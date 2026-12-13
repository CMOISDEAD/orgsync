use chrono::Utc;
use orgsync_core::{Timestamp, TodoConfig};
use sqlx::SqliteConnection;

use crate::model::{DocumentRecord, NodeRecord};

pub(super) const NODE_COLUMNS: &str =
    "id, document_id, parent_id, position, level, raw, version, seq, deleted";

pub(super) async fn next_seq(conn: &mut SqliteConnection) -> sqlx::Result<i64> {
    sqlx::query_scalar("UPDATE sequence SET value = value + 1 WHERE id = 1 RETURNING value")
        .fetch_one(conn)
        .await
}

pub(super) async fn load_document(
    conn: &mut SqliteConnection,
    id: &str,
) -> sqlx::Result<Option<DocumentRecord>> {
    sqlx::query_as("SELECT id, path, preamble, version, seq, deleted FROM documents WHERE id = ?")
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub(super) async fn live_document_id_by_path(
    conn: &mut SqliteConnection,
    path: &str,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT id FROM documents WHERE path = ? AND deleted = 0")
        .bind(path)
        .fetch_optional(conn)
        .await
}

pub(super) async fn load_node(
    conn: &mut SqliteConnection,
    id: &str,
) -> sqlx::Result<Option<NodeRecord>> {
    sqlx::query_as(&format!("SELECT {NODE_COLUMNS} FROM nodes WHERE id = ?"))
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub(super) async fn load_revision(
    conn: &mut SqliteConnection,
    id: &str,
    version: Option<i64>,
) -> sqlx::Result<Option<String>> {
    let Some(version) = version else {
        return Ok(None);
    };
    sqlx::query_scalar("SELECT content FROM revisions WHERE entity_id = ? AND version = ?")
        .bind(id)
        .bind(version)
        .fetch_optional(conn)
        .await
}

pub(super) async fn save_document(
    conn: &mut SqliteConnection,
    record: &DocumentRecord,
    device_id: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO documents (id, path, preamble, version, seq, deleted) VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET path = excluded.path, preamble = excluded.preamble,
           version = excluded.version, seq = excluded.seq, deleted = excluded.deleted",
    )
    .bind(&record.id)
    .bind(&record.path)
    .bind(&record.preamble)
    .bind(record.version)
    .bind(record.seq)
    .bind(record.deleted)
    .execute(&mut *conn)
    .await?;
    save_revision(
        conn,
        &record.id,
        record.version,
        &record.preamble,
        device_id,
    )
    .await
}

pub(super) async fn save_node(
    conn: &mut SqliteConnection,
    record: &NodeRecord,
    config: &TodoConfig,
    device_id: Option<&str>,
) -> sqlx::Result<()> {
    let view = record.node().view(config);
    let format = |timestamp: Option<&Timestamp>| timestamp.map(ToString::to_string);
    let date =
        |timestamp: Option<&Timestamp>| timestamp.map(|timestamp| timestamp.date.to_string());
    sqlx::query(
        "INSERT INTO nodes (id, document_id, parent_id, position, level, raw, version, seq, deleted,
           keyword, is_done, priority, title, tags, scheduled, scheduled_on, deadline, deadline_on, closed_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET document_id = excluded.document_id, parent_id = excluded.parent_id,
           position = excluded.position, level = excluded.level, raw = excluded.raw,
           version = excluded.version, seq = excluded.seq, deleted = excluded.deleted,
           keyword = excluded.keyword, is_done = excluded.is_done, priority = excluded.priority,
           title = excluded.title, tags = excluded.tags, scheduled = excluded.scheduled,
           scheduled_on = excluded.scheduled_on, deadline = excluded.deadline,
           deadline_on = excluded.deadline_on, closed_at = excluded.closed_at",
    )
    .bind(&record.id)
    .bind(&record.document_id)
    .bind(&record.parent_id)
    .bind(&record.position)
    .bind(record.level)
    .bind(&record.raw)
    .bind(record.version)
    .bind(record.seq)
    .bind(record.deleted)
    .bind(&view.keyword)
    .bind(view.is_done)
    .bind(view.priority.map(String::from))
    .bind(&view.title)
    .bind(serde_json::to_string(&view.tags).unwrap_or_else(|_| "[]".into()))
    .bind(format(view.planning.scheduled.as_ref()))
    .bind(date(view.planning.scheduled.as_ref()))
    .bind(format(view.planning.deadline.as_ref()))
    .bind(date(view.planning.deadline.as_ref()))
    .bind(format(view.planning.closed.as_ref()))
    .execute(&mut *conn)
    .await?;
    save_revision(conn, &record.id, record.version, &record.raw, device_id).await
}

pub(super) async fn tombstone_node(conn: &mut SqliteConnection, id: &str) -> sqlx::Result<()> {
    let seq = next_seq(conn).await?;
    sqlx::query("UPDATE nodes SET deleted = 1, version = version + 1, seq = ? WHERE id = ?")
        .bind(seq)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub(super) async fn subtree_ids(
    conn: &mut SqliteConnection,
    root: &str,
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "WITH RECURSIVE subtree(id) AS (
           SELECT ?
           UNION
           SELECT nodes.id FROM nodes JOIN subtree ON nodes.parent_id = subtree.id WHERE nodes.deleted = 0
         )
         SELECT id FROM subtree",
    )
    .bind(root)
    .fetch_all(conn)
    .await
}

pub(super) async fn next_sibling_position(
    conn: &mut SqliteConnection,
    node: &NodeRecord,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT position FROM nodes
         WHERE document_id = ? AND parent_id IS ? AND position > ? AND deleted = 0
         ORDER BY position LIMIT 1",
    )
    .bind(&node.document_id)
    .bind(&node.parent_id)
    .bind(&node.position)
    .fetch_optional(conn)
    .await
}

pub(super) async fn last_child_position(
    conn: &mut SqliteConnection,
    document_id: &str,
    parent_id: Option<&str>,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT MAX(position) FROM nodes WHERE document_id = ? AND parent_id IS ? AND deleted = 0",
    )
    .bind(document_id)
    .bind(parent_id)
    .fetch_one(conn)
    .await
}

async fn save_revision(
    conn: &mut SqliteConnection,
    id: &str,
    version: i64,
    content: &str,
    device_id: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO revisions (entity_id, version, content, device_id, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(version)
    .bind(content)
    .bind(device_id)
    .bind(Utc::now().to_rfc3339())
    .execute(conn)
    .await?;
    Ok(())
}
