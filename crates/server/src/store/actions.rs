use chrono::NaiveDateTime;
use orgsync_core::{Node, Timestamp, position_between};
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::Store;
use super::records::{last_child_position, load_document, load_node, subtree_ids};
use super::sync::apply;
use crate::error::{AppError, AppResult};
use crate::model::{
    CreateDocument, CreateNode, Device, DocumentRecord, MoveNode, Mutation, MutationResult,
    NodeAction, NodeDetail, NodeRecord, NodeUpsert,
};

impl Store {
    pub async fn apply_action(
        &self,
        device: &Device,
        node_id: &str,
        action: NodeAction,
        now: NaiveDateTime,
    ) -> AppResult<NodeDetail> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (current, document) = live_node(&mut tx, node_id).await?;
        let config = document.todo_config();
        let mut node = current.node();
        match action {
            NodeAction::SetTodo { keyword } => node.set_todo(&config, keyword.as_deref(), now),
            NodeAction::SetPriority { priority } => node.set_priority(&config, priority),
            NodeAction::SetTitle { title } => node.set_title(&config, &title),
            NodeAction::SetTags { tags } => node.set_tags(&config, &tags),
            NodeAction::SetPlanning { kind, timestamp } => {
                let timestamp = match timestamp {
                    Some(text) => Some(Timestamp::parse(&text).ok_or_else(|| {
                        AppError::BadRequest(format!("invalid timestamp: {text}"))
                    })?),
                    None => None,
                };
                node.set_planning(kind, timestamp.as_ref());
            }
            NodeAction::SetProperty { key, .. } if key.eq_ignore_ascii_case("ID") => {
                return Err(AppError::BadRequest("ID is managed by the server".into()));
            }
            NodeAction::SetProperty { key, value } => node.set_property(&key, value.as_deref()),
            NodeAction::SetBody { body } => node.set_body(&body),
        }
        let upsert = NodeUpsert {
            node_id: current.id.clone(),
            base_version: Some(current.version),
            document_id: current.document_id,
            parent_id: current.parent_id,
            position: current.position,
            level: current.level,
            raw: node.raw,
        };
        let detail = commit_node(&mut tx, device, upsert, &document).await?;
        tx.commit().await?;
        Ok(detail)
    }

    pub async fn create_node(&self, device: &Device, request: CreateNode) -> AppResult<NodeDetail> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let document = load_document(&mut tx, &request.document_id)
            .await?
            .filter(|document| !document.deleted)
            .ok_or(AppError::NotFound)?;
        let level = match &request.parent_id {
            Some(parent_id) => {
                let (parent, _) = live_node(&mut tx, parent_id).await?;
                if parent.document_id != document.id {
                    return Err(AppError::BadRequest(
                        "parent belongs to another document".into(),
                    ));
                }
                parent.level + 1
            }
            None => 1,
        };
        let last = last_child_position(&mut tx, &document.id, request.parent_id.as_deref()).await?;
        let id = Uuid::now_v7().to_string();
        let config = document.todo_config();
        let mut node = Node::new(
            usize::try_from(level).unwrap_or(1),
            format!("{}\n", request.title.trim()),
        );
        if let Some(keyword) = &request.keyword {
            node.set_keyword(&config, Some(keyword));
        }
        node.set_property("ID", Some(&id));
        let upsert = NodeUpsert {
            node_id: id,
            base_version: None,
            document_id: document.id.clone(),
            parent_id: request.parent_id,
            position: position_between(last.as_deref(), None),
            level,
            raw: node.raw,
        };
        let detail = commit_node(&mut tx, device, upsert, &document).await?;
        tx.commit().await?;
        Ok(detail)
    }

    pub async fn move_node(
        &self,
        device: &Device,
        node_id: &str,
        request: MoveNode,
    ) -> AppResult<NodeDetail> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (current, document) = live_node(&mut tx, node_id).await?;
        let subtree = subtree_ids(&mut tx, node_id).await?;
        let level = match &request.parent_id {
            Some(parent_id) if subtree.contains(parent_id) => {
                return Err(AppError::BadRequest(
                    "cannot move a node into itself".into(),
                ));
            }
            Some(parent_id) => {
                let (parent, _) = live_node(&mut tx, parent_id).await?;
                if parent.document_id != current.document_id {
                    return Err(AppError::BadRequest(
                        "parent belongs to another document".into(),
                    ));
                }
                parent.level + 1
            }
            None => 1,
        };

        let siblings: Vec<(String, String)> = sqlx::query_as(
            "SELECT id, position FROM nodes
             WHERE document_id = ? AND parent_id IS ? AND deleted = 0 AND id != ?
             ORDER BY position, id",
        )
        .bind(&current.document_id)
        .bind(&request.parent_id)
        .bind(node_id)
        .fetch_all(&mut *tx)
        .await?;
        let (before, after) = match &request.after_id {
            None => (None, siblings.first()),
            Some(after_id) => {
                let index = siblings
                    .iter()
                    .position(|(id, _)| id == after_id)
                    .ok_or_else(|| AppError::BadRequest("after_id is not a sibling".into()))?;
                (siblings.get(index), siblings.get(index + 1))
            }
        };
        let position = position_between(
            before.map(|(_, position)| position.as_str()),
            after.map(|(_, position)| position.as_str()),
        );

        let delta = level - current.level;
        let moved = NodeUpsert {
            node_id: current.id.clone(),
            base_version: Some(current.version),
            document_id: current.document_id.clone(),
            parent_id: request.parent_id,
            position,
            level,
            raw: current.raw,
        };
        expect_applied(apply(&mut tx, Some(&device.id), Mutation::UpsertNode(moved)).await?)?;
        if delta != 0 {
            for descendant_id in subtree.iter().filter(|id| *id != node_id) {
                let Some(descendant) = load_node(&mut tx, descendant_id).await? else {
                    continue;
                };
                let shifted = NodeUpsert {
                    node_id: descendant.id,
                    base_version: Some(descendant.version),
                    document_id: descendant.document_id,
                    parent_id: descendant.parent_id,
                    position: descendant.position,
                    level: descendant.level + delta,
                    raw: descendant.raw,
                };
                expect_applied(
                    apply(&mut tx, Some(&device.id), Mutation::UpsertNode(shifted)).await?,
                )?;
            }
        }
        let record = load_node(&mut tx, node_id)
            .await?
            .ok_or(AppError::NotFound)?;
        tx.commit().await?;
        Ok(NodeDetail::new(record, &document.todo_config()))
    }

    pub async fn delete_node(&self, device: &Device, node_id: &str) -> AppResult<()> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let (current, _) = live_node(&mut tx, node_id).await?;
        let mutation = Mutation::DeleteNode {
            node_id: current.id,
            base_version: Some(current.version),
        };
        expect_applied(apply(&mut tx, Some(&device.id), mutation).await?)?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn create_document(
        &self,
        device: &Device,
        request: CreateDocument,
    ) -> AppResult<DocumentRecord> {
        let _guard = self.write_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let id = Uuid::now_v7().to_string();
        let mutation = Mutation::UpsertDocument {
            document_id: id.clone(),
            base_version: None,
            path: request.path,
            preamble: request.preamble.unwrap_or_default(),
        };
        expect_applied(apply(&mut tx, Some(&device.id), mutation).await?)?;
        let document = load_document(&mut tx, &id)
            .await?
            .ok_or(AppError::NotFound)?;
        tx.commit().await?;
        Ok(document)
    }
}

async fn live_node(
    conn: &mut SqliteConnection,
    node_id: &str,
) -> AppResult<(NodeRecord, DocumentRecord)> {
    let node = load_node(conn, node_id)
        .await?
        .filter(|node| !node.deleted)
        .ok_or(AppError::NotFound)?;
    let document = load_document(conn, &node.document_id)
        .await?
        .filter(|document| !document.deleted)
        .ok_or(AppError::NotFound)?;
    Ok((node, document))
}

async fn commit_node(
    conn: &mut SqliteConnection,
    device: &Device,
    upsert: NodeUpsert,
    document: &DocumentRecord,
) -> AppResult<NodeDetail> {
    let node_id = upsert.node_id.clone();
    expect_applied(apply(conn, Some(&device.id), Mutation::UpsertNode(upsert)).await?)?;
    let record = load_node(conn, &node_id).await?.ok_or(AppError::NotFound)?;
    Ok(NodeDetail::new(record, &document.todo_config()))
}

fn expect_applied(result: MutationResult) -> AppResult<()> {
    match result {
        MutationResult::Rejected { reason } => Err(AppError::BadRequest(reason)),
        _ => Ok(()),
    }
}
