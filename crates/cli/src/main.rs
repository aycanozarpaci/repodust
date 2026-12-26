//! `repodust`: the same core, for the terminal and for scripts.

use clap::{Args, Parser, Subcommand};
use repodust_core::clean::{Job, Mode, Status, clean};
use repodust_core::history;
use repodust_core::paths::{Env, suggested_roots, whole_computer};
use repodust_core::rules::RuleSet;
use repodust_core::scan::{ScanOptions, scan};
use repodust_core::{Finding, Project, Safety, ScanReport, Text, caches, now_secs};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

#[derive(Parser)]
#[command(name = "repodust", version, about = "Find and safely remove regenerable developer artifacts")]
struct Cli {
    /// Output language: tr or en (default: system language)
    #[arg(long, global = true, value_parser = ["tr", "en"])]
    lang: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List what could be removed. Never deletes anything.
    Scan {
        #[command(flatten)]
        filter: Filter,
        /// Print the full report as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove folders marked safe. Items that need a look are never touched.
    Clean {
        #[command(flatten)]
        filter: Filter,
        /// Delete immediately instead of moving to the trash
        #[arg(long)]
        permanent: bool,
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
    },
    /// List machine-wide developer caches. Never deletes anything.
    Caches {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Args)]
struct Filter {
    /// Folders to scan (default: known project folders on this computer)
    paths: Vec<PathBuf>,
    /// Scan every fixed drive
    #[arg(long, conflicts_with = "paths")]
    all: bool,
    /// Only projects untouched for this long, e.g. 30d, 8w, 6m, 1y
    #[arg(long, value_parser = parse_age)]
    older_than: Option<u64>,
    /// Hide anything smaller, e.g. 500KB, 10MB
    #[arg(long, value_parser = parse_size, default_value = "1MB")]
    min_size: u64,
    /// Skip a folder; can be repeated
    #[arg(long)]
    exclude: Vec<PathBuf>,
}

fn parse_age(s: &str) -> Result<u64, String> {
    let (number, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()));
    let n: u64 = number.parse().map_err(|_| "expected something like 30d".to_string())?;
    let days = match unit {
        "" | "d" | "g" => 1,
        "w" | "h" => 7,
        "m" | "a" => 30,
        "y" => 365,
        _ => return Err("unit must be d, w, m or y".into()),
    };
    Ok(n * days * 86_400)
}

fn parse_size(s: &str) -> Result<u64, String> {
    let upper = s.trim().to_ascii_uppercase();
    let (number, unit) = upper.split_at(upper.find(|c: char| !c.is_ascii_digit()).unwrap_or(upper.len()));
    let n: u64 = number.parse().map_err(|_| "expected something like 10MB".to_string())?;
    let factor = match unit.trim() {
        "" | "B" => 1,
        "K" | "KB" => 1 << 10,
        "M" | "MB" => 1 << 20,
        "G" | "GB" => 1 << 30,
        _ => return Err("unit must be KB, MB or GB".into()),
    };
    Ok(n * factor)
}

#[derive(Clone, Copy)]
struct Lang {
    tr: bool,
}

impl Lang {
    fn pick<'a>(self, tr: &'a str, en: &'a str) -> &'a str {
        if self.tr { tr } else { en }
    }

    fn text(self, t: &Text) -> &str {
        self.pick(&t.tr, &t.en)
    }

    fn size(self, bytes: u64) -> String {
        const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
        let mut v = bytes as f64;
        let mut u = 0;
        while v >= 1024.0 && u < UNITS.len() - 1 {
            v /= 1024.0;
            u += 1;
        }
        let s = if u == 0 || v >= 100.0 { format!("{v:.0}") } else { format!("{v:.1}") };
        format!("{} {}", if self.tr { s.replace('.', ",") } else { s }, UNITS[u])
    }

    fn age(self, last: Option<u64>) -> String {
        let Some(last) = last else { return self.pick("tarih yok", "no date").into() };
        let days = now_secs().saturating_sub(last) / 86_400;
        match days {
            0 => self.pick("bugün", "today").into(),
            1..=59 => format!("{days} {}", self.pick("gün önce", "days ago")),
            60..=729 => format!("{} {}", days / 30, self.pick("ay önce", "months ago")),
            _ => format!("{} {}", days / 365, self.pick("yıl önce", "years ago")),
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let system = sys_locale::get_locale().unwrap_or_default();
    let lang = Lang { tr: cli.lang.as_deref().unwrap_or(&system).starts_with("tr") };
    let Some(env) = Env::current() else {
        eprintln!("{}", lang.pick("Ev klasörü bulunamadı.", "Could not find your home folder."));
        return ExitCode::FAILURE;
    };
    match cli.command {
        Command::Scan { filter, json } => {
            let Some(report) = run_scan(&filter, &env, lang, json) else { return ExitCode::FAILURE };
            if json {
                return print_json(&report);
            }
            print_report(&report, lang);
        }
        Command::Caches { json } => {
            let found = caches::scan_caches(&env, RuleSet::builtin(), 1 << 20, &AtomicBool::new(false));
            if json {
                return print_json(&found);
            }
            print_caches(&found, lang);
        }
        Command::Clean { filter, permanent, yes } => return run_clean(&filter, permanent, yes, &env, lang),
    }
    ExitCode::SUCCESS
}

fn print_json(value: &impl serde::Serialize) -> ExitCode {
    // When the output goes to a command that closes early, such as `| head`, stop quietly instead of panicking.
    match serde_json::to_writer_pretty(std::io::stdout().lock(), value) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn run_scan(filter: &Filter, env: &Env, lang: Lang, quiet: bool) -> Option<ScanReport> {
    let roots = match (filter.all, filter.paths.is_empty()) {
        (true, _) => whole_computer(env),
        (_, false) => filter.paths.clone(),
        _ => suggested_roots(env),
    };
    if let Some(missing) = filter.paths.iter().find(|p| !p.is_dir()) {
        eprintln!("{}: {}", lang.pick("Klasör bulunamadı", "Folder not found"), missing.display());
        return None;
    }
    if roots.is_empty() {
        eprintln!(
            "{}",
            lang.pick("Taranacak klasör yok. Bir yol ver ya da --all kullan.", "Nothing to scan. Pass a path or use --all.")
        );
        return None;
    }
    let exclude = filter.exclude.iter().filter_map(|p| std::path::absolute(p).ok()).collect();
    let options = ScanOptions { roots, exclude, min_size: filter.min_size };
    let live = !quiet && std::io::stderr().is_terminal();
    let mut report = scan(&options, env, RuleSet::builtin(), &AtomicBool::new(false), &|p| {
        if live {
            eprint!("\r{} {}  {}    ", p.dirs, lang.pick("klasör", "folders"), lang.size(p.bytes));
        }
    });
    if live {
        eprint!("\r{:60}\r", "");
    }
    if let Some(age) = filter.older_than {
        let limit = now_secs().saturating_sub(age);
        // A project without a known date does not count as old.
        report.projects.retain(|p| p.last_active.is_some_and(|t| t <= limit));
    }
    Some(report)
}

fn mark(s: Safety, lang: Lang) -> &'static str {
    match s {
        Safety::Safe => lang.pick("güvenli  ", "safe     "),
        Safety::Review => lang.pick("önce bak ", "review   "),
        Safety::Protected => lang.pick("korunuyor", "protected"),
    }
}

fn print_project(p: &Project, lang: Lang, only_safe: bool) {
    println!("\n{}  ({})\n  {}", p.name, lang.age(p.last_active), p.path.display());
    for f in p.findings.iter().filter(|f| !only_safe || f.safety == Safety::Safe) {
        let title = RuleSet::builtin().rule(&f.rule).map_or(f.rule.as_str(), |r| lang.text(&r.title));
        let more = if f.targets.len() > 1 { format!(" +{}", f.targets.len() - 1) } else { String::new() };
        println!("  {:>9}  {}  {}{more}  ({title})", lang.size(f.size), mark(f.safety, lang), f.label);
    }
}

fn sum(report: &ScanReport, s: Safety) -> u64 {
    report.projects.iter().flat_map(|p| &p.findings).filter(|f| f.safety == s).map(|f| f.size).sum()
}

fn print_report(r: &ScanReport, lang: Lang) {
    for p in &r.projects {
        print_project(p, lang, false);
    }
    println!(
        "\n{}: {}   {}: {}   {}: {}",
        lang.pick("Güvenli", "Safe"),
        lang.size(sum(r, Safety::Safe)),
        lang.pick("Önce bak", "Review"),
        lang.size(sum(r, Safety::Review)),
        lang.pick("Korunuyor", "Protected"),
        lang.size(sum(r, Safety::Protected)),
    );
    println!(
        "{} {}, {:.1} {}",
        r.dirs_visited,
        lang.pick("klasör gezildi", "folders visited"),
        r.elapsed_ms as f64 / 1000.0,
        lang.pick("saniye", "seconds")
    );
}

fn print_caches(found: &[Finding], lang: Lang) {
    for f in found {
        let rule = RuleSet::builtin().caches.iter().find(|c| c.id == f.rule);
        let title = rule.map_or(f.rule.as_str(), |r| lang.text(&r.title));
        println!("{:>9}  {}  {title} {}", lang.size(f.size), mark(f.safety, lang), f.label);
        if let Some(cmd) = rule.and_then(|r| r.official_command(&f.label)) {
            println!("{:23}{cmd}", "");
        }
    }
    println!("\n{}: {}", lang.pick("Toplam", "Total"), lang.size(found.iter().map(|f| f.size).sum()));
}

fn run_clean(filter: &Filter, permanent: bool, yes: bool, env: &Env, lang: Lang) -> ExitCode {
    let Some(mut report) = run_scan(filter, env, lang, false) else { return ExitCode::FAILURE };
    report.projects.iter_mut().for_each(|p| p.findings.retain(|f| f.safety == Safety::Safe));
    report.projects.retain(|p| !p.findings.is_empty());
    if report.projects.is_empty() {
        println!("{}", lang.pick("Güvenle silinecek bir şey bulunamadı.", "Nothing safe to remove was found."));
        return ExitCode::SUCCESS;
    }
    for p in &report.projects {
        print_project(p, lang, true);
    }
    let total = lang.size(sum(&report, Safety::Safe));
    if !yes {
        if !std::io::stdin().is_terminal() {
            println!("\n{total}. {}", lang.pick("Silmek için --yes ekle.", "Add --yes to remove."));
            return ExitCode::SUCCESS;
        }
        let question = if permanent {
            lang.pick("kalıcı olarak silinsin mi? [e/H]", "delete permanently? [y/N]")
        } else {
            lang.pick("çöp kutusuna taşınsın mı? [e/H]", "move to trash? [y/N]")
        };
        print!("\n{total} {question} ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().read_line(&mut answer);
        if !matches!(answer.trim().to_lowercase().as_str(), "e" | "evet" | "y" | "yes") {
            println!("{}", lang.pick("Hiçbir şey silinmedi.", "Nothing was removed."));
            return ExitCode::SUCCESS;
        }
    }
    let jobs: Vec<Job> = report
        .projects
        .iter()
        .flat_map(|p| p.findings.iter().map(move |f| Job { finding: f, project: Some((p.path.as_path(), p.is_git)) }))
        .collect();
    let mode = if permanent { Mode::Permanent } else { Mode::Trash };
    let outcomes = clean(&jobs, mode, env, RuleSet::builtin(), &AtomicBool::new(false), &|_| {});
    let failed: Vec<_> = outcomes.iter().filter(|o| o.status != Status::Done).collect();
    for o in &failed {
        eprintln!("{:?}  {}  {}", o.status, o.path.display(), o.detail.as_deref().unwrap_or(""));
    }
    let failed = failed.len();
    let entry = history::Entry::new(mode, outcomes);
    let done = if permanent { lang.pick("silindi", "removed") } else { lang.pick("çöp kutusuna taşındı", "moved to trash") };
    println!("\n{} {done}", lang.size(entry.freed));
    if entry.touched_disk()
        && let Some(file) = history::default_file()
        && let Err(e) = history::append(&file, &entry)
    {
        eprintln!("{}: {e}", lang.pick("Geçmişe yazılamadı", "Could not write history"));
    }
    if failed > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
