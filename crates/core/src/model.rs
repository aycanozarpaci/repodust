//! The data model of a scan result. It reaches the interface unchanged, as JSON.

use serde::{Deserialize, Deserializer, Serialize};
use std::path::PathBuf;

/// Text in both languages. A plain string in TOML is used for both.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Text {
    pub tr: String,
    pub en: String,
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Same(String),
            Both { tr: String, en: String },
        }
        Ok(match Raw::deserialize(de)? {
            Raw::Same(s) => Text { tr: s.clone(), en: s },
            Raw::Both { tr, en } => Text { tr, en },
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Dependencies,
    Build,
    Cache,
    Toolchain,
    /// Unusable: the project or tool that owned it is gone.
    Dead,
}

/// The order matters: a greater value is more cautious.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Safety {
    /// One command brings it back exactly as it was.
    Safe,
    /// It can be removed, but there is a reason for the user to look first.
    Review,
    /// Never removed.
    Protected,
}

/// Why a finding is "look first" or "protected". The interface writes the text.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "code", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Reason {
    TrackedByGit {
        files: usize,
    },
    IsRepository,
    GitUnreadable {
        detail: String,
    },
    NotIgnored,
    NoGit,
    NoLockfile,
    NestedRepo {
        path: String,
    },
    Deliverable {
        path: String,
    },
    UserData {
        path: String,
    },
    Secret {
        path: String,
    },
    /// Something sits among the files the tool put there, so it belongs to the user.
    ForeignFiles {
        path: String,
    },
    /// Another disk or folder is mounted inside; deleting would empty it too.
    MountInside {
        path: String,
    },
    BrokenVenv {
        home: String,
    },
    MissingSource {
        path: String,
    },
    MissingWorkspace {
        path: String,
    },
    Orphan,
    OpenInTool {
        file: String,
    },
    Unreadable {
        entries: u64,
    },
    /// The rule itself always wants to ask; the text is in the rule's `review` field.
    RuleNote,
}

/// A single folder to remove.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub path: PathBuf,
    /// Bytes that removing it really frees.
    pub size: u64,
    /// Bytes that stay in use because other folders share them through hard links.
    pub shared: u64,
    pub files: u64,
    /// The folder where the rule's evidence was found. Kept so it can be checked again before deleting.
    #[serde(skip)]
    pub anchor: PathBuf,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Project,
    Global,
}

/// Folders in one project that match the same rule with the same safety level form one finding.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: u32,
    pub source: Source,
    pub rule: String,
    pub ecosystem: String,
    pub kind: Kind,
    pub safety: Safety,
    pub reasons: Vec<Reason>,
    /// The path relative to the project, or the name of the cache's subfolder.
    pub label: String,
    pub targets: Vec<Target>,
    pub size: u64,
    pub shared: u64,
    pub files: u64,
    /// Time of the newest file inside (Unix seconds).
    pub modified: Option<u64>,
    /// The command that brings the folder back.
    pub rebuild: Option<String>,
    /// The tool's own command that does the same cleanup.
    pub official: Option<String>,
    /// Whether the folder itself is removed or only emptied.
    pub keep_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub path: PathBuf,
    pub is_git: bool,
    /// When the sources, the build output or the git history last changed (Unix seconds).
    pub last_active: Option<u64>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub roots: Vec<PathBuf>,
    pub projects: Vec<Project>,
    pub dirs_visited: u64,
    /// Number of folders that could not be read because of permissions.
    pub dirs_denied: u64,
    pub elapsed_ms: u64,
    pub finished_at: u64,
    pub cancelled: bool,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub(crate) fn next_id() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
