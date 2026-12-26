//! Asks how much space Docker takes. Nothing is deleted here, only the official command is shown.

use serde::{Deserialize, Serialize};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DockerUsage {
    pub kind: DockerKind,
    pub total: u64,
    pub reclaimable: u64,
    /// Volumes may hold databases, so no command is suggested for them.
    pub command: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DockerKind {
    Images,
    Containers,
    Volumes,
    BuildCache,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Row {
    r#type: String,
    size: String,
    reclaimable: String,
}

/// `None` when Docker is not installed, not running, or does not answer in time.
pub fn usage() -> Option<Vec<DockerUsage>> {
    let mut cmd = Command::new("docker");
    cmd.args(["system", "df", "--format", "{{json .}}"]).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(cmd.output()));
    let output = rx.recv_timeout(Duration::from_secs(20)).ok()?.ok()?;
    output.status.success().then(|| parse(&String::from_utf8_lossy(&output.stdout)))
}

fn parse(text: &str) -> Vec<DockerUsage> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Row>(l).ok())
        .filter_map(|r| {
            let (kind, command) = match r.r#type.as_str() {
                "Images" => (DockerKind::Images, Some("docker image prune -a")),
                "Containers" => (DockerKind::Containers, Some("docker container prune")),
                "Local Volumes" => (DockerKind::Volumes, None),
                "Build Cache" => (DockerKind::BuildCache, Some("docker builder prune")),
                _ => return None,
            };
            Some(DockerUsage { kind, command, total: bytes(&r.size)?, reclaimable: bytes(&r.reclaimable)? })
        })
        .collect()
}

/// `12.3GB (45%)` -> bytes. Docker uses decimal units.
fn bytes(s: &str) -> Option<u64> {
    let s = s.split_whitespace().next()?;
    let split = s.find(|c: char| c.is_ascii_alphabetic())?;
    let value: f64 = s[..split].parse().ok()?;
    let unit = match &s[split..] {
        "B" => 1.0,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((value * unit) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_output_is_read() {
        let out = parse(concat!(
            r#"{"Active":"2","Reclaimable":"1.5GB (75%)","Size":"2GB","TotalCount":"9","Type":"Images"}"#,
            "\n",
            r#"{"Active":"1","Reclaimable":"0B (0%)","Size":"12kB","TotalCount":"1","Type":"Local Volumes"}"#,
            "\n",
            "broken line\n",
        ));
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].total, out[0].reclaimable), (2_000_000_000, 1_500_000_000));
        assert_eq!((out[1].kind, out[1].command), (DockerKind::Volumes, None));
    }
}
