use std::collections::{BTreeMap, HashMap};

use chrono::{NaiveDate, TimeDelta};
use orgsync_core::TodoConfig;
use orgsync_protocol::{in_tree_order, render_document};
use sqlx::{QueryBuilder, Sqlite};

use super::Store;
use super::records::NODE_COLUMNS;
use crate::error::{AppError, AppResult};
use crate::model::{
    AgendaItem, AgendaQuery, DayCount, DocumentCount, DocumentDetail, DocumentRecord,
    DocumentSummary, KeywordCount, NodeDetail, NodeFilter, NodeRecord, Stats, TagCount,
};

const MAX_AGENDA_DAYS: i64 = 400;
const MAX_STATS_DAYS: i64 = 90;
const DUE_SOON_DAYS: i64 = 7;
const TOP_TAGS: usize = 10;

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
                    todo: TodoConfig::from_text(&preamble).into(),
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
            todo: config.into(),
            document,
        })
    }

    pub async fn render_document(&self, id: &str) -> AppResult<String> {
        let (document, nodes) = self.document_tree(id).await?;
        Ok(render_document(&document.preamble, &nodes))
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

    pub async fn stats(&self, today: NaiveDate, days: i64) -> AppResult<Stats> {
        let days = days.clamp(1, MAX_STATS_DAYS);
        let first_day = today - TimeDelta::days(days - 1);
        let due_limit = today + TimeDelta::days(DUE_SOON_DAYS);
        let documents = self.live_documents().await?;
        let mut stats = Stats::default();
        let mut completed: BTreeMap<NaiveDate, i64> = (0..days)
            .map(|offset| (first_day + TimeDelta::days(offset), 0))
            .collect();
        let mut keywords: BTreeMap<(bool, String), i64> = BTreeMap::new();
        let mut per_document: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
        let mut tags: HashMap<String, i64> = HashMap::new();

        let details = self.search_nodes(NodeFilter::default()).await?;
        for detail in &details {
            let view = &detail.view;
            let Some(keyword) = &view.keyword else {
                continue;
            };
            *keywords.entry((view.is_done, keyword.clone())).or_default() += 1;
            let counts = per_document.entry(&detail.record.document_id).or_default();
            if view.is_done {
                stats.done += 1;
                counts.1 += 1;
                if let Some(closed) = &view.planning.closed
                    && let Some(count) = completed.get_mut(&closed.date)
                {
                    *count += 1;
                }
                continue;
            }
            stats.open += 1;
            counts.0 += 1;
            if let Some(deadline) = &view.planning.deadline {
                if deadline.date < today {
                    stats.overdue += 1;
                } else if deadline.date <= due_limit {
                    stats.due_soon += 1;
                }
            }
            if view
                .planning
                .scheduled
                .as_ref()
                .is_some_and(|scheduled| scheduled.date <= today)
            {
                stats.scheduled += 1;
            }
            for tag in &view.tags {
                *tags.entry(tag.clone()).or_default() += 1;
            }
        }

        stats.by_keyword = keywords
            .into_iter()
            .map(|((done, keyword), count)| KeywordCount {
                keyword,
                done,
                count,
            })
            .collect();
        stats.by_document = per_document
            .into_iter()
            .filter_map(|(id, (open, done))| {
                Some(DocumentCount {
                    path: documents.get(id)?.path.clone(),
                    document_id: id.to_string(),
                    open,
                    done,
                })
            })
            .collect();
        stats.by_document.sort_by(|a, b| a.path.cmp(&b.path));
        let mut by_tag: Vec<TagCount> = tags
            .into_iter()
            .map(|(tag, open)| TagCount { tag, open })
            .collect();
        by_tag.sort_by(|a, b| b.open.cmp(&a.open).then_with(|| a.tag.cmp(&b.tag)));
        by_tag.truncate(TOP_TAGS);
        stats.by_tag = by_tag;
        stats.completed = completed
            .into_iter()
            .map(|(date, count)| DayCount { date, count })
            .collect();
        Ok(stats)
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
        Ok((document, in_tree_order(nodes)))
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

fn title_of(preamble: &str) -> Option<String> {
    preamble.lines().find_map(|line| {
        let (key, value) = line.trim_start().split_once(':')?;
        key.eq_ignore_ascii_case("#+TITLE")
            .then(|| value.trim().to_string())
    })
}
