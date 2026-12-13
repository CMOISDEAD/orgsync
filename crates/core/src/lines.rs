use std::ops::Range;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Line {
    pub start: usize,
    pub content_end: usize,
    pub end: usize,
}

impl Line {
    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    pub fn content<'a>(&self, text: &'a str) -> &'a str {
        &text[self.start..self.content_end]
    }

    pub fn has_terminator(&self) -> bool {
        self.end > self.content_end
    }
}

pub(crate) fn lines(text: &str) -> impl Iterator<Item = Line> + '_ {
    let mut start = 0;
    text.split_inclusive('\n').map(move |chunk| {
        let content = chunk.trim_end_matches(['\n', '\r']);
        let line = Line {
            start,
            content_end: start + content.len(),
            end: start + chunk.len(),
        };
        start = line.end;
        line
    })
}

pub(crate) fn eol(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

pub(crate) fn leading_whitespace(text: &str) -> &str {
    &text[..text.len() - text.trim_start().len()]
}

pub(crate) fn skip_whitespace(text: &str, from: usize) -> usize {
    from + (text[from..].len() - text[from..].trim_start().len())
}
