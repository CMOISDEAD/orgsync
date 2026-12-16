mod model;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{Local, NaiveDate};
use orgsync_core::{PlanningKind, Timestamp, TodoConfig, agenda, preamble_title};
use orgsync_protocol::{NodeAction, NodeRecord, in_tree_order, render_document};
use orgsync_replica::{Client, ClientError, Exchange, PUSH_BATCH, State};

pub use model::*;

uniffi::setup_scaffolding!();

#[derive(uniffi::Object)]
pub struct Replica {
    dir: PathBuf,
    state: Mutex<State>,
    settings: Mutex<Option<Settings>>,
    syncing: Mutex<()>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredSettings {
    server: String,
    token: String,
}

#[uniffi::export]
impl Replica {
    #[uniffi::constructor]
    pub fn open(data_dir: String) -> Result<Arc<Self>, MobileError> {
        let dir = PathBuf::from(data_dir);
        fs::create_dir_all(&dir).map_err(MobileError::storage)?;
        let state = State::load(&dir.join("state.json")).map_err(MobileError::storage)?;
        let settings = match fs::read_to_string(dir.join("settings.json")) {
            Ok(text) => serde_json::from_str::<StoredSettings>(&text)
                .ok()
                .map(|stored| Settings {
                    server: stored.server,
                    token: stored.token,
                }),
            Err(_) => None,
        };
        Ok(Arc::new(Self {
            dir,
            state: Mutex::new(state),
            settings: Mutex::new(settings),
            syncing: Mutex::new(()),
        }))
    }

    pub fn settings(&self) -> Option<Settings> {
        lock(&self.settings).clone()
    }

    pub fn configure(&self, server: String, token: String) -> Result<(), MobileError> {
        let server = server.trim().trim_end_matches('/').to_string();
        let token = token.trim().to_string();
        if server.is_empty() || token.is_empty() {
            return Err(MobileError::invalid("server and token are required"));
        }
        let changed_server = lock(&self.settings)
            .as_ref()
            .is_some_and(|current| current.server != server);
        if changed_server {
            let mut state = lock(&self.state);
            *state = State::default();
            self.save(&state)?;
        }
        let stored = StoredSettings {
            server: server.clone(),
            token: token.clone(),
        };
        write_atomic(
            &self.dir.join("settings.json"),
            &serde_json::to_vec(&stored).map_err(MobileError::storage)?,
        )?;
        *lock(&self.settings) = Some(Settings { server, token });
        Ok(())
    }

    pub fn sign_out(&self) -> Result<(), MobileError> {
        let _sync = lock(&self.syncing);
        let mut state = lock(&self.state);
        *state = State::default();
        self.save(&state)?;
        let _ = fs::remove_file(self.dir.join("settings.json"));
        *lock(&self.settings) = None;
        Ok(())
    }

    pub fn pending_count(&self) -> u32 {
        count(lock(&self.state).pending.len())
    }

    pub fn sync(&self) -> Result<SyncReport, MobileError> {
        let settings = self.settings().ok_or(MobileError::NotConfigured)?;
        let _sync = lock(&self.syncing);
        let client = Client::new(&settings.server, &settings.token);
        let mut outcome = Exchange::default();
        match self.exchange(&client, &mut outcome) {
            Ok(()) => {}
            Err(ClientError::Offline(message)) => outcome.offline = Some(message),
            Err(ClientError::Server(reason)) => return Err(MobileError::Server { reason }),
        }
        Ok(SyncReport {
            pushed: count(outcome.pushed),
            pulled: count(outcome.pulled),
            conflicts: count(outcome.conflicts),
            pending: self.pending_count(),
            offline: outcome.offline,
            warnings: outcome.warnings,
        })
    }

    pub fn documents(&self) -> Vec<DocumentItem> {
        let state = lock(&self.state);
        let mut items: Vec<DocumentItem> = state
            .documents
            .iter()
            .map(|(id, document)| {
                let config = TodoConfig::from_text(&document.preamble);
                let (mut open, mut done) = (0, 0);
                for record in state.document_nodes(id) {
                    let view = record.node().view(&config);
                    match (&view.keyword, view.is_done) {
                        (Some(_), true) => done += 1,
                        (Some(_), false) => open += 1,
                        _ => {}
                    }
                }
                DocumentItem {
                    id: id.clone(),
                    path: document.path.clone(),
                    title: preamble_title(&document.preamble)
                        .unwrap_or_else(|| file_stem(&document.path)),
                    open,
                    done,
                    keywords: Keywords::from(&config),
                }
            })
            .collect();
        items.sort_by(|a, b| a.path.cmp(&b.path));
        items
    }

    pub fn outline(&self, document_id: String) -> Vec<NodeItem> {
        document_items(&lock(&self.state), &document_id)
    }

    pub fn node(&self, node_id: String) -> Option<NodeItem> {
        let state = lock(&self.state);
        let document_id = state.node_record(&node_id)?.document_id;
        document_items(&state, &document_id)
            .into_iter()
            .find(|item| item.id == node_id)
    }

    pub fn keywords(&self, document_id: String) -> Keywords {
        Keywords::from(&config_of(&lock(&self.state), &document_id))
    }

    pub fn tasks(&self, query: String, include_done: bool) -> Vec<TaskGroup> {
        let state = lock(&self.state);
        let needle = query.trim().to_lowercase();
        let mut groups: Vec<TaskGroup> = Vec::new();
        for (document_id, document) in &state.documents {
            let items = document_items(&state, document_id);
            let parents: HashMap<String, Option<String>> = items
                .iter()
                .map(|item| (item.id.clone(), item.parent_id.clone()))
                .collect();
            let mut placed: HashMap<String, (usize, u32)> = HashMap::new();
            for item in items {
                if item.keyword.is_none()
                    || (item.is_done && !include_done)
                    || !matches_query(&item, &needle)
                {
                    continue;
                }
                let mut anchor = None;
                let mut current = item.parent_id.clone();
                for _ in 0..parents.len() {
                    let Some(parent) = current else { break };
                    if let Some(&slot) = placed.get(&parent) {
                        anchor = Some(slot);
                        break;
                    }
                    current = parents.get(&parent).cloned().flatten();
                }
                match anchor {
                    Some((group, depth)) => {
                        placed.insert(item.id.clone(), (group, depth + 1));
                        groups[group].entries.push(TaskEntry {
                            depth: depth + 1,
                            node: item,
                        });
                    }
                    None => {
                        placed.insert(item.id.clone(), (groups.len(), 0));
                        groups.push(TaskGroup {
                            path: document.path.clone(),
                            breadcrumb: item.ancestors.clone(),
                            entries: vec![TaskEntry {
                                depth: 0,
                                node: item,
                            }],
                        });
                    }
                }
            }
        }
        groups.sort_by_cached_key(|group| {
            let root = &group.entries[0].node;
            let first = group
                .entries
                .iter()
                .filter(|entry| root.is_done || !entry.node.is_done)
                .flat_map(|entry| [&entry.node.deadline, &entry.node.scheduled])
                .flatten()
                .map(|stamp| stamp.date.clone())
                .min()
                .unwrap_or_else(|| "9999".into());
            (
                root.is_done,
                first,
                root.priority.clone().unwrap_or_else(|| "Z".into()),
                group.path.clone(),
            )
        });
        groups
    }

    pub fn agenda(
        &self,
        from: String,
        to: String,
        today: String,
    ) -> Result<Vec<AgendaItem>, MobileError> {
        let (from, to, today) = (parse_date(&from)?, parse_date(&to)?, parse_date(&today)?);
        if to < from || (to - from).num_days() > 400 {
            return Err(MobileError::invalid("invalid range"));
        }
        let state = lock(&self.state);
        let mut records: Vec<(NodeRecord, String, TodoConfig)> = Vec::new();
        let mut items: HashMap<String, NodeItem> = HashMap::new();
        for (id, document) in &state.documents {
            let config = TodoConfig::from_text(&document.preamble);
            for record in in_tree_order(state.document_nodes(id)) {
                records.push((record, document.path.clone(), config.clone()));
            }
            items.extend(
                document_items(&state, id)
                    .into_iter()
                    .map(|item| (item.id.clone(), item)),
            );
        }
        let views: Vec<_> = records
            .iter()
            .map(|(record, _, config)| record.node().view(config))
            .collect();
        let mut entries: Vec<AgendaItem> = agenda(&views, from, to, today)
            .into_iter()
            .map(|entry| {
                let (record, path, _) = &records[entry.index];
                let (kind, days) = agenda_kind(entry.kind);
                AgendaItem {
                    date: entry.date.format("%Y-%m-%d").to_string(),
                    time: entry.time.map(|time| time.format("%H:%M").to_string()),
                    end_time: entry.end_time.map(|time| time.format("%H:%M").to_string()),
                    kind,
                    days,
                    path: path.clone(),
                    node: items[&record.id].clone(),
                }
            })
            .collect();
        entries.sort_by(|a, b| {
            (&a.date, a.time.is_none(), &a.time).cmp(&(&b.date, b.time.is_none(), &b.time))
        });
        Ok(entries)
    }

    pub fn org_source(&self, document_id: String) -> Result<String, MobileError> {
        let state = lock(&self.state);
        let document = state
            .documents
            .get(&document_id)
            .ok_or(MobileError::NotFound)?;
        Ok(render_document(
            &document.preamble,
            &state.document_nodes(&document_id),
        ))
    }

    pub fn toggle_done(&self, node_id: String) -> Result<(), MobileError> {
        self.mutate(|state| {
            let record = state.node_record(&node_id).ok_or(MobileError::NotFound)?;
            let config = config_of(state, &record.document_id);
            let view = record.node().view(&config);
            let keyword = if view.is_done || view.keyword.is_none() {
                config.first_todo().map(str::to_string)
            } else {
                config.done.first().cloned()
            };
            state.edit_node(&node_id, vec![NodeAction::SetTodo { keyword }], now())?;
            Ok(())
        })
    }

    pub fn clock_in(&self, node_id: String) -> Result<(), MobileError> {
        self.mutate(|state| {
            let at = now();
            let running: Vec<String> = state
                .nodes
                .keys()
                .filter(|id| **id != node_id)
                .filter(|id| {
                    state.node_record(id).is_some_and(|record| {
                        record.raw.contains("CLOCK:")
                            && record
                                .node()
                                .clocks()
                                .iter()
                                .any(|clock| clock.is_running())
                    })
                })
                .cloned()
                .collect();
            for id in running {
                state.edit_node(&id, vec![NodeAction::ClockOut], at)?;
            }
            state.edit_node(&node_id, vec![NodeAction::ClockIn], at)?;
            Ok(())
        })
    }

    pub fn clock_out(&self, node_id: String) -> Result<(), MobileError> {
        self.mutate(|state| {
            state.edit_node(&node_id, vec![NodeAction::ClockOut], now())?;
            Ok(())
        })
    }

    pub fn active_clock(&self) -> Option<ActiveClockItem> {
        let state = lock(&self.state);
        state
            .documents
            .iter()
            .flat_map(|(id, document)| {
                document_items(&state, id)
                    .into_iter()
                    .filter_map(|node| {
                        Some(ActiveClockItem {
                            start: node.clock_start.clone()?,
                            path: document.path.clone(),
                            node,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .max_by(|a, b| a.start.cmp(&b.start))
    }

    pub fn update_node(&self, node_id: String, edit: NodeEdit) -> Result<(), MobileError> {
        self.mutate(|state| {
            let record = state.node_record(&node_id).ok_or(MobileError::NotFound)?;
            let config = config_of(state, &record.document_id);
            let view = record.node().view(&config);
            let mut actions = Vec::new();
            let keyword = edit.keyword.filter(|keyword| !keyword.is_empty());
            if keyword != view.keyword {
                actions.push(NodeAction::SetTodo { keyword });
            }
            let priority = edit
                .priority
                .and_then(|priority| priority.trim().chars().next());
            if priority != view.priority {
                actions.push(NodeAction::SetPriority { priority });
            }
            let title = edit.title.trim().to_string();
            if title.is_empty() {
                return Err(MobileError::invalid("title is required"));
            }
            if title != view.title {
                actions.push(NodeAction::SetTitle { title });
            }
            let tags: Vec<String> = edit
                .tags
                .iter()
                .flat_map(|tag| tag.split([' ', ':']))
                .filter(|tag| !tag.is_empty())
                .map(str::to_string)
                .collect();
            if tags != view.tags {
                actions.push(NodeAction::SetTags { tags });
            }
            for (kind, date, current) in [
                (
                    PlanningKind::Scheduled,
                    edit.scheduled,
                    view.planning.scheduled.as_ref(),
                ),
                (
                    PlanningKind::Deadline,
                    edit.deadline,
                    view.planning.deadline.as_ref(),
                ),
            ] {
                let date = date
                    .filter(|date| !date.is_empty())
                    .map(|date| parse_date(&date))
                    .transpose()?;
                if date == current.map(|timestamp| timestamp.date) {
                    continue;
                }
                let timestamp = date.map(|date| with_date(current, date).to_string());
                actions.push(NodeAction::SetPlanning { kind, timestamp });
            }
            let body = edit.body.trim_end();
            let body = if body.trim().is_empty() {
                String::new()
            } else {
                format!("{body}\n")
            };
            if body != view.body {
                actions.push(NodeAction::SetBody { body });
            }
            if !actions.is_empty() {
                state.edit_node(&node_id, actions, now())?;
            }
            Ok(())
        })
    }

    pub fn create_node(
        &self,
        document_id: String,
        parent_id: Option<String>,
        title: String,
        keyword: Option<String>,
    ) -> Result<String, MobileError> {
        if title.trim().is_empty() {
            return Err(MobileError::invalid("title is required"));
        }
        self.mutate(|state| {
            Ok(state.create_node(
                &document_id,
                parent_id.as_deref(),
                &title,
                keyword.as_deref().filter(|keyword| !keyword.is_empty()),
            )?)
        })
    }

    pub fn move_node(&self, node_id: String, direction: MoveDirection) -> Result<(), MobileError> {
        self.mutate(|state| {
            let record = state.node_record(&node_id).ok_or(MobileError::NotFound)?;
            let nodes = state.document_nodes(&record.document_id);
            let (parent_id, after_id) = placement(&nodes, &record, direction)
                .ok_or_else(|| MobileError::invalid("cannot move further"))?;
            state.move_node(&node_id, parent_id.as_deref(), after_id.as_deref())?;
            Ok(())
        })
    }

    pub fn delete_node(&self, node_id: String) -> Result<(), MobileError> {
        self.mutate(|state| Ok(state.delete_node(&node_id)?))
    }

    pub fn create_document(
        &self,
        path: String,
        title: Option<String>,
    ) -> Result<String, MobileError> {
        let path = path.trim().to_string();
        let path = if path.ends_with(".org") {
            path
        } else {
            format!("{path}.org")
        };
        let preamble = title
            .map(|title| title.trim().to_string())
            .filter(|title| !title.is_empty())
            .map(|title| format!("#+TITLE: {title}\n"))
            .unwrap_or_default();
        self.mutate(|state| Ok(state.create_document(&path, &preamble)?))
    }
}

impl Replica {
    fn save(&self, state: &State) -> Result<(), MobileError> {
        state
            .save(&self.dir.join("state.json"))
            .map_err(MobileError::storage)
    }

    fn mutate<T>(
        &self,
        edit: impl FnOnce(&mut State) -> Result<T, MobileError>,
    ) -> Result<T, MobileError> {
        let mut state = lock(&self.state);
        let snapshot = serde_json::to_vec(&*state).map_err(MobileError::storage)?;
        match edit(&mut state) {
            Ok(value) => {
                self.save(&state)?;
                Ok(value)
            }
            Err(error) => {
                *state = serde_json::from_slice(&snapshot).map_err(MobileError::storage)?;
                Err(error)
            }
        }
    }

    fn exchange(&self, client: &Client, outcome: &mut Exchange) -> Result<(), ClientError> {
        loop {
            let batch = lock(&self.state).next_batch(PUSH_BATCH);
            if batch.is_empty() {
                break;
            }
            let results = client.push(&batch)?;
            let mut state = lock(&self.state);
            state.acknowledge(batch, results, outcome);
            let _ = self.save(&state);
        }
        loop {
            let cursor = lock(&self.state).cursor;
            let page = client.pull(cursor)?;
            let more = page.has_more;
            let mut state = lock(&self.state);
            state.absorb(page, outcome);
            let _ = self.save(&state);
            if !more {
                return Ok(());
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn now() -> chrono::NaiveDateTime {
    Local::now().naive_local()
}

fn parse_date(text: &str) -> Result<NaiveDate, MobileError> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d")
        .map_err(|_| MobileError::invalid(format!("invalid date: {text}")))
}

fn with_date(current: Option<&Timestamp>, date: NaiveDate) -> Timestamp {
    match current {
        Some(timestamp) => Timestamp {
            date,
            ..timestamp.clone()
        },
        None => Timestamp {
            active: true,
            date,
            time: None,
            end_time: None,
            repeater: None,
            warning: None,
        },
    }
}

fn file_stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".org").unwrap_or(name).to_string()
}

fn config_of(state: &State, document_id: &str) -> TodoConfig {
    state
        .documents
        .get(document_id)
        .map(|document| TodoConfig::from_text(&document.preamble))
        .unwrap_or_default()
}

fn document_items(state: &State, document_id: &str) -> Vec<NodeItem> {
    let config = config_of(state, document_id);
    node_items(in_tree_order(state.document_nodes(document_id)), &config)
}

fn node_items(records: Vec<NodeRecord>, config: &TodoConfig) -> Vec<NodeItem> {
    let views: Vec<_> = records
        .iter()
        .map(|record| record.node().view(config))
        .collect();
    let index: HashMap<&str, usize> = records
        .iter()
        .enumerate()
        .map(|(position, record)| (record.id.as_str(), position))
        .collect();
    let mut parents: HashSet<&str> = HashSet::new();
    let mut subtasks: HashMap<&str, (u32, u32)> = HashMap::new();
    for (record, view) in records.iter().zip(&views) {
        let Some(parent) = record.parent_id.as_deref() else {
            continue;
        };
        parents.insert(parent);
        if view.keyword.is_some() {
            let counts = subtasks.entry(parent).or_default();
            counts.0 += 1;
            counts.1 += u32::from(view.is_done);
        }
    }
    records
        .iter()
        .zip(&views)
        .map(|(record, view)| {
            let mut ancestors = Vec::new();
            let mut current = record.parent_id.as_deref();
            while let Some(position) = current.and_then(|id| index.get(id).copied()) {
                if ancestors.len() >= records.len() {
                    break;
                }
                ancestors.push(views[position].title.clone());
                current = records[position].parent_id.as_deref();
            }
            ancestors.reverse();
            let (total, done) = subtasks
                .get(record.id.as_str())
                .copied()
                .unwrap_or_default();
            NodeItem {
                id: record.id.clone(),
                document_id: record.document_id.clone(),
                parent_id: record.parent_id.clone(),
                level: u32::try_from(view.level).unwrap_or(1),
                keyword: view.keyword.clone(),
                is_done: view.is_done,
                priority: view.priority.map(String::from),
                title: view.title.clone(),
                tags: view.tags.clone(),
                scheduled: view.planning.scheduled.as_ref().map(Stamp::from),
                deadline: view.planning.deadline.as_ref().map(Stamp::from),
                closed: view.planning.closed.as_ref().map(Stamp::from),
                body: view.body.clone(),
                has_children: parents.contains(record.id.as_str()),
                ancestors,
                subtasks: total,
                subtasks_done: done,
                clocked_minutes: view
                    .clocks
                    .iter()
                    .map(|clock| ClockEntry::from(clock).minutes)
                    .sum(),
                clock_start: view
                    .clocks
                    .iter()
                    .find(|clock| clock.is_running())
                    .map(|clock| format_datetime(clock.start)),
                clocks: view.clocks.iter().map(ClockEntry::from).collect(),
            }
        })
        .collect()
}

fn matches_query(item: &NodeItem, needle: &str) -> bool {
    needle.is_empty()
        || item.title.to_lowercase().contains(needle)
        || item.body.to_lowercase().contains(needle)
        || item.tags.iter().any(|tag| tag.to_lowercase() == needle)
        || item
            .ancestors
            .iter()
            .any(|title| title.to_lowercase().contains(needle))
}

fn placement(
    nodes: &[NodeRecord],
    node: &NodeRecord,
    direction: MoveDirection,
) -> Option<(Option<String>, Option<String>)> {
    let mut groups: HashMap<Option<&str>, Vec<&NodeRecord>> = HashMap::new();
    for candidate in nodes {
        groups
            .entry(candidate.parent_id.as_deref())
            .or_default()
            .push(candidate);
    }
    for siblings in groups.values_mut() {
        siblings.sort_by(|a, b| (&a.position, &a.id).cmp(&(&b.position, &b.id)));
    }
    let parent_id = node.parent_id.as_deref();
    let siblings = &groups[&parent_id];
    let index = siblings.iter().position(|sibling| sibling.id == node.id)?;
    let id = |record: &&NodeRecord| record.id.clone();
    match direction {
        MoveDirection::Up => {
            let _ = index.checked_sub(1)?;
            Some((
                parent_id.map(str::to_string),
                index.checked_sub(2).map(|before| id(&siblings[before])),
            ))
        }
        MoveDirection::Down => siblings
            .get(index + 1)
            .map(|next| (parent_id.map(str::to_string), Some(id(next)))),
        MoveDirection::Demote => {
            let previous = siblings.get(index.checked_sub(1)?)?;
            let last_child = groups
                .get(&Some(previous.id.as_str()))
                .and_then(|children| children.last())
                .map(id);
            Some((Some(previous.id.clone()), last_child))
        }
        MoveDirection::Promote => {
            let parent = nodes
                .iter()
                .find(|candidate| Some(candidate.id.as_str()) == parent_id)?;
            Some((parent.parent_id.clone(), Some(parent.id.clone())))
        }
    }
}

fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<(), MobileError> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes).map_err(MobileError::storage)?;
    fs::rename(&temporary, path).map_err(MobileError::storage)
}
