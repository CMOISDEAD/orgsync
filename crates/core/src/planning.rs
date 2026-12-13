use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::timestamp::Timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PlanningKind {
    Scheduled,
    Deadline,
    Closed,
}

impl PlanningKind {
    pub const ALL: [Self; 3] = [Self::Scheduled, Self::Deadline, Self::Closed];

    pub fn keyword(self) -> &'static str {
        match self {
            Self::Scheduled => "SCHEDULED",
            Self::Deadline => "DEADLINE",
            Self::Closed => "CLOSED",
        }
    }

    fn from_keyword(keyword: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.keyword() == keyword)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Planning {
    pub scheduled: Option<Timestamp>,
    pub deadline: Option<Timestamp>,
    pub closed: Option<Timestamp>,
}

impl Planning {
    pub fn get(&self, kind: PlanningKind) -> Option<&Timestamp> {
        match kind {
            PlanningKind::Scheduled => self.scheduled.as_ref(),
            PlanningKind::Deadline => self.deadline.as_ref(),
            PlanningKind::Closed => self.closed.as_ref(),
        }
    }

    fn slot(&mut self, kind: PlanningKind) -> &mut Option<Timestamp> {
        match kind {
            PlanningKind::Scheduled => &mut self.scheduled,
            PlanningKind::Deadline => &mut self.deadline,
            PlanningKind::Closed => &mut self.closed,
        }
    }
}

pub(crate) struct PlanningItem {
    pub kind: PlanningKind,
    pub timestamp: Option<Timestamp>,
    pub span: Range<usize>,
}

static ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(SCHEDULED|DEADLINE|CLOSED):\s*([<\[][^>\]]*[>\]])").expect("valid regex")
});

pub(crate) fn parse_line(line: &str) -> Option<Vec<PlanningItem>> {
    let trimmed = line.trim_start();
    if !PlanningKind::ALL.iter().any(|kind| {
        trimmed
            .strip_prefix(kind.keyword())
            .is_some_and(|rest| rest.starts_with(':'))
    }) {
        return None;
    }
    let items = ITEM
        .captures_iter(line)
        .filter_map(|captures| {
            Some(PlanningItem {
                kind: PlanningKind::from_keyword(&captures[1])?,
                timestamp: Timestamp::parse(&captures[2]),
                span: captures.get(0)?.range(),
            })
        })
        .collect();
    Some(items)
}

pub(crate) fn to_planning(items: &[PlanningItem]) -> Planning {
    let mut planning = Planning::default();
    for item in items {
        *planning.slot(item.kind) = item.timestamp.clone();
    }
    planning
}
