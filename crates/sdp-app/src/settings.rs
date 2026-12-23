//! App settings, kept outside the studio repo: `<data dir>/AI-SDP/settings.toml`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub studio_repo: PathBuf,
    pub agents_dir: PathBuf,
    pub max_parallel: usize,
    pub default_model: String,
}

impl Settings {
    pub fn new(studio_repo: PathBuf, agents_dir: PathBuf) -> Settings {
        Settings { studio_repo, agents_dir, max_parallel: 4, default_model: "opus".to_string() }
    }

    pub fn path() -> PathBuf {
        dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("AI-SDP").join("settings.toml")
    }

    /// None on first run (or when the file cannot be read).
    pub fn load() -> Option<Settings> {
        Self::load_from(&Self::path())
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }

    pub fn load_from(path: &Path) -> Option<Settings> {
        toml::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, toml::to_string(self).map_err(std::io::Error::other)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("nested/settings.toml");
        assert_eq!(Settings::load_from(&path), None);
        let s = Settings::new(d.path().join("studio"), d.path().join("agents"));
        assert_eq!((s.max_parallel, s.default_model.as_str()), (4, "opus"));
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), Some(s));
    }
}
