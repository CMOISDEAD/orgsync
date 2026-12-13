use std::fmt;

use chrono::{Months, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    fn from_symbol(symbol: char) -> Option<Self> {
        match symbol {
            'h' => Some(Self::Hour),
            'd' => Some(Self::Day),
            'w' => Some(Self::Week),
            'm' => Some(Self::Month),
            'y' => Some(Self::Year),
            _ => None,
        }
    }

    fn symbol(self) -> char {
        match self {
            Self::Hour => 'h',
            Self::Day => 'd',
            Self::Week => 'w',
            Self::Month => 'm',
            Self::Year => 'y',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Interval {
    pub value: u32,
    pub unit: Unit,
}

impl Interval {
    fn parse(text: &str) -> Option<Self> {
        let unit = Unit::from_symbol(text.chars().last()?)?;
        let value: u32 = text[..text.len() - 1].parse().ok()?;
        (value > 0).then_some(Self { value, unit })
    }

    pub fn approx_days(self) -> i64 {
        let value = i64::from(self.value);
        match self.unit {
            Unit::Hour => 0,
            Unit::Day => value,
            Unit::Week => value * 7,
            Unit::Month => value * 30,
            Unit::Year => value * 365,
        }
    }

    pub fn add_to(self, start: NaiveDateTime, times: u32) -> NaiveDateTime {
        let amount = self.value * times;
        match self.unit {
            Unit::Hour => start + TimeDelta::hours(amount.into()),
            Unit::Day => start + TimeDelta::days(amount.into()),
            Unit::Week => start + TimeDelta::weeks(amount.into()),
            Unit::Month => start
                .checked_add_months(Months::new(amount))
                .unwrap_or(start),
            Unit::Year => start
                .checked_add_months(Months::new(amount * 12))
                .unwrap_or(start),
        }
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value, self.unit.symbol())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RepeatKind {
    Cumulate,
    CatchUp,
    Restart,
}

impl RepeatKind {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Cumulate => "+",
            Self::CatchUp => "++",
            Self::Restart => ".+",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Repeater {
    pub kind: RepeatKind,
    pub interval: Interval,
}

impl Repeater {
    fn parse(kind: RepeatKind, text: &str) -> Option<Self> {
        let interval = Interval::parse(text.split('/').next()?)?;
        Some(Self { kind, interval })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Timestamp {
    pub active: bool,
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub repeater: Option<Repeater>,
    pub warning: Option<Interval>,
}

impl Timestamp {
    pub fn inactive(at: NaiveDateTime) -> Self {
        Self {
            active: false,
            date: at.date(),
            time: Some(at.time()),
            end_time: None,
            repeater: None,
            warning: None,
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let active = match (text.chars().next()?, text.chars().last()?) {
            ('<', '>') => true,
            ('[', ']') => false,
            _ => return None,
        };
        let mut tokens = text[1..text.len() - 1].split_whitespace();
        let date = NaiveDate::parse_from_str(tokens.next()?, "%Y-%m-%d").ok()?;
        let mut timestamp = Self {
            active,
            date,
            time: None,
            end_time: None,
            repeater: None,
            warning: None,
        };
        for token in tokens {
            if let Some(rest) = token.strip_prefix(".+") {
                timestamp.repeater = Some(Repeater::parse(RepeatKind::Restart, rest)?);
            } else if let Some(rest) = token.strip_prefix("++") {
                timestamp.repeater = Some(Repeater::parse(RepeatKind::CatchUp, rest)?);
            } else if let Some(rest) = token.strip_prefix('+') {
                timestamp.repeater = Some(Repeater::parse(RepeatKind::Cumulate, rest)?);
            } else if let Some(rest) = token.strip_prefix("--").or_else(|| token.strip_prefix('-'))
            {
                timestamp.warning = Some(Interval::parse(rest)?);
            } else if token.contains(':') {
                let (start, end) = match token.split_once('-') {
                    Some((start, end)) => (start, Some(end)),
                    None => (token, None),
                };
                timestamp.time = Some(parse_time(start)?);
                timestamp.end_time = match end {
                    Some(end) => Some(parse_time(end)?),
                    None => None,
                };
            } else if !token.chars().all(|c| c.is_alphabetic() || c == '.') {
                return None;
            }
        }
        Some(timestamp)
    }

    pub fn start(&self) -> NaiveDateTime {
        self.date.and_time(self.time.unwrap_or(NaiveTime::MIN))
    }

    pub fn next_repeat(&self, now: NaiveDateTime) -> Option<Self> {
        let repeater = self.repeater?;
        let interval = repeater.interval;
        let start = self.start();
        let next = match repeater.kind {
            RepeatKind::Cumulate => interval.add_to(start, 1),
            RepeatKind::CatchUp => (1..)
                .map(|times| interval.add_to(start, times))
                .find(|candidate| self.is_after(*candidate, now))?,
            RepeatKind::Restart if interval.unit == Unit::Hour => interval.add_to(now, 1),
            RepeatKind::Restart => interval.add_to(now.date().and_time(start.time()), 1),
        };
        Some(self.moved_to(next))
    }

    pub fn occurrences(&self, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
        let Some(repeater) = self.repeater else {
            return (from..=to)
                .contains(&self.date)
                .then_some(self.date)
                .into_iter()
                .collect();
        };
        let step = match repeater.interval.unit {
            Unit::Hour => Interval {
                value: 1,
                unit: Unit::Day,
            },
            _ => repeater.interval,
        };
        let start = self.start();
        (0..)
            .map(|times| step.add_to(start, times).date())
            .take_while(|date| *date <= to)
            .filter(|date| *date >= from)
            .collect()
    }

    fn is_after(&self, candidate: NaiveDateTime, now: NaiveDateTime) -> bool {
        if self.time.is_some() {
            candidate > now
        } else {
            candidate.date() > now.date()
        }
    }

    fn moved_to(&self, start: NaiveDateTime) -> Self {
        let mut moved = self.clone();
        moved.date = start.date();
        if let Some(time) = self.time {
            moved.time = Some(start.time());
            moved.end_time = self.end_time.map(|end| start.time() + (end - time));
        }
        moved
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (open, close) = if self.active { ('<', '>') } else { ('[', ']') };
        write!(f, "{open}{}", self.date.format("%Y-%m-%d %a"))?;
        if let Some(time) = self.time {
            write!(f, " {}", time.format("%H:%M"))?;
            if let Some(end) = self.end_time {
                write!(f, "-{}", end.format("%H:%M"))?;
            }
        }
        if let Some(repeater) = self.repeater {
            write!(f, " {}{}", repeater.kind.symbol(), repeater.interval)?;
        }
        if let Some(warning) = self.warning {
            write!(f, " -{warning}")?;
        }
        write!(f, "{close}")
    }
}

fn parse_time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text, "%H:%M").ok()
}
