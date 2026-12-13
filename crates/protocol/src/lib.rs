mod ops;

pub use ops::{
    NodeAction, OpError, apply_action, child_level, last_child_position, new_node, plan_move,
    subtree_ids,
};
use orgsync_core::{Document, Node, TodoConfig, TreeItem, tree_order};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct DocumentRecord {
    pub id: String,
    pub path: String,
    pub preamble: String,
    pub version: i64,
    pub seq: i64,
    pub deleted: bool,
}

impl DocumentRecord {
    pub fn todo_config(&self) -> TodoConfig {
        TodoConfig::from_text(&self.preamble)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct NodeRecord {
    pub id: String,
    pub document_id: String,
    pub parent_id: Option<String>,
    pub position: String,
    pub level: i64,
    pub raw: String,
    pub version: i64,
    pub seq: i64,
    pub deleted: bool,
}

impl NodeRecord {
    pub fn node(&self) -> Node {
        Node::new(usize::try_from(self.level).unwrap_or(1), self.raw.clone())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MutationEnvelope {
    pub mutation_id: String,
    #[serde(flatten)]
    pub mutation: Mutation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mutation {
    UpsertDocument {
        document_id: String,
        base_version: Option<i64>,
        path: String,
        preamble: String,
    },
    DeleteDocument {
        document_id: String,
        base_version: Option<i64>,
    },
    UpsertNode(NodeUpsert),
    DeleteNode {
        node_id: String,
        base_version: Option<i64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NodeUpsert {
    pub node_id: String,
    pub base_version: Option<i64>,
    pub document_id: String,
    pub parent_id: Option<String>,
    pub position: String,
    pub level: i64,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum MutationResult {
    Applied {
        version: i64,
        seq: i64,
    },
    Merged {
        record: Record,
    },
    Conflict {
        record: Record,
        conflict_node_id: Option<String>,
    },
    Ignored,
    Rejected {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Record {
    Document(DocumentRecord),
    Node(NodeRecord),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PushRequest {
    pub mutations: Vec<MutationEnvelope>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PushResponse {
    pub results: Vec<MutationResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PullResponse {
    pub documents: Vec<DocumentRecord>,
    pub nodes: Vec<NodeRecord>,
    pub next_since: i64,
    pub has_more: bool,
}

pub fn render_document(preamble: &str, nodes: &[NodeRecord]) -> String {
    let items: Vec<TreeItem> = nodes
        .iter()
        .map(|node| TreeItem {
            id: &node.id,
            parent_id: node.parent_id.as_deref(),
            position: &node.position,
        })
        .collect();
    Document {
        preamble: preamble.to_string(),
        nodes: tree_order(&items)
            .into_iter()
            .map(|index| nodes[index].node())
            .collect(),
    }
    .render()
}

pub fn in_tree_order(nodes: Vec<NodeRecord>) -> Vec<NodeRecord> {
    let order = {
        let items: Vec<TreeItem> = nodes
            .iter()
            .map(|node| TreeItem {
                id: &node.id,
                parent_id: node.parent_id.as_deref(),
                position: &node.position,
            })
            .collect();
        tree_order(&items)
    };
    let mut slots: Vec<Option<NodeRecord>> = nodes.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}
