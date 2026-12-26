//! The last line of defence: places that are never removed, whatever a rule says.

use crate::paths::{Env, Os, is_within, simplify};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The path does not exist or is not a folder.
    Missing,
    /// A symbolic link or junction.
    Link,
    /// A disk root, or a folder directly below one.
    TooShallow,
    /// A folder of the operating system.
    System,
    /// The home folder, a personal folder such as Documents, or a folder that contains one of them.
    Personal,
    /// The running RepoDust lives in this folder.
    Running,
}

fn system_dirs(env: &Env) -> Vec<PathBuf> {
    match env.os {
        Os::Windows => {
            let mut out: Vec<PathBuf> = ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"]
                .iter()
                .filter_map(|v| env.var(v).map(PathBuf::from))
                .collect();
            out.extend([r"C:\Windows", r"C:\Program Files", r"C:\Program Files (x86)", r"C:\ProgramData"].map(PathBuf::from));
            out
        }
        Os::Macos => {
            ["/System", "/Library", "/Applications", "/usr", "/bin", "/sbin", "/etc", "/opt", "/private/etc", "/private/var/db"]
                .map(PathBuf::from)
                .to_vec()
        }
        Os::Linux => [
            "/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/etc", "/boot", "/proc", "/sys", "/dev", "/var/lib", "/opt",
            "/snap", "/nix",
        ]
        .map(PathBuf::from)
        .to_vec(),
    }
}

/// These cannot be removed themselves, but a cache below them can.
fn personal_dirs(env: &Env) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [
        "Desktop",
        "Documents",
        "Downloads",
        "Pictures",
        "Music",
        "Videos",
        "Movies",
        "OneDrive",
        "Library",
        "Library/Caches",
        "Library/Application Support",
        "Library/Developer",
        "Library/Developer/Xcode",
        "AppData",
        "AppData/Local",
        "AppData/Roaming",
        "AppData/LocalLow",
        ".config",
        ".local",
        ".local/share",
        ".cache",
        ".ssh",
        ".gnupg",
        ".aws",
        ".kube",
        ".docker",
        ".cargo",
        ".cargo/bin",
        ".rustup",
        ".rustup/toolchains",
        ".gradle",
        ".m2",
        ".npm",
        ".nuget",
        ".android",
        "go",
        "go/bin",
        "go/src",
    ]
    .iter()
    .map(|p| env.home.join(p))
    .collect();
    out.extend([env.home.clone(), env.local(), env.roaming(), env.cache(), env.config(), env.data()]);
    out
}

/// Folders of the operating system that the scanner never enters.
pub fn is_system(path: &Path, env: &Env) -> bool {
    system_dirs(env).iter().any(|s| is_within(path, s))
}

/// May this location be removed? The real path, with links resolved, is checked as well.
pub fn check(path: &Path, env: &Env) -> Result<(), Refusal> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| Refusal::Missing)?;
    if meta.file_type().is_symlink() {
        return Err(Refusal::Link);
    }
    if !meta.is_dir() || !path.is_absolute() {
        return Err(Refusal::Missing);
    }
    let real = simplify(std::fs::canonicalize(path).map_err(|_| Refusal::Missing)?);
    for p in [path, real.as_path()] {
        // The root plus at least two parts: C:\a\b, /a/b
        if p.components().filter(|c| matches!(c, std::path::Component::Normal(_))).count() < 2 {
            return Err(Refusal::TooShallow);
        }
        if is_system(p, env) {
            return Err(Refusal::System);
        }
        if personal_dirs(env).iter().any(|d| is_within(d, p)) {
            return Err(Refusal::Personal);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && is_within(&simplify(exe), &real)
    {
        return Err(Refusal::Running);
    }
    Ok(())
}
