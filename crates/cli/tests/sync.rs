use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;

use orgsync_cli::client::Client;
use orgsync_cli::engine::{Report, sync};
use orgsync_server::{Store, router};
use tempfile::TempDir;

struct Server {
    url: String,
    tokens: Vec<String>,
}

fn start_server(devices: usize) -> Server {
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
    Server {
        url: format!("http://{address}"),
        tokens,
    }
}

struct Device {
    root: TempDir,
    state_dir: TempDir,
    client: Client,
    token: String,
}

impl Device {
    fn new(server: &Server, index: usize) -> Self {
        Self {
            root: TempDir::new().unwrap(),
            state_dir: TempDir::new().unwrap(),
            client: Client::new(&server.url, &server.tokens[index]),
            token: server.tokens[index].clone(),
        }
    }

    fn state(&self) -> PathBuf {
        self.state_dir.path().join("state.json")
    }

    fn sync(&self) -> Report {
        self.sync_with(&self.client)
    }

    fn sync_with(&self, client: &Client) -> Report {
        let report = sync(self.root.path(), &self.state(), client).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        report
    }

    fn write(&self, path: &str, text: &str) {
        let target = self.root.path().join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.path().join(path)).unwrap()
    }

    fn edit(&self, path: &str, from: &str, to: &str) {
        let text = self.read(path);
        assert!(text.contains(from), "{from:?} not in {text}");
        self.write(path, &text.replacen(from, to, 1));
    }
}

#[test]
fn two_devices_converge_on_edits_and_deletes() {
    let server = start_server(2);
    let (laptop, desktop) = (Device::new(&server, 0), Device::new(&server, 1));
    laptop.write(
        "work/sprint.org",
        "#+TITLE: Sprint\n\n* TODO Implement login :backend:\n  SCHEDULED: <2026-12-14 Mon>\n** Bugs\n   - token refresh\n* TODO Write docs\n",
    );

    laptop.sync();
    let synced = laptop.read("work/sprint.org");
    assert_eq!(synced.matches(":ID:").count(), 3);

    assert_eq!(laptop.sync().pushed, 0);

    desktop.sync();
    assert_eq!(desktop.read("work/sprint.org"), synced);
    assert_eq!(desktop.sync().pushed, 0);

    desktop.edit("work/sprint.org", "* TODO Write docs", "* DONE Write docs");
    let with_new = format!("{}* TODO Review PR\n", desktop.read("work/sprint.org"));
    desktop.write("work/sprint.org", &with_new);
    desktop.sync();
    laptop.sync();
    assert_eq!(
        laptop.read("work/sprint.org"),
        desktop.read("work/sprint.org")
    );
    assert!(
        laptop
            .read("work/sprint.org")
            .contains("* TODO Review PR\n")
    );

    let text = laptop.read("work/sprint.org");
    let start = text.find("** Bugs").unwrap();
    let end = text.find("* DONE Write docs").unwrap();
    laptop.write(
        "work/sprint.org",
        &format!("{}{}", &text[..start], &text[end..]),
    );
    laptop.sync();
    desktop.sync();
    assert_eq!(
        desktop.read("work/sprint.org"),
        laptop.read("work/sprint.org")
    );
    assert!(!desktop.read("work/sprint.org").contains("Bugs"));

    fs::remove_file(laptop.root.path().join("work/sprint.org")).unwrap();
    laptop.sync();
    let report = desktop.sync();
    assert_eq!(report.removed, ["work/sprint.org"]);
}

#[test]
fn offline_edits_are_queued_and_merged() {
    let server = start_server(2);
    let (laptop, phone) = (Device::new(&server, 0), Device::new(&server, 1));
    laptop.write(
        "home.org",
        "* TODO Pay rent\n  DEADLINE: <2026-12-20 Sun>\n  notes\n",
    );
    laptop.sync();
    phone.sync();

    let unreachable = Client::new("http://127.0.0.1:1", &laptop.token);
    laptop.edit("home.org", "<2026-12-20 Sun>", "<2026-12-22 Tue>");
    let offline = laptop.sync_with(&unreachable);
    assert!(offline.offline.is_some());
    assert_eq!(offline.pending, 1);

    phone.edit("home.org", "* TODO Pay rent", "* TODO Pay rent :home:");
    phone.sync();

    let back = laptop.sync();
    assert_eq!((back.offline.is_none(), back.pending), (true, 0));
    let merged = laptop.read("home.org");
    assert!(
        merged.starts_with("* TODO Pay rent :home:\n  DEADLINE: <2026-12-22 Tue>\n"),
        "{merged}"
    );
    phone.sync();
    assert_eq!(phone.read("home.org"), merged);

    laptop.edit("home.org", "Pay rent :home:", "Pay rent today :home:");
    phone.edit("home.org", "Pay rent :home:", "Pay the rent :home:");
    laptop.sync();
    let conflicted = phone.sync();
    assert_eq!(conflicted.conflicts, 1);
    laptop.sync();
    let text = laptop.read("home.org");
    assert_eq!(text, phone.read("home.org"));
    assert!(text.contains("* TODO Pay rent today :home:\n"), "{text}");
    assert!(
        text.contains("* TODO Pay the rent :home:CONFLICT:\n"),
        "{text}"
    );
    assert_eq!((laptop.sync().pushed, phone.sync().pushed), (0, 0));
}

#[test]
fn same_path_created_on_two_devices_is_merged() {
    let server = start_server(2);
    let (laptop, desktop) = (Device::new(&server, 0), Device::new(&server, 1));
    laptop.write("notes.org", "#+TITLE: Notes\n* Git\n  git log --oneline\n");
    desktop.write("notes.org", "#+TITLE: Notes\n* CSS\n  .container\n");

    laptop.sync();
    desktop.sync();
    laptop.sync();

    let text = desktop.read("notes.org");
    assert_eq!(laptop.read("notes.org"), text);
    assert!(text.starts_with("#+TITLE: Notes\n* Git\n"), "{text}");
    assert!(text.contains("* CSS\n"), "{text}");
}
