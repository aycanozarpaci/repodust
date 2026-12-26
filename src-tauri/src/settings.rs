//! User settings. If the file is damaged or missing, the defaults are used.

use repodust_core::clean::Mode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// `tr`, `en`, or empty for the system language.
    pub language: Option<String>,
    /// `light`, `dark`, or empty for the system theme.
    pub theme: Option<String>,
    pub whole_computer: bool,
    pub roots: Vec<PathBuf>,
    pub exclude: Vec<PathBuf>,
    pub mode: Mode,
    /// Projects untouched for this many days are selected automatically.
    pub age_days: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: None,
            theme: None,
            whole_computer: false,
            roots: Vec::new(),
            exclude: Vec::new(),
            mode: Mode::Trash,
            age_days: 30,
        }
    }
}

impl Settings {
    pub fn load(file: &Path) -> Settings {
        fs::read_to_string(file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Written to a side file first, so a power cut cannot damage the old settings.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)
    }
}
