//! Asks git two things: does this folder hold tracked files, and is it ignored?
//!
//! The repository is read directly, so this works even when the `git` command is not installed.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub struct GitView {
    root: PathBuf,
    repo: gix::Repository,
    index: gix::worktree::Index,
}

impl GitView {
    pub fn open(root: &Path) -> Result<GitView, String> {
        let repo = gix::open(root).map_err(|e| e.to_string())?;
        let index = match repo.try_index().map_err(|e| e.to_string())? {
            Some(index) => index,
            // Normal before the first `git add`. Later it means that the list of tracked files is lost.
            None if repo.head().is_ok_and(|h| h.is_unborn()) => repo.index_or_empty().map_err(|e| e.to_string())?,
            None => return Err("the repository has commits but no index".into()),
        };
        Ok(GitView { root: root.to_path_buf(), repo, index })
    }

    fn relative(&self, path: &Path) -> Result<String, String> {
        let rel = path.strip_prefix(&self.root).ok().and_then(Path::to_str).filter(|r| !r.is_empty());
        let rel = rel.ok_or("the path is not a folder of the repository")?;
        Ok(if cfg!(windows) { rel.replace('\\', "/") } else { rel.into() })
    }

    /// Number of files inside the folder that git tracks.
    ///
    /// Letter case is ignored on purpose: on Windows and macOS `Dist` and `dist` are the same folder,
    /// and if this has to be wrong, it should be wrong on the side of protecting.
    pub fn tracked_under(&self, path: &Path) -> Result<usize, String> {
        let rel = self.relative(path)?;
        let plain = rel.is_ascii();
        let rel = fold(rel.as_bytes());
        let rel = &rel[..];
        Ok(self
            .index
            .entries()
            .iter()
            .filter(|e| {
                let entry: &[u8] = e.path(&self.index);
                let entry = if plain { Cow::Borrowed(entry) } else { fold(entry) };
                let entry = &entry[..];
                // A submodule (the `vendor` entry itself) or a file inside the folder.
                let inside = entry.len() >= rel.len()
                    && entry[..rel.len()].eq_ignore_ascii_case(rel)
                    && (entry.len() == rel.len() || entry[rel.len()] == b'/');
                // Sparse index: the entry is `a/`, the folder is `a/b`.
                let above =
                    entry.last() == Some(&b'/') && rel.len() >= entry.len() && rel[..entry.len()].eq_ignore_ascii_case(entry);
                inside || above
            })
            .count())
    }

    pub fn is_ignored(&self, path: &Path) -> Result<bool, String> {
        let rel = self.relative(path)?;
        let mut stack = self.repo.excludes(&self.index, None, Default::default()).map_err(|e| e.to_string())?;
        let platform = stack.at_entry(rel.as_str(), Some(gix::index::entry::Mode::DIR)).map_err(|e| e.to_string())?;
        Ok(platform.is_excluded())
    }
}

/// One spelling for names that Windows and macOS treat as the same: `Ç` and `ç`, and `é` as one or two characters.
fn fold(name: &[u8]) -> Cow<'_, [u8]> {
    match std::str::from_utf8(name) {
        Ok(s) if !s.is_ascii() => {
            // Part by part, like git: an emoji in one name must not stop the others from being composed.
            let parts: Vec<_> = s.split('/').map(|part| gix::utils::str::precompose(part.into())).collect();
            Cow::Owned(parts.join("/").to_lowercase().into_bytes())
        }
        _ => Cow::Borrowed(name),
    }
}

/// The root of the repository that contains `start`, if there is one.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|p| !matches!(p.join(".git").try_exists(), Ok(false))).map(Path::to_path_buf)
}
