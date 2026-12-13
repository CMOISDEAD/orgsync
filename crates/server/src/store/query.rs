use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use orgsync_core::{Document, TodoConfig};
use sqlx::{QueryBuilder, Sqlite};

use super::Store;
use super::records::NODE_COLUMNS;
use crate::error::{AppError, AppResult};
use crate::model::{
    AgendaItem, AgendaQuery, DocumentDetail, DocumentRecord, DocumentSummary, NodeDetail,
    NodeFilter, NodeRecord,
};

const MAX_AGENDA_DAYS: i64 = 400;

impl Store {
    pub async fn list_documents(&self) -> AppResult<Vec<DocumentSummary>> {
        let rows: Vec<(String, String, String, i64, i64, i64)> = sqlx::query_as(
            "SELECT d.id, d.path, d.preamble, d.version,
               COALESCE(SUM(n.keyword IS NOT NULL AND n.is_done = 0), 0),
               COALESCE(SUM(n.is_done = 1), 0)
             FROM documents d
             LEFT JOIN nodes n ON n.document_id = d.id AND n.deleted = 0
             WHERE d.deleted = 0
             GROUP BY d.id
             ORDER BY d.path",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, path, preamble, version, open, done)| DocumentSummary {
                    title: title_of(&preamble),
                    id,
                    path,
                    version,
                    open,
                    done,
                },
            )
            .collect())
    }

    pub async fn document_detail(&self, id: &str) -> AppResult<DocumentDetail> {
        let (document, nodes) = self.document_tree(id).await?;
        let config = document.todo_config();
        Ok(DocumentDetail {
            nodes: nodes
                .into_iter()
                .map(|record| NodeDetail::new(record, &config))
                .collect(),
            document,
        })
    }

    pub async fn render_document(&self, id: &str) -> AppResult<String> {
        let (document, nodes) = self.document_tree(id).await?;
        Ok(Document {
            preamble: document.preamble,
            nodes: nodes.iter().map(NodeRecord::node).collect(),
        }
        .render())
    }

    pub async fn search_nodes(&self, filter: NodeFilter) -> AppResult<Vec<NodeDetail>> {
        let mut query: QueryBuilder<Sqlite> = QueryBuilder::new(format!(
            "SELECT {NODE_COLUMNS} FROM nodes WHERE deleted = 0"
        ));
        if let Some(document_id) = filter.document_id {
            query.push(" AND document_id = ").push_bind(document_id);
        }
        if let Some(keyword) = filter.keyword {
            query.push(" AND keyword = ").push_bind(keyword);
        }
        if let Some(tag) = filter.tag {
            query
                .push(" AND EXISTS (SELECT 1 FROM json_each(nodes.tags) WHERE value = ")
                .push_bind(tag)
                .push(")");
        }
        if let Some(done) = filter.done {
            query.push(" AND is_done = ").push_bind(done);
        }
        if let Some(text) = filter.q {
            query
                .push(" AND title LIKE ")
                .push_bind(format!("%{text}%"));
        }
        query.push(" ORDER BY document_id, position");
        let records: Vec<NodeRecord> = query.build_query_as().fetch_all(&self.pool).await?;
        let configs = self.live_configs().await?;
        Ok(records
            .into_iter()
            .filter_map(|record| {
                let config = configs.get(&record.document_id)?;
                Some(NodeDetail::new(record, config))
            })
            .collect())
    }

    pub async fn agenda(&self, query: AgendaQuery, today: NaiveDate) -> AppResult<Vec<AgendaItem>> {
        let today = query.today.unwrap_or(today);
        let span = (query.to - query.from).num_days();
        if !(0..=MAX_AGENDA_DAYS).contains(&span) {
            return Err(AppError::BadRequest(format!(
                "range must be between 0 and {MAX_AGENDA_DAYS} days"
            )));
        }
        let documents = self.live_documents().await?;
        let configs: HashMap<&str, TodoConfig> = documents
            .iter()
            .map(|(id, document)| (id.as_str(), document.todo_config()))
            .collect();
        let records: Vec<NodeRecord> = sqlx::query_as(&format!(
            "SELECT {NODE_COLUMNS} FROM nodes
             WHERE deleted = 0 AND (scheduled IS NOT NULL OR deadline IS NOT NULL)"
        ))
        .fetch_all(&self.pool)
        .await?;
        let details: Vec<NodeDetail> = records
            .into_iter()
            .filter_map(|record| {
                let config = configs.get(record.document_id.as_str())?;
                Some(NodeDetail::new(record, config))
            })
            .collect();
        let views: Vec<_> = details.iter().map(|detail| detail.view.clone()).collect();
        Ok(orgsync_core::agenda(&views, query.from, query.to, today)
            .into_iter()
            .map(|entry| {
                let node = details[entry.index].clone();
                AgendaItem {
                    date: entry.date,
                    time: entry.time,
                    kind: entry.kind,
                    path: documents[&node.record.document_id].path.clone(),
                    node,
                }
            })
            .collect())
    }

    async fn document_tree(&self, id: &str) -> AppResult<(DocumentRecord, Vec<NodeRecord>)> {
        let document: DocumentRecord = sqlx::query_as(
            "SELECT id, path, preamble, version, seq, deleted FROM documents WHERE id = ? AND deleted = 0",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::NotFound)?;
        let nodes: Vec<NodeRecord> = sqlx::query_as(&format!(
            "SELECT {NODE_COLUMNS} FROM nodes WHERE document_id = ? AND deleted = 0"
        ))
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        Ok((document, tree_order(nodes)))
    }

    async fn live_documents(&self) -> sqlx::Result<HashMap<String, DocumentRecord>> {
        let documents: Vec<DocumentRecord> = sqlx::query_as(
            "SELECT id, path, preamble, version, seq, deleted FROM documents WHERE deleted = 0",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(documents
            .into_iter()
            .map(|document| (document.id.clone(), document))
            .collect())
    }

    async fn live_configs(&self) -> sqlx::Result<HashMap<String, TodoConfig>> {
        Ok(self
            .live_documents()
            .await?
            .into_iter()
            .map(|(id, document)| (id, document.todo_config()))
            .collect())
    }
}

fn tree_order(nodes: Vec<NodeRecord>) -> Vec<NodeRecord> {
    let known: HashSet<String> = nodes.iter().map(|node| node.id.clone()).collect();
    let mut children: HashMap<Option<String>, Vec<NodeRecord>> = HashMap::new();
    for node in nodes {
        let parent = node
            .parent_id
            .clone()
            .filter(|parent| known.contains(parent));
        children.entry(parent).or_default().push(node);
    }
    for siblings in children.values_mut() {
        siblings.sort_by(|a, b| (&b.position, &b.id).cmp(&(&a.position, &a.id)));
    }
    let mut ordered = Vec::with_capacity(known.len());
    let mut stack = children.remove(&None).unwrap_or_default();
    while let Some(node) = stack.pop() {
        if let Some(kids) = children.remove(&Some(node.id.clone())) {
            stack.extend(kids);
        }
        ordered.push(node);
    }
    ordered
}

fn title_of(preamble: &str) -> Option<String> {
    preamble.lines().find_map(|line| {
        let (key, value) = line.trim_start().split_once(':')?;
        key.eq_ignore_ascii_case("#+TITLE")
            .then(|| value.trim().to_string())
    })
}
