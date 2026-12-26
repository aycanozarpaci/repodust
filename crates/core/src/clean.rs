//! Removes the folders the user confirmed.
//!
//! Minutes can pass between the scan and the cleanup, so every folder is checked again right before it
//! is removed. A permanent delete renames the folder first: if a file inside is open this step fails
//! and the folder has not been touched at all, so no half-deleted node_modules is left behind. If
//! permissions prevent anything from being deleted, the folder gets its old name back.

use crate::classify::{GitState, git_block};
use crate::guard::{self, Refusal};
use crate::measure::measure;
use crate::model::{Finding, Reason, Safety, Source, Target};
use crate::mounts;
use crate::paths::{Env, is_within, simplify};
use crate::rules::RuleSet;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Moves to the trash. Can be undone, but frees no space until the trash is emptied.
    Trash,
    Permanent,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Done,
    /// Some of it was removed; the rest is in use or permission is missing.
    Partial,
    /// A file is open, or a program is running in the project.
    InUse,
    Denied,
    /// It changed after the scan; the evidence is no longer there.
    Changed,
    /// A protected location, or files tracked by git.
    Refused,
    Missing,
    /// Does not fit in the trash, or this disk has none.
    NoTrash,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub id: u32,
    pub rule: String,
    pub path: PathBuf,
    pub status: Status,
    pub freed: u64,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanProgress {
    pub done: usize,
    pub total: usize,
    pub freed: u64,
    pub current: PathBuf,
}

/// A finding to remove and the root of its project (machine-wide caches have none).
pub struct Job<'a> {
    pub finding: &'a Finding,
    pub project: Option<(&'a Path, bool)>,
}

pub fn clean(
    jobs: &[Job],
    mode: Mode,
    env: &Env,
    rules: &RuleSet,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(CleanProgress),
) -> Vec<Outcome> {
    let total = jobs.iter().map(|j| j.finding.targets.len()).sum();
    let busy = Processes::snapshot();
    let mut repos: HashMap<&Path, GitState> = HashMap::new();
    let mut out: Vec<Outcome> = Vec::with_capacity(total);
    let mut freed = 0;

    for job in jobs {
        if let Some((root, is_git)) = job.project {
            repos.entry(root).or_insert_with(|| GitState::open(root, is_git));
        }
        for target in &job.finding.targets {
            on_progress(CleanProgress { done: out.len(), total, freed, current: target.path.clone() });
            let result = if cancel.load(Ordering::Relaxed) {
                Err((Status::Cancelled, None))
            } else {
                verify(job, target, env, rules, job.project.and_then(|(r, _)| repos.get(r)), &busy)
                    .and_then(|()| remove(target, job.finding.keep_dir, mode))
            };
            let (status, bytes, detail) = match result {
                Ok(Removed { freed, partial: None }) => (Status::Done, freed, None),
                Ok(Removed { freed, partial: Some(d) }) => (Status::Partial, freed, Some(d)),
                Err((status, detail)) => (status, 0, detail),
            };
            freed += bytes;
            out.push(Outcome {
                id: job.finding.id,
                rule: job.finding.rule.clone(),
                path: target.path.clone(),
                status,
                freed: bytes,
                detail,
            });
        }
    }
    on_progress(CleanProgress { done: total, total, freed, current: PathBuf::new() });
    out
}

type Failure = (Status, Option<String>);

struct Removed {
    freed: u64,
    partial: Option<String>,
}

fn verify(
    job: &Job,
    target: &Target,
    env: &Env,
    rules: &RuleSet,
    git: Option<&GitState>,
    busy: &Processes,
) -> Result<(), Failure> {
    let f = job.finding;
    if f.safety == Safety::Protected {
        return Err((Status::Refused, None));
    }
    guard::check(&target.path, env).map_err(|r| match r {
        Refusal::Missing => (Status::Missing, None),
        other => (Status::Refused, Some(format!("{other:?}"))),
    })?;
    // A cache folder can be a separate disk, because the folder itself stays. Nothing below it can be.
    if let Some(mount) = mounts::at_or_below(&target.path).filter(|m| !f.keep_dir || *m != target.path) {
        return Err((Status::Refused, Some(mount.display().to_string())));
    }
    let mut owners = Vec::new();
    if f.source == Source::Global {
        owners = rules.caches.iter().find(|c| c.id == f.rule).map(|c| c.owners(&target.path)).unwrap_or_default();
    } else {
        let rule = rules.rule(&f.rule).ok_or((Status::Changed, None))?;
        if !rule.still_matches(&target.anchor, &target.path) || rule.foreign_entry(&target.path).is_some() {
            return Err((Status::Changed, None));
        }
        if let Some(git) = git {
            match git_block(&target.path, git) {
                Some(Reason::TrackedByGit { files }) => return Err((Status::Refused, Some(format!("git: {files}")))),
                Some(_) => return Err((Status::Refused, Some("git".into()))),
                None => {}
            }
            // If the scan could read the repository and we cannot now, the protection cannot be confirmed.
            if matches!(git, GitState::Broken(_)) && f.safety == Safety::Safe {
                return Err((Status::Changed, None));
            }
        }
    }
    if let Some(name) = busy.using(&target.path, job.project.map(|(root, _)| root), &owners) {
        return Err((Status::InUse, Some(name)));
    }
    Ok(())
}

fn remove(target: &Target, keep_dir: bool, mode: Mode) -> Result<Removed, Failure> {
    let all = Ok(Removed { freed: target.size, partial: None });
    match (mode, keep_dir) {
        (Mode::Trash, false) => {
            to_trash(vec![target.path.clone()])?;
            all
        }
        (Mode::Trash, true) => match to_trash(children(&target.path)?) {
            Ok(()) => all,
            Err(failure) => settle(target, &target.path, failure),
        },
        (Mode::Permanent, false) => {
            // A folder left over from an interrupted cleanup has already been moved aside.
            if is_staged(&target.path) {
                return wipe(&target.path).map_or_else(|e| settle(target, &target.path, stuck(e)), |()| all);
            }
            let staged = target.path.with_file_name(staging_name(&target.path));
            fs::rename(&target.path, &staged).map_err(io_failure)?;
            let Err(error) = wipe(&staged) else { return all };
            settle(target, &staged, stuck(error)).map_err(|failure| match fs::rename(&staged, &target.path) {
                Ok(()) => failure,
                Err(_) => (Status::Failed, Some(format!("{} -> {}", target.path.display(), staged.display()))),
            })
        }
        (Mode::Permanent, true) => {
            let staging = target.path.join(staging_name(&target.path));
            let children = children(&target.path)?;
            fs::create_dir(&staging).map_err(io_failure)?;
            let mut failure = None;
            for child in children {
                let Some(name) = child.file_name() else { continue };
                let moved = if is_staged(&child) {
                    wipe(&child).map_err(stuck)
                } else {
                    fs::rename(&child, staging.join(name)).map_err(io_failure)
                };
                failure = failure.or(moved.err());
            }
            failure = failure.or(wipe(&staging).err().map(stuck));
            let Some(failure) = failure else { return all };
            settle(target, &target.path, failure).inspect_err(|_| {
                for child in children_of(&staging) {
                    if let Some(name) = child.file_name() {
                        let _ = fs::rename(&child, target.path.join(name));
                    }
                }
                let _ = fs::remove_dir(&staging);
            })
        }
    }
}

/// Works out the freed space if some of it was removed; returns the error as is if nothing was.
fn settle(target: &Target, rest: &Path, failure: Failure) -> Result<Removed, Failure> {
    let left = measure(rest, true, &AtomicBool::new(false));
    if left.files >= target.files {
        return Err(failure);
    }
    Ok(Removed { freed: target.size.saturating_sub(left.size), partial: Some(failure.1.unwrap_or_default()) })
}

/// A folder that could be renamed has no open files, so from here on "access denied" from Windows
/// means missing permission.
fn stuck(e: io::Error) -> Failure {
    if cfg!(windows) && e.raw_os_error() == Some(5) { (Status::Denied, Some(e.to_string())) } else { io_failure(e) }
}

fn children_of(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

fn children(dir: &Path) -> Result<Vec<PathBuf>, Failure> {
    Ok(fs::read_dir(dir).map_err(io_failure)?.flatten().map(|e| e.path()).collect())
}

const STAGING_PREFIX: &str = ".repodust-";

fn is_staged(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(STAGING_PREFIX))
}

/// If the cleanup is interrupted, the `leftover` rule recognises this name in the next scan.
fn staging_name(path: &Path) -> OsString {
    use std::hash::{BuildHasher, Hasher};
    let token = std::collections::hash_map::RandomState::new().build_hasher().finish() as u32;
    let mut name = OsString::from(format!("{STAGING_PREFIX}{token:08x}-"));
    name.push(path.file_name().unwrap_or_default());
    name
}

/// Deletes the contents in parallel and the folder itself last. One stubborn entry does not stop the
/// others; if anything is left, one of the errors is returned.
///
/// The folder may have been replaced since it was checked. Reading a link would list, and then delete,
/// the contents of the place it points to.
fn wipe(dir: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let entries = fs::read_dir(dir).or_else(|_| {
        make_writable(dir);
        fs::read_dir(dir)
    })?;
    let entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    if let Some(error) = entries.par_iter().filter_map(|p| remove_stubborn(p).err()).reduce_with(|first, _| first) {
        return Err(error);
    }
    fs::remove_dir(dir).or_else(|_| {
        make_writable(dir);
        fs::remove_dir(dir)
    })
}

fn remove_stubborn(path: &Path) -> io::Result<()> {
    remove_entry(path)
        .or_else(|_| {
            // Go modules and some git objects are left read-only.
            make_writable(path);
            remove_entry(path)
        })
        .or_else(|e| {
            // Only one branch of the folder may be resisting; delete the rest anyway.
            if fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) { wipe(path) } else { Err(e) }
        })
}

/// Touches the link itself, not what it points to.
fn remove_entry(path: &Path) -> io::Result<()> {
    let kind = match fs::symlink_metadata(path) {
        Ok(m) => m.file_type(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if kind.is_symlink() {
        fs::remove_file(path).or_else(|_| fs::remove_dir(path))
    } else if kind.is_dir() {
        // The standard library version is protected against links slipped in while deleting.
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn make_writable(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else { return };
    if meta.file_type().is_symlink() {
        return;
    }
    let mut perms = meta.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(perms.mode() | 0o700);
    }
    #[cfg(not(unix))]
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "the warning is about Unix permissions, where this line is not compiled"
    )]
    perms.set_readonly(false);
    let _ = fs::set_permissions(path, perms);
    if meta.is_dir() {
        for e in fs::read_dir(path).into_iter().flatten().flatten() {
            make_writable(&e.path());
        }
    }
}

fn io_failure(e: io::Error) -> Failure {
    // Windows: 32 = sharing violation, 5 = access denied (also returned for a folder with an open file).
    let status = match (e.kind(), e.raw_os_error()) {
        (io::ErrorKind::NotFound, _) => Status::Missing,
        (_, Some(32 | 5)) if cfg!(windows) => Status::InUse,
        (io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem, _) => Status::Denied,
        (io::ErrorKind::ResourceBusy, _) => Status::InUse,
        _ => Status::Failed,
    };
    (status, Some(e.to_string()))
}

fn to_trash(paths: Vec<PathBuf>) -> Result<(), Failure> {
    if paths.is_empty() {
        return Ok(());
    }
    // The Windows shell ties COM to the calling thread; keep it away from the interface's thread.
    let result = std::thread::spawn(move || {
        #[allow(unused_mut)]
        let mut ctx = trash::TrashContext::default();
        #[cfg(target_os = "macos")]
        {
            use trash::macos::{DeleteMethod, TrashContextExtMacos};
            // The Finder method asks for automation permission and plays a sound on every delete.
            ctx.set_delete_method(DeleteMethod::NsFileManager);
        }
        ctx.delete_all(paths)
    })
    .join();
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err((Status::NoTrash, Some(e.to_string()))),
        Err(_) => Err((Status::Failed, None)),
    }
}

/// Recognises programs that use a folder. Needed because Unix lets you delete files that are open.
struct Processes(Vec<Program>);

struct Program {
    /// The name shown to the user.
    label: String,
    /// The process name and the executable's file name. On Linux the former can change (node -> MainThread).
    names: [String; 2],
    exe: Option<PathBuf>,
    cwd: Option<PathBuf>,
    command: String,
}

/// Tools that use the dependencies while running in a project folder. Terminals and editors are left out on purpose.
const RUNTIMES: &[&str] = &[
    "node",
    "bun",
    "deno",
    "esbuild",
    "cargo",
    "rustc",
    "java",
    "gradle",
    "python",
    "pythonw",
    "php",
    "php-fpm",
    "ruby",
    "beam.smp",
    "dotnet",
    "msbuild",
    "go",
    "dart",
    "flutter",
    "unity",
    "unrealeditor",
    "ue4editor",
    "godot",
    "terraform",
    "cmake",
    "ninja",
    "zig",
    "xcodebuild",
    "swift-build",
];

/// `python3.11`, `idea64.exe`, `php8.3` -> `python`, `idea`, `php`
fn program_name(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    stem.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').to_string()
}

/// So that a command line and a path are compared in the same form.
fn comparable(text: &str) -> String {
    if cfg!(windows) {
        text.to_lowercase().replace('/', "\\")
    } else if cfg!(target_os = "macos") {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

/// Does the command line mention this path or one below it? `/a/web` must not match `/a/web2`.
fn mentions(command: &str, path: &Path) -> bool {
    let path = comparable(&path.to_string_lossy());
    command
        .match_indices(&path)
        .any(|(at, _)| command[at + path.len()..].chars().next().is_none_or(|c| r#"/\"':;, "#.contains(c)))
}

impl Processes {
    fn snapshot() -> Processes {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        // Without a process list, Windows file locks and the rename step still protect us.
        let Ok(mut sys) = System::new() else { return Processes(Vec::new()) };
        let what = ProcessRefreshKind::nothing()
            .without_tasks()
            .with_exe(UpdateKind::Always)
            .with_cwd(UpdateKind::Always)
            .with_cmd(UpdateKind::Always);
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
        let me = std::process::id();
        let clean = |p: &Path| simplify(p.to_path_buf());
        Processes(
            sys.processes()
                .values()
                .filter(|p| p.pid().as_u32() != me)
                .map(|p| {
                    let name = p.name().to_string_lossy().into_owned();
                    let file = p.exe().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let words: Vec<_> = p.cmd().iter().map(|w| w.to_string_lossy()).collect();
                    Program {
                        names: [program_name(&name), program_name(&file)],
                        label: if file.is_empty() { name } else { file },
                        exe: p.exe().map(clean),
                        cwd: p.cwd().map(clean),
                        command: comparable(&words.join(" ")),
                    }
                })
                .collect(),
        )
    }

    fn using(&self, target: &Path, project: Option<&Path>, owners: &[&str]) -> Option<String> {
        self.0.iter().find(|p| p.uses(target, project, owners)).map(|p| p.label.clone())
    }
}

impl Program {
    fn uses(&self, target: &Path, project: Option<&Path>, owners: &[&str]) -> bool {
        let inside = |p: &Option<PathBuf>, dir: &Path| p.as_deref().is_some_and(|p| is_within(p, dir));
        let named = |n: &str| self.names.iter().any(|own| own == n);
        // On macOS the main process of VS Code is "Electron" and its helpers are "Code Helper (Renderer)".
        let owned = |o: &&str| named(o) || self.names.iter().any(|own| own.starts_with(&format!("{o} helper")));
        inside(&self.exe, target)
            || inside(&self.cwd, target)
            || mentions(&self.command, target)
            || owners.iter().any(owned)
            || (RUNTIMES.iter().any(|r| named(r))
                && project.is_some_and(|root| inside(&self.cwd, root) || mentions(&self.command, root)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, command: &str) -> Program {
        Program {
            label: name.into(),
            names: [program_name(name), String::new()],
            exe: None,
            cwd: None,
            command: comparable(command),
        }
    }

    #[test]
    fn deleting_never_goes_through_a_link() {
        let tmp = tempfile::tempdir().unwrap();
        let (real, link) = (tmp.path().join("real"), tmp.path().join("link"));
        fs::create_dir(&real).unwrap();
        fs::write(real.join("thesis.txt"), "important").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).unwrap();
        #[cfg(windows)]
        std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&real).output().unwrap();
        assert!(link.join("thesis.txt").exists(), "could not create the link");
        assert!(wipe(&link).is_err());
        assert!(real.join("thesis.txt").exists());
    }

    #[test]
    fn version_number_and_extension_are_not_part_of_the_name() {
        for (raw, name) in [("python3.11", "python"), ("idea64.exe", "idea"), ("PHP8.3.exe", "php"), ("Code.exe", "code")] {
            assert_eq!(program_name(raw), name);
        }
    }

    #[test]
    fn a_project_on_the_command_line_is_recognised() {
        let (web, other) = if cfg!(windows) { (r"D:\work\web", "d:/work/web2/a.js") } else { ("/work/web", "/work/web2/a.js") };
        let root = Path::new(web);
        let target = root.join("node_modules");
        let uses = |name: &str, command: &str| program(name, command).uses(&target, Some(root), &[]);
        assert!(uses("node", &format!("node {}", root.join("server.js").display())));
        assert!(uses("Unity.exe", &format!("Unity -projectPath \"{web}\"")));
        assert!(!uses("node", &format!("node {other}")), "another project with a similar name");
        assert!(!uses("bash", &format!("bash -c \"ls {web}\"")), "a terminal does not count");
        assert!(uses("bash", &format!("bash {}", target.join("x.sh").display())), "it uses something inside the target");
    }

    #[test]
    fn the_program_that_owns_a_cache_is_recognised() {
        let rules = RuleSet::builtin();
        let owners = |id: &str, dir: &str| {
            let rule = rules.caches.iter().find(|c| c.id == id).unwrap();
            rule.owners(Path::new(dir)).into_iter().map(String::from).collect::<Vec<_>>()
        };
        let open = |name: &str, id: &str, dir: &str| {
            let owners = owners(id, dir);
            program(name, "").uses(Path::new(dir), None, &owners.iter().map(String::as_str).collect::<Vec<_>>())
        };
        assert!(open("Code.exe", "vscode", "/data/Code/Cache"));
        assert!(open("Code Helper (Renderer)", "vscode", "/data/Code/Cache"));
        assert!(!open("Code.exe", "vscode", "/data/Cursor/Cache"), "the open editor is a different one");
        assert!(open("idea64.exe", "jetbrains", "/cache/JetBrains/IntelliJIdea2026.2/index"));
        assert!(open("studio64.exe", "jetbrains", "/cache/Google/AndroidStudio2026.1/index"));
    }
}
