use std::net::SocketAddr;
use std::sync::mpsc;

use orgsync_mobile::{AgendaKindItem, MoveDirection, NodeEdit, Replica};
use orgsync_server::{Store, router};
use tempfile::TempDir;

fn start_server() -> (String, String) {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async move {
            let store = Store::open(":memory:").await.unwrap();
            let token = store.add_device("phone").await.unwrap().1;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address: SocketAddr = listener.local_addr().unwrap();
            sender.send((address, token)).unwrap();
            axum::serve(listener, router(store)).await.unwrap();
        });
    });
    let (address, token) = receiver.recv().unwrap();
    (format!("http://{address}"), token)
}

#[test]
fn phone_edits_persist_and_sync() {
    let (url, token) = start_server();
    let dir = TempDir::new().unwrap();
    let data = dir.path().to_string_lossy().to_string();
    let phone = Replica::open(data.clone()).unwrap();
    phone.configure(url.clone(), token.clone()).unwrap();

    let document = phone
        .create_document("work/sprint".into(), Some("Sprint".into()))
        .unwrap();
    let checkout = phone
        .create_node(
            document.clone(),
            None,
            "Checkout".into(),
            Some("TODO".into()),
        )
        .unwrap();
    let standup = phone
        .create_node(
            document.clone(),
            None,
            "Standup".into(),
            Some("TODO".into()),
        )
        .unwrap();
    phone
        .update_node(
            standup.clone(),
            NodeEdit {
                keyword: Some("TODO".into()),
                priority: Some("A".into()),
                title: "Daily standup".into(),
                tags: vec!["meeting".into()],
                scheduled: Some("2026-12-14".into()),
                deadline: None,
                body: "Notes".into(),
            },
        )
        .unwrap();
    phone.move_node(standup.clone(), MoveDirection::Up).unwrap();
    phone
        .move_node(checkout.clone(), MoveDirection::Demote)
        .unwrap();
    assert!(phone.move_node(standup.clone(), MoveDirection::Up).is_err());
    phone.toggle_done(checkout.clone()).unwrap();

    let report = phone.sync().unwrap();
    assert!(
        report.offline.is_none() && report.pending == 0,
        "{report:?}"
    );

    let reopened = Replica::open(data).unwrap();
    let outline = reopened.outline(document.clone());
    assert_eq!(outline.len(), 2);
    assert_eq!(outline[0].title, "Daily standup");
    assert_eq!(outline[0].priority.as_deref(), Some("A"));
    assert_eq!(outline[1].level, 2);
    assert!(outline[1].is_done && outline[1].closed.is_some());
    assert_eq!(outline[1].ancestors, ["Daily standup"]);
    assert_eq!((outline[0].subtasks, outline[0].subtasks_done), (1, 1));
    assert_eq!(reopened.documents()[0].title, "Sprint");

    let groups = reopened.tasks(String::new(), true);
    assert_eq!(groups.len(), 1);
    let depths: Vec<u32> = groups[0].entries.iter().map(|entry| entry.depth).collect();
    assert_eq!(depths, [0, 1]);
    assert_eq!(reopened.tasks(String::new(), false)[0].entries.len(), 1);

    let agenda = reopened
        .agenda(
            "2026-12-14".into(),
            "2026-12-20".into(),
            "2026-12-14".into(),
        )
        .unwrap();
    assert_eq!(agenda.len(), 1);
    assert_eq!(agenda[0].kind, AgendaKindItem::Scheduled);
    assert_eq!(agenda[0].path, "work/sprint.org");

    reopened.clock_in(checkout.clone()).unwrap();
    reopened.clock_in(standup.clone()).unwrap();
    assert!(reopened.clock_in(standup.clone()).is_err());
    let active = reopened.active_clock().unwrap();
    assert_eq!(active.node.id, standup);
    let checkout_item = reopened.node(checkout.clone()).unwrap();
    assert!(checkout_item.clock_start.is_none() && checkout_item.clocks.len() == 1);
    reopened.clock_out(standup.clone()).unwrap();
    assert!(reopened.active_clock().is_none());
    reopened.sync().unwrap();

    let laptop_dir = TempDir::new().unwrap();
    let laptop = Replica::open(laptop_dir.path().to_string_lossy().to_string()).unwrap();
    laptop.configure(url, token).unwrap();
    laptop.sync().unwrap();
    assert_eq!(
        laptop.org_source(document.clone()).unwrap(),
        reopened.org_source(document).unwrap()
    );
}
