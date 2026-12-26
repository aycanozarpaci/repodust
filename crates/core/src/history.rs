//! The record of past cleanups: what was removed, when and how.

use crate::clean::{Mode, Outcome, Status};
use crate::model::now_secs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub at: u64,
    pub mode: Mode,
    pub freed: u64,
    pub items: Vec<Outcome>,
}

impl Entry {
    pub fn new(mode: Mode, items: Vec<Outcome>) -> Entry {
        Entry { at: now_secs(), mode, freed: items.iter().map(|i| i.freed).sum(), items }
    }

    pub fn touched_disk(&self) -> bool {
        self.items.iter().any(|i| matches!(i.status, Status::Done | Status::Partial))
    }
}

/// The desktop app and the command line share the same history.
pub fn default_file() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("RepoDust").join("history.jsonl"))
}

/// One JSON object per line. A half-written last line does not damage the others.
pub fn append(file: &Path, entry: &Entry) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    fs::OpenOptions::new().create(true).append(true).open(file)?.write_all(&line)
}

/// Newest first.
pub fn read(file: &Path, limit: usize) -> Vec<Entry> {
    let text = fs::read_to_string(file).unwrap_or_default();
    text.lines().rev().filter_map(|l| serde_json::from_str(l).ok()).take(limit).collect()
}
