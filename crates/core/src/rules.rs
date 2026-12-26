//! Loads the rule pack and checks whether a folder matches a rule.

use crate::listing::Listing;
use crate::model::{Kind, Text};
use crate::paths::is_within;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const PROJECT_RULES: &str = include_str!("../rules/projects.toml");
const CACHE_RULES: &str = include_str!("../rules/caches.toml");

/// Signature of folders that tag themselves as a cache: https://bford.info/cachedir/
const CACHEDIR_SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Ecosystem {
    pub id: String,
    pub name: Text,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rebuild {
    pub when: Option<String>,
    pub run: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub ecosystem: String,
    pub kind: Kind,
    pub title: Text,
    pub note: Option<Text>,
    pub review: Option<Text>,
    #[serde(default)]
    pub dirs: Vec<Pattern>,
    #[serde(default)]
    pub self_any: Vec<Pattern>,
    #[serde(default)]
    pub self_none: Vec<Pattern>,
    #[serde(default)]
    pub beside_any: Vec<Pattern>,
    #[serde(default)]
    pub beside_all: Vec<Pattern>,
    #[serde(default)]
    pub beside_none: Vec<Pattern>,
    #[serde(default)]
    pub inside_any: Vec<String>,
    #[serde(default)]
    pub lockfiles: Vec<String>,
    #[serde(default)]
    pub busy_if: Vec<String>,
    #[serde(default)]
    pub rebuild: Vec<Rebuild>,
    #[serde(default)]
    pub generic: bool,
    #[serde(default)]
    pub needs_project: bool,
    #[serde(default)]
    pub nested_git_ok: bool,
    #[serde(default)]
    pub hardlinks: bool,
    #[serde(default)]
    pub alone: bool,
    /// Written in lower case; tools name the same folder `Scripts` on one system and `scripts` on another.
    #[serde(default)]
    pub layout: Vec<Pattern>,
    #[serde(default)]
    pub layout_flat: Vec<String>,
    pub source_mark: Option<String>,
    #[serde(default)]
    pub usual_names: Vec<String>,
    #[serde(default)]
    pub holds_data: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CacheRule {
    pub id: String,
    pub ecosystem: String,
    pub kind: Kind,
    pub title: Text,
    pub note: Option<Text>,
    pub review: Option<Text>,
    pub official: Option<String>,
    pub detector: Option<String>,
    #[serde(default)]
    pub each: bool,
    #[serde(default)]
    pub any: Vec<String>,
    #[serde(default)]
    pub windows: Vec<String>,
    #[serde(default)]
    pub macos: Vec<String>,
    #[serde(default)]
    pub linux: Vec<String>,
    #[serde(default)]
    pub env_check: Vec<String>,
    #[serde(default)]
    pub hardlinks: bool,
    /// Subfolders that take the place of `{sub}` in the path template, one after another.
    #[serde(default)]
    pub sub: Vec<String>,
    /// Folder name in the path -> names of the programs that use that cache.
    #[serde(default)]
    pub used_by: BTreeMap<String, Vec<String>>,
}

impl CacheRule {
    pub fn official_command(&self, label: &str) -> Option<String> {
        // The emulator folder is called `Pixel_7.avd`; the command expects `Pixel_7`.
        fill(self.official.as_ref()?, "{label}", label.trim_end_matches(".avd"))
    }

    /// Names of the programs that use this folder.
    pub fn owners(&self, path: &Path) -> Vec<&str> {
        let parts: Vec<_> = path.components().map(|c| c.as_os_str().to_string_lossy()).collect();
        self.used_by
            .iter()
            .filter(|(dir, _)| parts.iter().any(|p| Pattern::from(dir.to_string()).matches(p)))
            .flat_map(|(_, names)| names.iter().map(String::as_str))
            .collect()
    }
}

/// Puts a folder name into a command that people copy into their terminal. A shell could run part of a
/// name such as `env$(...)`, so anything but a plain word gives no command at all.
fn fill(command: &str, slot: &str, name: &str) -> Option<String> {
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-');
    let fits = !name.is_empty() && !name.starts_with('-') && name.chars().all(plain);
    (fits || !command.contains(slot)).then(|| command.replace(slot, name))
}

/// An exact name, or a pattern with a single `*`.
#[derive(Debug, Clone, Deserialize)]
#[serde(from = "String")]
pub enum Pattern {
    Exact(String),
    Glob { prefix: String, suffix: String },
}

impl From<String> for Pattern {
    fn from(s: String) -> Self {
        match s.split_once('*') {
            None => Pattern::Exact(s),
            Some((prefix, suffix)) => Pattern::Glob { prefix: prefix.into(), suffix: suffix.into() },
        }
    }
}

impl Pattern {
    pub fn matches(&self, name: &str) -> bool {
        match self {
            Pattern::Exact(s) => s == name,
            Pattern::Glob { prefix, suffix } => {
                name.len() >= prefix.len() + suffix.len() && name.starts_with(prefix) && name.ends_with(suffix)
            }
        }
    }

    pub fn found_in(&self, listing: &Listing) -> bool {
        match self {
            Pattern::Exact(s) => listing.has(s),
            Pattern::Glob { .. } => listing.names().iter().any(|n| self.matches(n)),
        }
    }
}

#[derive(Deserialize)]
struct ProjectFile {
    ecosystem: Vec<Ecosystem>,
    rule: Vec<Rule>,
}

#[derive(Deserialize)]
struct CacheFile {
    cache: Vec<CacheRule>,
}

pub struct RuleSet {
    pub ecosystems: Vec<Ecosystem>,
    pub rules: Vec<Rule>,
    pub caches: Vec<CacheRule>,
    /// From the first part of a target path to a list of (rule, position in dirs).
    by_name: HashMap<String, Vec<(usize, usize)>>,
    globs: Vec<(usize, usize)>,
    self_rules: Vec<usize>,
}

/// A target below a folder that matches a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub rule: usize,
    pub path: PathBuf,
}

impl RuleSet {
    /// The rules embedded in the program. A broken rule is caught by the tests, so a panic is enough here.
    pub fn builtin() -> &'static RuleSet {
        static SET: OnceLock<RuleSet> = OnceLock::new();
        SET.get_or_init(|| RuleSet::parse(PROJECT_RULES, CACHE_RULES).expect("the built-in rules must be valid"))
    }

    pub fn parse(projects: &str, caches: &str) -> Result<RuleSet, toml::de::Error> {
        let projects: ProjectFile = toml::from_str(projects)?;
        let caches: CacheFile = toml::from_str(caches)?;
        let mut by_name: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        let mut globs = Vec::new();
        let mut self_rules = Vec::new();
        for (r, rule) in projects.rule.iter().enumerate() {
            if !rule.self_any.is_empty() {
                self_rules.push(r);
            }
            for (d, dir) in rule.dirs.iter().enumerate() {
                match dir {
                    Pattern::Exact(s) => {
                        let first = s.split('/').next().unwrap_or(s);
                        by_name.entry(first.to_string()).or_default().push((r, d));
                    }
                    Pattern::Glob { .. } => globs.push((r, d)),
                }
            }
        }
        Ok(RuleSet { ecosystems: projects.ecosystem, rules: projects.rule, caches: caches.cache, by_name, globs, self_rules })
    }

    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.id == id)
    }

    /// Returns the first matching rules for the subfolder `child` of `anchor`.
    /// With multi-part targets (Saved/Logs) the same `child` can give several targets.
    pub fn match_child(&self, anchor: &Path, listing: &Listing, child: &str, in_project: bool) -> Vec<Match> {
        let mut out: Vec<Match> = Vec::new();
        let named = self.by_name.get(child).into_iter().flatten().copied();
        let globbed = self.globs.iter().copied().filter(|&(r, d)| self.rules[r].dirs[d].matches(child));
        for (r, d) in named.chain(globbed) {
            let rule = &self.rules[r];
            let path = match &rule.dirs[d] {
                Pattern::Exact(s) => anchor.join(s.split('/').collect::<PathBuf>()),
                Pattern::Glob { .. } => anchor.join(child),
            };
            if out.iter().any(|m| m.path == path || path.starts_with(&m.path)) {
                continue;
            }
            if rule.accepts(anchor, listing, &path, in_project) {
                out.push(Match { rule: r, path });
            }
        }
        out
    }

    /// Rules recognised by marks inside the folder itself (virtual environments, CMake...).
    pub fn match_self(&self, dir: &Path, listing: &Listing, in_project: bool) -> Option<usize> {
        self.self_rules.iter().copied().find(|&r| self.rules[r].accepts_self(dir, listing, in_project))
    }
}

/// Is the path a real folder, with no links among the relative parts leading to it?
fn is_real_dir(anchor: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(anchor) else { return false };
    let mut cur = anchor.to_path_buf();
    for part in rel.components() {
        cur.push(part);
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.is_dir() => {}
            _ => return false,
        }
    }
    true
}

impl Rule {
    fn accepts(&self, anchor: &Path, listing: &Listing, path: &Path, in_project: bool) -> bool {
        if self.needs_project && !in_project {
            return false;
        }
        if !self.beside_any.is_empty() && !self.beside_any.iter().any(|p| p.found_in(listing)) {
            return false;
        }
        if !self.beside_all.iter().all(|p| p.found_in(listing)) || self.beside_none.iter().any(|p| p.found_in(listing)) {
            return false;
        }
        // There is nothing next to it except dotfiles.
        if self.alone && (listing.dirs.len() != 1 || listing.names().iter().filter(|n| !n.starts_with('.')).count() != 1) {
            return false;
        }
        is_real_dir(anchor, path) && (self.inside_any.is_empty() || self.inside_any.iter().any(|p| path.join(p).exists()))
    }

    fn accepts_self(&self, dir: &Path, listing: &Listing, in_project: bool) -> bool {
        if self.needs_project && !in_project {
            return false;
        }
        if !self.self_any.iter().any(|p| p.found_in(listing)) || self.self_none.iter().any(|p| p.found_in(listing)) {
            return false;
        }
        let wants_tag = self.self_any.iter().any(|p| p.matches("CACHEDIR.TAG"));
        (!wants_tag || has_cachedir_signature(dir)) && !self.contains_source(dir, listing)
    }

    /// Running `cmake source` in the project folder writes the build files into the project itself.
    fn contains_source(&self, dir: &Path, listing: &Listing) -> bool {
        let Some(mark) = &self.source_mark else { return false };
        listing.dirs.iter().any(|d| dir.join(d).join(mark).exists())
            || match cmake_source(dir) {
                Ok(None) => false,
                Ok(Some(s)) => {
                    let real = std::fs::canonicalize(&s).map_or_else(|_| s.clone(), crate::paths::simplify);
                    is_within(&s, dir) || is_within(&real, dir)
                }
                // The source is somewhere, but we do not know where.
                Err(_) => true,
            }
    }

    /// The first thing in the folder that the tool did not put there, or a part that could not be looked at.
    /// Always empty for rules without a layout.
    pub fn foreign_entry(&self, path: &Path) -> Option<PathBuf> {
        if self.layout.is_empty() {
            return None;
        }
        let Ok(listing) = Listing::read(path) else { return Some(path.to_path_buf()) };
        if let Some(name) = listing.names().iter().find(|n| !self.layout.iter().any(|p| p.matches(&n.to_lowercase()))) {
            return Some(path.join(name));
        }
        listing.dirs.iter().filter(|d| self.layout_flat.contains(&d.to_string_lossy().to_lowercase())).find_map(|d| {
            let flat = path.join(d);
            let Ok(inner) = Listing::read(&flat) else { return Some(flat) };
            inner.dirs.iter().find(|n| *n != "__pycache__" && *n != "node_modules").map(|n| flat.join(n))
        })
    }

    /// The folder's name alone does not tell what it is.
    pub fn is_generic(&self, path: &Path) -> bool {
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        self.generic || (!self.usual_names.is_empty() && !self.usual_names.iter().any(|u| name.contains(u.as_str())))
    }

    /// Right before deleting: is the evidence still there?
    pub fn still_matches(&self, anchor: &Path, path: &Path) -> bool {
        // The scan confirmed that it is in a project; only the evidence of the folder is checked here.
        if !self.self_any.is_empty() {
            return is_real_dir(anchor, path) && Listing::read(path).is_ok_and(|l| self.accepts_self(path, &l, true));
        }
        let Ok(listing) = Listing::read(anchor) else { return false };
        let Ok(rel) = path.strip_prefix(anchor) else { return false };
        let rel = rel.to_string_lossy().replace('\\', "/");
        self.dirs.iter().any(|d| d.matches(&rel)) && self.accepts(anchor, &listing, path, true)
    }

    /// Counting links on Windows means opening every file one by one, which makes the scan many times slower.
    /// So there it is only done in folders of tools that really create hard links.
    pub fn counts_links(&self, anchor: &Path, path: &Path) -> bool {
        if cfg!(unix) || !self.hardlinks {
            return cfg!(unix);
        }
        match self.ecosystem.as_str() {
            "node" => {
                [".modules.yaml", ".pnpm", ".bun"].iter().any(|n| path.join(n).exists())
                    || anchor.ancestors().take(6).any(|d| d.join("bun.lock").exists() || d.join("bun.lockb").exists())
            }
            "python" => std::fs::read_to_string(path.join("pyvenv.cfg")).is_ok_and(|c| c.lines().any(|l| l.starts_with("uv "))),
            _ => true,
        }
    }

    /// Picks the restore command from the lockfiles that were found.
    pub fn rebuild_command(&self, target: &Path, has_file: impl Fn(&str) -> bool) -> Option<String> {
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.rebuild.iter().find(|r| r.when.as_deref().is_none_or(&has_file)).and_then(|r| fill(&r.run, "{name}", &name))
    }
}

/// The source a CMake build folder was made from. An error means that there is one, but it cannot be read.
pub(crate) fn cmake_source(dir: &Path) -> io::Result<Option<PathBuf>> {
    let cache = match std::fs::read(dir.join("CMakeCache.txt")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let line = cache.split(|b| *b == b'\n').find_map(|l| l.strip_prefix(b"CMAKE_HOME_DIRECTORY:INTERNAL="));
    let source = std::str::from_utf8(line.unwrap_or_default()).map_err(io::Error::other)?.trim();
    Ok((!source.is_empty()).then(|| PathBuf::from(source)))
}

fn has_cachedir_signature(dir: &Path) -> bool {
    use std::io::Read;
    let mut buf = [0u8; CACHEDIR_SIGNATURE.len()];
    std::fs::File::open(dir.join("CACHEDIR.TAG"))
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_ok_and(|()| buf == CACHEDIR_SIGNATURE)
}
