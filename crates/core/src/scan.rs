//! Walks the disk in parallel, finds folders that match the rules and groups them by project.

use crate::classify::{GitState, classify, find_upwards};
use crate::guard;
use crate::listing::{Listing, mtime};
use crate::measure::{Measure, measure};
use crate::model::{Finding, Kind, Project, ScanReport, Source, Target, next_id, now_secs};
use crate::paths::{Env, is_ordinary, is_within, simplify};
use crate::rules::{Pattern, RuleSet};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub roots: Vec<PathBuf>,
    pub exclude: Vec<PathBuf>,
    /// Findings smaller than this are left out.
    pub min_size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub dirs: u64,
    pub found: u64,
    pub bytes: u64,
    pub current: PathBuf,
    pub by_kind: BTreeMap<Kind, u64>,
}

struct ProjectCtx {
    root: PathBuf,
    git: bool,
    /// A workspace with members: the packages inside do not count as separate projects.
    workspace: bool,
    newest: AtomicU64,
}

struct Candidate {
    rule: usize,
    path: PathBuf,
    anchor: PathBuf,
    ctx: Arc<ProjectCtx>,
    measure: Measure,
}

struct Walker<'a> {
    rules: &'a RuleSet,
    env: &'a Env,
    exclude: &'a [PathBuf],
    cancel: &'a AtomicBool,
    on_progress: &'a (dyn Fn(Progress) + Sync),
    started: Instant,
    last_emit: AtomicU64,
    dirs: AtomicU64,
    denied: AtomicU64,
    found: AtomicU64,
    bytes: AtomicU64,
    by_kind: Mutex<BTreeMap<Kind, u64>>,
    out: Mutex<Vec<Candidate>>,
    /// Deeper targets such as Saved/Logs: the walker must not enter them when it gets there.
    claimed: RwLock<HashSet<PathBuf>>,
}

/// Files that show a folder is the root of a project.
const MARKERS: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "setup.py",
    "requirements.txt",
    "Pipfile",
    "manage.py",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "build.sbt",
    "Podfile",
    "Package.swift",
    "*.xcodeproj",
    "pubspec.yaml",
    "*.sln",
    "*.slnx",
    "*.csproj",
    "*.fsproj",
    "*.vbproj",
    "*.vcxproj",
    "CMakeLists.txt",
    "meson.build",
    "go.mod",
    "composer.json",
    "Gemfile",
    "mix.exs",
    "stack.yaml",
    "*.cabal",
    "dune-project",
    "elm.json",
    "build.zig",
    "*.uproject",
    "ProjectSettings",
    "project.godot",
    "game.project",
    "main.tf",
    "serverless.yml",
    "cdk.json",
];

const WORKSPACE_MARKERS: &[&str] = &[
    "settings.gradle",
    "settings.gradle.kts",
    "pnpm-workspace.yaml",
    "lerna.json",
    "nx.json",
    "turbo.json",
    "go.work",
    "pom.xml",
    "pubspec.yaml",
    "*.sln",
    "*.slnx",
    "*.uproject",
    "ProjectSettings",
    "project.godot",
    "CMakeLists.txt",
];

/// The platform folders of a mobile project are not projects of their own.
const PLATFORM_DIRS: &[&str] = &["android", "ios", "macos", "linux", "windows", "app"];

fn patterns(list: &'static [&'static str]) -> Vec<Pattern> {
    list.iter().map(|s| Pattern::from(s.to_string())).collect()
}

fn has_any(listing: &Listing, list: &'static [&'static str], cell: &'static std::sync::OnceLock<Vec<Pattern>>) -> bool {
    cell.get_or_init(|| patterns(list)).iter().any(|p| p.found_in(listing))
}

fn is_marked(listing: &Listing) -> bool {
    static CELL: std::sync::OnceLock<Vec<Pattern>> = std::sync::OnceLock::new();
    has_any(listing, MARKERS, &CELL)
}

fn is_workspace(dir: &Path, listing: &Listing) -> bool {
    static CELL: std::sync::OnceLock<Vec<Pattern>> = std::sync::OnceLock::new();
    let mentions =
        |file: &str, needle: &str| listing.has(file) && std::fs::read_to_string(dir.join(file)).is_ok_and(|s| s.contains(needle));
    has_any(listing, WORKSPACE_MARKERS, &CELL)
        || mentions("package.json", "\"workspaces\"")
        || mentions("Cargo.toml", "[workspace")
}

/// The folder of an installed program: a node_modules or vendor inside belongs to that program.
fn is_installed_app(listing: &Listing) -> bool {
    ["unins000.exe", "uninstall.exe", "Uninstall.exe", "app.asar", "conda-meta"].iter().any(|n| listing.has(n))
        || (listing.has("python.exe") && listing.has("Lib"))
        || (listing.has("node.exe") && listing.has("node_modules"))
}

/// Local server bundles keep the projects in one folder; the rest is the program itself.
fn server_stack_docroot(dir_name: &str) -> Option<&'static str> {
    match dir_name.to_ascii_lowercase().as_str() {
        "laragon" | "wamp" | "wamp64" => Some("www"),
        "xampp" | "mamp" => Some("htdocs"),
        _ => None,
    }
}

impl Walker<'_> {
    fn should_descend(&self, dir: &Path, name: &str, path: &Path) -> bool {
        if name.starts_with('.') {
            // Dot folders belong to tools. Exceptions: virtual environments and the worktrees of coding agents.
            let in_home = dir == self.env.home;
            return !in_home && matches!(name, ".venv" | ".virtualenv" | ".env" | ".worktrees" | ".claude" | ".conda");
        }
        const NEVER: &[&str] = &[
            "$RECYCLE.BIN",
            "$Recycle.Bin",
            "System Volume Information",
            "Windows.old",
            "Recovery",
            "PerfLogs",
            "AppData",
            "node_modules",
            "steamapps",
            "SteamLibrary",
            "Epic Games",
            "lost+found",
            "Application Data",
            "WindowsApps",
            // Installed Python packages; the dist and build folders inside belong to the package.
            "site-packages",
            "dist-packages",
        ];
        if NEVER.contains(&name) || name.ends_with(".app") || name.ends_with(".photoslibrary") {
            return false;
        }
        if let Some(docroot) = dir.file_name().and_then(|d| server_stack_docroot(&d.to_string_lossy()))
            && !name.eq_ignore_ascii_case(docroot)
        {
            return false;
        }
        if cfg!(target_os = "macos") && dir == self.env.home && name == "Library" {
            return false;
        }
        !guard::is_system(path, self.env)
    }

    fn context(&self, dir: &Path, listing: &Listing, parent: Option<Arc<ProjectCtx>>) -> Option<Arc<ProjectCtx>> {
        let new = |git: bool| {
            Some(Arc::new(ProjectCtx {
                root: dir.to_path_buf(),
                git,
                workspace: is_workspace(dir, listing),
                newest: AtomicU64::new(0),
            }))
        };
        if listing.has(".git") {
            return new(true);
        }
        if !is_marked(listing) {
            return parent;
        }
        match &parent {
            Some(p) if p.git || p.workspace => parent,
            Some(p)
                if dir.parent() == Some(&p.root) && dir.file_name().is_some_and(|n| PLATFORM_DIRS.iter().any(|d| n == *d)) =>
            {
                parent
            }
            _ => new(false),
        }
    }

    fn visit<'s>(&'s self, scope: &rayon::Scope<'s>, dir: PathBuf, parent: Option<Arc<ProjectCtx>>) {
        if self.cancel.load(Ordering::Relaxed) || self.exclude.iter().any(|e| is_within(&dir, e)) {
            return;
        }
        if self.claimed.read().unwrap().contains(&dir) {
            return;
        }
        let Ok(listing) = Listing::read(&dir) else {
            self.denied.fetch_add(1, Ordering::Relaxed);
            return;
        };
        self.dirs.fetch_add(1, Ordering::Relaxed);
        self.emit(&dir, false);
        if is_installed_app(&listing) {
            return;
        }
        if let Some(rule) = self.rules.match_self(&dir, &listing, parent.is_some())
            && !self.holds_excluded(&dir)
        {
            let anchor = dir.parent().unwrap_or(&dir).to_path_buf();
            let ctx = parent.unwrap_or_else(|| self.loose(&anchor));
            self.claim(scope, rule, dir, anchor, ctx);
            return;
        }
        let ctx = self.context(&dir, &listing, parent);
        if let Some(c) = &ctx {
            c.newest.fetch_max(listing.newest_file, Ordering::Relaxed);
        }
        for child in &listing.dirs {
            if !is_ordinary(child) {
                self.denied.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let path = dir.join(child);
            let name = child.to_string_lossy();
            let excluded = self.exclude.iter().any(|e| is_within(&path, e));
            let mut matches = if excluded { Vec::new() } else { self.rules.match_child(&dir, &listing, &name, ctx.is_some()) };
            matches.retain(|m| !self.holds_excluded(&m.path));
            let whole = matches.iter().any(|m| m.path == path);
            if !whole && !matches.is_empty() {
                self.claimed.write().unwrap().extend(matches.iter().map(|m| m.path.clone()));
            }
            for m in matches {
                let ctx = ctx.clone().unwrap_or_else(|| self.loose(&dir));
                self.claim(scope, m.rule, m.path, dir.clone(), ctx);
            }
            if !whole && !excluded && self.should_descend(&dir, &name, &path) {
                let ctx = ctx.clone();
                scope.spawn(move |s| self.visit(s, path, ctx));
            }
        }
    }

    /// If a folder the user wants to skip is inside this target, the target must not be removed.
    fn holds_excluded(&self, target: &Path) -> bool {
        self.exclude.iter().any(|e| is_within(e, target))
    }

    /// For a finding without a known project, the folder it sits in counts as the project.
    fn loose(&self, dir: &Path) -> Arc<ProjectCtx> {
        Arc::new(ProjectCtx { root: dir.to_path_buf(), git: false, workspace: false, newest: AtomicU64::new(0) })
    }

    fn claim<'s>(&'s self, scope: &rayon::Scope<'s>, rule: usize, path: PathBuf, anchor: PathBuf, ctx: Arc<ProjectCtx>) {
        scope.spawn(move |_| {
            let r = &self.rules.rules[rule];
            let m = measure(&path, r.counts_links(&anchor, &path), self.cancel);
            if self.cancel.load(Ordering::Relaxed) {
                return;
            }
            self.found.fetch_add(1, Ordering::Relaxed);
            self.bytes.fetch_add(m.size, Ordering::Relaxed);
            *self.by_kind.lock().unwrap().entry(r.kind).or_default() += m.size;
            self.emit(&path, false);
            self.out.lock().unwrap().push(Candidate { rule, path, anchor, ctx, measure: m });
        });
    }

    /// Reports at most ten times a second so that the interface is not flooded.
    fn emit(&self, current: &Path, force: bool) {
        let now = self.started.elapsed().as_millis() as u64;
        let last = self.last_emit.load(Ordering::Relaxed);
        if !force
            && (now < last + 100 || self.last_emit.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err())
        {
            return;
        }
        (self.on_progress)(Progress {
            dirs: self.dirs.load(Ordering::Relaxed),
            found: self.found.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            current: current.to_path_buf(),
            by_kind: self.by_kind.lock().unwrap().clone(),
        });
    }
}

/// Waiting for the disk dominates, so twice as many threads as cores are used.
pub(crate) fn pool() -> rayon::ThreadPool {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    rayon::ThreadPoolBuilder::new()
        .num_threads((cores * 2).clamp(4, 32))
        .thread_name(|i| format!("scan-{i}"))
        .build()
        .expect("could not create the thread pool")
}

/// Drops roots that do not exist, and keeps the outer one when roots are nested.
fn normalize_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> =
        roots.iter().filter_map(|r| std::fs::canonicalize(r).ok()).map(simplify).filter(|p| p.is_dir()).collect();
    all.sort_by_key(|p| p.components().count());
    let mut out: Vec<PathBuf> = Vec::new();
    for p in all {
        if !out.iter().any(|o| is_within(&p, o)) {
            out.push(p);
        }
    }
    out
}

pub fn scan(
    options: &ScanOptions,
    env: &Env,
    rules: &RuleSet,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> ScanReport {
    let started = Instant::now();
    let roots = normalize_roots(&options.roots);
    // The walker works with real paths; an exclude may have been given through a link.
    let real = options.exclude.iter().filter_map(|e| std::fs::canonicalize(e).ok()).map(simplify);
    let exclude: Vec<PathBuf> = options.exclude.iter().cloned().chain(real).collect();
    let walker = Walker {
        rules,
        env,
        exclude: &exclude,
        cancel,
        on_progress,
        started,
        last_emit: AtomicU64::new(0),
        dirs: AtomicU64::new(0),
        denied: AtomicU64::new(0),
        found: AtomicU64::new(0),
        bytes: AtomicU64::new(0),
        by_kind: Mutex::default(),
        out: Mutex::default(),
        claimed: RwLock::default(),
    };
    let pool = pool();
    pool.scope(|s| {
        for root in &roots {
            // When the root is a subfolder of a repository, tracked files must still be protected.
            let ctx = crate::git::find_root(root)
                .filter(|g| g != root)
                .map(|g| Arc::new(ProjectCtx { root: g, git: true, workspace: true, newest: AtomicU64::new(0) }));
            let walker = &walker;
            s.spawn(move |s| walker.visit(s, root.clone(), ctx));
        }
    });
    walker.emit(Path::new(""), true);

    let candidates = std::mem::take(&mut *walker.out.lock().unwrap());
    let projects = pool.install(|| group(candidates, rules, options.min_size));
    ScanReport {
        roots,
        projects,
        dirs_visited: walker.dirs.load(Ordering::Relaxed),
        dirs_denied: walker.denied.load(Ordering::Relaxed),
        elapsed_ms: started.elapsed().as_millis() as u64,
        finished_at: now_secs(),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

fn group(candidates: Vec<Candidate>, rules: &RuleSet, min_size: u64) -> Vec<Project> {
    let mut by_root: BTreeMap<PathBuf, Vec<Candidate>> = BTreeMap::new();
    for c in candidates {
        by_root.entry(c.ctx.root.clone()).or_default().push(c);
    }
    let mut projects: Vec<Project> =
        by_root.into_par_iter().filter_map(|(root, list)| build_project(root, list, rules, min_size)).collect();
    let total = |p: &Project| p.findings.iter().map(|f| f.size).sum::<u64>();
    projects.sort_by_key(|p| std::cmp::Reverse(total(p)));
    projects
}

fn build_project(root: PathBuf, mut list: Vec<Candidate>, rules: &RuleSet, min_size: u64) -> Option<Project> {
    let ctx = list[0].ctx.clone();
    let git = GitState::open(&root, ctx.git);
    list.sort_by_key(|c| std::cmp::Reverse(c.measure.size));

    let mut findings: Vec<Finding> = Vec::new();
    for c in list {
        let rule = &rules.rules[c.rule];
        let verdict = classify(rule, &c.path, &c.anchor, &root, &c.measure, &git);
        let target = Target {
            path: c.path.clone(),
            size: c.measure.size,
            shared: c.measure.shared,
            files: c.measure.files,
            anchor: c.anchor.clone(),
        };
        let modified = (c.measure.newest > 0).then_some(c.measure.newest);
        // A finding with a reason stays on its own row, so the user can see which one it is.
        let same = findings.iter_mut().find(|f| {
            f.rule == rule.id
                && f.kind == verdict.kind
                && f.safety == verdict.safety
                && f.reasons.is_empty()
                && verdict.reasons.is_empty()
        });
        if let Some(f) = same {
            f.size += target.size;
            f.shared += target.shared;
            f.files += target.files;
            f.modified = f.modified.max(modified);
            f.targets.push(target);
            continue;
        }
        let has_file = |name: &str| find_upwards(&c.anchor, &root, &[name.to_string()]).is_some();
        findings.push(Finding {
            id: next_id(),
            source: Source::Project,
            rule: rule.id.clone(),
            ecosystem: rule.ecosystem.clone(),
            kind: verdict.kind,
            safety: verdict.safety,
            reasons: verdict.reasons,
            label: c.path.strip_prefix(&root).unwrap_or(&c.path).display().to_string(),
            size: target.size,
            shared: target.shared,
            files: target.files,
            modified,
            rebuild: if verdict.kind == Kind::Dead && rule.alone { None } else { rule.rebuild_command(&c.path, has_file) },
            official: None,
            keep_dir: false,
            targets: vec![target],
        });
    }
    // A project that is built or run is in use even if its sources do not change. Package folders do not
    // count: a single `npm install` must not make an old project look new.
    let built = findings.iter().filter(|f| matches!(f.kind, Kind::Build | Kind::Cache)).filter_map(|f| f.modified).max();
    findings.retain(|f| f.size + f.shared >= min_size.max(1));
    if findings.is_empty() {
        return None;
    }
    findings.sort_by_key(|f| std::cmp::Reverse(f.size));

    let git_activity = git_log_time(&root).unwrap_or(0);
    let last = ctx.newest.load(Ordering::Relaxed).max(git_activity).max(built.unwrap_or(0)).min(now_secs());
    Some(Project {
        name: root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned()),
        is_git: ctx.git,
        last_active: (last > 0).then_some(last),
        path: root,
        findings,
    })
}

/// Time of the last commit, checkout or pull. `.git/index` is not used because editors refresh it constantly.
fn git_log_time(root: &Path) -> Option<u64> {
    let dot_git = root.join(".git");
    let dir = if dot_git.is_dir() {
        dot_git
    } else {
        // A worktree or submodule: .git is a file that points to the real folder.
        root.join(std::fs::read_to_string(dot_git).ok()?.strip_prefix("gitdir:")?.trim())
    };
    std::fs::metadata(dir.join("logs/HEAD")).ok().map(|m| mtime(&m))
}
