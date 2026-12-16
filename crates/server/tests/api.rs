use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use orgsync_server::{Store, router};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Harness {
    app: Router,
    store: Store,
}

impl Harness {
    async fn new() -> Self {
        let store = Store::open(":memory:").await.unwrap();
        Self {
            app: router(store.clone()),
            store,
        }
    }

    async fn token(&self, name: &str) -> String {
        self.store.add_device(name).await.unwrap().1
    }

    async fn send(
        &self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, String) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        let body = match body {
            Some(value) => {
                builder = builder.header("content-type", "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .app
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    async fn json(&self, method: &str, uri: &str, token: &str, body: Option<Value>) -> Value {
        let (status, text) = self.send(method, uri, Some(token), body).await;
        assert!(status.is_success(), "{method} {uri} -> {status}: {text}");
        serde_json::from_str(&text).unwrap_or(Value::Null)
    }

    async fn text(&self, uri: &str, token: &str) -> String {
        let (status, text) = self.send("GET", uri, Some(token), None).await;
        assert!(status.is_success(), "{uri} -> {status}: {text}");
        text
    }

    async fn push(&self, token: &str, mutations: Value) -> Vec<Value> {
        let response = self
            .json(
                "POST",
                "/v1/sync/push",
                token,
                Some(json!({ "mutations": mutations })),
            )
            .await;
        response["results"].as_array().unwrap().clone()
    }

    async fn seed(&self, token: &str) {
        let results = self
            .push(
                token,
                json!([
                    document_upsert(),
                    node_upsert("m1", "n1", None, None, 1, "TODO Task\n"),
                    node_upsert("m2", "n2", None, Some("n1"), 2, "Child\n"),
                ]),
            )
            .await;
        assert!(
            results.iter().all(|result| result["status"] == "applied"),
            "{results:?}"
        );
    }
}

fn document_upsert() -> Value {
    json!({
        "mutation_id": "m-doc", "kind": "upsert_document", "document_id": "d1",
        "base_version": null, "path": "work/sprint.org", "preamble": "#+TITLE: Sprint\n"
    })
}

fn node_upsert(
    mutation_id: &str,
    node_id: &str,
    base: Option<i64>,
    parent: Option<&str>,
    level: i64,
    raw: &str,
) -> Value {
    json!({
        "mutation_id": mutation_id, "kind": "upsert_node", "node_id": node_id, "base_version": base,
        "document_id": "d1", "parent_id": parent, "position": "V", "level": level, "raw": raw
    })
}

#[tokio::test]
async fn rejects_missing_unknown_and_revoked_tokens() {
    let harness = Harness::new().await;
    let (device, token) = harness.store.add_device("laptop").await.unwrap();

    assert_eq!(
        harness.send("GET", "/health", None, None).await.0,
        StatusCode::OK
    );
    assert_eq!(
        harness.send("GET", "/v1/documents", None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        harness
            .send("GET", "/v1/documents", Some("osk_bad"), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        harness
            .send("GET", "/v1/documents", Some(&token), None)
            .await
            .0,
        StatusCode::OK
    );

    assert!(harness.store.revoke_device(&device.id).await.unwrap());
    assert_eq!(
        harness
            .send("GET", "/v1/documents", Some(&token), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn push_is_idempotent_and_pull_pages_by_seq() {
    let harness = Harness::new().await;
    let (laptop, phone) = (harness.token("laptop").await, harness.token("phone").await);
    harness.seed(&laptop).await;

    let replay = harness
        .push(
            &laptop,
            json!([
                document_upsert(),
                node_upsert("m1", "n1", None, None, 1, "TODO Task\n")
            ]),
        )
        .await;
    assert_eq!(
        replay[0],
        json!({ "status": "applied", "version": 1, "seq": 1 })
    );
    assert_eq!(
        replay[1],
        json!({ "status": "applied", "version": 1, "seq": 2 })
    );

    let everything = harness
        .json("GET", "/v1/sync/pull?since=0", &phone, None)
        .await;
    assert_eq!(
        (
            everything["documents"].as_array().unwrap().len(),
            everything["nodes"].as_array().unwrap().len()
        ),
        (1, 2)
    );
    assert_eq!(
        (
            everything["next_since"].clone(),
            everything["has_more"].clone()
        ),
        (json!(3), json!(false))
    );

    let first = harness
        .json("GET", "/v1/sync/pull?since=0&limit=2", &phone, None)
        .await;
    assert_eq!(
        (first["next_since"].clone(), first["has_more"].clone()),
        (json!(2), json!(true))
    );
    let rest = harness
        .json("GET", "/v1/sync/pull?since=2&limit=2", &phone, None)
        .await;
    assert_eq!(rest["nodes"][0]["id"], "n2");
    assert_eq!(rest["has_more"], false);

    let org = harness.text("/v1/documents/d1/org", &phone).await;
    assert_eq!(org, "#+TITLE: Sprint\n* TODO Task\n** Child\n");
}

#[tokio::test]
async fn stale_pushes_merge_or_fork_a_conflict_copy() {
    let harness = Harness::new().await;
    let (laptop, phone) = (harness.token("laptop").await, harness.token("phone").await);
    let original = "TODO Task\n  SCHEDULED: <2026-12-14 Mon>\n";
    harness
        .push(
            &laptop,
            json!([
                document_upsert(),
                node_upsert("m1", "n1", None, None, 1, original)
            ]),
        )
        .await;

    harness
        .push(
            &laptop,
            json!([node_upsert(
                "m2",
                "n1",
                Some(1),
                None,
                1,
                "TODO Task\n  SCHEDULED: <2026-12-15 Tue>\n"
            )]),
        )
        .await;
    let merged = harness
        .push(
            &phone,
            json!([node_upsert(
                "p1",
                "n1",
                Some(1),
                None,
                1,
                "TODO Task :x:\n  SCHEDULED: <2026-12-14 Mon>\n"
            )]),
        )
        .await;
    assert_eq!(merged[0]["status"], "merged");
    assert_eq!(
        merged[0]["record"]["raw"],
        "TODO Task :x:\n  SCHEDULED: <2026-12-15 Tue>\n"
    );
    assert_eq!(merged[0]["record"]["version"], 3);

    harness
        .push(
            &laptop,
            json!([node_upsert(
                "m3",
                "n1",
                Some(3),
                None,
                1,
                "TODO A title :x:\n  SCHEDULED: <2026-12-15 Tue>\n"
            )]),
        )
        .await;
    let conflict = harness
        .push(
            &phone,
            json!([node_upsert(
                "p2",
                "n1",
                Some(3),
                None,
                1,
                "TODO B title :x:\n  SCHEDULED: <2026-12-15 Tue>\n"
            )]),
        )
        .await;
    assert_eq!(conflict[0]["status"], "conflict");
    assert_eq!(
        conflict[0]["record"]["raw"],
        "TODO A title :x:\n  SCHEDULED: <2026-12-15 Tue>\n"
    );

    let copies = harness
        .json("GET", "/v1/nodes?tag=CONFLICT", &laptop, None)
        .await;
    let copy = &copies[0];
    assert_eq!(copy["id"], conflict[0]["conflict_node_id"]);
    assert_eq!(copy["view"]["title"], "B title");
    assert_eq!(copy["view"]["tags"], json!(["x", "CONFLICT"]));
    assert_eq!(copy["view"]["id"], copy["id"]);
}

#[tokio::test]
async fn deleting_a_node_tombstones_its_subtree() {
    let harness = Harness::new().await;
    let (laptop, phone) = (harness.token("laptop").await, harness.token("phone").await);
    harness.seed(&laptop).await;

    let stale = harness
        .push(&laptop, json!([{ "mutation_id": "d0", "kind": "delete_node", "node_id": "n1", "base_version": 0 }]))
        .await;
    assert_eq!(stale[0]["status"], "conflict");

    harness
        .push(&laptop, json!([{ "mutation_id": "d1", "kind": "delete_node", "node_id": "n1", "base_version": 1 }]))
        .await;
    let changes = harness
        .json("GET", "/v1/sync/pull?since=3", &phone, None)
        .await;
    let deleted: Vec<(&str, bool)> = changes["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            (
                node["id"].as_str().unwrap(),
                node["deleted"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(deleted, [("n1", true), ("n2", true)]);
    assert_eq!(
        harness.text("/v1/documents/d1/org", &phone).await,
        "#+TITLE: Sprint\n"
    );
}

#[tokio::test]
async fn actions_apply_org_semantics_and_feed_the_agenda() {
    let harness = Harness::new().await;
    let token = harness.token("web").await;

    let document = harness
        .json(
            "POST",
            "/v1/documents",
            &token,
            Some(json!({ "path": "home.org", "preamble": "#+TITLE: Home\n" })),
        )
        .await;
    let node = harness
        .json(
            "POST",
            "/v1/nodes",
            &token,
            Some(json!({ "document_id": document["id"], "title": "Pay rent", "keyword": "TODO" })),
        )
        .await;
    let actions = format!("/v1/nodes/{}/actions", node["id"].as_str().unwrap());

    let invalid = harness
        .send(
            "POST",
            &actions,
            Some(&token),
            Some(json!({ "action": "set_planning", "kind": "deadline", "timestamp": "tomorrow" })),
        )
        .await;
    assert_eq!(invalid.0, StatusCode::BAD_REQUEST);

    harness
        .json("POST", &actions, &token, Some(json!({ "action": "set_planning", "kind": "deadline", "timestamp": "<2026-12-20 Sun +1m>" })))
        .await;
    let done = harness
        .json(
            "POST",
            &actions,
            &token,
            Some(json!({ "action": "set_todo", "keyword": "DONE" })),
        )
        .await;
    assert_eq!(done["view"]["keyword"], "TODO");
    assert_eq!(done["view"]["planning"]["deadline"]["date"], "2027-01-20");
    assert_eq!(done["version"], 3);

    let agenda = harness
        .json(
            "GET",
            "/v1/agenda?from=2026-12-13&to=2027-01-31&today=2026-12-13",
            &token,
            None,
        )
        .await;
    let entries = agenda.as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (
            entries[0]["date"].clone(),
            entries[0]["kind"].clone(),
            entries[0]["path"].clone()
        ),
        (json!("2027-01-20"), json!("deadline"), json!("home.org"))
    );

    let documents = harness.json("GET", "/v1/documents", &token, None).await;
    assert_eq!(documents[0]["title"], "Home");
    assert_eq!(
        (documents[0]["open"].clone(), documents[0]["done"].clone()),
        (json!(1), json!(0))
    );
}

impl Harness {
    async fn create(
        &self,
        token: &str,
        document_id: &Value,
        title: &str,
        keyword: Option<&str>,
    ) -> String {
        let node = self
            .json(
                "POST",
                "/v1/nodes",
                token,
                Some(json!({ "document_id": document_id, "title": title, "keyword": keyword })),
            )
            .await;
        node["id"].as_str().unwrap().to_string()
    }

    async fn action(&self, token: &str, id: &str, action: Value) -> Value {
        self.json(
            "POST",
            &format!("/v1/nodes/{id}/actions"),
            token,
            Some(action),
        )
        .await
    }

    async fn headlines(&self, token: &str, document_id: &Value) -> Vec<String> {
        let org = self
            .text(
                &format!("/v1/documents/{}/org", document_id.as_str().unwrap()),
                token,
            )
            .await;
        org.lines()
            .filter(|line| line.starts_with('*'))
            .map(str::to_string)
            .collect()
    }
}

#[tokio::test]
async fn moving_nodes_reorders_and_reparents_subtrees() {
    let harness = Harness::new().await;
    let token = harness.token("web").await;
    let document = harness
        .json(
            "POST",
            "/v1/documents",
            &token,
            Some(json!({ "path": "tree.org" })),
        )
        .await;
    let a = harness.create(&token, &document["id"], "A", None).await;
    let b = harness.create(&token, &document["id"], "B", None).await;
    let c = harness.create(&token, &document["id"], "C", None).await;
    let child = harness
        .json(
            "POST",
            "/v1/nodes",
            &token,
            Some(json!({ "document_id": document["id"], "parent_id": a, "title": "A1" })),
        )
        .await;

    let move_to = |id: &str| format!("/v1/nodes/{id}/move");
    harness
        .json(
            "POST",
            &move_to(&c),
            &token,
            Some(json!({ "parent_id": null, "after_id": null })),
        )
        .await;
    harness
        .json(
            "POST",
            &move_to(&a),
            &token,
            Some(json!({ "parent_id": b, "after_id": null })),
        )
        .await;
    assert_eq!(
        harness.headlines(&token, &document["id"]).await,
        ["* C", "* B", "** A", "*** A1"]
    );

    let cycle = harness
        .send(
            "POST",
            &move_to(&a),
            Some(&token),
            Some(json!({ "parent_id": child["id"] })),
        )
        .await;
    assert_eq!(cycle.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn stats_summarize_open_done_and_deadlines() {
    let harness = Harness::new().await;
    let token = harness.token("web").await;
    let document = harness
        .json(
            "POST",
            "/v1/documents",
            &token,
            Some(json!({ "path": "work.org" })),
        )
        .await;
    let late = harness
        .create(&token, &document["id"], "Late", Some("TODO"))
        .await;
    let soon = harness
        .create(&token, &document["id"], "Soon", Some("TODO"))
        .await;
    let finished = harness
        .create(&token, &document["id"], "Finished", Some("TODO"))
        .await;
    harness
        .create(&token, &document["id"], "Plain note", None)
        .await;
    let deadline = |date: &str| json!({ "action": "set_planning", "kind": "deadline", "timestamp": format!("<{date}>") });
    harness.action(&token, &late, deadline("2026-12-01")).await;
    harness.action(&token, &soon, deadline("2026-12-16")).await;
    harness
        .action(
            &token,
            &late,
            json!({ "action": "set_tags", "tags": ["backend"] }),
        )
        .await;
    harness
        .action(
            &token,
            &finished,
            json!({ "action": "set_todo", "keyword": "DONE" }),
        )
        .await;

    let today = chrono::Local::now().date_naive();
    let stats = harness
        .json(
            "GET",
            &format!("/v1/stats?today={today}&days=7"),
            &token,
            None,
        )
        .await;
    assert_eq!(
        (stats["open"].clone(), stats["done"].clone()),
        (json!(2), json!(1))
    );
    assert_eq!(stats["by_tag"], json!([{ "tag": "backend", "open": 1 }]));
    assert_eq!(stats["completed"].as_array().unwrap().len(), 7);
    assert_eq!(
        stats["completed"][6],
        json!({ "date": today.to_string(), "count": 1 })
    );

    let fixed = harness
        .json("GET", "/v1/stats?today=2026-12-13", &token, None)
        .await;
    assert_eq!(
        (fixed["overdue"].clone(), fixed["due_soon"].clone()),
        (json!(1), json!(1))
    );
}

#[tokio::test]
async fn clocks_switch_and_feed_the_weekly_review() {
    let harness = Harness::new().await;
    let token = harness.token("web").await;
    harness
        .push(
            &token,
            json!([
                document_upsert(),
                node_upsert("m1", "n1", None, None, 1,
                    "TODO Forms :work:\n:LOGBOOK:\nCLOCK: [2026-12-14 Mon 09:00]--[2026-12-14 Mon 10:30] =>  1:30\n:END:\n"),
                node_upsert("m2", "n2", None, Some("n1"), 2,
                    "TODO Sub\n:LOGBOOK:\nCLOCK: [2026-12-15 Tue 23:30]--[2026-12-16 Wed 00:30] =>  1:00\n:END:\n"),
                node_upsert("m3", "n3", None, None, 1, "Planning\n<2026-12-02 Wed 09:00-10:00 +2w>\n"),
            ]),
        )
        .await;

    let review = harness
        .json(
            "GET",
            "/v1/review?from=2026-12-14&to=2026-12-20&today=2026-12-15",
            &token,
            None,
        )
        .await;
    assert_eq!(review["clocked_minutes"], json!(150));
    let per_day: Vec<_> = review["by_day"].as_array().unwrap()[..3]
        .iter()
        .map(|day| day["minutes"].clone())
        .collect();
    assert_eq!(per_day, [json!(90), json!(30), json!(30)]);
    assert_eq!(review["by_tag"], json!([{ "tag": "work", "minutes": 150 }]));
    assert_eq!(review["events"].as_array().unwrap().len(), 1);
    assert_eq!(review["events"][0]["date"], json!("2026-12-16"));
    assert_eq!(review["events"][0]["end_time"], json!("10:00:00"));

    let clock_in = json!({ "action": "clock_in" });
    harness.action(&token, "n1", clock_in.clone()).await;
    harness.action(&token, "n2", clock_in).await;
    let active = harness.json("GET", "/v1/clock", &token, None).await;
    assert_eq!(active["node"]["id"], json!("n2"));
    let nodes = harness.json("GET", "/v1/nodes", &token, None).await;
    let running: Vec<_> = nodes
        .as_array()
        .unwrap()
        .iter()
        .filter(|node| {
            node["view"]["clocks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|clock| clock["end"].is_null())
        })
        .map(|node| node["id"].clone())
        .collect();
    assert_eq!(running, [json!("n2")]);
}

#[test]
fn committed_openapi_spec_matches_the_code() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi.json");
    let generated = format!("{}\n", orgsync_server::openapi_json());
    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        std::fs::write(path, &generated).unwrap();
    }
    let committed = std::fs::read_to_string(path).unwrap();
    assert!(
        committed == generated,
        "openapi.json is stale; run `UPDATE_OPENAPI=1 cargo test -p orgsync-server`"
    );
}
