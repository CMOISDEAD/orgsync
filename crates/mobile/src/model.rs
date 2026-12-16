use chrono::NaiveDateTime;
use orgsync_core::{AgendaKind, Clock, Timestamp, TodoConfig};

#[derive(Debug, Clone, uniffi::Record)]
pub struct Settings {
    pub server: String,
    pub token: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncReport {
    pub pushed: u32,
    pub pulled: u32,
    pub conflicts: u32,
    pub pending: u32,
    pub offline: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Keywords {
    pub todo: Vec<String>,
    pub done: Vec<String>,
}

impl From<&TodoConfig> for Keywords {
    fn from(config: &TodoConfig) -> Self {
        Self {
            todo: config.todo.clone(),
            done: config.done.clone(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DocumentItem {
    pub id: String,
    pub path: String,
    pub title: String,
    pub open: u32,
    pub done: u32,
    pub keywords: Keywords,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Stamp {
    pub date: String,
    pub time: Option<String>,
    pub repeater: Option<String>,
    pub org: String,
}

impl From<&Timestamp> for Stamp {
    fn from(timestamp: &Timestamp) -> Self {
        Self {
            date: timestamp.date.format("%Y-%m-%d").to_string(),
            time: timestamp.time.map(|time| time.format("%H:%M").to_string()),
            repeater: timestamp
                .repeater
                .map(|repeater| format!("{}{}", repeater.kind.symbol(), repeater.interval)),
            org: timestamp.to_string(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NodeItem {
    pub id: String,
    pub document_id: String,
    pub parent_id: Option<String>,
    pub level: u32,
    pub keyword: Option<String>,
    pub is_done: bool,
    pub priority: Option<String>,
    pub title: String,
    pub tags: Vec<String>,
    pub scheduled: Option<Stamp>,
    pub deadline: Option<Stamp>,
    pub closed: Option<Stamp>,
    pub body: String,
    pub has_children: bool,
    pub ancestors: Vec<String>,
    pub subtasks: u32,
    pub subtasks_done: u32,
    pub clocked_minutes: u32,
    pub clock_start: Option<String>,
    pub clocks: Vec<ClockEntry>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ClockEntry {
    pub start: String,
    pub end: Option<String>,
    pub minutes: u32,
}

impl From<&Clock> for ClockEntry {
    fn from(clock: &Clock) -> Self {
        Self {
            start: format_datetime(clock.start),
            end: clock.end.map(format_datetime),
            minutes: clock.end.map_or(0, |end| minutes(clock.start, end)),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ActiveClockItem {
    pub start: String,
    pub path: String,
    pub node: NodeItem,
}

pub fn format_datetime(at: NaiveDateTime) -> String {
    at.format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn minutes(start: NaiveDateTime, end: NaiveDateTime) -> u32 {
    u32::try_from((end - start).num_minutes().max(0)).unwrap_or(u32::MAX)
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TaskEntry {
    pub depth: u32,
    pub node: NodeItem,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TaskGroup {
    pub path: String,
    pub breadcrumb: Vec<String>,
    pub entries: Vec<TaskEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AgendaKindItem {
    DeadlineOverdue,
    Deadline,
    DeadlineUpcoming,
    ScheduledPast,
    Scheduled,
    Event,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AgendaItem {
    pub date: String,
    pub time: Option<String>,
    pub end_time: Option<String>,
    pub kind: AgendaKindItem,
    pub days: i64,
    pub path: String,
    pub node: NodeItem,
}

pub fn agenda_kind(kind: AgendaKind) -> (AgendaKindItem, i64) {
    match kind {
        AgendaKind::DeadlineOverdue { days } => (AgendaKindItem::DeadlineOverdue, days),
        AgendaKind::Deadline => (AgendaKindItem::Deadline, 0),
        AgendaKind::DeadlineUpcoming { days } => (AgendaKindItem::DeadlineUpcoming, days),
        AgendaKind::ScheduledPast { days } => (AgendaKindItem::ScheduledPast, days),
        AgendaKind::Scheduled => (AgendaKindItem::Scheduled, 0),
        AgendaKind::Event => (AgendaKindItem::Event, 0),
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NodeEdit {
    pub keyword: Option<String>,
    pub priority: Option<String>,
    pub title: String,
    pub tags: Vec<String>,
    pub scheduled: Option<String>,
    pub deadline: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MoveDirection {
    Up,
    Down,
    Demote,
    Promote,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MobileError {
    #[error("not configured")]
    NotConfigured,
    #[error("not found")]
    NotFound,
    #[error("{reason}")]
    Invalid { reason: String },
    #[error("{reason}")]
    Server { reason: String },
    #[error("{reason}")]
    Storage { reason: String },
}

impl MobileError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid {
            reason: message.into(),
        }
    }

    pub fn storage(error: impl std::fmt::Display) -> Self {
        Self::Storage {
            reason: error.to_string(),
        }
    }
}

impl From<orgsync_replica::EditError> for MobileError {
    fn from(error: orgsync_replica::EditError) -> Self {
        match error {
            orgsync_replica::EditError::NotFound => Self::NotFound,
            orgsync_replica::EditError::Invalid(reason) => Self::Invalid { reason },
        }
    }
}
