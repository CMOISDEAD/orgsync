use serde::{Deserialize, Serialize};

use crate::node::Node;
use crate::planning::PlanningKind;
use crate::todo::TodoConfig;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "field", content = "key", rename_all = "snake_case")]
pub enum Field {
    Keyword,
    Priority,
    Title,
    Tags,
    Planning(PlanningKind),
    Property(String),
    Body,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeOutcome {
    pub raw: String,
    pub conflicts: Vec<Field>,
}

pub fn merge3(
    level: usize,
    base: &str,
    ours: &str,
    theirs: &str,
    config: &TodoConfig,
) -> MergeOutcome {
    let [base, ours, theirs] = [base, ours, theirs].map(|raw| Node::new(level, raw));
    let mut result = theirs.clone();
    let mut conflicts = Vec::new();

    let (b, o, t) = (
        base.headline(config),
        ours.headline(config),
        theirs.headline(config),
    );
    if take_ours(
        Field::Keyword,
        &b.keyword,
        &o.keyword,
        &t.keyword,
        &mut conflicts,
    ) {
        result.set_keyword(config, o.keyword.as_deref());
    }
    if take_ours(
        Field::Priority,
        &b.priority,
        &o.priority,
        &t.priority,
        &mut conflicts,
    ) {
        result.set_priority(config, o.priority);
    }
    if take_ours(Field::Title, &b.title, &o.title, &t.title, &mut conflicts) {
        result.set_title(config, &o.title);
    }
    if take_ours(Field::Tags, &b.tags, &o.tags, &t.tags, &mut conflicts) {
        result.set_tags(config, &o.tags);
    }

    let (b, o, t) = (base.planning(), ours.planning(), theirs.planning());
    for kind in PlanningKind::ALL {
        if take_ours(
            Field::Planning(kind),
            &b.get(kind),
            &o.get(kind),
            &t.get(kind),
            &mut conflicts,
        ) {
            result.set_planning(kind, o.get(kind));
        }
    }

    let (b, o, t) = (base.properties(), ours.properties(), theirs.properties());
    let mut keys: Vec<&str> = Vec::new();
    for (key, _) in b.iter().chain(&o).chain(&t) {
        if !keys.contains(&key.as_str()) {
            keys.push(key);
        }
    }
    for key in keys {
        let (bv, ov, tv) = (lookup(&b, key), lookup(&o, key), lookup(&t, key));
        if take_ours(
            Field::Property(key.to_string()),
            &bv,
            &ov,
            &tv,
            &mut conflicts,
        ) {
            result.set_property(key, ov);
        }
    }

    let (b, o, t) = (base.logbook(), ours.logbook(), theirs.logbook());
    if o != b && o != t {
        let merged = merge_entries(&b, &o, &t);
        if merged != t {
            result.set_logbook(&merged);
        }
    }

    match diffy::merge(base.body(), ours.body(), theirs.body()) {
        Ok(body) if body != theirs.body() => result.set_body(&body),
        Ok(_) => {}
        Err(_) => conflicts.push(Field::Body),
    }

    MergeOutcome {
        raw: result.raw,
        conflicts,
    }
}

fn merge_entries(base: &[String], ours: &[String], theirs: &[String]) -> Vec<String> {
    let mut merged: Vec<String> = ours
        .iter()
        .filter(|entry| !base.contains(entry) && !theirs.contains(entry))
        .cloned()
        .collect();
    merged.extend(
        theirs
            .iter()
            .filter(|entry| !base.contains(entry) || ours.contains(entry))
            .cloned(),
    );
    merged
}

fn take_ours<T: PartialEq>(
    field: Field,
    base: &T,
    ours: &T,
    theirs: &T,
    conflicts: &mut Vec<Field>,
) -> bool {
    if ours == base || ours == theirs {
        false
    } else if theirs == base {
        true
    } else {
        conflicts.push(field);
        false
    }
}

fn lookup<'a>(properties: &'a [(String, String)], key: &str) -> Option<&'a str> {
    properties
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}
