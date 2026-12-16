use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use orgsync_core::{AgendaKind, TodoConfig, preamble_title};
use orgsync_protocol::{in_tree_order, render_document};
use sqlx::{QueryBuilder, Sqlite};

use super::Store;
use super::records::NODE_COLUMNS;
use crate::error::{AppError, AppResult};
use crate::model::{
    ActiveClock, AgendaItem, AgendaQuery, CompletedTask, DayCount, DayMinutes, DocumentCount,
    DocumentDetail, DocumentRecord, DocumentSummary, KeywordCount, NodeDetail, NodeFilter,
    NodeRecord, Review, ReviewQuery, Stats, TagCount, TagMinutes, TaskMinutes, TaskRef,
};

const MAX_AGENDA_DAYS: i64 = 400;
const MAX_REVIEW_DAYS: i64 = 31;
const UPCOMING_DAYS: i64 = 7;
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
                    title: preamble_title(&preamble),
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
        check_range(query.from, query.to, MAX_AGENDA_DAYS)?;
        self.agenda_items(query.from, query.to, today).await
    }

    async fn agenda_items(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        today: NaiveDate,
    ) -> AppResult<Vec<AgendaItem>> {
        let documents = self.live_documents().await?;
        let configs: HashMap<&str, TodoConfig> = documents
            .iter()
            .map(|(id, document)| (id.as_str(), document.todo_config()))
            .collect();
        let records: Vec<NodeRecord> = sqlx::query_as(&format!(
            "SELECT {NODE_COLUMNS} FROM nodes
             WHERE deleted = 0 AND (scheduled IS NOT NULL OR deadline IS NOT NULL OR instr(raw, '<') > 0)"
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
        Ok(orgsync_core::agenda(&views, from, to, today)
            .into_iter()
            .map(|entry| {
                let node = details[entry.index].clone();
                AgendaItem {
                    date: entry.date,
                    time: entry.time,
                    end_time: entry.end_time,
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

    pub async fn active_clock(&self) -> AppResult<Option<ActiveClock>> {
        let documents = self.live_documents().await?;
        let details = self.search_nodes(NodeFilter::default()).await?;
        Ok(details
            .into_iter()
            .filter_map(|node| {
                let start = node
                    .view
                    .clocks
                    .iter()
                    .find(|clock| clock.is_running())?
                    .start;
                let path = documents.get(&node.record.document_id)?.path.clone();
                Some(ActiveClock { start, path, node })
            })
            .max_by_key(|active| active.start))
    }

    pub async fn review(&self, query: ReviewQuery, now: NaiveDateTime) -> AppResult<Review> {
        let (from, to) = (query.from, query.to);
        let today = query.today.unwrap_or(now.date());
        check_range(from, to, MAX_REVIEW_DAYS)?;
        let documents = self.live_documents().await?;
        let details = self.search_nodes(NodeFilter::default()).await?;
        let start = from.and_time(NaiveTime::MIN);
        let end = (to + TimeDelta::days(1)).and_time(NaiveTime::MIN);
        let days: Vec<NaiveDate> = from.iter_days().take_while(|day| *day <= to).collect();

        let by_id: HashMap<&str, &NodeDetail> = details
            .iter()
            .map(|detail| (detail.record.id.as_str(), detail))
            .collect();
        let inherited_tags = |detail: &NodeDetail| {
            let mut tags: Vec<String> = Vec::new();
            let mut current = Some(detail);
            while let Some(node) = current {
                for tag in &node.view.tags {
                    if !tags.contains(tag) {
                        tags.push(tag.clone());
                    }
                }
                current = node
                    .record
                    .parent_id
                    .as_deref()
                    .and_then(|parent| by_id.get(parent).copied());
            }
            tags
        };

        let mut per_day = vec![0_i64; days.len()];
        let mut per_tag: HashMap<Option<String>, i64> = HashMap::new();
        let mut by_task = Vec::new();
        let mut completed = Vec::new();
        let mut overdue = Vec::new();
        for detail in &details {
            let Some(document) = documents.get(&detail.record.document_id) else {
                continue;
            };
            let path = document.path.clone();
            let view = &detail.view;

            let mut minutes = 0;
            for clock in &view.clocks {
                for (slot, day) in per_day.iter_mut().zip(&days) {
                    let day_start = day.and_time(NaiveTime::MIN);
                    let spent =
                        clock.minutes_between(day_start, day_start + TimeDelta::days(1), now);
                    *slot += spent;
                    minutes += spent;
                }
            }
            if minutes > 0 {
                let tags = inherited_tags(detail);
                if tags.is_empty() {
                    *per_tag.entry(None).or_default() += minutes;
                }
                for tag in tags {
                    *per_tag.entry(Some(tag)).or_default() += minutes;
                }
                by_task.push(TaskMinutes {
                    minutes,
                    path: path.clone(),
                    node: detail.clone(),
                });
            }

            let config = document.todo_config();
            for at in detail.record.node().completions(&config) {
                if (start..end).contains(&at) {
                    completed.push(CompletedTask {
                        at,
                        path: path.clone(),
                        node: detail.clone(),
                    });
                }
            }

            let late = view
                .planning
                .deadline
                .as_ref()
                .is_some_and(|deadline| deadline.date < today);
            if view.keyword.is_some() && !view.is_done && late {
                overdue.push(TaskRef {
                    path,
                    node: detail.clone(),
                });
            }
        }

        by_task.sort_by_key(|task| std::cmp::Reverse(task.minutes));
        completed.sort_by_key(|task| task.at);
        let mut by_tag: Vec<TagMinutes> = per_tag
            .into_iter()
            .map(|(tag, minutes)| TagMinutes { tag, minutes })
            .collect();
        by_tag.sort_by(|a, b| b.minutes.cmp(&a.minutes).then_with(|| a.tag.cmp(&b.tag)));

        let events = self
            .agenda_items(from, to, today)
            .await?
            .into_iter()
            .filter(|item| item.kind == AgendaKind::Event)
            .collect();
        let next_from = to + TimeDelta::days(1);
        let mut seen = HashSet::new();
        let upcoming = self
            .agenda_items(next_from, to + TimeDelta::days(UPCOMING_DAYS), today)
            .await?
            .into_iter()
            .filter(|item| {
                matches!(
                    item.kind,
                    AgendaKind::Scheduled | AgendaKind::Deadline | AgendaKind::Event
                ) && !item.node.view.is_done
                    && seen.insert((item.node.record.id.clone(), item.date))
            })
            .collect();

        Ok(Review {
            from,
            to,
            clocked_minutes: per_day.iter().sum(),
            by_day: days
                .into_iter()
                .zip(per_day)
                .map(|(date, minutes)| DayMinutes { date, minutes })
                .collect(),
            by_tag,
            by_task,
            completed,
            overdue,
            events,
            upcoming,
        })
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

fn check_range(from: NaiveDate, to: NaiveDate, max_days: i64) -> AppResult<()> {
    if (0..=max_days).contains(&(to - from).num_days()) {
        Ok(())
    } else {
        Err(AppError::BadRequest(format!(
            "range must be between 0 and {max_days} days"
        )))
    }
}
