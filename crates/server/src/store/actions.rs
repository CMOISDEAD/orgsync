use chrono::NaiveDateTime;
use orgsync_core::position_between;
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::Store;
use super::records::{NODE_COLUMNS, live_nodes, load_document, load_node};
use super::sync::apply;
use crate::error::{AppError, AppResult};
use crate::model::{
    CreateDocument, CreateNode, Device, DocumentRecord, MoveNode, Mutation, MutationResult,
    NodeAction, NodeDetail, NodeRecord, NodeUpsert, OpError, apply_action, child_level,
    last_child_position, new_node, plan_move,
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
        if matches!(action, NodeAction::ClockIn) {
            clock_out_others(&mut tx, device, node_id, now).await?;
        }
        let config = document.todo_config();
        let mut node = current.node();
        apply_action(&mut node, &config, action, now).map_err(bad_request)?;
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
        let nodes = live_nodes(&mut tx, &document.id).await?;
        let parent_id = request.parent_id.as_deref();
        let level = child_level(&nodes, &document.id, parent_id).map_err(bad_request)?;
        let last = last_child_position(&nodes, parent_id);
        let id = Uuid::now_v7().to_string();
        let node = new_node(
            &document.todo_config(),
            &id,
            level,
            &request.title,
            request.keyword.as_deref(),
        );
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
        let nodes = live_nodes(&mut tx, &current.document_id).await?;
        let upserts = plan_move(
            &nodes,
            node_id,
            request.parent_id.as_deref(),
            request.after_id.as_deref(),
        )
        .map_err(bad_request)?;
        for upsert in upserts {
            expect_applied(apply(&mut tx, Some(&device.id), Mutation::UpsertNode(upsert)).await?)?;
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

async fn clock_out_others(
    conn: &mut SqliteConnection,
    device: &Device,
    node_id: &str,
    now: NaiveDateTime,
) -> AppResult<()> {
    let running: Vec<NodeRecord> = sqlx::query_as(&format!(
        "SELECT {NODE_COLUMNS} FROM nodes WHERE deleted = 0 AND id != ? AND instr(raw, 'CLOCK:') > 0"
    ))
    .bind(node_id)
    .fetch_all(&mut *conn)
    .await?;
    for record in running {
        let mut node = record.node();
        if !node.clock_out(now) {
            continue;
        }
        let upsert = NodeUpsert {
            node_id: record.id,
            base_version: Some(record.version),
            document_id: record.document_id,
            parent_id: record.parent_id,
            position: record.position,
            level: record.level,
            raw: node.raw,
        };
        expect_applied(apply(conn, Some(&device.id), Mutation::UpsertNode(upsert)).await?)?;
    }
    Ok(())
}

fn bad_request(error: OpError) -> AppError {
    AppError::BadRequest(error.0)
}

fn expect_applied(result: MutationResult) -> AppResult<()> {
    match result {
        MutationResult::Rejected { reason } => Err(AppError::BadRequest(reason)),
        _ => Ok(()),
    }
}
