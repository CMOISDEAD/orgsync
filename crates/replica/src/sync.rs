use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use orgsync_protocol::{Mutation, MutationEnvelope, MutationResult, PullResponse, Record};

use crate::client::{Client, ClientError};
use crate::envelope;
use crate::state::{DocumentState, NodeState, State};

pub const PUSH_BATCH: usize = 200;
const PATH_TAKEN: &str = "path_taken:";
const UNKNOWN_DOCUMENT: &str = "unknown_document";

#[derive(Debug, Default)]
pub struct Exchange {
    pub pushed: usize,
    pub pulled: usize,
    pub conflicts: usize,
    pub warnings: Vec<String>,
    pub dirty: BTreeSet<String>,
    pub offline: Option<String>,
}

pub fn exchange(state: &mut State, state_path: &Path, client: &Client) -> Result<Exchange> {
    let mut outcome = Exchange::default();
    let result = (|| -> Result<()> {
        loop {
            let batch = state.next_batch(PUSH_BATCH);
            if batch.is_empty() {
                break;
            }
            let results = client.push(&batch)?;
            state.acknowledge(batch, results, &mut outcome);
            state.save(state_path)?;
        }
        loop {
            let page = client.pull(state.cursor)?;
            let more = page.has_more;
            state.absorb(page, &mut outcome);
            if !more {
                return Ok(());
            }
        }
    })();
    if let Err(error) = result {
        match error.downcast_ref::<ClientError>() {
            Some(ClientError::Offline(message)) => outcome.offline = Some(message.clone()),
            _ => {
                state.save(state_path)?;
                return Err(error);
            }
        }
    }
    Ok(outcome)
}

impl State {
    pub fn next_batch(&self, limit: usize) -> Vec<MutationEnvelope> {
        self.pending.iter().take(limit).cloned().collect()
    }

    pub fn acknowledge(
        &mut self,
        batch: Vec<MutationEnvelope>,
        results: Vec<MutationResult>,
        outcome: &mut Exchange,
    ) {
        let sent: BTreeSet<&str> = batch.iter().map(|item| item.mutation_id.as_str()).collect();
        self.pending
            .retain(|item| !sent.contains(item.mutation_id.as_str()));
        outcome.pushed += batch.len();
        for (item, result) in batch.into_iter().zip(results) {
            self.apply_result(item.mutation, result, outcome);
        }
    }

    pub fn absorb(&mut self, page: PullResponse, outcome: &mut Exchange) {
        outcome.pulled += page.documents.len() + page.nodes.len();
        for document in page.documents {
            self.apply_record(Record::Document(document), &mut outcome.dirty);
        }
        for node in page.nodes {
            self.apply_record(Record::Node(node), &mut outcome.dirty);
        }
        self.cursor = page.next_since;
    }

    pub fn has_pending_node(&self, node_id: &str) -> bool {
        self.pending.iter().any(|item| match &item.mutation {
            Mutation::UpsertNode(upsert) => upsert.node_id == node_id,
            Mutation::DeleteNode { node_id: id, .. } => id == node_id,
            _ => false,
        })
    }

    fn apply_result(&mut self, mutation: Mutation, result: MutationResult, outcome: &mut Exchange) {
        match result {
            MutationResult::Applied { version, .. } => match mutation {
                Mutation::UpsertDocument { document_id, .. } => {
                    if let Some(document) = self.documents.get_mut(&document_id) {
                        document.version = Some(version);
                    }
                }
                Mutation::UpsertNode(upsert) => {
                    if let Some(node) = self.nodes.get_mut(&upsert.node_id) {
                        node.version = Some(version);
                    }
                    for item in &mut self.pending {
                        if let Mutation::UpsertNode(later) = &mut item.mutation
                            && later.node_id == upsert.node_id
                            && later.base_version == upsert.base_version
                        {
                            later.base_version = Some(version);
                        }
                    }
                }
                Mutation::DeleteDocument { .. } | Mutation::DeleteNode { .. } => {}
            },
            MutationResult::Merged { record } => self.apply_record(record, &mut outcome.dirty),
            MutationResult::Conflict { record, .. } => {
                outcome.conflicts += 1;
                self.apply_record(record, &mut outcome.dirty);
            }
            MutationResult::Ignored => {}
            MutationResult::Rejected { reason } => match mutation {
                Mutation::UpsertDocument { document_id, .. } if reason.starts_with(PATH_TAKEN) => {
                    self.adopt_document(
                        &document_id,
                        &reason[PATH_TAKEN.len()..],
                        &mut outcome.dirty,
                    );
                }
                Mutation::UpsertNode(mut upsert)
                    if reason == UNKNOWN_DOCUMENT
                        && self.aliases.contains_key(&upsert.document_id) =>
                {
                    upsert.document_id = self.aliases[&upsert.document_id].clone();
                    self.pending.push(envelope(Mutation::UpsertNode(upsert)));
                }
                other => outcome
                    .warnings
                    .push(format!("server rejected {}: {reason}", describe(&other))),
            },
        }
    }

    fn adopt_document(&mut self, local_id: &str, owner_id: &str, dirty: &mut BTreeSet<String>) {
        self.aliases
            .insert(local_id.to_string(), owner_id.to_string());
        if let Some(document) = self.documents.remove(local_id) {
            self.documents
                .entry(owner_id.to_string())
                .or_insert(document);
        }
        for node in self.nodes.values_mut() {
            if node.document_id == local_id {
                node.document_id = owner_id.to_string();
            }
        }
        for pending in &mut self.pending {
            if let Mutation::UpsertNode(upsert) = &mut pending.mutation
                && upsert.document_id == local_id
            {
                upsert.document_id = owner_id.to_string();
            }
        }
        dirty.insert(owner_id.to_string());
    }

    fn apply_record(&mut self, record: Record, dirty: &mut BTreeSet<String>) {
        match record {
            Record::Document(document) => {
                dirty.insert(document.id.clone());
                if document.deleted {
                    self.documents.remove(&document.id);
                } else {
                    self.documents.insert(
                        document.id,
                        DocumentState {
                            path: document.path,
                            preamble: document.preamble,
                            version: Some(document.version),
                        },
                    );
                }
            }
            Record::Node(node) => {
                if self.has_pending_node(&node.id) {
                    return;
                }
                if let Some(known) = self.nodes.get(&node.id) {
                    dirty.insert(known.document_id.clone());
                }
                dirty.insert(node.document_id.clone());
                if node.deleted {
                    self.nodes.remove(&node.id);
                } else {
                    self.nodes.insert(node.id.clone(), NodeState::from(node));
                }
            }
        }
    }
}

fn describe(mutation: &Mutation) -> String {
    match mutation {
        Mutation::UpsertDocument { path, .. } => format!("document {path}"),
        Mutation::DeleteDocument { document_id, .. } => {
            format!("deletion of document {document_id}")
        }
        Mutation::UpsertNode(upsert) => format!("node {}", upsert.node_id),
        Mutation::DeleteNode { node_id, .. } => format!("deletion of node {node_id}"),
    }
}
