use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use orgsync_protocol::{MutationEnvelope, NodeRecord};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub cursor: i64,
    pub documents: BTreeMap<String, DocumentState>,
    pub nodes: BTreeMap<String, NodeState>,
    pub pending: Vec<MutationEnvelope>,
    pub aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentState {
    pub path: String,
    pub preamble: String,
    pub version: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeState {
    pub document_id: String,
    pub parent_id: Option<String>,
    pub position: String,
    pub level: i64,
    pub raw: String,
    pub version: Option<i64>,
}

impl NodeState {
    pub fn record(&self, id: &str) -> NodeRecord {
        NodeRecord {
            id: id.to_string(),
            document_id: self.document_id.clone(),
            parent_id: self.parent_id.clone(),
            position: self.position.clone(),
            level: self.level,
            raw: self.raw.clone(),
            version: self.version.unwrap_or_default(),
            seq: 0,
            deleted: false,
        }
    }

    pub fn same_content(&self, other: &Self) -> bool {
        self.document_id == other.document_id
            && self.parent_id == other.parent_id
            && self.position == other.position
            && self.level == other.level
            && self.raw == other.raw
    }
}

impl From<NodeRecord> for NodeState {
    fn from(record: NodeRecord) -> Self {
        Self {
            document_id: record.document_id,
            parent_id: record.parent_id,
            position: record.position,
            level: record.level,
            raw: record.raw,
            version: Some(record.version),
        }
    }
}

impl State {
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => {
                serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec(self)?)?;
        fs::rename(&temporary, path)?;
        Ok(())
    }

    pub fn document_nodes(&self, document_id: &str) -> Vec<NodeRecord> {
        self.nodes
            .iter()
            .filter(|(_, node)| node.document_id == document_id)
            .map(|(id, node)| node.record(id))
            .collect()
    }
}

pub struct StateLock {
    _file: File,
}

impl StateLock {
    pub fn acquire(state_path: &Path) -> Result<Self> {
        let path: PathBuf = state_path.with_extension("lock");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => Err(SyncBusy.into()),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }
}

#[derive(Debug)]
pub struct SyncBusy;

impl std::fmt::Display for SyncBusy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("another sync is already running")
    }
}

impl std::error::Error for SyncBusy {}
