use chrono::Utc;
use orgsync_core::{Node, TodoConfig, merge3, position_between};
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::Store;
use super::records::{
    NODE_COLUMNS, live_document_id_by_path, load_document, load_node, load_revision, next_seq,
    next_sibling_position, save_document, save_node, subtree_ids, tombstone_node,
};
use crate::error::AppResult;
use crate::model::{
    Device, DocumentRecord, Mutation, MutationEnvelope, MutationResult, NodeRecord, NodeUpsert,
    PullResponse, Record,
};

const DEFAULT_PULL_LIMIT: i64 = 500;
const MAX_PULL_LIMIT: i64 = 1000;
const CONFLICT_TAG: &str = "CONFLICT";

impl Store {
    pub async fn push(
        &self,
        device: &Device,
        mutations: Vec<MutationEnvelope>,
    ) -> AppResult<Vec<MutationResult>> {
        let _guard = self.write_lock.lock().await;
        let mut results = Vec::with_capacity(mutations.len());
        for envelope in mutations {
            let mut tx = self.pool.begin().await?;
            let stored: Option<String> = sqlx::query_scalar(
                "SELECT result FROM applied_mutations WHERE device_id = ? AND mutation_id = ?",
            )
            .bind(&device.id)
            .bind(&envelope.mutation_id)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(stored) = stored {
                results.push(serde_json::from_str(&stored)?);
                continue;
            }
            let result = apply(&mut tx, Some(&device.id), envelope.mutation).await?;
            sqlx::query(
                "INSERT INTO applied_mutations (device_id, mutation_id, result, created_at)
                 VALUES (?, ?, ?, ?)",
            )
            .bind(&device.id)
            .bind(&envelope.mutation_id)
            .bind(serde_json::to_string(&result)?)
            .bind(Utc::now().to_rfc3339())
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            results.push(result);
        }
        Ok(results)
    }

    pub async fn pull(&self, since: i64, limit: Option<i64>) -> AppResult<PullResponse> {
        let limit = limit.unwrap_or(DEFAULT_PULL_LIMIT).clamp(1, MAX_PULL_LIMIT);
        let documents: Vec<DocumentRecord> = sqlx::query_as(
            "SELECT id, path, preamble, version, seq, deleted FROM documents
             WHERE seq > ? ORDER BY seq LIMIT ?",
        )
        .bind(since)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let nodes: Vec<NodeRecord> = sqlx::query_as(&format!(
            "SELECT {NODE_COLUMNS} FROM nodes WHERE seq > ? ORDER BY seq LIMIT ?"
        ))
        .bind(since)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        let saturated = documents.len() as i64 == limit || nodes.len() as i64 == limit;
        let mut seqs: Vec<i64> = documents
            .iter()
            .map(|document| document.seq)
            .chain(nodes.iter().map(|node| node.seq))
            .collect();
        seqs.sort_unstable();
        let truncated = seqs.len() as i64 > limit;
        let Some(cutoff) = seqs.iter().take(limit as usize).next_back().copied() else {
            return Ok(PullResponse {
                documents,
                nodes,
                next_since: since,
                has_more: false,
            });
        };
        Ok(PullResponse {
            documents: documents
                .into_iter()
                .filter(|document| document.seq <= cutoff)
                .collect(),
            nodes: nodes
                .into_iter()
                .filter(|node| node.seq <= cutoff)
                .collect(),
            next_since: cutoff,
            has_more: truncated || saturated,
        })
    }
}

pub(super) async fn apply(
    conn: &mut SqliteConnection,
    device_id: Option<&str>,
    mutation: Mutation,
) -> sqlx::Result<MutationResult> {
    match mutation {
        Mutation::UpsertDocument {
            document_id,
            base_version,
            path,
            preamble,
        } => upsert_document(conn, device_id, document_id, base_version, path, preamble).await,
        Mutation::DeleteDocument {
            document_id,
            base_version,
        } => delete_document(conn, &document_id, base_version).await,
        Mutation::UpsertNode(upsert) => upsert_node(conn, device_id, upsert).await,
        Mutation::DeleteNode {
            node_id,
            base_version,
        } => delete_node(conn, &node_id, base_version).await,
    }
}

async fn upsert_document(
    conn: &mut SqliteConnection,
    device_id: Option<&str>,
    id: String,
    base_version: Option<i64>,
    path: String,
    preamble: String,
) -> sqlx::Result<MutationResult> {
    let current = load_document(conn, &id).await?;
    let stale = current
        .as_ref()
        .filter(|current| !current.deleted && Some(current.version) != base_version);

    let (path, preamble, conflict) = match stale {
        None => (path, preamble, false),
        Some(current) => {
            let base = load_revision(conn, &id, base_version)
                .await?
                .unwrap_or_default();
            match diffy::merge(&base, &preamble, &current.preamble) {
                Ok(merged) => (current.path.clone(), merged, false),
                Err(_) => (current.path.clone(), current.preamble.clone(), true),
            }
        }
    };

    if let Some(owner) = live_document_id_by_path(conn, &path).await?
        && owner != id
    {
        return Ok(MutationResult::Rejected {
            reason: format!("path_taken:{owner}"),
        });
    }

    if let Some(current) = stale
        && current.path == path
        && current.preamble == preamble
    {
        let record = Record::Document(current.clone());
        return Ok(if conflict {
            MutationResult::Conflict {
                record,
                conflict_node_id: None,
            }
        } else {
            MutationResult::Merged { record }
        });
    }

    let record = DocumentRecord {
        version: current.as_ref().map_or(1, |current| current.version + 1),
        seq: next_seq(conn).await?,
        id,
        path,
        preamble,
        deleted: false,
    };
    save_document(conn, &record, device_id).await?;
    Ok(match (stale.is_some(), conflict) {
        (_, true) => MutationResult::Conflict {
            record: Record::Document(record),
            conflict_node_id: None,
        },
        (true, false) => MutationResult::Merged {
            record: Record::Document(record),
        },
        (false, false) => MutationResult::Applied {
            version: record.version,
            seq: record.seq,
        },
    })
}

async fn delete_document(
    conn: &mut SqliteConnection,
    id: &str,
    base_version: Option<i64>,
) -> sqlx::Result<MutationResult> {
    let Some(current) = load_document(conn, id).await? else {
        return Ok(MutationResult::Ignored);
    };
    if current.deleted {
        return Ok(MutationResult::Applied {
            version: current.version,
            seq: current.seq,
        });
    }
    if Some(current.version) != base_version {
        return Ok(MutationResult::Conflict {
            record: Record::Document(current),
            conflict_node_id: None,
        });
    }
    let node_ids: Vec<String> =
        sqlx::query_scalar("SELECT id FROM nodes WHERE document_id = ? AND deleted = 0")
            .bind(id)
            .fetch_all(&mut *conn)
            .await?;
    for node_id in node_ids {
        tombstone_node(conn, &node_id).await?;
    }
    let record = DocumentRecord {
        version: current.version + 1,
        seq: next_seq(conn).await?,
        deleted: true,
        ..current
    };
    save_document(conn, &record, None).await?;
    Ok(MutationResult::Applied {
        version: record.version,
        seq: record.seq,
    })
}

async fn upsert_node(
    conn: &mut SqliteConnection,
    device_id: Option<&str>,
    upsert: NodeUpsert,
) -> sqlx::Result<MutationResult> {
    let Some(document) = load_document(conn, &upsert.document_id)
        .await?
        .filter(|document| !document.deleted)
    else {
        return Ok(MutationResult::Rejected {
            reason: "unknown_document".into(),
        });
    };
    let config = document.todo_config();
    match load_node(conn, &upsert.node_id).await? {
        Some(current) if !current.deleted && Some(current.version) != upsert.base_version => {
            merge_node(conn, device_id, &config, current, upsert).await
        }
        current => {
            let record = NodeRecord {
                version: current.map_or(1, |current| current.version + 1),
                seq: next_seq(conn).await?,
                id: upsert.node_id,
                document_id: upsert.document_id,
                parent_id: upsert.parent_id,
                position: upsert.position,
                level: upsert.level,
                raw: upsert.raw,
                deleted: false,
            };
            save_node(conn, &record, &config, device_id).await?;
            Ok(MutationResult::Applied {
                version: record.version,
                seq: record.seq,
            })
        }
    }
}

async fn merge_node(
    conn: &mut SqliteConnection,
    device_id: Option<&str>,
    config: &TodoConfig,
    current: NodeRecord,
    upsert: NodeUpsert,
) -> sqlx::Result<MutationResult> {
    let base = load_revision(conn, &current.id, upsert.base_version)
        .await?
        .unwrap_or_default();
    let outcome = merge3(
        current.node().level,
        &base,
        &upsert.raw,
        &current.raw,
        config,
    );
    let merged = if outcome.raw == current.raw {
        current
    } else {
        let record = NodeRecord {
            version: current.version + 1,
            seq: next_seq(conn).await?,
            raw: outcome.raw,
            ..current
        };
        save_node(conn, &record, config, device_id).await?;
        record
    };
    if outcome.conflicts.is_empty() {
        return Ok(MutationResult::Merged {
            record: Record::Node(merged),
        });
    }
    let copy = conflict_copy(conn, device_id, config, &merged, &upsert.raw).await?;
    Ok(MutationResult::Conflict {
        record: Record::Node(merged),
        conflict_node_id: Some(copy),
    })
}

async fn conflict_copy(
    conn: &mut SqliteConnection,
    device_id: Option<&str>,
    config: &TodoConfig,
    original: &NodeRecord,
    raw: &str,
) -> sqlx::Result<String> {
    let id = Uuid::now_v7().to_string();
    let mut node = Node::new(original.node().level, raw);
    node.set_property("ID", Some(&id));
    let mut tags = node.headline(config).tags;
    if !tags.iter().any(|tag| tag == CONFLICT_TAG) {
        tags.push(CONFLICT_TAG.into());
        node.set_tags(config, &tags);
    }
    let next = next_sibling_position(conn, original).await?;
    let record = NodeRecord {
        id: id.clone(),
        document_id: original.document_id.clone(),
        parent_id: original.parent_id.clone(),
        position: position_between(Some(&original.position), next.as_deref()),
        level: original.level,
        raw: node.raw,
        version: 1,
        seq: next_seq(conn).await?,
        deleted: false,
    };
    save_node(conn, &record, config, device_id).await?;
    Ok(id)
}

async fn delete_node(
    conn: &mut SqliteConnection,
    id: &str,
    base_version: Option<i64>,
) -> sqlx::Result<MutationResult> {
    let Some(current) = load_node(conn, id).await? else {
        return Ok(MutationResult::Ignored);
    };
    if current.deleted {
        return Ok(MutationResult::Applied {
            version: current.version,
            seq: current.seq,
        });
    }
    if Some(current.version) != base_version {
        return Ok(MutationResult::Conflict {
            record: Record::Node(current),
            conflict_node_id: None,
        });
    }
    for node_id in subtree_ids(conn, id).await? {
        tombstone_node(conn, &node_id).await?;
    }
    Ok(match load_node(conn, id).await? {
        Some(deleted) => MutationResult::Applied {
            version: deleted.version,
            seq: deleted.seq,
        },
        None => MutationResult::Ignored,
    })
}
