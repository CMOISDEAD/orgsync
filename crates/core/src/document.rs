use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::lines::lines;
use crate::node::Node;
use crate::todo::TodoConfig;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    pub preamble: String,
    pub nodes: Vec<Node>,
}

impl Document {
    pub fn parse(text: &str) -> Self {
        let mut preamble_end = text.len();
        let mut nodes = Vec::new();
        let mut current: Option<(usize, usize)> = None;
        for line in lines(text) {
            let Some(level) = headline_level(&text[line.range()]) else {
                continue;
            };
            match current.take() {
                Some((level, start)) => nodes.push(Node::new(level, &text[start..line.start])),
                None => preamble_end = line.start,
            }
            current = Some((level, line.start + level + 1));
        }
        if let Some((level, start)) = current {
            nodes.push(Node::new(level, &text[start..]));
        }
        Self {
            preamble: text[..preamble_end].to_string(),
            nodes,
        }
    }

    pub fn render(&self) -> String {
        let mut text = self.preamble.clone();
        for node in &self.nodes {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&"*".repeat(node.level));
            text.push(' ');
            text.push_str(&node.raw);
        }
        text
    }

    pub fn todo_config(&self) -> TodoConfig {
        TodoConfig::from_text(&self.render())
    }

    pub fn ensure_ids(&mut self) -> usize {
        let mut created = 0;
        for node in &mut self.nodes {
            if node.id().is_none() {
                node.set_property("ID", Some(&Uuid::now_v7().to_string()));
                created += 1;
            }
        }
        created
    }

    pub fn parents(&self) -> Vec<Option<usize>> {
        let mut stack: Vec<usize> = Vec::new();
        self.nodes
            .iter()
            .enumerate()
            .map(|(index, node)| {
                while stack
                    .last()
                    .is_some_and(|&top| self.nodes[top].level >= node.level)
                {
                    stack.pop();
                }
                let parent = stack.last().copied();
                stack.push(index);
                parent
            })
            .collect()
    }
}

fn headline_level(line: &str) -> Option<usize> {
    let stars = line.bytes().take_while(|byte| *byte == b'*').count();
    (stars > 0 && line.as_bytes().get(stars) == Some(&b' ')).then_some(stars)
}

pub fn preamble_title(preamble: &str) -> Option<String> {
    preamble.lines().find_map(|line| {
        let (key, value) = line.trim_start().split_once(':')?;
        key.eq_ignore_ascii_case("#+TITLE")
            .then(|| value.trim().to_string())
    })
}
