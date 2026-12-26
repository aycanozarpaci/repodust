//! Is a disk, a network share or a `mount --bind` folder mounted inside the folder to be removed?
//!
//! Renaming a folder moves the mounted disk along with it, and deleting would then empty that disk.
//! Windows does not need this: a mount point there is a reparse point, which is never entered.

use crate::paths::is_within;
use std::path::{Path, PathBuf};

/// Returns the mount point at `path` itself or anywhere below it.
pub fn at_or_below(path: &Path) -> Option<PathBuf> {
    let list = list();
    if list.is_empty() && cfg!(any(target_os = "linux", target_os = "macos")) {
        // There is always a root, so an empty list means it could not be read. Assume the worst.
        return Some("/".into());
    }
    list.into_iter().find(|m| is_within(m, path))
}

#[cfg(target_os = "linux")]
fn list() -> Vec<PathBuf> {
    parse_mountinfo(&std::fs::read("/proc/self/mountinfo").unwrap_or_default())
}

#[cfg(target_os = "macos")]
fn list() -> Vec<PathBuf> {
    let out = std::process::Command::new("/sbin/mount").output().map(|o| o.stdout).unwrap_or_default();
    parse_mount_command(&String::from_utf8_lossy(&out))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn list() -> Vec<PathBuf> {
    Vec::new()
}

/// The fifth field is the mount point; characters such as spaces are written as `\040`.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn parse_mountinfo(text: &[u8]) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    text.split(|b| *b == b'\n')
        .filter_map(|line| line.split(|b| *b == b' ').nth(4))
        .map(|field| {
            let mut out = Vec::with_capacity(field.len());
            let mut rest = field;
            while let Some((&first, tail)) = rest.split_first() {
                let code = (first == b'\\').then(|| tail.get(..3)).flatten();
                match code.and_then(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 8).ok()) {
                    Some(byte) => {
                        out.push(byte);
                        rest = &tail[3..];
                    }
                    None => {
                        out.push(first);
                        rest = tail;
                    }
                }
            }
            PathBuf::from(std::ffi::OsString::from_vec(out))
        })
        .collect()
}

/// Line format: `/dev/disk3s1 on /Volumes/Backup Disk (apfs, local, journaled)`
#[cfg(any(target_os = "macos", test))]
fn parse_mount_command(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(|l| {
            let (_, rest) = l.split_once(" on ")?;
            Some(PathBuf::from(rest.rsplit_once(" (").map_or(rest, |(path, _)| path)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn linux_mount_list_is_read() {
        let text = b"22 1 8:1 / / rw - ext4 /dev/sda1 rw\n35 22 0:40 /x /home/a/web/node_modules/caf\\303\\251\\040disk rw - ext4 /dev/sda1 rw\n";
        assert_eq!(parse_mountinfo(text), [PathBuf::from("/"), PathBuf::from("/home/a/web/node_modules/café disk")]);
    }

    #[test]
    fn macos_mount_list_is_read() {
        let text = "/dev/disk3s1s1 on / (apfs, sealed, local, read-only)\n//a@nas/store on /Users/a/web/node_modules/remote store (smbfs, nodev)\n";
        assert_eq!(parse_mount_command(text), [PathBuf::from("/"), PathBuf::from("/Users/a/web/node_modules/remote store")]);
    }
}
