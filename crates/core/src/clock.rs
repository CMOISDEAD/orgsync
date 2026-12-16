use std::sync::LazyLock;

use chrono::{NaiveDateTime, Timelike};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::timestamp::Timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Clock {
    pub start: NaiveDateTime,
    pub end: Option<NaiveDateTime>,
}

static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^CLOCK:\s*(\[[^\]]+\])(?:--(\[[^\]]+\]))?").expect("valid regex")
});

impl Clock {
    pub fn parse(line: &str) -> Option<Self> {
        let captures = CLOCK.captures(line.trim())?;
        let start = stamp(&captures[1])?;
        let end = match captures.get(2) {
            Some(end) => Some(stamp(end.as_str())?),
            None => None,
        };
        Some(Self { start, end })
    }

    pub fn is_running(&self) -> bool {
        self.end.is_none()
    }

    pub fn minutes_between(
        &self,
        from: NaiveDateTime,
        to: NaiveDateTime,
        now: NaiveDateTime,
    ) -> i64 {
        let start = self.start.max(from);
        let end = self.end.unwrap_or(now).min(to);
        (end - start).num_minutes().max(0)
    }

    pub fn closed(self, end: NaiveDateTime) -> Self {
        Self {
            start: self.start,
            end: Some(end.max(self.start)),
        }
    }

    pub fn render(&self) -> String {
        let start = Timestamp::inactive(self.start);
        match self.end {
            None => format!("CLOCK: {start}"),
            Some(end) => {
                let minutes = (end - self.start).num_minutes().max(0);
                format!(
                    "CLOCK: {start}--{} => {:>2}:{:02}",
                    Timestamp::inactive(end),
                    minutes / 60,
                    minutes % 60
                )
            }
        }
    }
}

fn stamp(text: &str) -> Option<NaiveDateTime> {
    let timestamp = Timestamp::parse(text)?;
    timestamp.time?;
    Some(timestamp.start())
}

pub(crate) fn truncate_to_minute(at: NaiveDateTime) -> NaiveDateTime {
    at.with_second(0)
        .and_then(|at| at.with_nanosecond(0))
        .unwrap_or(at)
}
