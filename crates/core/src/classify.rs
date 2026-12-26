//! Is a folder safe to remove, worth a look first, or off limits?

use crate::git::GitView;
use crate::measure::Measure;
use crate::model::{Kind, Reason, Safety};
use crate::paths::is_gone;
use crate::rules::{Rule, cmake_source};
use std::path::{Path, PathBuf};

/// The git state of a project.
pub enum GitState {
    None,
    Repo(Box<GitView>),
    /// There is a .git, but it could not be read. What we do not know is not treated as safe.
    Broken(String),
}

impl GitState {
    pub fn open(root: &Path, is_git: bool) -> GitState {
        if !is_git {
            return GitState::None;
        }
        match GitView::open(root) {
            Ok(view) => GitState::Repo(Box::new(view)),
            Err(e) => GitState::Broken(e),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub kind: Kind,
    pub safety: Safety,
    pub reasons: Vec<Reason>,
}

/// Does git rule this out completely? The same function runs in the scan and right before deleting.
pub fn git_block(path: &Path, git: &GitState) -> Option<Reason> {
    if !matches!(path.join(".git").try_exists(), Ok(false)) {
        return Some(Reason::IsRepository);
    }
    let GitState::Repo(view) = git else { return None };
    match view.tracked_under(path) {
        Ok(0) => None,
        Ok(files) => Some(Reason::TrackedByGit { files }),
        Err(detail) => Some(Reason::GitUnreadable { detail }),
    }
}

pub fn classify(rule: &Rule, path: &Path, anchor: &Path, root: &Path, m: &Measure, git: &GitState) -> Verdict {
    if let Some(reason) = git_block(path, git) {
        return Verdict { kind: rule.kind, safety: Safety::Protected, reasons: vec![reason] };
    }
    let show = |p: &Path| match p.strip_prefix(path) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.display().to_string(),
        _ => p.display().to_string(),
    };
    let foreign = rule.foreign_entry(path).map(|p| Reason::ForeignFiles { path: show(&p) });
    if let Some(reason) = foreign.or_else(|| m.mount.as_deref().map(|p| Reason::MountInside { path: show(p) })) {
        return Verdict { kind: rule.kind, safety: Safety::Protected, reasons: vec![reason] };
    }
    let mut kind = rule.kind;
    let mut reasons = Vec::new();
    let generic = rule.is_generic(path);

    match git {
        GitState::Broken(detail) => reasons.push(Reason::GitUnreadable { detail: detail.clone() }),
        GitState::None if generic => reasons.push(Reason::NoGit),
        GitState::Repo(view) if generic => match view.is_ignored(path) {
            Ok(true) => {}
            Ok(false) => reasons.push(Reason::NotIgnored),
            Err(detail) => reasons.push(Reason::GitUnreadable { detail }),
        },
        _ => {}
    }
    if !rule.lockfiles.is_empty() && find_upwards(anchor, root, &rule.lockfiles).is_none() {
        reasons.push(Reason::NoLockfile);
    }
    if let Some(p) = &m.nested_repo
        && !rule.nested_git_ok
    {
        // When the repository is the folder itself the path is empty, and the interface fills in the text.
        reasons.push(Reason::NestedRepo { path: p.strip_prefix(path).unwrap_or(p).display().to_string() });
    }
    if rule.kind == Kind::Build
        && let Some(p) = &m.deliverable
    {
        reasons.push(Reason::Deliverable { path: show(p) });
    }
    if (rule.kind == Kind::Build || rule.holds_data)
        && let Some(p) = &m.user_data
    {
        reasons.push(Reason::UserData { path: show(p) });
    }
    // Sample keys inside packages mean nothing; only look where people put files by hand.
    if generic && let Some(p) = &m.secret {
        reasons.push(Reason::Secret { path: show(p) });
    }
    if m.errors > 0 {
        reasons.push(Reason::Unreadable { entries: m.errors });
    }
    if let Some(file) = rule.busy_if.iter().find(|f| anchor.join(f).exists()) {
        reasons.push(Reason::OpenInTool { file: file.clone() });
    }
    if rule.alone {
        reasons.push(Reason::Orphan);
    }
    if rule.review.is_some() {
        reasons.push(Reason::RuleNote);
    }
    if let Some(source) = cmake_source(path).ok().flatten().filter(|s| is_gone(s)) {
        kind = Kind::Dead;
        reasons.push(Reason::MissingSource { path: source.display().to_string() });
    }

    let mut safety = if reasons.is_empty() { Safety::Safe } else { Safety::Review };
    // A broken virtual environment does not work anyway; with a package list nothing else stands in the way.
    if let Some(home) = broken_venv(path) {
        kind = Kind::Dead;
        reasons.push(Reason::BrokenVenv { home });
        safety = safety.max(Safety::Safe);
    }
    Verdict { kind, safety, reasons }
}

/// Walks up from `anchor` to the project root looking for one of the names.
pub fn find_upwards(anchor: &Path, root: &Path, names: &[String]) -> Option<PathBuf> {
    for dir in anchor.ancestors().take(10) {
        if let Some(found) = names.iter().map(|n| dir.join(n)).find(|p| p.exists()) {
            return Some(found);
        }
        if dir == root {
            break;
        }
    }
    None
}

/// An environment stops working when its Python is uninstalled. Returns the missing path.
fn broken_venv(path: &Path) -> Option<String> {
    let cfg = std::fs::read_to_string(path.join("pyvenv.cfg")).ok()?;
    let home = cfg.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        (key.trim() == "home").then(|| value.trim().to_string())
    })?;
    is_gone(Path::new(&home)).then_some(home)
}
