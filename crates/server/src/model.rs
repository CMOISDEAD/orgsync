use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use orgsync_core::{AgendaKind, NodeView, TodoConfig};
pub use orgsync_protocol::*;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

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

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PullQuery {
    pub since: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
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

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentSummary {
    pub id: String,
    pub path: String,
    pub title: Option<String>,
    pub version: i64,
    pub open: i64,
    pub done: i64,
    pub todo: TodoKeywords,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentDetail {
    #[serde(flatten)]
    pub document: DocumentRecord,
    pub todo: TodoKeywords,
    pub nodes: Vec<NodeDetail>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TodoKeywords {
    pub todo: Vec<String>,
    pub done: Vec<String>,
}

impl From<TodoConfig> for TodoKeywords {
    fn from(config: TodoConfig) -> Self {
        Self {
            todo: config.todo,
            done: config.done,
        }
    }
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct NodeFilter {
    pub document_id: Option<String>,
    pub keyword: Option<String>,
    pub tag: Option<String>,
    pub done: Option<bool>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AgendaQuery {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub today: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AgendaItem {
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    #[serde(flatten)]
    pub kind: AgendaKind,
    pub path: String,
    pub node: NodeDetail,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateNode {
    pub document_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveNode {
    pub parent_id: Option<String>,
    pub after_id: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateDocument {
    pub path: String,
    pub preamble: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StatsQuery {
    pub today: Option<NaiveDate>,
    pub days: Option<i64>,
}

#[derive(Debug, Default, Serialize, ToSchema)]
pub struct Stats {
    pub open: i64,
    pub done: i64,
    pub overdue: i64,
    pub due_soon: i64,
    pub scheduled: i64,
    pub by_keyword: Vec<KeywordCount>,
    pub by_document: Vec<DocumentCount>,
    pub by_tag: Vec<TagCount>,
    pub completed: Vec<DayCount>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KeywordCount {
    pub keyword: String,
    pub done: bool,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentCount {
    pub document_id: String,
    pub path: String,
    pub open: i64,
    pub done: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagCount {
    pub tag: String,
    pub open: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayCount {
    pub date: NaiveDate,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ActiveClock {
    pub start: NaiveDateTime,
    pub path: String,
    pub node: NodeDetail,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReviewQuery {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub today: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Review {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub clocked_minutes: i64,
    pub by_day: Vec<DayMinutes>,
    pub by_tag: Vec<TagMinutes>,
    pub by_task: Vec<TaskMinutes>,
    pub completed: Vec<CompletedTask>,
    pub overdue: Vec<TaskRef>,
    pub events: Vec<AgendaItem>,
    pub upcoming: Vec<AgendaItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayMinutes {
    pub date: NaiveDate,
    pub minutes: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagMinutes {
    pub tag: Option<String>,
    pub minutes: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TaskMinutes {
    pub minutes: i64,
    pub path: String,
    pub node: NodeDetail,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompletedTask {
    pub at: NaiveDateTime,
    pub path: String,
    pub node: NodeDetail,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TaskRef {
    pub path: String,
    pub node: NodeDetail,
}
