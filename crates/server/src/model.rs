use chrono::{NaiveDate, NaiveTime};
use orgsync_core::{AgendaKind, Node, NodeView, PlanningKind, TodoConfig};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub last_seen: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct DocumentRecord {
    pub id: String,
    pub path: String,
    pub preamble: String,
    pub version: i64,
    pub seq: i64,
    pub deleted: bool,
}

impl DocumentRecord {
    pub fn todo_config(&self) -> TodoConfig {
        TodoConfig::from_text(&self.preamble)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow)]
pub struct NodeRecord {
    pub id: String,
    pub document_id: String,
    pub parent_id: Option<String>,
    pub position: String,
    pub level: i64,
    pub raw: String,
    pub version: i64,
    pub seq: i64,
    pub deleted: bool,
}

impl NodeRecord {
    pub fn node(&self) -> Node {
        Node::new(usize::try_from(self.level).unwrap_or(1), self.raw.clone())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MutationEnvelope {
    pub mutation_id: String,
    #[serde(flatten)]
    pub mutation: Mutation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mutation {
    UpsertDocument {
        document_id: String,
        base_version: Option<i64>,
        path: String,
        preamble: String,
    },
    DeleteDocument {
        document_id: String,
        base_version: Option<i64>,
    },
    UpsertNode(NodeUpsert),
    DeleteNode {
        node_id: String,
        base_version: Option<i64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeUpsert {
    pub node_id: String,
    pub base_version: Option<i64>,
    pub document_id: String,
    pub parent_id: Option<String>,
    pub position: String,
    pub level: i64,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum MutationResult {
    Applied {
        version: i64,
        seq: i64,
    },
    Merged {
        record: Record,
    },
    Conflict {
        record: Record,
        conflict_node_id: Option<String>,
    },
    Ignored,
    Rejected {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Record {
    Document(DocumentRecord),
    Node(NodeRecord),
}

#[derive(Debug, Deserialize)]
pub struct PushRequest {
    pub mutations: Vec<MutationEnvelope>,
}

#[derive(Debug, Serialize)]
pub struct PushResponse {
    pub results: Vec<MutationResult>,
}

#[derive(Debug, Deserialize)]
pub struct PullQuery {
    pub since: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PullResponse {
    pub documents: Vec<DocumentRecord>,
    pub nodes: Vec<NodeRecord>,
    pub next_since: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodeDetail {
    #[serde(flatten)]
    pub record: NodeRecord,
    pub view: NodeView,
}

impl NodeDetail {
    pub fn new(record: NodeRecord, config: &TodoConfig) -> Self {
        let view = record.node().view(config);
        Self { record, view }
    }
}

#[derive(Debug, Serialize)]
pub struct DocumentSummary {
    pub id: String,
    pub path: String,
    pub title: Option<String>,
    pub version: i64,
    pub open: i64,
    pub done: i64,
}

#[derive(Debug, Serialize)]
pub struct DocumentDetail {
    #[serde(flatten)]
    pub document: DocumentRecord,
    pub nodes: Vec<NodeDetail>,
}

#[derive(Debug, Default, Deserialize)]
pub struct NodeFilter {
    pub document_id: Option<String>,
    pub keyword: Option<String>,
    pub tag: Option<String>,
    pub done: Option<bool>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AgendaQuery {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub today: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct AgendaItem {
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    #[serde(flatten)]
    pub kind: AgendaKind,
    pub path: String,
    pub node: NodeDetail,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum NodeAction {
    SetTodo {
        keyword: Option<String>,
    },
    SetPriority {
        priority: Option<char>,
    },
    SetTitle {
        title: String,
    },
    SetTags {
        tags: Vec<String>,
    },
    SetPlanning {
        kind: PlanningKind,
        timestamp: Option<String>,
    },
    SetProperty {
        key: String,
        value: Option<String>,
    },
    SetBody {
        body: String,
    },
}

#[derive(Debug, Deserialize)]
pub struct CreateNode {
    pub document_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDocument {
    pub path: String,
    pub preamble: Option<String>,
}
