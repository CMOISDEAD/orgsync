use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::node::NodeView;
use crate::timestamp::Timestamp;

pub const DEFAULT_DEADLINE_WARNING_DAYS: i64 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgendaKind {
    DeadlineOverdue { days: i64 },
    Deadline,
    DeadlineUpcoming { days: i64 },
    ScheduledPast { days: i64 },
    Scheduled,
    Event,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgendaEntry {
    pub index: usize,
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub kind: AgendaKind,
}

pub fn agenda(
    views: &[NodeView],
    from: NaiveDate,
    to: NaiveDate,
    today: NaiveDate,
) -> Vec<AgendaEntry> {
    let mut entries = Vec::new();
    let today_in_range = (from..=to).contains(&today);
    for (index, view) in views.iter().enumerate() {
        let mut push = |date, timestamp: &Timestamp, kind| {
            entries.push(AgendaEntry {
                index,
                date,
                time: timestamp.time,
                end_time: timestamp.end_time,
                kind,
            })
        };
        let pending = !view.is_done && today_in_range;

        if let Some(scheduled) = &view.planning.scheduled {
            let overdue = pending && scheduled.date < today;
            for date in scheduled.occurrences(from, to) {
                if !(overdue && date == today) {
                    push(date, scheduled, AgendaKind::Scheduled);
                }
            }
            if overdue {
                let days = (today - scheduled.date).num_days();
                push(today, scheduled, AgendaKind::ScheduledPast { days });
            }
        }

        if let Some(deadline) = &view.planning.deadline {
            let overdue = pending && deadline.date < today;
            for date in deadline.occurrences(from, to) {
                if !(overdue && date == today) {
                    push(date, deadline, AgendaKind::Deadline);
                }
            }
            if pending {
                let days = (deadline.date - today).num_days();
                let warning = deadline
                    .warning
                    .map_or(DEFAULT_DEADLINE_WARNING_DAYS, |interval| {
                        interval.approx_days()
                    });
                if days < 0 {
                    push(today, deadline, AgendaKind::DeadlineOverdue { days: -days });
                } else if days > 0 && days <= warning {
                    push(today, deadline, AgendaKind::DeadlineUpcoming { days });
                }
            }
        }

        for timestamp in &view.timestamps {
            for date in timestamp.occurrences(from, to) {
                push(date, timestamp, AgendaKind::Event);
            }
        }
    }
    entries.sort_by_key(|entry| {
        (
            entry.date,
            entry.time.is_none(),
            entry.time,
            entry.kind,
            entry.index,
        )
    });
    entries
}
