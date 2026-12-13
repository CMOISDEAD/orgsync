use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;

use chrono::NaiveDate;
use orgsync_protocol::{NodeAction, render_document};
use orgsync_replica::{Client, Exchange, State, exchange};
use orgsync_server::{Store, router};
use tempfile::TempDir;

fn start_server(devices: usize) -> (String, Vec<String>) {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async move {
            let store = Store::open(":memory:").await.unwrap();
            let mut tokens = Vec::new();
            for index in 0..devices {
                tokens.push(
                    store
                        .add_device(&format!("device-{index}"))
                        .await
                        .unwrap()
                        .1,
                );
            }
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address: SocketAddr = listener.local_addr().unwrap();
            sender.send((address, tokens)).unwrap();
            axum::serve(listener, router(store)).await.unwrap();
        });
    });
    let (address, tokens) = receiver.recv().unwrap();
    (format!("http://{address}"), tokens)
}

struct Replica {
    dir: TempDir,
    state: State,
    client: Client,
}

impl Replica {
    fn new(url: &str, token: &str) -> Self {
        Self {
            dir: TempDir::new().unwrap(),
            state: State::default(),
            client: Client::new(url, token),
        }
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("state.json")
    }

    fn sync(&mut self) -> Exchange {
        let path = self.path();
        let outcome = exchange(&mut self.state, &path, &self.client).unwrap();
        assert!(
            outcome.offline.is_none() && outcome.warnings.is_empty(),
            "{outcome:?}"
        );
        outcome
    }

    fn text(&self, document_id: &str) -> String {
        let document = &self.state.documents[document_id];
        render_document(&document.preamble, &self.state.document_nodes(document_id))
    }
}

fn now() -> chrono::NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 13)
        .unwrap()
        .and_hms_opt(9, 30, 0)
        .unwrap()
}

#[test]
fn offline_edits_reach_other_replicas() {
    let (url, tokens) = start_server(2);
    let mut phone = Replica::new(&url, &tokens[0]);
    let mut laptop = Replica::new(&url, &tokens[1]);

    let document = phone
        .state
        .create_document("work/sprint.org", "#+TITLE: Sprint\n")
        .unwrap();
    let parent = phone
        .state
        .create_node(&document, None, "Checkout", Some("TODO"))
        .unwrap();
    let child = phone
        .state
        .create_node(&document, Some(&parent), "Fix rounding", Some("TODO"))
        .unwrap();
    let other = phone
        .state
        .create_node(&document, None, "Webhooks", None)
        .unwrap();
    phone
        .state
        .edit_node(
            &child,
            vec![NodeAction::SetTitle {
                title: "Fix totals rounding".into(),
            }],
            now(),
        )
        .unwrap();
    phone
        .state
        .edit_node(
            &child,
            vec![NodeAction::SetTags {
                tags: vec!["bug".into()],
            }],
            now(),
        )
        .unwrap();
    assert_eq!(phone.state.pending.len(), 4);
    phone.state.move_node(&other, None, None).unwrap();
    phone.sync();
    assert!(phone.state.pending.is_empty());

    laptop.sync();
    let expected = phone.text(&document);
    assert_eq!(laptop.text(&document), expected);
    assert!(expected.contains("* Webhooks"));
    assert!(expected.find("* Webhooks") < expected.find("* TODO Checkout"));
    assert!(expected.contains("** TODO Fix totals rounding :bug:"));

    laptop
        .state
        .edit_node(
            &child,
            vec![NodeAction::SetTodo {
                keyword: Some("DONE".into()),
            }],
            now(),
        )
        .unwrap();
    laptop.state.move_node(&child, None, Some(&parent)).unwrap();
    laptop.state.delete_node(&other).unwrap();
    laptop.sync();
    phone.sync();

    let text = phone.text(&document);
    assert_eq!(text, laptop.text(&document));
    assert!(text.contains("* DONE Fix totals rounding :bug:\n   CLOSED: [2026-12-13 Sun 09:30]"));
    assert!(!text.contains("Webhooks"));
}

#[test]
fn edits_made_while_a_push_is_in_flight_are_not_lost() {
    let (url, tokens) = start_server(1);
    let mut phone = Replica::new(&url, &tokens[0]);
    let document = phone.state.create_document("notes.org", "").unwrap();
    let node = phone
        .state
        .create_node(&document, None, "Commands", None)
        .unwrap();
    phone.sync();

    phone
        .state
        .edit_node(
            &node,
            vec![NodeAction::SetTitle {
                title: "Shell commands".into(),
            }],
            now(),
        )
        .unwrap();
    let batch = phone.state.next_batch(10);
    let results = phone.client.push(&batch).unwrap();
    phone
        .state
        .edit_node(
            &node,
            vec![NodeAction::SetTitle {
                title: "Useful shell commands".into(),
            }],
            now(),
        )
        .unwrap();
    phone
        .state
        .acknowledge(batch, results, &mut Exchange::default());
    let outcome = phone.sync();

    assert_eq!(outcome.conflicts, 0);
    assert!(phone.text(&document).contains("* Useful shell commands"));
    let mut fresh = Replica::new(&url, &tokens[0]);
    fresh.sync();
    assert_eq!(fresh.text(&document), phone.text(&document));
}
