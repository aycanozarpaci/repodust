//! The contents of a folder, read once so that the rule checks do not go back to the disk.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Default)]
pub struct Listing {
    /// Real subfolders. Symbolic links and junctions are not listed here.
    pub dirs: Vec<OsString>,
    /// Every name (file, folder, link), sorted.
    names: Vec<String>,
    pub file_count: usize,
    /// Modification time of the newest file.
    pub newest_file: u64,
}

/// Files that change without anyone working on the project must not distort its last activity.
fn is_noise(name: &str) -> bool {
    matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") || name.ends_with(".log")
}

pub(crate) fn mtime(meta: &fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

impl Listing {
    pub fn read(dir: &Path) -> io::Result<Self> {
        let mut out = Listing::default();
        for entry in fs::read_dir(dir)? {
            // The rules also decide by what is missing, so half a list must not pass for a whole one.
            let entry = entry?;
            let os_name = entry.file_name();
            let name = os_name.to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                out.names.push(name);
                continue;
            };
            if kind.is_dir() {
                out.dirs.push(os_name);
            } else if kind.is_file() {
                out.file_count += 1;
                if !is_noise(&name)
                    && let Ok(meta) = entry.metadata()
                {
                    out.newest_file = out.newest_file.max(mtime(&meta));
                }
            }
            out.names.push(name);
        }
        out.names.sort_unstable();
        Ok(out)
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.binary_search_by(|n| n.as_str().cmp(name)).is_ok()
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }
}
