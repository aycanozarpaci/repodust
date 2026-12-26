//! Paths that depend on the operating system, and helpers to compare paths.

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

impl Os {
    pub const fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        }
    }
}

/// Home folder and environment variables. Not read directly, so that tests can supply a fake home.
#[derive(Debug, Clone)]
pub struct Env {
    pub os: Os,
    pub home: PathBuf,
    pub vars: HashMap<String, String>,
}

impl Env {
    pub fn current() -> Option<Env> {
        Some(Env {
            os: Os::current(),
            home: dirs::home_dir()?,
            vars: std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect(),
        })
    }

    pub fn var(&self, name: &str) -> Option<&str> {
        let found = if self.os == Os::Windows {
            self.vars.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v)
        } else {
            self.vars.get(name)
        };
        found.map(String::as_str).filter(|v| !v.trim().is_empty())
    }

    fn var_dir(&self, name: &str, fallback: &str) -> PathBuf {
        self.var(name).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| self.home.join(fallback))
    }

    pub fn local(&self) -> PathBuf {
        self.var_dir("LOCALAPPDATA", "AppData/Local")
    }

    pub fn roaming(&self) -> PathBuf {
        self.var_dir("APPDATA", "AppData/Roaming")
    }

    pub fn cache(&self) -> PathBuf {
        match self.os {
            Os::Windows => self.local(),
            Os::Macos => self.home.join("Library/Caches"),
            Os::Linux => self.var_dir("XDG_CACHE_HOME", ".cache"),
        }
    }

    pub fn config(&self) -> PathBuf {
        self.var_dir("XDG_CONFIG_HOME", ".config")
    }

    pub fn data(&self) -> PathBuf {
        self.var_dir("XDG_DATA_HOME", ".local/share")
    }
}

/// Drops the Windows `\\?\` prefix where it is not needed, so that paths look plain to the user.
pub fn simplify(path: PathBuf) -> PathBuf {
    if cfg!(windows)
        && let Some(s) = path.to_str()
    {
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path
}

fn normal_parts(path: &Path) -> Vec<String> {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .map(|c| {
            let s = c.as_os_str().to_string_lossy();
            // Windows and macOS file systems ignore letter case.
            if cfg!(any(windows, target_os = "macos")) { s.to_lowercase() } else { s.into_owned() }
        })
        .collect()
}

/// Is `path` the same as `parent` or below it?
pub fn is_within(path: &Path, parent: &Path) -> bool {
    let (path, parent) = (normal_parts(path), normal_parts(parent));
    path.len() >= parent.len() && path[..parent.len()] == parent[..]
}

/// Where removable disks are mounted, and how deep a disk's own folder is (`/media/ali/USB` -> 4).
const VOLUME_ROOTS: &[(&str, usize)] = &[("/Volumes", 3), ("/mnt", 3), ("/run/media", 5), ("/media", 4)];

/// Is the path really deleted? Paths on an unplugged disk, an offline network share or from another
/// operating system do not count as deleted; whenever there is doubt the answer is no.
pub fn is_gone(path: &Path) -> bool {
    is_gone_with(path, VOLUME_ROOTS)
}

fn is_gone_with(path: &Path, volumes: &[(&str, usize)]) -> bool {
    // `/usr/bin` on Windows and `C:\Python` on Linux are not absolute: another system created them.
    if !path.is_absolute() || path.to_string_lossy().starts_with(r"\\") || !matches!(path.try_exists(), Ok(false)) {
        return false;
    }
    let Some(nearest) = path.ancestors().skip(1).find(|a| a.is_dir()) else { return false };
    let depth = nearest.components().count();
    if volumes.iter().any(|(root, min)| path.starts_with(root) && depth < *min) {
        return false;
    }
    // The folder of a disk that is not mounted is empty.
    std::fs::read_dir(nearest).is_ok_and(|mut entries| entries.next().is_some())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    pub mount: PathBuf,
    pub name: String,
    pub total: u64,
    pub free: u64,
}

pub fn disks() -> Vec<Disk> {
    let Ok(list) = sysinfo::Disks::new_with_refreshed_list() else { return Vec::new() };
    let mut out: Vec<Disk> = list
        .iter()
        .filter(|d| d.total_space() > 0 && !d.is_removable() && !d.is_read_only())
        .filter(|d| {
            let m = d.mount_point();
            match Os::current() {
                Os::Windows => true,
                // System volumes hold no user data.
                Os::Macos => m == Path::new("/") || (m.starts_with("/Volumes") && !m.starts_with("/Volumes/Recovery")),
                Os::Linux => !["/boot", "/snap", "/run", "/sys", "/proc", "/dev", "/var/lib"].iter().any(|p| m.starts_with(p)),
            }
        })
        .map(|d| Disk {
            mount: d.mount_point().to_path_buf(),
            name: d.name().to_string_lossy().into_owned(),
            total: d.total_space(),
            free: d.available_space(),
        })
        .collect();
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out.dedup_by(|a, b| a.mount == b.mount);
    out
}

/// The roots scanned by the "Whole computer" option.
pub fn whole_computer(env: &Env) -> Vec<PathBuf> {
    let mounts = disks().into_iter().map(|d| d.mount);
    match env.os {
        Os::Windows => mounts.collect(),
        // The root file system belongs to the operating system; projects live in the home folder and on extra disks.
        Os::Macos | Os::Linux => std::iter::once(env.home.clone())
            .chain(mounts.filter(|m| m != Path::new("/") && !is_within(&env.home, m)))
            .chain(["/var/www", "/srv"].map(PathBuf::from).into_iter().filter(|p| p.is_dir()))
            .collect(),
    }
}

/// Well-known places where developers keep projects, limited to those that exist on this computer.
pub fn suggested_roots(env: &Env) -> Vec<PathBuf> {
    const IN_HOME: &[&str] = &[
        "Projects",
        "projects",
        "Projeler",
        "projeler",
        "Developer",
        "dev",
        "Dev",
        "code",
        "Code",
        "src",
        "workspace",
        "work",
        "repos",
        "git",
        "github",
        "GitHub",
        "source/repos",
        "Documents/GitHub",
        "Documents/Projects",
        "Documents/Unreal Projects",
        "Documents/Unity Projects",
        "Unity Projects",
        "UnityProjects",
        "StudioProjects",
        "AndroidStudioProjects",
        "IdeaProjects",
        "PycharmProjects",
        "WebstormProjects",
        "PhpstormProjects",
        "RiderProjects",
        "RustroverProjects",
        "CLionProjects",
        "go/src",
        "Desktop",
        "www",
        "htdocs",
        "Sites",
    ];
    const ON_DRIVE: &[&str] = &[
        "laragon/www",
        "xampp/htdocs",
        "wamp64/www",
        "www",
        "dev",
        "code",
        "projects",
        "projeler",
        "repos",
        "git",
        "src",
        "workspace",
        "source",
        "Unity",
        "UnrealProjects",
        "Unreal Projects",
    ];
    let mut out: Vec<PathBuf> = IN_HOME.iter().map(|p| env.home.join(p)).collect();
    match env.os {
        Os::Windows => {
            for disk in disks() {
                out.extend(ON_DRIVE.iter().map(|p| disk.mount.join(p)));
            }
        }
        Os::Macos => out.push("/Applications/MAMP/htdocs".into()),
        Os::Linux => out.push("/var/www".into()),
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| p.is_dir() && std::fs::canonicalize(p).is_ok_and(|c| seen.insert(normal_parts(&c))));
    // Use one kind of separator (C:\laragon\www, not C:\laragon/www).
    out.into_iter().map(|p| p.components().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_on_an_unplugged_disk_is_not_called_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("disk/projects")).unwrap();
        std::fs::create_dir_all(root.join("not-mounted")).unwrap();
        let depth = root.components().count() + 1;
        let volumes = [(root.to_str().unwrap(), depth)];
        let gone = |p: &str| is_gone_with(&root.join(p), &volumes);
        assert!(gone("disk/deleted"));
        assert!(!gone("disk/projects"), "the folder is still there");
        assert!(!gone("unplugged/project"), "the disk has no folder");
        assert!(!gone("not-mounted/project"), "the folder of the disk is empty");
        assert!(!is_gone(Path::new(if cfg!(windows) { "/home/a/none" } else { r"C:\none\project" })));
        assert!(!is_gone(Path::new(r"\\server\share\project")));
    }
}
