use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use orgsync_core::{Document, position_between};
use orgsync_protocol::{Mutation, NodeUpsert, render_document};
use orgsync_replica::{Client, DocumentState, NodeState, State, StateLock, envelope, new_id};

use crate::workspace::{self, LocalFile};

#[derive(Debug, Default)]
pub struct Report {
    pub pushed: usize,
    pub pulled: usize,
    pub written: Vec<String>,
    pub removed: Vec<String>,
    pub conflicts: usize,
    pub pending: usize,
    pub offline: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Default)]
struct Scan {
    texts: HashMap<String, String>,
    paths: HashMap<String, String>,
}

pub fn sync(root: &Path, state_path: &Path, client: &Client) -> Result<Report> {
    let _lock = StateLock::acquire(state_path)?;
    let mut state = State::load(state_path)?;
    let mut report = Report::default();

    let mut files = workspace::scan(root, &mut report.warnings)?;
    assign_ids(root, &mut files)?;
    let scan = enqueue_local_changes(&mut state, &files);
    state.save(state_path)?;

    let exchange = orgsync_replica::exchange(&mut state, state_path, client)?;
    report.pushed = exchange.pushed;
    report.pulled = exchange.pulled;
    report.conflicts = exchange.conflicts;
    report.offline = exchange.offline;
    report.warnings.extend(exchange.warnings);
    let dirty = exchange.dirty;

    render_dirty(root, &state, &dirty, &scan, &mut report)?;
    report.pending = state.pending.len();
    state.save(state_path)?;
    Ok(report)
}

fn assign_ids(root: &Path, files: &mut [LocalFile]) -> Result<()> {
    let mut seen = HashSet::new();
    for file in files {
        let mut document = Document::parse(&file.text);
        let mut changed = false;
        for node in &mut document.nodes {
            match node.id() {
                Some(id) if !seen.contains(&id) => {
                    seen.insert(id);
                }
                _ => {
                    let id = new_id();
                    node.set_property("ID", Some(&id));
                    seen.insert(id);
                    changed = true;
                }
            }
        }
        if changed {
            file.text = document.render();
            workspace::write(root, &file.path, &file.text)?;
        }
    }
    Ok(())
}

fn enqueue_local_changes(state: &mut State, files: &[LocalFile]) -> Scan {
    let mut scan = Scan::default();
    let by_path: HashMap<String, String> = state
        .documents
        .iter()
        .map(|(id, document)| (document.path.clone(), id.clone()))
        .collect();
    let (mut document_upserts, mut node_upserts, mut node_deletes, mut document_deletes) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut seen_documents = HashSet::new();
    let mut seen_nodes = HashSet::new();

    for file in files {
        let document = Document::parse(&file.text);
        let document_id = by_path.get(&file.path).cloned().unwrap_or_else(new_id);
        seen_documents.insert(document_id.clone());
        scan.paths.insert(document_id.clone(), file.path.clone());
        scan.texts.insert(file.path.clone(), file.text.clone());

        match state.documents.get_mut(&document_id) {
            None => {
                document_upserts.push(Mutation::UpsertDocument {
                    document_id: document_id.clone(),
                    base_version: None,
                    path: file.path.clone(),
                    preamble: document.preamble.clone(),
                });
                state.documents.insert(
                    document_id.clone(),
                    DocumentState {
                        path: file.path.clone(),
                        preamble: document.preamble.clone(),
                        version: None,
                    },
                );
            }
            Some(known) if known.preamble != document.preamble => {
                document_upserts.push(Mutation::UpsertDocument {
                    document_id: document_id.clone(),
                    base_version: known.version,
                    path: known.path.clone(),
                    preamble: document.preamble.clone(),
                });
                known.preamble = document.preamble.clone();
            }
            Some(_) => {}
        }

        let ids: Vec<String> = document
            .nodes
            .iter()
            .map(|node| node.id().unwrap_or_default())
            .collect();
        let parents = document.parents();
        let positions = assign_positions(state, &document_id, &ids, &parents);
        for (index, node) in document.nodes.iter().enumerate() {
            let id = &ids[index];
            seen_nodes.insert(id.clone());
            let desired = NodeState {
                document_id: document_id.clone(),
                parent_id: parents[index].map(|parent| ids[parent].clone()),
                position: positions[index].clone(),
                level: node.level as i64,
                raw: node.raw.clone(),
                version: None,
            };
            let base_version = match state.nodes.get(id) {
                Some(known) if known.same_content(&desired) => continue,
                Some(known) => known.version,
                None => None,
            };
            node_upserts.push(Mutation::UpsertNode(NodeUpsert {
                node_id: id.clone(),
                base_version,
                document_id: desired.document_id.clone(),
                parent_id: desired.parent_id.clone(),
                position: desired.position.clone(),
                level: desired.level,
                raw: desired.raw.clone(),
            }));
            state.nodes.insert(
                id.clone(),
                NodeState {
                    version: base_version,
                    ..desired
                },
            );
        }
    }

    let vanished_nodes: Vec<String> = state
        .nodes
        .keys()
        .filter(|id| !seen_nodes.contains(*id))
        .cloned()
        .collect();
    for id in vanished_nodes {
        if let Some(node) = state.nodes.remove(&id)
            && seen_documents.contains(&node.document_id)
        {
            node_deletes.push(Mutation::DeleteNode {
                node_id: id,
                base_version: node.version,
            });
        }
    }
    let vanished_documents: Vec<String> = state
        .documents
        .keys()
        .filter(|id| !seen_documents.contains(*id))
        .cloned()
        .collect();
    for id in vanished_documents {
        if let Some(document) = state.documents.remove(&id) {
            document_deletes.push(Mutation::DeleteDocument {
                document_id: id,
                base_version: document.version,
            });
        }
    }

    state.pending.extend(
        [
            document_upserts,
            node_upserts,
            node_deletes,
            document_deletes,
        ]
        .into_iter()
        .flatten()
        .map(envelope),
    );
    scan
}

fn assign_positions(
    state: &State,
    document_id: &str,
    ids: &[String],
    parents: &[Option<usize>],
) -> Vec<String> {
    let mut groups: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for (index, parent) in parents.iter().enumerate() {
        groups.entry(*parent).or_default().push(index);
    }
    let mut positions = vec![String::new(); ids.len()];
    for siblings in groups.values() {
        let mut kept: Vec<Option<&str>> = vec![None; siblings.len()];
        let mut last: Option<&str> = None;
        for (slot, &index) in siblings.iter().enumerate() {
            let parent_id = parents[index].map(|parent| ids[parent].as_str());
            let candidate = state
                .nodes
                .get(&ids[index])
                .filter(|known| {
                    known.document_id == document_id && known.parent_id.as_deref() == parent_id
                })
                .map(|known| known.position.as_str());
            if let Some(candidate) = candidate
                && last.is_none_or(|last| candidate > last)
            {
                kept[slot] = Some(candidate);
                last = Some(candidate);
            }
        }
        let mut previous: Option<String> = None;
        for (slot, &index) in siblings.iter().enumerate() {
            let position = match kept[slot] {
                Some(position) => position.to_string(),
                None => {
                    let upper = kept[slot + 1..].iter().flatten().next().copied();
                    position_between(previous.as_deref(), upper)
                }
            };
            positions[index] = position.clone();
            previous = Some(position);
        }
    }
    positions
}

fn render_dirty(
    root: &Path,
    state: &State,
    dirty: &BTreeSet<String>,
    scan: &Scan,
    report: &mut Report,
) -> Result<()> {
    for document_id in dirty {
        let previous_path = scan.paths.get(document_id).or_else(|| {
            state
                .aliases
                .iter()
                .find(|(_, owner)| *owner == document_id)
                .and_then(|(local, _)| scan.paths.get(local))
        });
        match state.documents.get(document_id) {
            Some(document) => {
                if let Some(previous) = previous_path
                    && *previous != document.path
                {
                    remove_if_unchanged(root, previous, scan, report)?;
                }
                let text = render_document(&document.preamble, &state.document_nodes(document_id));
                write_if_unchanged(root, &document.path, &text, scan, report)?;
            }
            None => {
                if let Some(previous) = previous_path {
                    remove_if_unchanged(root, previous, scan, report)?;
                }
            }
        }
    }
    Ok(())
}

fn write_if_unchanged(
    root: &Path,
    path: &str,
    text: &str,
    scan: &Scan,
    report: &mut Report,
) -> Result<()> {
    let current = workspace::read(root, path)?;
    if current.as_deref() == Some(text) {
        return Ok(());
    }
    if current.as_ref() != scan.texts.get(path) {
        report
            .warnings
            .push(format!("skipped {path}: modified during sync"));
        return Ok(());
    }
    workspace::write(root, path, text)?;
    report.written.push(path.to_string());
    Ok(())
}

fn remove_if_unchanged(root: &Path, path: &str, scan: &Scan, report: &mut Report) -> Result<()> {
    let current = workspace::read(root, path)?;
    if current.is_none() {
        return Ok(());
    }
    if current.as_ref() != scan.texts.get(path) {
        report
            .warnings
            .push(format!("kept {path}: modified during sync"));
        return Ok(());
    }
    workspace::remove(root, path)?;
    report.removed.push(path.to_string());
    Ok(())
}
