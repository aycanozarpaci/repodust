//! End-to-end checks: fake projects are built, scanned and cleaned, then we look at what is left on disk.
//! Tests that need git create repositories with the real `git` command.

use repodust_core::clean::{Job, Mode, Outcome, Status, clean};
use repodust_core::paths::{Env, Os};
use repodust_core::rules::RuleSet;
use repodust_core::scan::{ScanOptions, scan};
use repodust_core::{Finding, Kind, Project, Reason, Safety, ScanReport, caches, guard};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

struct Lab {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    env: Env,
}

impl Lab {
    fn new() -> Lab {
        let tmp = tempfile::Builder::new().prefix("repodust-lab").tempdir().unwrap();
        let root = repodust_core::paths::simplify(fs::canonicalize(tmp.path()).unwrap());
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(root.join("ws")).unwrap();
        Lab { _tmp: tmp, env: Env { os: Os::current(), home, vars: HashMap::new() }, root }
    }

    fn ws(&self) -> PathBuf {
        self.root.join("ws")
    }

    fn file(&self, rel: &str, body: &str) -> PathBuf {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, body).unwrap();
        p
    }

    fn git(&self, rel: &str, args: &[&str]) {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(self.root.join(rel))
            .output()
            .expect("the tests need git");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn scan(&self) -> ScanReport {
        self.scan_from(&self.ws())
    }

    fn scan_from(&self, root: &Path) -> ScanReport {
        let options = ScanOptions { roots: vec![root.to_path_buf()], exclude: vec![], min_size: 0 };
        scan(&options, &self.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {})
    }

    fn clean(&self, report: &ScanReport, mode: Mode) -> Vec<Outcome> {
        let jobs: Vec<Job> = report
            .projects
            .iter()
            .flat_map(|p| p.findings.iter().map(move |f| Job { finding: f, project: Some((p.path.as_path(), p.is_git)) }))
            .collect();
        clean(&jobs, mode, &self.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {})
    }

    fn node_app(&self, rel: &str) {
        self.file(&format!("{rel}/package.json"), "{}");
        self.file(&format!("{rel}/package-lock.json"), "{}");
        self.file(&format!("{rel}/src/index.js"), "source");
        self.file(&format!("{rel}/node_modules/a/index.js"), "package");
        self.file(&format!("{rel}/node_modules/b/c/index.js"), "package");
    }
}

fn project<'a>(r: &'a ScanReport, name: &str) -> &'a Project {
    r.projects.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name} is missing: {:#?}", r.projects))
}

fn finding<'a>(p: &'a Project, rule: &str) -> &'a Finding {
    p.findings.iter().find(|f| f.rule == rule).unwrap_or_else(|| panic!("{rule} is missing: {:#?}", p.findings))
}

fn rules_found(r: &ScanReport) -> Vec<&str> {
    r.projects.iter().flat_map(|p| &p.findings).map(|f| f.rule.as_str()).collect()
}

// ------------------------------------------------------------------ rule pack

#[test]
fn builtin_rules_are_consistent() {
    let set = RuleSet::builtin();
    let known: Vec<&str> = set.ecosystems.iter().map(|e| e.id.as_str()).collect();
    let mut ids: Vec<&str> = set.rules.iter().map(|r| r.id.as_str()).chain(set.caches.iter().map(|c| c.id.as_str())).collect();
    for r in &set.rules {
        assert!(known.contains(&r.ecosystem.as_str()), "{}: unknown ecosystem", r.id);
        assert!(r.dirs.is_empty() != r.self_any.is_empty(), "{}: needs exactly one of dirs and self_any", r.id);
        // No rule may decide to delete based on the name alone.
        let evidence =
            !r.beside_any.is_empty() || !r.beside_all.is_empty() || !r.self_any.is_empty() || r.alone || r.needs_project;
        assert!(evidence || r.id == "leftover", "{}: asks for no evidence", r.id);
    }
    for c in &set.caches {
        assert!(known.contains(&c.ecosystem.as_str()), "{}: unknown ecosystem", c.id);
        assert!(!(c.any.is_empty() && c.windows.is_empty() && c.macos.is_empty() && c.linux.is_empty()), "{}: has no path", c.id);
    }
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "a rule id is used twice");
}

// ------------------------------------------------------------------ finding

#[test]
fn leftovers_of_different_ecosystems_are_found() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    lab.file("ws/web/.next/cache/x", "x");
    lab.file("ws/cli/Cargo.toml", "[package]");
    lab.file("ws/cli/target/.rustc_info.json", "{}");
    lab.file("ws/cli/target/debug/app", "binary");
    lab.file("ws/api/pom.xml", "");
    lab.file("ws/api/target/classes/A.class", "x");
    lab.file("ws/net/App.csproj", "");
    lab.file("ws/net/obj/project.assets.json", "{}");
    lab.file("ws/net/bin/Debug/net8.0/App.dll", "x");
    lab.file("ws/game/Assets/a.png", "x");
    lab.file("ws/game/ProjectSettings/ProjectVersion.txt", "x");
    lab.file("ws/game/Library/ArtifactDB", "x");
    lab.file("ws/shooter/Shooter.uproject", "{}");
    lab.file("ws/shooter/Saved/Logs/a.txt", "x");
    lab.file("ws/shooter/Saved/SaveGames/slot1.sav", "x");
    lab.file("ws/mobile/pubspec.yaml", "");
    lab.file("ws/mobile/.dart_tool/x", "x");

    let r = lab.scan();
    assert_eq!(finding(project(&r, "web"), "node.modules").safety, Safety::Safe);
    assert_eq!(finding(project(&r, "web"), "node.modules").rebuild.as_deref(), Some("npm ci"));
    finding(project(&r, "web"), "node.framework");
    finding(project(&r, "cli"), "rust.target");
    finding(project(&r, "api"), "jvm.maven");
    finding(project(&r, "net"), "dotnet.bin");
    finding(project(&r, "net"), "dotnet.obj");
    finding(project(&r, "game"), "unity.library");
    finding(project(&r, "mobile"), "flutter.tool");
    // Only the part of Saved that is made again is a target.
    let logs = finding(project(&r, "shooter"), "unreal.intermediate");
    assert_eq!(logs.targets.len(), 1);
    assert!(logs.targets[0].path.ends_with("Saved/Logs"));
}

#[test]
fn a_matching_name_alone_is_not_enough() {
    let lab = Lab::new();
    // All of them carry a "leftover" name, but there is no evidence.
    lab.file("ws/a/target/goals.txt", "written by hand");
    lab.file("ws/b/build/plan.txt", "written by hand");
    lab.file("ws/c/vendor/suppliers.csv", "written by hand");
    lab.file("ws/d/Library/book.pdf", "written by hand");
    lab.file("ws/e/bin/script.sh", "written by hand");
    lab.file("ws/f/Cargo.toml", "");
    lab.file("ws/f/target/notes.txt", "no Cargo marker");
    lab.file("ws/g/env/settings.txt", "not a virtual environment");
    // An in-source CMake build: the folder is the project itself.
    lab.file("ws/h/CMakeLists.txt", "");
    lab.file("ws/h/CMakeCache.txt", "");
    lab.file("ws/h/main.c", "");
    assert_eq!(rules_found(&lab.scan()), Vec::<&str>::new());
}

#[test]
fn installed_programs_are_not_entered() {
    let lab = Lab::new();
    lab.node_app("ws/Program");
    lab.file("ws/Program/unins000.exe", "");
    lab.node_app("ws/laragon/etc/apps/phpmyadmin");
    lab.node_app("ws/laragon/www/site");
    let r = lab.scan();
    assert_eq!(r.projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["site"]);
}

#[test]
fn a_workspace_is_reported_as_one_project() {
    let lab = Lab::new();
    lab.file("ws/mono/package.json", r#"{"workspaces":["packages/*"]}"#);
    lab.file("ws/mono/yarn.lock", "");
    for p in ["a", "b"] {
        lab.file(&format!("ws/mono/packages/{p}/package.json"), "{}");
        lab.file(&format!("ws/mono/packages/{p}/node_modules/x/i.js"), "x");
    }
    let r = lab.scan();
    assert_eq!(r.projects.len(), 1);
    let f = finding(project(&r, "mono"), "node.modules");
    // The lockfile sits at the root, yet the member packages count as safe and share one row.
    assert_eq!((f.targets.len(), f.safety), (2, Safety::Safe));
    assert_eq!(f.rebuild.as_deref(), Some("yarn install"));
}

#[test]
fn last_activity_comes_from_source_files() {
    let lab = Lab::new();
    lab.node_app("ws/old");
    let old = fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000));
    for f in ["package.json", "package-lock.json", "src/index.js"] {
        let file = fs::OpenOptions::new().write(true).open(lab.ws().join("old").join(f)).unwrap();
        file.set_times(old).unwrap();
    }
    // The project is old even if the leftover itself and a log file changed today.
    lab.file("ws/old/npm-debug.log", "x");
    assert_eq!(project(&lab.scan(), "old").last_active, Some(1_600_000_000));
}

// ------------------------------------------------------------------ classification

#[test]
fn a_folder_tracked_by_git_is_protected_and_not_removed() {
    let lab = Lab::new();
    lab.file("ws/php/composer.json", "{}");
    lab.file("ws/php/composer.lock", "{}");
    lab.file("ws/php/vendor/autoload.php", "edited by hand");
    lab.git("ws/php", &["init", "-q"]);
    lab.git("ws/php", &["add", "-A"]);
    let r = lab.scan();
    let f = finding(project(&r, "php"), "php.vendor");
    assert_eq!(f.safety, Safety::Protected);
    assert_eq!(f.reasons, [Reason::TrackedByGit { files: 1 }]);
    assert_eq!(lab.clean(&r, Mode::Permanent)[0].status, Status::Refused);
    assert!(lab.ws().join("php/vendor/autoload.php").exists());
}

#[test]
fn a_folder_added_to_git_after_the_scan_is_not_removed() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    lab.git("ws/web", &["init", "-q"]);
    let r = lab.scan();
    assert_eq!(finding(project(&r, "web"), "node.modules").safety, Safety::Safe);
    lab.git("ws/web", &["add", "-A"]);
    assert_eq!(lab.clean(&r, Mode::Permanent)[0].status, Status::Refused);
    assert!(lab.ws().join("web/node_modules/a/index.js").exists());
}

#[test]
fn tracked_files_are_protected_when_a_subfolder_of_the_repository_is_scanned() {
    let lab = Lab::new();
    lab.node_app("ws/repo/apps/web");
    lab.git("ws/repo", &["init", "-q"]);
    lab.git("ws/repo", &["add", "-A"]);
    let r = lab.scan_from(&lab.ws().join("repo/apps"));
    assert_eq!(r.projects[0].findings[0].safety, Safety::Protected);
}

#[test]
fn output_with_a_common_name_is_safe_only_when_git_ignores_it() {
    let lab = Lab::new();
    for (name, ignore) in [("ignored", "/dist\n"), ("unignored", "")] {
        lab.file(&format!("ws/{name}/package.json"), "{}");
        lab.file(&format!("ws/{name}/dist/a.js"), "x");
        lab.file(&format!("ws/{name}/.gitignore"), ignore);
        lab.git(&format!("ws/{name}"), &["init", "-q"]);
    }
    lab.file("ws/nogit/package.json", "{}");
    lab.file("ws/nogit/dist/a.js", "x");
    let r = lab.scan();
    let of = |n| finding(project(&r, n), "node.output");
    assert_eq!(of("ignored").safety, Safety::Safe);
    assert_eq!((of("unignored").safety, &of("unignored").reasons[..]), (Safety::Review, &[Reason::NotIgnored][..]));
    assert_eq!((of("nogit").safety, &of("nogit").reasons[..]), (Safety::Review, &[Reason::NoGit][..]));
}

#[test]
fn files_worth_keeping_raise_a_warning() {
    let lab = Lab::new();
    lab.file("ws/apk/build.gradle", "");
    lab.file("ws/apk/build/outputs/apk/release/app-release.apk", "signed");
    lab.file("ws/mid/build.gradle", "");
    lab.file("ws/mid/build/intermediates/bundle/release/mid.aab", "intermediate");
    lab.file("ws/net/App.csproj", "");
    lab.file("ws/net/bin/Debug/app.db", "data");
    lab.file("ws/js/package.json", "{}");
    lab.file("ws/js/node_modules/fork/.git/HEAD", "ref");
    lab.file("ws/js/node_modules/fork/i.js", "x");
    let r = lab.scan();
    let reasons = |p, rule| &finding(project(&r, p), rule).reasons;
    assert!(matches!(reasons("apk", "android.build")[..], [Reason::Deliverable { .. }]));
    assert!(reasons("mid", "android.build").is_empty());
    assert!(matches!(reasons("net", "dotnet.bin")[..], [Reason::UserData { .. }]));
    assert_eq!(reasons("js", "node.modules")[..], [Reason::NoLockfile, Reason::NestedRepo { path: "fork".into() }]);
}

#[test]
fn unusable_folders_are_recognised() {
    let lab = Lab::new();
    lab.file("ws/remnant/node_modules/a/i.js", "x");
    let gone = lab.root.join("removed-python");
    lab.file("ws/py/requirements.txt", "");
    lab.file("ws/py/.venv/pyvenv.cfg", &format!("home = {}\n", gone.display()));
    lab.file("ws/py2/requirements.txt", "");
    lab.file("ws/py2/.venv/pyvenv.cfg", &format!("home = {}\n", lab.root.display()));
    let r = lab.scan();
    let orphan = finding(project(&r, "remnant"), "node.orphan");
    assert_eq!((orphan.kind, orphan.safety), (Kind::Dead, Safety::Review));
    let broken = finding(project(&r, "py"), "python.venv");
    assert_eq!((broken.kind, broken.safety), (Kind::Dead, Safety::Safe));
    assert_eq!(finding(project(&r, "py2"), "python.venv").kind, Kind::Dependencies);
}

// ------------------------------------------------------------------ measuring

#[test]
fn hard_links_are_counted_correctly() {
    let lab = Lab::new();
    lab.file("ws/p/package.json", "{}");
    lab.file("ws/p/package-lock.json", "{}");
    // Marks a pnpm install. On Windows links are only counted for tools that create them.
    lab.file("ws/p/node_modules/.modules.yaml", "");
    let body = "x".repeat(40_000);
    let store = lab.file("home/store/package.js", &body);
    let inner = lab.file("ws/p/node_modules/a/inner.js", &body);
    fs::hard_link(&store, lab.ws().join("p/node_modules/a/shared.js")).unwrap();
    fs::hard_link(&inner, lab.ws().join("p/node_modules/a/second-name.js")).unwrap();
    let r = lab.scan();
    let f = finding(project(&r, "p"), "node.modules");
    // Only the file with both names inside counts, once; the one shared with the store frees nothing.
    assert!((40_000..50_000).contains(&f.size), "{}", f.size);
    assert!((40_000..50_000).contains(&f.shared), "{}", f.shared);
}

// ------------------------------------------------------------------ deleting

#[test]
fn a_permanent_delete_removes_only_the_target() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    let outside = lab.file("home/important/document.txt", "do not touch");
    link_dir(&lab.root.join("home/important"), &lab.ws().join("web/node_modules/linked"));
    let mut perms = fs::metadata(lab.ws().join("web/node_modules/a/index.js")).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(lab.ws().join("web/node_modules/a/index.js"), perms).unwrap();

    let r = lab.scan();
    let out = lab.clean(&r, Mode::Permanent);
    assert_eq!(out.iter().map(|o| o.status).collect::<Vec<_>>(), [Status::Done], "{out:?}");
    assert!(out[0].freed > 0);
    let mut left: Vec<_> = fs::read_dir(lab.ws().join("web")).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["package-lock.json", "package.json", "src"]);
    // What the link inside node_modules points to must still be there.
    assert_eq!(fs::read_to_string(outside).unwrap(), "do not touch");
}

/// Uses the real trash. Windows and Linux can list it, so there the test also empties what it put in:
/// that is the moment the files behind a link would be lost. On macOS the three small folders stay.
#[test]
fn the_trash_never_takes_what_a_link_points_to() {
    let mut lab = Lab::new();
    let outside = lab.file("home/important/document.txt", "do not touch");
    let important = lab.root.join("home/important");
    let kept = || assert_eq!(fs::read_to_string(&outside).unwrap(), "do not touch");
    lab.node_app("ws/web");
    let modules = lab.ws().join("web/node_modules");
    link_dir(&important, &modules.join("linked"));
    // A cache folder stays and is emptied entry by entry, so here the link itself goes to the trash.
    let cache = lab.root.join("home/relocated/_cacache");
    lab.file("home/relocated/_cacache/content/x", "download");
    link_dir(&important, &cache.join("linked"));
    lab.env.vars.insert("npm_config_cache".into(), lab.root.join("home/relocated").display().to_string());
    assert!(modules.join("linked/document.txt").exists() && cache.join("linked/document.txt").exists());

    let out = lab.clean(&lab.scan(), Mode::Trash);
    assert_eq!(out.iter().map(|o| o.status).collect::<Vec<_>>(), [Status::Done], "{out:?}");
    assert!(!modules.exists());
    kept();

    let found = caches::scan_caches(&lab.env, RuleSet::builtin(), 0, &AtomicBool::new(false));
    assert_eq!(found.iter().map(|f| f.rule.as_str()).collect::<Vec<_>>(), ["npm"]);
    let jobs = [Job { finding: &found[0], project: None }];
    let out = clean(&jobs, Mode::Trash, &lab.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {});
    assert_eq!(out[0].status, Status::Done, "{out:?}");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
    kept();

    #[cfg(any(windows, target_os = "linux"))]
    {
        use trash::os_limited::{list, purge_all};
        let mine: Vec<_> = list().unwrap().into_iter().filter(|i| i.original_parent.starts_with(&lab.root)).collect();
        assert!(mine.iter().any(|i| i.name == "node_modules"), "{mine:?}");
        // The link still works from inside the trash, so emptying it is a real test.
        #[cfg(windows)]
        assert!(mine.iter().any(|i| Path::new(&i.id).join("linked/document.txt").exists()), "{mine:?}");
        purge_all(mine).unwrap();
        kept();
    }
}

#[test]
fn a_node_modules_that_is_a_link_is_not_a_target() {
    let lab = Lab::new();
    lab.file("ws/p/package.json", "{}");
    lab.file("home/shared/a/i.js", "x");
    link_dir(&lab.root.join("home/shared"), &lab.ws().join("p/node_modules"));
    assert_eq!(rules_found(&lab.scan()), Vec::<&str>::new());
}

#[test]
fn a_folder_whose_evidence_is_gone_is_not_removed() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    let r = lab.scan();
    fs::remove_file(lab.ws().join("web/package.json")).unwrap();
    assert_eq!(lab.clean(&r, Mode::Permanent)[0].status, Status::Changed);
    assert!(lab.ws().join("web/node_modules").exists());
}

#[cfg(windows)]
#[test]
fn a_folder_with_an_open_file_is_not_touched_at_all() {
    use std::os::windows::fs::OpenOptionsExt;
    let lab = Lab::new();
    lab.node_app("ws/web");
    let r = lab.scan();
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(lab.ws().join("web/node_modules/a/index.js")).unwrap();
    assert_eq!(lab.clean(&r, Mode::Permanent)[0].status, Status::InUse);
    assert!(lab.ws().join("web/node_modules/b/c/index.js").exists(), "must not be half deleted");
    drop(held);
    assert_eq!(lab.clean(&r, Mode::Permanent)[0].status, Status::Done);
}

#[test]
fn an_interrupted_cleanup_is_found_by_the_next_scan() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    lab.file("ws/web/.repodust-0011aabb-node_modules/a.js", "x");
    let r = lab.scan();
    assert_eq!(finding(project(&r, "web"), "leftover").safety, Safety::Safe);
}

#[test]
fn an_excluded_folder_is_not_scanned() {
    let lab = Lab::new();
    lab.node_app("ws/a");
    lab.node_app("ws/b");
    let options = ScanOptions { roots: vec![lab.ws()], exclude: vec![lab.ws().join("b")], min_size: 0 };
    let r = scan(&options, &lab.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {});
    assert_eq!(r.projects.len(), 1);
}

// ------------------------------------------------------------------ machine-wide caches and protection

#[test]
fn a_cache_is_emptied_but_its_folder_stays() {
    let mut lab = Lab::new();
    let cache = lab.root.join("home/relocated");
    lab.file("home/relocated/_cacache/content/x", "download");
    lab.file("home/relocated/settings.txt", "settings");
    lab.env.vars.insert("npm_config_cache".into(), cache.display().to_string());
    // A wrongly set variable: a folder without Go's marks must not be mistaken for a cache.
    lab.file("home/my-documents/thesis.txt", "important");
    lab.env.vars.insert("GOCACHE".into(), lab.root.join("home/my-documents").display().to_string());

    let found = caches::scan_caches(&lab.env, RuleSet::builtin(), 0, &AtomicBool::new(false));
    assert_eq!(found.iter().map(|f| f.rule.as_str()).collect::<Vec<_>>(), ["npm"]);
    let jobs = [Job { finding: &found[0], project: None }];
    let out = clean(&jobs, Mode::Permanent, &lab.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {});
    assert_eq!(out[0].status, Status::Done, "{out:?}");
    assert_eq!(fs::read_dir(cache.join("_cacache")).unwrap().count(), 0);
    assert!(cache.join("settings.txt").exists());
}

#[test]
fn editor_data_of_a_deleted_project_is_found() {
    let mut lab = Lab::new();
    let data = lab.root.join("home/data");
    let store = match lab.env.os {
        Os::Windows => {
            lab.env.vars.insert("APPDATA".into(), data.display().to_string());
            "home/data/Code/User/workspaceStorage"
        }
        Os::Macos => "home/Library/Application Support/Code/User/workspaceStorage",
        Os::Linux => "home/.config/Code/User/workspaceStorage",
    };
    let uri =
        |p: &Path| format!("file:///{}", p.display().to_string().replace('\\', "/").trim_start_matches('/').replace(' ', "%20"));
    fs::create_dir_all(lab.ws().join("kept")).unwrap();
    for (id, p) in [("1", lab.ws().join("kept")), ("2", lab.ws().join("deleted project"))] {
        lab.file(&format!("{store}/{id}/workspace.json"), &format!(r#"{{"folder":"{}"}}"#, uri(&p)));
        lab.file(&format!("{store}/{id}/state.vscdb"), "x");
    }
    let second = store.replace("Code/User", "Cursor/User");
    lab.file(&format!("{second}/9/workspace.json"), &format!(r#"{{"folder":"{}"}}"#, uri(&lab.ws().join("deleted project"))));
    lab.file(&format!("{store}/3/workspace.json"), r#"{"folder":"vscode-remote://ssh/home/a"}"#);
    let found = caches::scan_caches(&lab.env, RuleSet::builtin(), 0, &AtomicBool::new(false));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!((found[0].label.as_str(), found[0].kind, found[0].safety), ("deleted project", Kind::Dead, Safety::Review));
    assert_eq!(found[0].targets.len(), 2, "the data of both editors is on one row");
}

#[test]
fn personal_and_system_folders_are_refused() {
    let lab = Lab::new();
    for d in ["Documents", ".cargo", "projects/x"] {
        fs::create_dir_all(lab.env.home.join(d)).unwrap();
    }
    let check = |p: &Path| guard::check(p, &lab.env);
    assert_eq!(check(&lab.env.home), Err(guard::Refusal::Personal));
    assert_eq!(check(&lab.root), Err(guard::Refusal::Personal), "a folder that contains the home folder");
    assert_eq!(check(&lab.env.home.join("Documents")), Err(guard::Refusal::Personal));
    assert_eq!(check(&lab.env.home.join(".cargo")), Err(guard::Refusal::Personal));
    assert_eq!(check(&lab.env.home.join("projects/x")), Ok(()));
    let system = if cfg!(windows) { r"C:\Windows\System32" } else { "/usr/bin" };
    assert_eq!(check(Path::new(system)), Err(guard::Refusal::System));
    let disk = if cfg!(windows) { r"C:\" } else { "/" };
    assert_eq!(check(Path::new(disk)), Err(guard::Refusal::TooShallow));
    // Going through a link to a system folder must not work either.
    link_dir(Path::new(if cfg!(windows) { r"C:\Windows" } else { "/usr" }), &lab.ws().join("shortcut"));
    assert_eq!(check(&lab.ws().join("shortcut")), Err(guard::Refusal::Link));
    assert_eq!(
        check(&lab.ws().join("shortcut").join(if cfg!(windows) { "System32" } else { "bin" })),
        Err(guard::Refusal::System)
    );
}

// ------------------------------------------------------------------ review findings

#[test]
fn a_project_inside_a_virtual_environment_is_not_removed() {
    let lab = Lab::new();
    // A project created inside the environment.
    lab.file("ws/a/myenv/pyvenv.cfg", "");
    lab.file("ws/a/myenv/Lib/x.py", "x");
    lab.file("ws/a/myenv/shop/manage.py", "source");
    // A project created in the folder one is in after activating the environment.
    lab.file("ws/b/myenv/pyvenv.cfg", "");
    lab.file("ws/b/myenv/Scripts/activate", "x");
    lab.file("ws/b/myenv/Scripts/shop/manage.py", "source");
    // `python -m venv .`: the environment shares its folder with the project.
    lab.file("ws/c/pyvenv.cfg", "");
    lab.file("ws/c/requirements.txt", "");
    lab.file("ws/c/app.py", "source");
    lab.file("ws/c/Lib/site-packages/package/__pycache__/x.pyc", "x");
    // An ordinary environment; a file is added to it after the scan.
    lab.file("ws/d/requirements.txt", "");
    lab.file("ws/d/.venv/pyvenv.cfg", "");
    lab.file("ws/d/.venv/Scripts/activate", "x");
    lab.file("ws/d/.venv/Lib/site-packages/package/i.py", "x");

    let r = lab.scan();
    let reasons = |n| &finding(project(&r, n), "python.venv").reasons[..];
    assert_eq!(reasons("a"), [Reason::ForeignFiles { path: "shop".into() }]);
    assert_eq!(reasons("b"), [Reason::ForeignFiles { path: Path::new("Scripts").join("shop").display().to_string() }]);
    assert!(r.projects.iter().all(|p| p.name != "c"), "{:#?}", r.projects);
    assert_eq!(finding(project(&r, "d"), "python.venv").safety, Safety::Safe);

    lab.file("ws/d/.venv/my_notes.py", "source");
    let status: Vec<_> = lab.clean(&r, Mode::Permanent).iter().map(|o| o.status).collect();
    assert!(status.iter().all(|s| matches!(s, Status::Refused | Status::Changed)), "{status:?}");
    for f in ["a/myenv/shop/manage.py", "b/myenv/Scripts/shop/manage.py", "c/app.py", "d/.venv/my_notes.py"] {
        assert!(lab.ws().join(f).exists(), "{f} was removed");
    }
}

#[test]
fn a_cmake_folder_that_contains_its_source_is_not_a_target() {
    let lab = Lab::new();
    let home = |p: &Path| format!("CMAKE_HOME_DIRECTORY:INTERNAL={}\n", p.display().to_string().replace('\\', "/"));
    // `cmake source/sub` was run in the project folder.
    lab.file("ws/a/CMakeCache.txt", &home(&lab.ws().join("a/source/sub")));
    lab.file("ws/a/source/sub/CMakeLists.txt", "");
    // The same, but done from another operating system; the source path means nothing here.
    lab.file("ws/b/CMakeCache.txt", &home(Path::new(if cfg!(windows) { "/mnt/d/b/source" } else { "D:/b/source" })));
    lab.file("ws/b/source/CMakeLists.txt", "");
    assert_eq!(rules_found(&lab.scan()), Vec::<&str>::new());

    // An ordinary build folder is safe; one whose name does not look like a build folder is asked about.
    lab.file("ws/c/CMakeLists.txt", "");
    lab.file("ws/c/cmake-build-debug/CMakeCache.txt", &home(&lab.ws().join("c")));
    lab.file("ws/d/CMakeLists.txt", "");
    lab.file("ws/d/experiment/CMakeCache.txt", &home(&lab.ws().join("d")));
    lab.file("ws/d/experiment/measurements.txt", "written by hand");
    let r = lab.scan();
    assert_eq!(finding(project(&r, "c"), "cpp.cmake").safety, Safety::Safe);
    assert_eq!(finding(project(&r, "d"), "cpp.cmake").reasons[..], [Reason::NoGit]);
}

#[test]
fn data_an_app_keeps_next_to_itself_raises_a_warning() {
    let lab = Lab::new();
    for (name, db) in [("accounting", "records.accdb"), ("stock", "stock.mdb"), ("old", "local.sdf"), ("new", "data.db3")] {
        lab.file(&format!("ws/{name}/App.csproj"), "");
        lab.file(&format!("ws/{name}/bin/Debug/{db}"), "data");
    }
    lab.file("ws/mobile/pubspec.yaml", "");
    lab.file("ws/mobile/.dart_tool/sqflite_common_ffi/databases/app.db", "data");
    let r = lab.scan();
    for name in ["accounting", "stock", "old", "new"] {
        assert!(matches!(finding(project(&r, name), "dotnet.bin").reasons[..], [Reason::UserData { .. }]), "{name}");
    }
    assert!(matches!(finding(project(&r, "mobile"), "flutter.tool").reasons[..], [Reason::UserData { .. }]));
}

#[test]
fn a_project_that_runs_every_day_does_not_count_as_old() {
    let lab = Lab::new();
    let csproj = lab.file("ws/till/App.csproj", "");
    let old = fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000));
    fs::OpenOptions::new().write(true).open(csproj).unwrap().set_times(old).unwrap();
    // The sources have not changed for years, but the program ran today and wrote to its output.
    lab.file("ws/till/bin/Debug/App.dll", "x");
    assert!(project(&lab.scan(), "till").last_active.unwrap() > 1_700_000_000);
}

#[test]
fn settings_in_the_same_folder_as_a_cache_stay() {
    let lab = Lab::new();
    lab.file("ws/game/project.godot", "");
    lab.file("ws/game/.godot/imported/a.ctex", "x");
    lab.file("ws/game/.godot/shader_cache/b", "x");
    lab.file("ws/game/.godot/export_credentials.cfg", "signing password");
    lab.file("ws/game/.godot/editor/project_metadata.cfg", "open scenes");
    lab.file("ws/cloud/main.tf", "");
    lab.file("ws/cloud/.terraform/providers/x", "x");
    lab.file("ws/cloud/.terraform/modules/y", "x");
    lab.file("ws/cloud/.terraform/environment", "production");
    lab.file("ws/cloud/.terraform/terraform.tfstate", "backend settings");
    let r = lab.scan();
    let out = lab.clean(&r, Mode::Permanent);
    assert_eq!(out.len(), 4, "{out:#?}");
    assert!(out.iter().all(|o| o.status == Status::Done), "{out:#?}");
    for gone in ["game/.godot/imported", "game/.godot/shader_cache", "cloud/.terraform/providers", "cloud/.terraform/modules"] {
        assert!(!lab.ws().join(gone).exists(), "{gone} is still there");
    }
    for kept in [
        "game/.godot/export_credentials.cfg",
        "game/.godot/editor/project_metadata.cfg",
        "cloud/.terraform/environment",
        "cloud/.terraform/terraform.tfstate",
    ] {
        assert!(lab.ws().join(kept).exists(), "{kept} was removed");
    }
}

#[test]
fn output_kept_by_hand_is_recognised() {
    let lab = Lab::new();
    lab.file("ws/ios/App.xcodeproj/project.pbxproj", "");
    lab.file("ws/ios/build/Release/App.xcarchive/Info.plist", "x");
    lab.file("ws/apk/build.gradle", "");
    lab.file("ws/apk/build/intermediates/dex/release/classes.dex", "x");
    lab.file("ws/apk/build/outputs/mapping/release/mapping.txt", "x");
    lab.file("ws/game/Assets/a.png", "x");
    lab.file("ws/game/ProjectSettings/ProjectVersion.txt", "x");
    lab.file("ws/game/MemoryCaptures/capture.snap", "taken by hand");
    let r = lab.scan();
    assert!(matches!(finding(project(&r, "ios"), "apple.build").reasons[..], [Reason::Deliverable { .. }]));
    let apk = project(&r, "apk");
    assert!(matches!(apk.findings[0].reasons[..], [Reason::Deliverable { .. }]), "{apk:#?}");
    assert!(r.projects.iter().all(|p| p.name != "game"), "{:#?}", r.projects);
}

/// The templates only look at `env.os`, so the paths of all three systems can be tried anywhere.
#[test]
fn installs_and_settings_next_to_caches_are_out_of_scope() {
    let cases: [(Os, &[&str], &[&str]); 3] = [
        (
            Os::Windows,
            &[
                "AppData/Local/Coursier/cache/v1/x",
                "AppData/Local/ccache/a/x",
                "AppData/Local/Composer/files/x",
                "AppData/Local/Mozilla/sccache/cache/0/x",
                "AppData/Local/JetBrains/IntelliJIdea2026.2/index/x",
            ],
            &[
                "AppData/Local/Coursier/cache/jvm/java.exe",
                "AppData/Local/ccache/ccache.conf",
                "AppData/Local/Composer/auth.json",
                "AppData/Local/Mozilla/sccache/config/config",
                "AppData/Local/JetBrains/IntelliJIdea2026.2/caches/history",
                "AppData/Local/JetBrains/IntelliJIdea2026.2/LocalHistory/x",
            ],
        ),
        (
            Os::Macos,
            &[
                "Library/Caches/Coursier/v1/x",
                "Library/Caches/ccache/0/x",
                ".cocoapods/repos/trunk/x",
                "Library/Caches/CocoaPods/x",
            ],
            &["Library/Caches/Coursier/jvm/java", "Library/Caches/ccache/ccache.conf", ".cocoapods/repos/company-private/x"],
        ),
        (
            Os::Linux,
            &[".cache/coursier/v1/x", ".cache/ccache/f/x", ".cache/JetBrains/GoLand2026.1/index/x"],
            &[".cache/coursier/arc/java", ".cache/ccache/ccache.conf", ".cache/JetBrains/GoLand2026.1/caches/x"],
        ),
    ];
    for (os, taken, kept) in cases {
        let mut lab = Lab::new();
        lab.env.os = os;
        for f in taken.iter().chain(kept) {
            lab.file(&format!("home/{f}"), "x");
        }
        let found = caches::scan_caches(&lab.env, RuleSet::builtin(), 0, &AtomicBool::new(false));
        let covered = |f: &str| {
            let path = lab.env.home.join(f);
            found.iter().flat_map(|x| &x.targets).any(|t| repodust_core::paths::is_within(&path, &t.path))
        };
        for f in taken {
            assert!(covered(f), "{os:?}: {f} was not found");
        }
        for f in kept {
            assert!(!covered(f), "{os:?}: {f} is among the targets");
        }
    }
}

#[test]
fn an_exclude_given_through_a_link_works() {
    let lab = Lab::new();
    lab.node_app("ws/a");
    lab.node_app("ws/b");
    link_dir(&lab.ws().join("b"), &lab.root.join("home/shortcut"));
    let options = ScanOptions { roots: vec![lab.ws()], exclude: vec![lab.root.join("home/shortcut")], min_size: 0 };
    let r = scan(&options, &lab.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {});
    assert_eq!(r.projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["a"]);
}

#[test]
fn a_target_with_an_excluded_folder_inside_is_not_removed() {
    let lab = Lab::new();
    lab.node_app("ws/a");
    let options = ScanOptions { roots: vec![lab.ws()], exclude: vec![lab.ws().join("a/node_modules/b")], min_size: 0 };
    let r = scan(&options, &lab.env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {});
    assert_eq!(rules_found(&r), Vec::<&str>::new());
}

#[test]
fn a_path_from_another_operating_system_is_not_called_broken() {
    let lab = Lab::new();
    let foreign = if cfg!(windows) { "/usr/bin" } else { r"C:\Python313" };
    lab.file("ws/py/requirements.txt", "");
    lab.file("ws/py/.venv/pyvenv.cfg", &format!("home = {foreign}\n"));
    lab.file("ws/c/CMakeLists.txt", "");
    lab.file("ws/c/build/CMakeCache.txt", &format!("CMAKE_HOME_DIRECTORY:INTERNAL={foreign}\n"));
    let r = lab.scan();
    let venv = finding(project(&r, "py"), "python.venv");
    assert_eq!((venv.kind, venv.safety), (Kind::Dependencies, Safety::Safe));
    let build = finding(project(&r, "c"), "cpp.cmake");
    assert_eq!((build.kind, build.safety), (Kind::Build, Safety::Safe));
}

/// The test below runs a copy of this binary as the running program; in a normal run it ends at once.
#[test]
fn waiting_program() {
    if std::env::var_os("REPODUST_WAIT").is_some() {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}

/// When a versioned runtime (python3.11) runs in the project, its dependencies are left alone.
#[test]
fn a_program_running_in_the_project_is_recognised() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    let name = if cfg!(windows) { "python3.11.exe" } else { "python3.11" };
    let exe = lab.root.join("home").join(name);
    fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    let mut child = Command::new(&exe)
        .args(["--exact", "waiting_program"])
        .env("REPODUST_WAIT", "1")
        .current_dir(lab.ws().join("web/src"))
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let r = lab.scan();
    let out = lab.clean(&r, Mode::Permanent);
    let running = child.try_wait().unwrap().is_none();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(running, "the stand-in program ended early");
    assert_eq!((out[0].status, out[0].detail.as_deref()), (Status::InUse, Some(name)), "{out:#?}");
    assert!(lab.ws().join("web/node_modules/a/index.js").exists());
}

/// If permissions kept anything from being deleted, the folder must get its old name back; the project must not stay broken.
#[cfg(windows)]
#[test]
fn without_permission_the_folder_goes_back_and_a_partial_delete_continues() {
    let icacls = |args: &[&str], at: &Path| {
        assert!(Command::new("icacls").arg(at).args(args).output().unwrap().status.success(), "icacls {args:?}");
    };
    let deny: &[&str] = &["/deny", "*S-1-1-0:(OI)(CI)(DE,DC)"];
    let lab = Lab::new();
    lab.file("ws/web/package.json", "{}");
    lab.file("ws/web/package-lock.json", "{}");
    lab.file("ws/web/node_modules/locked/a.js", "package");
    icacls(deny, &lab.ws().join("web/node_modules/locked"));

    let out = lab.clean(&lab.scan(), Mode::Permanent);
    assert_eq!((out[0].status, out[0].freed), (Status::Denied, 0), "{out:#?}");
    assert!(lab.ws().join("web/node_modules/locked/a.js").exists(), "did not get its old name back");

    // Every package that can be deleted goes; the one that resists does not stop the others.
    for n in 0..30 {
        lab.file(&format!("ws/web/node_modules/p{n}/i.js"), "package");
    }
    let out = lab.clean(&lab.scan(), Mode::Permanent);
    assert_eq!(out[0].status, Status::Partial, "{out:#?}");
    let r = lab.scan();
    let rest = finding(project(&r, "web"), "leftover");
    assert_eq!(rest.files, 1, "{rest:#?}");

    // Once the permission is fixed, the rest is deleted without another rename.
    icacls(&["/reset", "/T"], &rest.targets[0].path);
    assert_eq!(lab.clean(&r, Mode::Permanent)[0].status, Status::Done);
    assert_eq!(fs::read_dir(lab.ws().join("web")).unwrap().count(), 2);
}

/// Needs an environment that can mount: `unshare -rm <test binary> --ignored mounted_inside`
#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs permission to mount"]
fn a_folder_with_a_disk_mounted_inside_is_not_removed() {
    let lab = Lab::new();
    lab.node_app("ws/web");
    let data = lab.file("home/data/thesis.txt", "important");
    lab.node_app("ws/later");
    let mount = |to: &Path| {
        fs::create_dir_all(to).unwrap();
        assert!(Command::new("mount").arg("--bind").arg(data.parent().unwrap()).arg(to).status().unwrap().success());
    };
    mount(&lab.ws().join("web/node_modules/linked folder"));
    let r = lab.scan();
    let f = finding(project(&r, "web"), "node.modules");
    assert_eq!(f.reasons, [Reason::MountInside { path: "linked folder".into() }]);
    // Something mounted after the scan must be caught too.
    mount(&lab.ws().join("later/node_modules/linked"));
    for mode in [Mode::Permanent, Mode::Trash] {
        let out = lab.clean(&r, mode);
        assert!(out.iter().all(|o| o.status == Status::Refused), "{out:#?}");
    }
    assert_eq!(fs::read_to_string(&data).unwrap(), "important");
}

// ------------------------------------------------------- what cannot be confirmed is not safe

#[test]
fn a_folder_name_cannot_slip_a_command_into_the_terminal() {
    let lab = Lab::new();
    for (project, env) in [("a", "my-env"), ("b", "env$(calc)"), ("c", "env & calc"), ("d", "-env")] {
        lab.file(&format!("ws/{project}/requirements.txt"), "");
        lab.file(&format!("ws/{project}/{env}/pyvenv.cfg"), "version = 3");
    }
    let r = lab.scan();
    let command = |p| finding(project(&r, p), "python.venv").rebuild.as_deref();
    assert_eq!(command("a"), Some("python -m venv my-env && pip install -r requirements.txt"));
    assert_eq!([command("b"), command("c"), command("d")], [None; 3]);

    for name in ["Pixel_7", "x;calc", "x`calc`"] {
        lab.file(&format!("home/.android/avd/{name}.avd/disk.img"), "x");
    }
    let found = caches::scan_caches(&lab.env, RuleSet::builtin(), 0, &AtomicBool::new(false));
    let commands: Vec<_> = found.iter().filter(|f| f.rule == "android-avd").filter_map(|f| f.official.as_deref()).collect();
    assert_eq!(commands, ["avdmanager delete avd -n Pixel_7"]);
}

#[test]
fn a_repository_that_lost_its_index_is_not_trusted() {
    let lab = Lab::new();
    for name in ["ws/new", "ws/lost"] {
        lab.node_app(name);
        lab.git(name, &["init", "-q"]);
    }
    lab.git("ws/lost", &["add", "-A"]);
    lab.git("ws/lost", &["commit", "-q", "-m", "all of it"]);
    fs::remove_file(lab.ws().join("lost/.git/index")).unwrap();
    let r = lab.scan();
    let f = finding(project(&r, "lost"), "node.modules");
    assert!(matches!(f.reasons[..], [Reason::GitUnreadable { .. }]), "{f:#?}");
    // Nothing was ever added here, so having no index is normal.
    assert_eq!(finding(project(&r, "new"), "node.modules").safety, Safety::Safe);
}

/// macOS keeps the letters of a name as they were typed, while git records them in composed form.
#[test]
fn tracked_files_are_recognised_whatever_form_the_letters_take() {
    let lab = Lab::new();
    lab.node_app("ws/repo/cafe\u{301}");
    lab.node_app("ws/repo/\u{c7}izim");
    lab.git("ws/repo", &["init", "-q"]);
    lab.git("ws/repo", &["add", "-A"]);
    if cfg!(any(windows, target_os = "macos")) {
        // The same folder for these systems; git still has the old name.
        fs::rename(lab.ws().join("repo/\u{c7}izim"), lab.ws().join("repo/\u{e7}izim")).unwrap();
    }
    let r = lab.scan();
    let all: Vec<_> = r.projects.iter().flat_map(|p| &p.findings).collect();
    assert!(all.len() == 2 && all.iter().all(|f| f.safety == Safety::Protected), "{all:#?}");
}

/// Windows drops a dot at the end, so `web.` would be read as its neighbour `web`, but under a path git does not know.
#[cfg(windows)]
#[test]
fn a_name_that_windows_reads_as_another_folder_is_skipped() {
    let lab = Lab::new();
    lab.node_app("ws/repo/web");
    lab.git("ws/repo", &["init", "-q"]);
    lab.git("ws/repo", &["add", "-A"]);
    let twin = format!(r"\\?\{}\repo\web.", lab.ws().display());
    fs::create_dir(&twin).unwrap();
    let r = lab.scan();
    lab.clean(&r, Mode::Permanent);
    fs::remove_dir(&twin).unwrap();
    assert!(lab.ws().join("repo/web/node_modules/a/index.js").exists(), "{r:#?}");
    assert_eq!(r.dirs_denied, 1);
}

/// The interface cannot show such a name, and the report must still reach it.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_text_is_skipped() {
    use std::os::unix::ffi::OsStrExt;
    let lab = Lab::new();
    lab.node_app("ws/web");
    lab.node_app("ws/x");
    fs::rename(lab.ws().join("x"), lab.ws().join(std::ffi::OsStr::from_bytes(b"caf\xe9"))).unwrap();
    let r = lab.scan();
    assert_eq!((rules_found(&r), r.dirs_denied), (vec!["node.modules"], 1));
    serde_json::to_string(&r).unwrap();
}

#[cfg(unix)]
#[test]
fn an_environment_with_an_unreadable_folder_is_protected() {
    use std::os::unix::fs::PermissionsExt;
    let lab = Lab::new();
    lab.file("ws/a/requirements.txt", "");
    lab.file("ws/a/.venv/pyvenv.cfg", "version = 3");
    lab.file("ws/a/.venv/bin/shop/manage.py", "source");
    let bin = lab.ws().join("a/.venv/bin");
    let mode = |m| fs::set_permissions(&bin, fs::Permissions::from_mode(m)).unwrap();
    mode(0);
    let readable = fs::read_dir(&bin).is_ok();
    let r = lab.scan();
    mode(0o755);
    // The administrator can read everything; the folder inside is then found the normal way.
    let path = if readable { "bin/shop" } else { "bin" };
    let f = finding(project(&r, "a"), "python.venv");
    assert_eq!((f.safety, &f.reasons[..]), (Safety::Protected, &[Reason::ForeignFiles { path: path.into() }][..]));
}

/// Old tools write the cache in the system's own encoding, so the source path may not be valid text.
#[test]
fn a_cmake_folder_whose_source_cannot_be_read_is_not_a_target() {
    let lab = Lab::new();
    let cache = lab.file("ws/a/CMakeCache.txt", "");
    lab.file("ws/a/source/sub/CMakeLists.txt", "");
    fs::write(&cache, b"CMAKE_HOME_DIRECTORY:INTERNAL=D:/\xd6zg\xfcr/a/source/sub\n").unwrap();
    assert_eq!(rules_found(&lab.scan()), Vec::<&str>::new());
}

/// A junction on Windows, which needs no administrator rights, and a symbolic link elsewhere.
fn link_dir(to: &Path, at: &Path) {
    #[cfg(windows)]
    {
        // mklink takes a forward slash in the path for an option.
        let native = |p: &Path| p.components().collect::<PathBuf>();
        let ok =
            Command::new("cmd").args(["/C", "mklink", "/J"]).arg(native(at)).arg(native(to)).output().unwrap().status.success();
        assert!(ok, "could not create the junction");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
}
