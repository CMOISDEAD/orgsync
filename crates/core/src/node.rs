use std::ops::Range;
use std::sync::LazyLock;

use chrono::NaiveDateTime;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::clock::{Clock, truncate_to_minute};
use crate::headline::{self, Headline, Spans};
use crate::lines::{Line, eol, leading_whitespace, lines, skip_whitespace};
use crate::planning::{self, Planning, PlanningKind};
use crate::timestamp::Timestamp;
use crate::todo::TodoConfig;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    pub level: usize,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NodeView {
    pub id: Option<String>,
    pub level: usize,
    pub keyword: Option<String>,
    pub is_done: bool,
    pub priority: Option<char>,
    pub title: String,
    pub tags: Vec<String>,
    pub planning: Planning,
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<Vec<String>>))]
    pub properties: Vec<(String, String)>,
    pub timestamps: Vec<Timestamp>,
    pub clocks: Vec<Clock>,
    pub body: String,
}

struct Layout {
    headline: Line,
    planning: Option<Line>,
    drawer: Option<Drawer>,
    logbook: Option<Logbook>,
    body_start: usize,
}

struct Logbook {
    first: Line,
    last: Line,
    entries: Vec<Line>,
}

static ACTIVE_TIMESTAMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<\d{4}-\d{2}-\d{2}[^<>\n]*>").expect("valid regex"));

static STATE_CHANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^- State "([^"]*)"\s+from "[^"]*"\s+(\[[^\]]+\])"#).expect("valid regex")
});

struct Drawer {
    first: Line,
    last: Line,
    properties: Vec<Property>,
}

struct Property {
    key: String,
    value: String,
    line: Line,
}

impl Node {
    pub fn new(level: usize, raw: impl Into<String>) -> Self {
        Self {
            level,
            raw: raw.into(),
        }
    }

    pub fn headline(&self, config: &TodoConfig) -> Headline {
        let content = self.headline_content();
        headline::headline(content, &headline::spans(content, config))
    }

    pub fn planning(&self) -> Planning {
        self.layout()
            .planning
            .and_then(|line| planning::parse_line(line.content(&self.raw)))
            .map(|items| planning::to_planning(&items))
            .unwrap_or_default()
    }

    pub fn properties(&self) -> Vec<(String, String)> {
        self.layout().drawer.map_or_else(Vec::new, |drawer| {
            drawer
                .properties
                .into_iter()
                .map(|property| (property.key, property.value))
                .collect()
        })
    }

    pub fn property(&self, key: &str) -> Option<String> {
        self.properties()
            .into_iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    pub fn id(&self) -> Option<String> {
        self.property("ID").filter(|id| !id.is_empty())
    }

    pub fn body(&self) -> &str {
        &self.raw[self.layout().body_start..]
    }

    pub fn logbook(&self) -> Vec<String> {
        self.layout().logbook.map_or_else(Vec::new, |logbook| {
            logbook
                .entries
                .iter()
                .map(|line| line.content(&self.raw).trim().to_string())
                .collect()
        })
    }

    pub fn clocks(&self) -> Vec<Clock> {
        self.logbook()
            .iter()
            .filter_map(|entry| Clock::parse(entry))
            .collect()
    }

    pub fn timestamps(&self) -> Vec<Timestamp> {
        ACTIVE_TIMESTAMP
            .find_iter(self.headline_content())
            .chain(ACTIVE_TIMESTAMP.find_iter(self.body()))
            .filter_map(|found| Timestamp::parse(found.as_str()))
            .collect()
    }

    pub fn completions(&self, config: &TodoConfig) -> Vec<NaiveDateTime> {
        let logged = self.logbook().into_iter().filter_map(|entry| {
            let captures = STATE_CHANGE.captures(&entry)?;
            if !config.is_done(&captures[1]) {
                return None;
            }
            Some(Timestamp::parse(&captures[2])?.start())
        });
        self.planning()
            .closed
            .map(|closed| closed.start())
            .into_iter()
            .chain(logged)
            .collect()
    }

    pub fn view(&self, config: &TodoConfig) -> NodeView {
        let headline = self.headline(config);
        NodeView {
            id: self.id(),
            level: self.level,
            is_done: headline
                .keyword
                .as_deref()
                .is_some_and(|keyword| config.is_done(keyword)),
            keyword: headline.keyword,
            priority: headline.priority,
            title: headline.title,
            tags: headline.tags,
            planning: self.planning(),
            properties: self.properties(),
            timestamps: self.timestamps(),
            clocks: self.clocks(),
            body: self.body().to_string(),
        }
    }

    pub fn set_keyword(&mut self, config: &TodoConfig, keyword: Option<&str>) {
        let spans = self.spans(config);
        match (spans.keyword, keyword) {
            (Some(range), Some(keyword)) => self.replace(range, keyword),
            (Some(range), None) => {
                let end = skip_whitespace(self.headline_content(), range.end);
                self.replace(range.start..end, "");
            }
            (None, Some(keyword)) if self.headline_content().is_empty() => {
                self.replace(0..0, keyword)
            }
            (None, Some(keyword)) => self.replace(0..0, &format!("{keyword} ")),
            (None, None) => {}
        }
    }

    pub fn set_priority(&mut self, config: &TodoConfig, priority: Option<char>) {
        let spans = self.spans(config);
        match (spans.priority, priority) {
            (Some(range), Some(value)) => self.replace(range, &format!("[#{value}]")),
            (Some(range), None) => {
                let end = skip_whitespace(self.headline_content(), range.end);
                self.replace(range.start..end, "");
            }
            (None, Some(value)) => match spans.keyword {
                Some(keyword) => self.replace(keyword.end..keyword.end, &format!(" [#{value}]")),
                None => self.replace(0..0, &format!("[#{value}] ")),
            },
            (None, None) => {}
        }
    }

    pub fn set_title(&mut self, config: &TodoConfig, title: &str) {
        let range = self.spans(config).title;
        let content = self.headline_content();
        let needs_space = range.is_empty()
            && !title.is_empty()
            && content[..range.start]
                .chars()
                .last()
                .is_some_and(|c| !c.is_whitespace());
        let text = if needs_space {
            format!(" {title}")
        } else {
            title.to_string()
        };
        self.replace(range, &text);
    }

    pub fn set_tags(&mut self, config: &TodoConfig, tags: &[String]) {
        let spans = self.spans(config);
        let content = self.headline_content();
        let formatted = (!tags.is_empty()).then(|| format!(":{}:", tags.join(":")));
        match (spans.tags, formatted) {
            (Some(range), Some(tags)) => self.replace(range, &tags),
            (Some(range), None) => {
                let start = content[..range.start].trim_end().len();
                self.replace(start..content.len(), "");
            }
            (None, Some(tags)) => {
                let end = content.trim_end().len();
                let text = if end == 0 { tags } else { format!(" {tags}") };
                self.replace(end..content.len(), &text);
            }
            (None, None) => {}
        }
    }

    pub fn set_planning(&mut self, kind: PlanningKind, timestamp: Option<&Timestamp>) {
        let layout = self.layout();
        let entry = timestamp.map(|timestamp| format!("{}: {timestamp}", kind.keyword()));
        let Some(line) = layout.planning else {
            if let Some(entry) = entry {
                let indent = self.indent(&layout);
                let at = self.ensure_terminated(layout.headline);
                let eol = eol(&self.raw);
                self.replace(at..at, &format!("{indent}{entry}{eol}"));
            }
            return;
        };
        let content = line.content(&self.raw);
        let items = planning::parse_line(content).unwrap_or_default();
        let existing = items.iter().find(|item| item.kind == kind);
        let offset = |range: Range<usize>| line.start + range.start..line.start + range.end;
        match (existing, entry) {
            (Some(item), Some(entry)) => self.replace(offset(item.span.clone()), &entry),
            (Some(_), None) if items.len() == 1 => self.replace(line.range(), ""),
            (Some(item), None) => {
                let mut start = item.span.start;
                let end = skip_whitespace(content, item.span.end);
                if end == content.len() {
                    start = content[..start].trim_end().len();
                }
                self.replace(offset(start..end), "");
            }
            (None, Some(entry)) if kind == PlanningKind::Closed => {
                let at = leading_whitespace(content).len();
                self.replace(offset(at..at), &format!("{entry} "));
            }
            (None, Some(entry)) => {
                let end = content.trim_end().len();
                self.replace(offset(end..content.len()), &format!(" {entry}"));
            }
            (None, None) => {}
        }
    }

    pub fn set_property(&mut self, key: &str, value: Option<&str>) {
        let layout = self.layout();
        let indent = self.indent(&layout);
        let eol = eol(&self.raw);
        let Some(drawer) = layout.drawer else {
            if let Some(value) = value {
                let after = layout.planning.unwrap_or(layout.headline);
                let at = self.ensure_terminated(after);
                let drawer = format!(
                    "{indent}:PROPERTIES:{eol}{indent}:{key}: {value}{eol}{indent}:END:{eol}"
                );
                self.replace(at..at, &drawer);
            }
            return;
        };
        let existing = drawer
            .properties
            .iter()
            .find(|property| property.key.eq_ignore_ascii_case(key));
        match (existing, value) {
            (Some(property), Some(value)) => {
                let line = property.line;
                let indent = leading_whitespace(line.content(&self.raw)).to_string();
                let text = format!("{indent}:{}: {value}", property.key);
                self.replace(line.start..line.content_end, &text);
            }
            (Some(property), None) => self.replace(property.line.range(), ""),
            (None, Some(value)) => {
                let at = drawer.last.start;
                self.replace(at..at, &format!("{indent}:{key}: {value}{eol}"));
            }
            (None, None) => {}
        }
    }

    pub fn set_body(&mut self, body: &str) {
        let start = if body.is_empty() {
            self.layout().body_start
        } else {
            self.body_insertion_point()
        };
        self.raw.replace_range(start.., body);
    }

    pub fn set_todo(&mut self, config: &TodoConfig, keyword: Option<&str>, now: NaiveDateTime) {
        let previous = self.headline(config).keyword;
        let was_done = previous
            .as_deref()
            .is_some_and(|keyword| config.is_done(keyword));
        let becomes_done = keyword.is_some_and(|keyword| config.is_done(keyword));

        if becomes_done && !was_done {
            let planning = self.planning();
            let repeated: Vec<(PlanningKind, Timestamp)> =
                [PlanningKind::Scheduled, PlanningKind::Deadline]
                    .into_iter()
                    .filter_map(|kind| Some((kind, planning.get(kind)?.next_repeat(now)?)))
                    .collect();
            if !repeated.is_empty() {
                for (kind, timestamp) in &repeated {
                    self.set_planning(*kind, Some(timestamp));
                }
                let reset = previous
                    .clone()
                    .filter(|keyword| !config.is_done(keyword))
                    .or_else(|| config.first_todo().map(str::to_string));
                self.set_keyword(config, reset.as_deref());
                let stamp = Timestamp::inactive(now).to_string();
                self.set_property("LAST_REPEAT", Some(&stamp));
                let note = format!(
                    "- State {:<12} from {:<12} {stamp}",
                    quoted(keyword),
                    quoted(previous.as_deref())
                );
                self.prepend_logbook(note);
                return;
            }
            self.set_keyword(config, keyword);
            self.set_planning(PlanningKind::Closed, Some(&Timestamp::inactive(now)));
            return;
        }

        self.set_keyword(config, keyword);
        if was_done && !becomes_done {
            self.set_planning(PlanningKind::Closed, None);
        }
    }

    pub fn clock_in(&mut self, now: NaiveDateTime) -> bool {
        if self.clocks().iter().any(Clock::is_running) {
            return false;
        }
        let clock = Clock {
            start: truncate_to_minute(now),
            end: None,
        };
        self.prepend_logbook(clock.render());
        true
    }

    pub fn clock_out(&mut self, now: NaiveDateTime) -> bool {
        let mut entries = self.logbook();
        let running = entries.iter().enumerate().find_map(|(index, entry)| {
            Clock::parse(entry)
                .filter(Clock::is_running)
                .map(|clock| (index, clock))
        });
        let Some((index, clock)) = running else {
            return false;
        };
        entries[index] = clock.closed(truncate_to_minute(now)).render();
        self.set_logbook(&entries);
        true
    }

    pub fn set_logbook(&mut self, entries: &[String]) {
        let layout = self.layout();
        let indent = self.indent(&layout);
        let eol = eol(&self.raw);
        let text = if entries.is_empty() {
            String::new()
        } else {
            let mut text = format!("{indent}:LOGBOOK:{eol}");
            for entry in entries {
                text.push_str(&format!("{indent}{entry}{eol}"));
            }
            text.push_str(&format!("{indent}:END:{eol}"));
            text
        };
        match layout.logbook {
            Some(logbook) => self.replace(logbook.first.start..logbook.last.end, &text),
            None if text.is_empty() => {}
            None => {
                let after = layout
                    .drawer
                    .as_ref()
                    .map(|drawer| drawer.last)
                    .or(layout.planning)
                    .unwrap_or(layout.headline);
                let at = self.ensure_terminated(after);
                self.replace(at..at, &text);
            }
        }
    }

    fn prepend_logbook(&mut self, entry: String) {
        let mut entries = self.logbook();
        entries.insert(0, entry);
        self.set_logbook(&entries);
    }

    fn body_insertion_point(&mut self) -> usize {
        let start = self.layout().body_start;
        if start == 0 || self.raw[..start].ends_with('\n') {
            return start;
        }
        let eol = eol(&self.raw);
        self.raw.insert_str(start, eol);
        start + eol.len()
    }

    fn ensure_terminated(&mut self, line: Line) -> usize {
        if line.has_terminator() {
            return line.end;
        }
        let eol = eol(&self.raw);
        self.raw.insert_str(line.content_end, eol);
        line.content_end + eol.len()
    }

    fn indent(&self, layout: &Layout) -> String {
        layout
            .planning
            .or(layout.drawer.as_ref().map(|drawer| drawer.first))
            .map(|line| leading_whitespace(line.content(&self.raw)).to_string())
            .unwrap_or_else(|| " ".repeat(self.level + 1))
    }

    fn headline_content(&self) -> &str {
        let end = self.raw.find(['\r', '\n']).unwrap_or(self.raw.len());
        &self.raw[..end]
    }

    fn spans(&self, config: &TodoConfig) -> Spans {
        headline::spans(self.headline_content(), config)
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.raw.replace_range(range, text);
    }

    fn layout(&self) -> Layout {
        let all: Vec<Line> = lines(&self.raw).collect();
        let headline = all.first().copied().unwrap_or_default();
        let planning = all
            .get(1)
            .copied()
            .filter(|line| planning::parse_line(line.content(&self.raw)).is_some());
        let drawer_from = if planning.is_some() { 2 } else { 1 };
        let drawer = parse_drawer(&self.raw, all.get(drawer_from..).unwrap_or_default());
        let logbook_from = drawer.as_ref().map_or(drawer_from, |drawer| {
            all.iter()
                .position(|line| line.start == drawer.last.start)
                .map_or(drawer_from, |index| index + 1)
        });
        let logbook = parse_logbook(&self.raw, all.get(logbook_from..).unwrap_or_default());
        let body_start = logbook
            .as_ref()
            .map(|logbook| logbook.last.end)
            .or(drawer.as_ref().map(|drawer| drawer.last.end))
            .or(planning.map(|line| line.end))
            .unwrap_or(headline.end);
        Layout {
            headline,
            planning,
            drawer,
            logbook,
            body_start,
        }
    }
}

fn parse_drawer(raw: &str, lines: &[Line]) -> Option<Drawer> {
    let (first, rest) = lines.split_first()?;
    if !first
        .content(raw)
        .trim()
        .eq_ignore_ascii_case(":PROPERTIES:")
    {
        return None;
    }
    let mut properties = Vec::new();
    for line in rest {
        let content = line.content(raw).trim();
        if content.eq_ignore_ascii_case(":END:") {
            return Some(Drawer {
                first: *first,
                last: *line,
                properties,
            });
        }
        if let Some((key, value)) = parse_property(content) {
            properties.push(Property {
                key,
                value,
                line: *line,
            });
        }
    }
    None
}

fn parse_logbook(raw: &str, lines: &[Line]) -> Option<Logbook> {
    let (first, rest) = lines.split_first()?;
    if !first.content(raw).trim().eq_ignore_ascii_case(":LOGBOOK:") {
        return None;
    }
    let end = rest
        .iter()
        .position(|line| line.content(raw).trim().eq_ignore_ascii_case(":END:"))?;
    Some(Logbook {
        first: *first,
        last: rest[end],
        entries: rest[..end].to_vec(),
    })
}

fn parse_property(content: &str) -> Option<(String, String)> {
    let (key, value) = content.strip_prefix(':')?.split_once(':')?;
    if key.is_empty() || key.contains(char::is_whitespace) {
        return None;
    }
    Some((key.to_string(), value.trim().to_string()))
}

fn quoted(keyword: Option<&str>) -> String {
    format!("\"{}\"", keyword.unwrap_or_default())
}
