//! Finds machine-wide developer caches.

use crate::guard;
use crate::measure::measure;
use crate::model::{Finding, Reason, Safety, Source, Target, next_id};
use crate::paths::{Env, Os, is_gone, is_ordinary, simplify};
use crate::rules::{CacheRule, Pattern, RuleSet};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub fn scan_caches(env: &Env, rules: &RuleSet, min_size: u64, cancel: &AtomicBool) -> Vec<Finding> {
    let mut found: Vec<Finding> =
        crate::scan::pool().install(|| rules.caches.par_iter().flat_map_iter(|r| scan_rule(r, env, cancel)).collect());
    found.retain(|f| f.size >= min_size.max(1));
    found.sort_by_key(|f| std::cmp::Reverse(f.size));
    found
}

fn scan_rule(rule: &CacheRule, env: &Env, cancel: &AtomicBool) -> Vec<Finding> {
    let dirs = resolve(rule, env);
    if rule.detector.as_deref() == Some("orphan-workspaces") {
        return orphan_workspaces(rule, &dirs, cancel);
    }
    if !rule.each {
        return finding(rule, dirs, String::new(), true, Vec::new(), cancel).into_iter().collect();
    }
    dirs.iter()
        .flat_map(|d| real_subdirs(d))
        .filter_map(|child| {
            let name = child.file_name()?.to_string_lossy().into_owned();
            finding(rule, vec![child], pretty_name(&name), false, Vec::new(), cancel)
        })
        .collect()
}

fn finding(
    rule: &CacheRule,
    dirs: Vec<PathBuf>,
    label: String,
    keep_dir: bool,
    mut reasons: Vec<Reason>,
    cancel: &AtomicBool,
) -> Option<Finding> {
    let mut modified = 0;
    let mut mount = None;
    let targets: Vec<Target> = dirs
        .into_iter()
        .map(|path| {
            let m = measure(&path, cfg!(unix) || rule.hardlinks, cancel);
            modified = modified.max(m.newest);
            // The folder itself may be a mount point for people who keep their cache on another disk.
            mount = mount.take().or(m.mount.filter(|p| !keep_dir || *p != path));
            Target { size: m.size, shared: m.shared, files: m.files, anchor: path.clone(), path }
        })
        .filter(|t| t.files > 0)
        .collect();
    if targets.is_empty() {
        return None;
    }
    if rule.review.is_some() {
        reasons.push(Reason::RuleNote);
    }
    if let Some(path) = &mount {
        reasons = vec![Reason::MountInside { path: path.display().to_string() }];
    }
    let safety = match (&mount, reasons.is_empty()) {
        (Some(_), _) => Safety::Protected,
        (None, true) => Safety::Safe,
        (None, false) => Safety::Review,
    };
    Some(Finding {
        id: next_id(),
        source: Source::Global,
        rule: rule.id.clone(),
        ecosystem: rule.ecosystem.clone(),
        kind: rule.kind,
        safety,
        reasons,
        official: rule.official_command(&label),
        label,
        size: targets.iter().map(|t| t.size).sum(),
        shared: targets.iter().map(|t| t.shared).sum(),
        files: targets.iter().map(|t| t.files).sum(),
        modified: (modified > 0).then_some(modified),
        rebuild: None,
        keep_dir,
        targets,
    })
}

/// `models--meta-llama--Llama-3` -> `meta-llama/Llama-3`
fn pretty_name(name: &str) -> String {
    ["models--", "datasets--", "spaces--"]
        .iter()
        .find_map(|p| name.strip_prefix(p))
        .map_or_else(|| name.to_string(), |rest| rest.replacen("--", "/", 1))
}

/// Turns a rule's templates into folders that exist on this computer and may be removed.
pub fn resolve(rule: &CacheRule, env: &Env) -> Vec<PathBuf> {
    let for_os = match env.os {
        Os::Windows => &rule.windows,
        Os::Macos => &rule.macos,
        Os::Linux => &rule.linux,
    };
    let mut seen = HashSet::new();
    rule.any
        .iter()
        .chain(for_os)
        .flat_map(
            |t| if t.contains("{sub}") { rule.sub.iter().map(|v| t.replace("{sub}", v)).collect() } else { vec![t.clone()] },
        )
        .flat_map(|t| {
            let from_env = t.starts_with('$');
            let paths = expand(&t, env);
            paths.into_iter().filter(move |p| {
                // If the variable points to the wrong folder, do not mistake it for a cache.
                !from_env || rule.env_check.is_empty() || rule.env_check.iter().any(|c| p.join(c).exists())
            })
        })
        // Resolve the link for people who keep their cache on another disk, and work on the real folder.
        .filter_map(|p| std::fs::canonicalize(p).ok().map(simplify))
        .filter(|p| p.is_dir() && guard::check(p, env).is_ok())
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

fn expand(template: &str, env: &Env) -> Vec<PathBuf> {
    let mut parts = template.split('/');
    let first = parts.next().unwrap_or_default();
    let base = match first {
        "{home}" => env.home.clone(),
        "{cache}" => env.cache(),
        "{local}" => env.local(),
        "{roaming}" => env.roaming(),
        "{config}" => env.config(),
        "{data}" => env.data(),
        _ => match first.strip_prefix('$').and_then(|v| env.var(v)) {
            // Variables such as GOPATH can hold several paths; the first one is used.
            Some(v) => match std::env::split_paths(v).next().filter(|p| p.is_absolute()) {
                Some(p) => p,
                None => return Vec::new(),
            },
            None => return Vec::new(),
        },
    };
    let mut paths = vec![base];
    for part in parts {
        paths = if part.contains('*') {
            let pattern = Pattern::from(part.to_string());
            paths
                .iter()
                .flat_map(|p| real_subdirs(p))
                .filter(|p| p.file_name().is_some_and(|n| pattern.matches(&n.to_string_lossy())))
                .collect()
        } else {
            paths.into_iter().map(|p| p.join(part)).collect()
        };
    }
    paths
}

fn real_subdirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && is_ordinary(&e.file_name()))
        .map(|e| e.path())
        .collect()
}

/// VS Code and its relatives keep data for every folder you open; it stays when the folder is deleted.
fn orphan_workspaces(rule: &CacheRule, stores: &[PathBuf], cancel: &AtomicBool) -> Vec<Finding> {
    // The same project may have been opened in several editors; all of it goes on one row.
    let mut gone: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for dir in stores.iter().flat_map(|s| real_subdirs(s)) {
        if let Some(folder) = workspace_folder(&dir).filter(|f| is_gone(f)) {
            gone.entry(folder).or_default().push(dir);
        }
    }
    gone.into_iter()
        .filter_map(|(folder, dirs)| {
            let label = folder.file_name()?.to_string_lossy().into_owned();
            let reason = Reason::MissingWorkspace { path: folder.display().to_string() };
            finding(rule, dirs, label, false, vec![reason], cancel)
        })
        .collect()
}

fn workspace_folder(dir: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(dir.join("workspace.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    file_uri_to_path(["folder", "workspace", "configuration"].iter().find_map(|k| json.get(k)?.as_str())?)
}

/// Local file addresses only. Remote servers, WSL and network shares cannot be checked.
fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let raw = uri.strip_prefix("file:///")?;
    let mut bytes = Vec::with_capacity(raw.len());
    let mut it = raw.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex = [it.next()?, it.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(b);
        }
    }
    let text = String::from_utf8(bytes).ok()?;
    Some(if cfg!(windows) { PathBuf::from(text.replace('/', "\\")) } else { PathBuf::from(format!("/{text}")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_names_become_readable() {
        assert_eq!(pretty_name("models--meta-llama--Llama-3--8B"), "meta-llama/Llama-3--8B");
        assert_eq!(pretty_name("gradle-8.5-bin"), "gradle-8.5-bin");
    }

    #[test]
    fn only_local_addresses_are_resolved() {
        assert!(file_uri_to_path("vscode-remote://wsl%2Bubuntu/home/a").is_none());
        assert!(file_uri_to_path("file://server/share").is_none());
        let p = file_uri_to_path(if cfg!(windows) { "file:///c%3A/caf%C3%A9/a%20b" } else { "file:///caf%C3%A9/a%20b" }).unwrap();
        assert_eq!(p, PathBuf::from(if cfg!(windows) { r"c:\café\a b" } else { "/café/a b" }));
    }
}
