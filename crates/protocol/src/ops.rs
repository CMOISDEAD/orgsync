use std::collections::HashSet;

use chrono::NaiveDateTime;
use orgsync_core::{Node, PlanningKind, Timestamp, TodoConfig, position_between};
use serde::{Deserialize, Serialize};

use crate::{NodeRecord, NodeUpsert};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum NodeAction {
    SetTodo {
        keyword: Option<String>,
    },
    SetPriority {
        priority: Option<char>,
    },
    SetTitle {
        title: String,
    },
    SetTags {
        tags: Vec<String>,
    },
    SetPlanning {
        kind: PlanningKind,
        timestamp: Option<String>,
    },
    SetProperty {
        key: String,
        value: Option<String>,
    },
    SetBody {
        body: String,
    },
    ClockIn,
    ClockOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpError(pub String);

impl std::fmt::Display for OpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OpError {}

fn invalid(message: impl Into<String>) -> OpError {
    OpError(message.into())
}

pub fn apply_action(
    node: &mut Node,
    config: &TodoConfig,
    action: NodeAction,
    now: NaiveDateTime,
) -> Result<(), OpError> {
    match action {
        NodeAction::SetTodo { keyword } => node.set_todo(config, keyword.as_deref(), now),
        NodeAction::SetPriority { priority } => node.set_priority(config, priority),
        NodeAction::SetTitle { title } => node.set_title(config, &title),
        NodeAction::SetTags { tags } => node.set_tags(config, &tags),
        NodeAction::SetPlanning { kind, timestamp } => {
            let timestamp = timestamp
                .map(|text| {
                    Timestamp::parse(&text)
                        .ok_or_else(|| invalid(format!("invalid timestamp: {text}")))
                })
                .transpose()?;
            node.set_planning(kind, timestamp.as_ref());
        }
        NodeAction::SetProperty { key, .. } if key.eq_ignore_ascii_case("ID") => {
            return Err(invalid("ID is managed by the server"));
        }
        NodeAction::SetProperty { key, value } => node.set_property(&key, value.as_deref()),
        NodeAction::SetBody { body } => node.set_body(&body),
        NodeAction::ClockIn => {
            if !node.clock_in(now) {
                return Err(invalid("clock already running"));
            }
        }
        NodeAction::ClockOut => {
            if !node.clock_out(now) {
                return Err(invalid("no running clock"));
            }
        }
    }
    Ok(())
}

pub fn new_node(
    config: &TodoConfig,
    id: &str,
    level: i64,
    title: &str,
    keyword: Option<&str>,
) -> Node {
    let mut node = Node::new(
        usize::try_from(level).unwrap_or(1),
        format!("{}\n", title.trim()),
    );
    if let Some(keyword) = keyword {
        node.set_keyword(config, Some(keyword));
    }
    node.set_property("ID", Some(id));
    node
}

pub fn subtree_ids(nodes: &[NodeRecord], root: &str) -> Vec<String> {
    let mut ids = vec![root.to_string()];
    let mut index = 0;
    while index < ids.len() {
        let parent = ids[index].clone();
        ids.extend(
            nodes
                .iter()
                .filter(|node| node.parent_id.as_deref() == Some(parent.as_str()))
                .map(|node| node.id.clone()),
        );
        index += 1;
    }
    ids
}

pub fn child_level(
    nodes: &[NodeRecord],
    document_id: &str,
    parent_id: Option<&str>,
) -> Result<i64, OpError> {
    match parent_id {
        None => Ok(1),
        Some(parent_id) => {
            let parent = nodes
                .iter()
                .find(|node| node.id == parent_id)
                .ok_or_else(|| invalid("unknown parent"))?;
            if parent.document_id != document_id {
                return Err(invalid("parent belongs to another document"));
            }
            Ok(parent.level + 1)
        }
    }
}

pub fn last_child_position(nodes: &[NodeRecord], parent_id: Option<&str>) -> Option<String> {
    nodes
        .iter()
        .filter(|node| node.parent_id.as_deref() == parent_id)
        .map(|node| node.position.clone())
        .max()
}

pub fn plan_move(
    nodes: &[NodeRecord],
    node_id: &str,
    parent_id: Option<&str>,
    after_id: Option<&str>,
) -> Result<Vec<NodeUpsert>, OpError> {
    let current = nodes
        .iter()
        .find(|node| node.id == node_id)
        .ok_or_else(|| invalid("unknown node"))?;
    let subtree: HashSet<String> = subtree_ids(nodes, node_id).into_iter().collect();
    if parent_id.is_some_and(|parent| subtree.contains(parent)) {
        return Err(invalid("cannot move a node into itself"));
    }
    let level = child_level(nodes, &current.document_id, parent_id)?;

    let mut siblings: Vec<&NodeRecord> = nodes
        .iter()
        .filter(|node| node.parent_id.as_deref() == parent_id && node.id != node_id)
        .collect();
    siblings.sort_by(|a, b| (&a.position, &a.id).cmp(&(&b.position, &b.id)));
    let (before, after) = match after_id {
        None => (None, siblings.first()),
        Some(after_id) => {
            let index = siblings
                .iter()
                .position(|node| node.id == after_id)
                .ok_or_else(|| invalid("after_id is not a sibling"))?;
            (siblings.get(index), siblings.get(index + 1))
        }
    };
    let position = position_between(
        before.map(|node| node.position.as_str()),
        after.map(|node| node.position.as_str()),
    );

    let delta = level - current.level;
    let mut upserts = vec![NodeUpsert {
        node_id: current.id.clone(),
        base_version: Some(current.version),
        document_id: current.document_id.clone(),
        parent_id: parent_id.map(str::to_string),
        position,
        level,
        raw: current.raw.clone(),
    }];
    if delta != 0 {
        upserts.extend(
            nodes
                .iter()
                .filter(|node| node.id != node_id && subtree.contains(&node.id))
                .map(|node| NodeUpsert {
                    node_id: node.id.clone(),
                    base_version: Some(node.version),
                    document_id: node.document_id.clone(),
                    parent_id: node.parent_id.clone(),
                    position: node.position.clone(),
                    level: node.level + delta,
                    raw: node.raw.clone(),
                }),
        );
    }
    Ok(upserts)
}
