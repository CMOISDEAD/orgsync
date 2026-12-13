use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::lines::skip_whitespace;
use crate::todo::TodoConfig;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headline {
    pub keyword: Option<String>,
    pub priority: Option<char>,
    pub title: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Spans {
    pub keyword: Option<Range<usize>>,
    pub priority: Option<Range<usize>>,
    pub title: Range<usize>,
    pub tags: Option<Range<usize>>,
}

static TAGS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)(:(?:[\w@#%]+:)+)\s*$").expect("valid regex"));

pub(crate) fn spans(content: &str, config: &TodoConfig) -> Spans {
    let mut cursor = 0;
    let keyword = word_at_start(content).filter(|range| config.is_keyword(&content[range.clone()]));
    if let Some(range) = &keyword {
        cursor = skip_whitespace(content, range.end);
    }
    let priority = priority_at(content, cursor);
    if let Some(range) = &priority {
        cursor = skip_whitespace(content, range.end);
    }
    let tags = TAGS
        .captures(&content[cursor..])
        .and_then(|captures| captures.get(1))
        .map(|found| cursor + found.start()..cursor + found.end());
    let title_end = tags.as_ref().map_or(content.len(), |range| range.start);
    let segment = &content[cursor..title_end];
    let start = cursor + (segment.len() - segment.trim_start().len());
    let end = cursor + segment.trim_end().len();
    Spans {
        keyword,
        priority,
        title: if start <= end {
            start..end
        } else {
            cursor..cursor
        },
        tags,
    }
}

pub(crate) fn headline(content: &str, spans: &Spans) -> Headline {
    Headline {
        keyword: spans
            .keyword
            .clone()
            .map(|range| content[range].to_string()),
        priority: spans
            .priority
            .clone()
            .and_then(|range| content[range].chars().nth(2)),
        title: content[spans.title.clone()].to_string(),
        tags: spans.tags.clone().map_or_else(Vec::new, |range| {
            content[range]
                .split(':')
                .filter(|tag| !tag.is_empty())
                .map(str::to_string)
                .collect()
        }),
    }
}

fn word_at_start(content: &str) -> Option<Range<usize>> {
    let end = content.find(char::is_whitespace).unwrap_or(content.len());
    (end > 0).then_some(0..end)
}

fn priority_at(content: &str, at: usize) -> Option<Range<usize>> {
    let rest = content[at..].strip_prefix("[#")?;
    let value = rest.chars().next()?;
    let after = &rest[value.len_utf8()..];
    if !after.starts_with(']') {
        return None;
    }
    let end = at + 3 + value.len_utf8();
    let followed_by_space = content[end..]
        .chars()
        .next()
        .is_none_or(char::is_whitespace);
    followed_by_space.then_some(at..end)
}
