//! The desktop shell. The interface sends the number of a finding, never a path; paths stay here, in the
//! result of the last scan. That way the interface cannot make the app delete an arbitrary folder.

mod settings;

use repodust_core::clean::{CleanProgress, Job, Mode, Outcome, Status, clean};
use repodust_core::docker::{self, DockerUsage};
use repodust_core::history;
use repodust_core::paths::{self, Disk, Env, Os};
use repodust_core::rules::RuleSet;
use repodust_core::scan::{Progress, ScanOptions, scan};
use repodust_core::{Finding, Project, ScanReport, Text, caches};
use serde::Serialize;
use settings::Settings;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Smaller findings would only clutter the list.
const MIN_SIZE: u64 = 1 << 20;

struct App {
    env: Env,
    settings_file: PathBuf,
    projects: Mutex<Vec<Project>>,
    caches: Mutex<Vec<Finding>>,
    cancel: AtomicBool,
    /// A scan and a cleanup must not run at the same time.
    busy: AtomicBool,
}

struct Busy<'a>(&'a App);

impl App {
    fn start(&self) -> Result<Busy<'_>, String> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err("busy".into());
        }
        self.cancel.store(false, Ordering::Release);
        Ok(Busy(self))
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RuleInfo {
    title: Text,
    note: Option<Text>,
    review: Option<Text>,
    official: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    version: String,
    os: Os,
    settings: Settings,
    suggested: Vec<PathBuf>,
    whole: Vec<PathBuf>,
    disks: Vec<Disk>,
    rules: BTreeMap<String, RuleInfo>,
    ecosystems: BTreeMap<String, Text>,
}

#[tauri::command(async)]
fn bootstrap(app: AppHandle, state: State<App>) -> Bootstrap {
    let set = RuleSet::builtin();
    let projects = set.rules.iter().map(|r| {
        let info = RuleInfo { title: r.title.clone(), note: r.note.clone(), review: r.review.clone(), official: None };
        (r.id.clone(), info)
    });
    let caches = set.caches.iter().map(|c| {
        let info =
            RuleInfo { title: c.title.clone(), note: c.note.clone(), review: c.review.clone(), official: c.official.clone() };
        (c.id.clone(), info)
    });
    Bootstrap {
        version: app.package_info().version.to_string(),
        os: state.env.os,
        settings: Settings::load(&state.settings_file),
        suggested: paths::suggested_roots(&state.env),
        whole: paths::whole_computer(&state.env),
        disks: paths::disks(),
        rules: projects.chain(caches).collect(),
        ecosystems: set.ecosystems.iter().map(|e| (e.id.clone(), e.name.clone())).collect(),
    }
}

#[tauri::command(async)]
fn save_settings(state: State<App>, settings: Settings) -> Result<(), String> {
    settings.save(&state.settings_file).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scan_projects(state: State<App>, on_progress: Channel<Progress>) -> Result<ScanReport, String> {
    let _busy = state.start()?;
    let settings = Settings::load(&state.settings_file);
    let roots = if settings.whole_computer { paths::whole_computer(&state.env) } else { settings.roots };
    let options = ScanOptions { roots, exclude: settings.exclude, min_size: MIN_SIZE };
    let report = scan(&options, &state.env, RuleSet::builtin(), &state.cancel, &|p| {
        // The channel can break while the window closes; that must not affect the scan.
        let _ = on_progress.send(p);
    });
    *lock(&state.projects) = report.projects.clone();
    Ok(report)
}

#[tauri::command(async)]
fn scan_caches(state: State<App>) -> Result<Vec<Finding>, String> {
    let _busy = state.start()?;
    let found = caches::scan_caches(&state.env, RuleSet::builtin(), MIN_SIZE, &state.cancel);
    *lock(&state.caches) = found.clone();
    Ok(found)
}

#[tauri::command(async)]
fn docker_usage() -> Option<Vec<DockerUsage>> {
    docker::usage()
}

#[tauri::command]
fn cancel(state: State<App>) {
    state.cancel.store(true, Ordering::Release);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanResult {
    outcomes: Vec<Outcome>,
    projects: Vec<Project>,
    caches: Vec<Finding>,
    disks: Vec<Disk>,
    history_error: Option<String>,
}

#[tauri::command(async)]
fn clean_findings(
    state: State<App>,
    ids: HashSet<u32>,
    mode: Mode,
    on_progress: Channel<CleanProgress>,
) -> Result<CleanResult, String> {
    let _busy = state.start()?;
    let mut projects = lock(&state.projects);
    let mut caches = lock(&state.caches);
    let jobs: Vec<Job> = projects
        .iter()
        .flat_map(|p| p.findings.iter().map(move |f| Job { finding: f, project: Some((p.path.as_path(), p.is_git)) }))
        .chain(caches.iter().map(|f| Job { finding: f, project: None }))
        .filter(|j| ids.contains(&j.finding.id))
        .collect();
    let outcomes = clean(&jobs, mode, &state.env, RuleSet::builtin(), &state.cancel, &|p| {
        let _ = on_progress.send(p);
    });
    for p in projects.iter_mut() {
        forget(&mut p.findings, &outcomes);
    }
    projects.retain(|p| !p.findings.is_empty());
    forget(&mut caches, &outcomes);

    let entry = history::Entry::new(mode, outcomes);
    let history_error = match history::default_file() {
        Some(file) if entry.touched_disk() => history::append(&file, &entry).err().map(|e| e.to_string()),
        _ => None,
    };
    Ok(CleanResult {
        outcomes: entry.items,
        projects: projects.clone(),
        caches: caches.clone(),
        disks: paths::disks(),
        history_error,
    })
}

/// Drops removed folders from the findings; a finding with nothing left leaves the list.
fn forget(findings: &mut Vec<Finding>, outcomes: &[Outcome]) {
    for o in outcomes {
        let Some(f) = findings.iter_mut().find(|f| f.id == o.id) else { continue };
        // A partly removed project folder has been moved aside from its old place; the next scan finds the rest.
        let gone = matches!(o.status, Status::Done | Status::Missing) || !o.path.exists();
        f.targets.retain(|t| !gone || t.path != o.path);
        for t in f.targets.iter_mut().filter(|t| t.path == o.path) {
            t.size = t.size.saturating_sub(o.freed);
        }
        f.size = f.targets.iter().map(|t| t.size).sum();
        f.shared = f.targets.iter().map(|t| t.shared).sum();
        f.files = f.targets.iter().map(|t| t.files).sum();
    }
    findings.retain(|f| !f.targets.is_empty());
}

#[tauri::command(async)]
fn read_history() -> Vec<history::Entry> {
    history::default_file().map(|f| history::read(&f, 200)).unwrap_or_default()
}

#[tauri::command(async)]
fn pick_folder(app: AppHandle) -> Option<PathBuf> {
    app.dialog().file().blocking_pick_folder()?.into_path().ok()
}

/// Shows a folder in the file manager. Only paths found by the last scan can be opened.
#[tauri::command(async)]
fn reveal(app: AppHandle, state: State<App>, path: PathBuf) -> Result<(), String> {
    let has = |findings: &[Finding]| findings.iter().any(|f| f.targets.iter().any(|t| t.path == path));
    let known = lock(&state.projects).iter().any(|p| p.path == path || has(&p.findings)) || has(&lock(&state.caches));
    if !known {
        return Err("unknown path".into());
    }
    app.opener().reveal_item_in_dir(&path).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let env = Env::current().ok_or("home folder not found")?;
            app.manage(App {
                env,
                settings_file: app.path().app_config_dir()?.join("settings.json"),
                projects: Mutex::default(),
                caches: Mutex::default(),
                cancel: AtomicBool::new(false),
                busy: AtomicBool::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            save_settings,
            scan_projects,
            scan_caches,
            docker_usage,
            cancel,
            clean_findings,
            read_history,
            pick_folder,
            reveal
        ])
        .run(tauri::generate_context!())
        .expect("could not start the app");
}
