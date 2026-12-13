use chrono::NaiveDateTime;
use orgsync_core::position_between;
use orgsync_protocol::{
    Mutation, NodeAction, NodeRecord, NodeUpsert, OpError, apply_action, child_level,
    last_child_position, new_node, plan_move, subtree_ids,
};

use crate::state::{DocumentState, NodeState, State};
use crate::{envelope, new_id};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    NotFound,
    Invalid(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => f.write_str("not found"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for EditError {}

impl From<OpError> for EditError {
    fn from(error: OpError) -> Self {
        Self::Invalid(error.0)
    }
}

impl State {
    pub fn node_record(&self, node_id: &str) -> Option<NodeRecord> {
        self.nodes.get(node_id).map(|node| node.record(node_id))
    }

    pub fn edit_node(
        &mut self,
        node_id: &str,
        actions: Vec<NodeAction>,
        now: NaiveDateTime,
    ) -> Result<(), EditError> {
        let current = self.nodes.get(node_id).ok_or(EditError::NotFound)?;
        let config = self
            .documents
            .get(&current.document_id)
            .map(|document| orgsync_core::TodoConfig::from_text(&document.preamble))
            .unwrap_or_default();
        let mut node = current.record(node_id).node();
        for action in actions {
            apply_action(&mut node, &config, action, now)?;
        }
        if node.raw == current.raw {
            return Ok(());
        }
        let mut updated = current.clone();
        updated.raw = node.raw;
        self.stage_node(node_id, updated);
        Ok(())
    }

    pub fn create_node(
        &mut self,
        document_id: &str,
        parent_id: Option<&str>,
        title: &str,
        keyword: Option<&str>,
    ) -> Result<String, EditError> {
        let document = self.documents.get(document_id).ok_or(EditError::NotFound)?;
        let config = orgsync_core::TodoConfig::from_text(&document.preamble);
        let nodes = self.document_nodes(document_id);
        let level = child_level(&nodes, document_id, parent_id)?;
        let last = last_child_position(&nodes, parent_id);
        let id = new_id();
        let node = new_node(&config, &id, level, title, keyword);
        self.stage_node(
            &id,
            NodeState {
                document_id: document_id.to_string(),
                parent_id: parent_id.map(str::to_string),
                position: position_between(last.as_deref(), None),
                level,
                raw: node.raw,
                version: None,
            },
        );
        Ok(id)
    }

    pub fn move_node(
        &mut self,
        node_id: &str,
        parent_id: Option<&str>,
        after_id: Option<&str>,
    ) -> Result<(), EditError> {
        let document_id = self
            .nodes
            .get(node_id)
            .ok_or(EditError::NotFound)?
            .document_id
            .clone();
        let nodes = self.document_nodes(&document_id);
        for upsert in plan_move(&nodes, node_id, parent_id, after_id)? {
            let NodeUpsert {
                node_id,
                document_id,
                parent_id,
                position,
                level,
                raw,
                ..
            } = upsert;
            let version = self.nodes.get(&node_id).and_then(|node| node.version);
            self.stage_node(
                &node_id,
                NodeState {
                    document_id,
                    parent_id,
                    position,
                    level,
                    raw,
                    version,
                },
            );
        }
        Ok(())
    }

    pub fn delete_node(&mut self, node_id: &str) -> Result<(), EditError> {
        let current = self.nodes.get(node_id).ok_or(EditError::NotFound)?;
        let nodes = self.document_nodes(&current.document_id.clone());
        let version = current.version;
        let ids = subtree_ids(&nodes, node_id);
        for id in &ids {
            self.nodes.remove(id);
        }
        self.pending.retain(|item| match &item.mutation {
            Mutation::UpsertNode(upsert) => !ids.contains(&upsert.node_id),
            _ => true,
        });
        if version.is_some() {
            self.pending.push(envelope(Mutation::DeleteNode {
                node_id: node_id.to_string(),
                base_version: version,
            }));
        }
        Ok(())
    }

    pub fn create_document(&mut self, path: &str, preamble: &str) -> Result<String, EditError> {
        let path = path.trim().trim_start_matches('/');
        if path.is_empty() {
            return Err(EditError::Invalid("path is empty".into()));
        }
        if self
            .documents
            .values()
            .any(|document| document.path == path)
        {
            return Err(EditError::Invalid(format!("{path} already exists")));
        }
        let id = new_id();
        self.documents.insert(
            id.clone(),
            DocumentState {
                path: path.to_string(),
                preamble: preamble.to_string(),
                version: None,
            },
        );
        self.pending.push(envelope(Mutation::UpsertDocument {
            document_id: id.clone(),
            base_version: None,
            path: path.to_string(),
            preamble: preamble.to_string(),
        }));
        Ok(id)
    }

    fn stage_node(&mut self, node_id: &str, node: NodeState) {
        self.pending.retain(|item| {
            !matches!(&item.mutation, Mutation::UpsertNode(upsert) if upsert.node_id == node_id)
        });
        self.pending.push(envelope(Mutation::UpsertNode(NodeUpsert {
            node_id: node_id.to_string(),
            base_version: node.version,
            document_id: node.document_id.clone(),
            parent_id: node.parent_id.clone(),
            position: node.position.clone(),
            level: node.level,
            raw: node.raw.clone(),
        })));
        self.nodes.insert(node_id.to_string(), node);
    }
}
