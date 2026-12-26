//! Asks git two things: does this folder hold tracked files, and is it ignored?
//!
//! The repository is read directly, so this works even when the `git` command is not installed.

use std::path::{Path, PathBuf};

pub struct GitView {
    root: PathBuf,
    repo: gix::Repository,
    index: gix::worktree::Index,
}

impl GitView {
    pub fn open(root: &Path) -> Result<GitView, String> {
        let repo = gix::open(root).map_err(|e| e.to_string())?;
        let index = repo.index_or_empty().map_err(|e| e.to_string())?;
        Ok(GitView { root: root.to_path_buf(), repo, index })
    }

    fn relative(&self, path: &Path) -> Option<String> {
        let rel = path.strip_prefix(&self.root).ok()?.to_str()?.replace('\\', "/");
        (!rel.is_empty()).then_some(rel)
    }

    /// Number of files inside the folder that git tracks.
    ///
    /// Letter case is ignored on purpose: on Windows and macOS `Dist` and `dist` are the same folder,
    /// and if this has to be wrong, it should be wrong on the side of protecting.
    pub fn tracked_under(&self, path: &Path) -> Option<usize> {
        let rel = self.relative(path)?;
        let rel = rel.as_bytes();
        Some(
            self.index
                .entries()
                .iter()
                .filter(|e| {
                    let entry: &[u8] = e.path(&self.index);
                    // A submodule (the `vendor` entry itself) or a file inside the folder.
                    let inside = entry.len() >= rel.len()
                        && entry[..rel.len()].eq_ignore_ascii_case(rel)
                        && (entry.len() == rel.len() || entry[rel.len()] == b'/');
                    // Sparse index: the entry is `a/`, the folder is `a/b`.
                    let above =
                        entry.last() == Some(&b'/') && rel.len() >= entry.len() && rel[..entry.len()].eq_ignore_ascii_case(entry);
                    inside || above
                })
                .count(),
        )
    }

    pub fn is_ignored(&self, path: &Path) -> Result<bool, String> {
        let rel = self.relative(path).ok_or("the path is outside the repository")?;
        let mut stack = self.repo.excludes(&self.index, None, Default::default()).map_err(|e| e.to_string())?;
        let platform = stack.at_entry(rel.as_str(), Some(gix::index::entry::Mode::DIR)).map_err(|e| e.to_string())?;
        Ok(platform.is_excluded())
    }
}

/// The root of the repository that contains `start`, if there is one.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|p| p.join(".git").exists()).map(Path::to_path_buf)
}
