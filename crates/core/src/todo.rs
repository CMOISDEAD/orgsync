use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoConfig {
    pub todo: Vec<String>,
    pub done: Vec<String>,
}

impl Default for TodoConfig {
    fn default() -> Self {
        Self {
            todo: vec!["TODO".into()],
            done: vec!["DONE".into()],
        }
    }
}

impl TodoConfig {
    pub fn from_text(text: &str) -> Self {
        let mut config = Self {
            todo: Vec::new(),
            done: Vec::new(),
        };
        for line in text.lines() {
            let Some((key, spec)) = line.trim_start().split_once(':') else {
                continue;
            };
            if matches!(
                key.to_ascii_uppercase().as_str(),
                "#+TODO" | "#+SEQ_TODO" | "#+TYP_TODO"
            ) {
                config.add_sequence(spec);
            }
        }
        if config.todo.is_empty() && config.done.is_empty() {
            Self::default()
        } else {
            config
        }
    }

    fn add_sequence(&mut self, spec: &str) {
        let words: Vec<&str> = spec.split_whitespace().collect();
        let (todo, done) = match words.iter().position(|word| *word == "|") {
            Some(bar) => (&words[..bar], &words[bar + 1..]),
            None if words.is_empty() => return,
            None => words.split_at(words.len() - 1),
        };
        self.todo
            .extend(todo.iter().map(|word| strip_shortcut(word)));
        self.done
            .extend(done.iter().map(|word| strip_shortcut(word)));
    }

    pub fn is_keyword(&self, word: &str) -> bool {
        self.todo
            .iter()
            .chain(&self.done)
            .any(|keyword| keyword == word)
    }

    pub fn is_done(&self, word: &str) -> bool {
        self.done.iter().any(|keyword| keyword == word)
    }

    pub fn first_todo(&self) -> Option<&str> {
        self.todo.first().map(String::as_str)
    }
}

fn strip_shortcut(word: &str) -> String {
    word.split('(').next().unwrap_or(word).to_string()
}
