use chrono::{NaiveDate, NaiveTime};
use orgsync_core::{AgendaKind, NodeView, PlanningKind, TodoConfig};
pub use orgsync_protocol::*;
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

#[derive(Debug, Deserialize)]
pub struct PullQuery {
    pub since: Option<i64>,
    pub limit: Option<i64>,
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
