//! Measures a folder and collects signs that removing it might be a bad idea.

use crate::listing::mtime;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Default, Clone)]
pub struct Measure {
    /// Bytes freed by removing it.
    pub size: u64,
    /// Bytes that are not freed because they are also linked from outside the folder.
    pub shared: u64,
    pub files: u64,
    pub newest: u64,
    pub errors: u64,
    /// A .git at the top level means the folder is a repository itself.
    pub is_repo: bool,
    pub nested_repo: Option<PathBuf>,
    pub deliverable: Option<PathBuf>,
    pub user_data: Option<PathBuf>,
    pub secret: Option<PathBuf>,
    /// Another disk or folder mounted inside. Its contents are not measured.
    pub mount: Option<PathBuf>,
    /// Files with more than one name: (volume, file number) -> (total links, links seen, bytes).
    links: HashMap<(u64, u64), (u64, u64, u64)>,
}

impl Measure {
    fn merge(mut self, mut other: Measure) -> Measure {
        self.size += other.size;
        self.shared += other.shared;
        self.files += other.files;
        self.newest = self.newest.max(other.newest);
        self.errors += other.errors;
        self.is_repo |= other.is_repo;
        self.nested_repo = self.nested_repo.or(other.nested_repo);
        self.deliverable = self.deliverable.or(other.deliverable);
        self.user_data = self.user_data.or(other.user_data);
        self.secret = self.secret.or(other.secret);
        self.mount = self.mount.or(other.mount);
        if self.links.len() < other.links.len() {
            std::mem::swap(&mut self.links, &mut other.links);
        }
        for (key, (total, seen, size)) in other.links {
            self.links.entry(key).or_insert((total, 0, size)).1 += seen;
        }
        self
    }

    /// Files with all their names inside this folder count once; those with a name outside free nothing.
    fn settle_links(mut self) -> Measure {
        for (_, (total, seen, size)) in self.links.drain() {
            if seen >= total {
                self.size += size;
            } else {
                self.shared += size;
            }
        }
        self
    }
}

pub fn measure(root: &Path, count_links: bool, cancel: &AtomicBool) -> Measure {
    let device = fs::symlink_metadata(root).map_or(0, |meta| device(&meta));
    let mut m = walk(root, device, count_links, cancel).settle_links();
    m.is_repo = root.join(".git").exists();
    // A folder mounted from the same disk keeps the device number; only the mount list reveals it.
    if cfg!(target_os = "linux") {
        m.mount = m.mount.or_else(|| crate::mounts::at_or_below(root));
    }
    m
}

fn walk(dir: &Path, root_device: u64, count_links: bool, cancel: &AtomicBool) -> Measure {
    let mut m = Measure::default();
    if cancel.load(Ordering::Relaxed) {
        return m;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        m.errors += 1;
        return m;
    };
    let mut subdirs = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            m.errors += 1;
            continue;
        };
        let Ok(kind) = entry.file_type() else {
            m.errors += 1;
            continue;
        };
        let name = entry.file_name();
        if name == ".git" && m.nested_repo.is_none() {
            m.nested_repo = Some(dir.to_path_buf());
        }
        if kind.is_dir() {
            if cfg!(unix) && entry.metadata().is_ok_and(|meta| device(&meta) != root_device) {
                m.mount.get_or_insert_with(|| entry.path());
                continue;
            }
            // An Xcode archive is a folder, and the dSYM files inside cannot be produced again.
            if name.to_string_lossy().ends_with(".xcarchive") {
                m.deliverable.get_or_insert_with(|| entry.path());
            }
            subdirs.push(entry.path());
            continue;
        }
        m.files += 1;
        if !kind.is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            m.errors += 1;
            continue;
        };
        m.newest = m.newest.max(mtime(&meta));
        let size = disk_size(&meta);
        match if count_links { link_info(&entry.path(), &meta) } else { None } {
            Some((key, total)) if total > 1 => m.links.entry(key).or_insert((total, 0, size)).1 += 1,
            _ => m.size += size,
        }
        note_special(&mut m, dir, &name.to_string_lossy());
    }
    subdirs.into_par_iter().map(|d| walk(&d, root_device, count_links, cancel)).reduce(Measure::default, Measure::merge).merge(m)
}

/// Files in build output that someone put there by hand or may want to keep.
fn note_special(m: &mut Measure, dir: &Path, name: &str) {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    // Packages in Android's intermediate folders are not for distribution; every build makes them again.
    let under = |folder: &str| dir.components().any(|c| c.as_os_str().eq_ignore_ascii_case(folder));
    let in_between = under("intermediates");
    let slot = match ext {
        "aab" | "apk" if in_between => return,
        // PyInstaller also writes .pkg intermediates; the installer kind only comes out of macOS.
        "pkg" if !cfg!(target_os = "macos") => return,
        "aab" | "ipa" | "msi" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "msix" | "msixbundle" | "appx" | "appxbundle" => {
            &mut m.deliverable
        }
        // Every build makes the debug APK again, but a signed release APK may be worth keeping.
        "apk" if lower.contains("release") || under("release") => &mut m.deliverable,
        // The R8/ProGuard mapping file: crash reports of a published version cannot be read without it.
        "txt" if lower == "mapping.txt" && under("mapping") => &mut m.deliverable,
        "exe" if lower.contains("setup") || lower.contains("installer") => &mut m.deliverable,
        "db" | "db3" | "sqlite" | "sqlite3" | "s3db" | "mdf" | "ldf" | "sdf" | "mdb" | "accdb" | "sav" => &mut m.user_data,
        "pem" | "key" | "keystore" | "jks" | "pfx" | "p12" => &mut m.secret,
        _ if lower == ".env" || lower.starts_with(".env.") => &mut m.secret,
        _ => return,
    };
    if slot.is_none() {
        *slot = Some(dir.join(name));
    }
}

#[cfg(unix)]
fn device(meta: &fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(meta)
}

#[cfg(not(unix))]
fn device(_: &fs::Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn disk_size(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    // For sparse files count the blocks really allocated, not the apparent size.
    meta.blocks() * 512
}

#[cfg(not(unix))]
fn disk_size(meta: &fs::Metadata) -> u64 {
    meta.len()
}

#[cfg(unix)]
fn link_info(_path: &Path, meta: &fs::Metadata) -> Option<((u64, u64), u64)> {
    use std::os::unix::fs::MetadataExt;
    Some(((meta.dev(), meta.ino()), meta.nlink()))
}

#[cfg(windows)]
fn link_info(path: &Path, _meta: &fs::Metadata) -> Option<((u64, u64), u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let file =
        fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path).ok()?;
    let info = winapi_util::file::information(&file).ok()?;
    Some(((info.volume_serial_number(), info.file_index()), info.number_of_links()))
}
