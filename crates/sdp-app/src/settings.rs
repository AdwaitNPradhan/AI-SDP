//! App settings, kept outside the studio repo: `<data dir>/AI-SDP/settings.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sdp_core::{Level, ModelChoice};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub studio_repo: PathBuf,
    /// None: the agents that ship with the app. Some: a folder the person chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents_dir: Option<PathBuf>,
    pub max_parallel: usize,
    /// What a run gets when nothing else chooses its model: "auto", a level, or one model name.
    #[serde(default, deserialize_with = "default_model")]
    pub default_model: ModelChoice,
    /// The ids of the badges whose toast was shown.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub seen_badges: BTreeSet<String>,
    /// A level for one purpose, for example `chat = "deep"`. Gate runs do not use it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub purpose_levels: BTreeMap<String, Level>,
}

/// "opus" was the fixed default of the first version, so it reads as Auto. Use "deep" to get it.
fn default_model<'de, D: Deserializer<'de>>(d: D) -> Result<ModelChoice, D::Error> {
    let choice = ModelChoice::deserialize(d)?;
    Ok(if choice == ModelChoice::Exact("opus".to_string()) { ModelChoice::Auto } else { choice })
}

impl Settings {
    pub fn new(studio_repo: PathBuf) -> Settings {
        Settings {
            studio_repo,
            agents_dir: None,
            max_parallel: 4,
            default_model: ModelChoice::Auto,
            seen_badges: BTreeSet::new(),
            purpose_levels: BTreeMap::new(),
        }
    }

    /// The chosen agents folder, or the app's own copy of the bundled agents, refreshed now.
    pub fn agents(&self) -> std::io::Result<PathBuf> {
        if let Some(dir) = &self.agents_dir {
            return Ok(dir.clone());
        }
        let dir = crate::agents::default_dir();
        crate::agents::install(&dir)?;
        Ok(dir)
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
        let s = Settings::new(d.path().join("studio"));
        assert_eq!((s.max_parallel, &s.default_model, &s.agents_dir), (4, &ModelChoice::Auto, &None));
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), Some(s));
    }

    /// Settings saved before the agents shipped with the app keep their chosen folder.
    #[test]
    fn old_settings_keep_their_agents_folder() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.toml");
        let old = "studio_repo = \"/s\"\nagents_dir = \"/a\"\nmax_parallel = 4\ndefault_model = \"opus\"\n";
        std::fs::write(&path, old).unwrap();
        let s = Settings::load_from(&path).unwrap();
        assert_eq!(s.agents_dir, Some(PathBuf::from("/a")));
    }

    #[test]
    fn seen_badges_are_optional() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.toml");
        std::fs::write(&path, "studio_repo = \"/s\"\nmax_parallel = 4\n\n[purpose_levels]\nchat = \"deep\"\n").unwrap();
        let mut s = Settings::load_from(&path).unwrap();
        assert!(s.seen_badges.is_empty());
        s.seen_badges.insert("first-lock".into());
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), Some(s));
    }

    /// "opus" was the fixed default of the first version: it now means Auto.
    #[test]
    fn old_opus_default_reads_as_auto() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.toml");
        let old = "studio_repo = \"/s\"\nmax_parallel = 4\ndefault_model = \"opus\"\n";
        std::fs::write(&path, old).unwrap();
        let s = Settings::load_from(&path).unwrap();
        assert_eq!(s.default_model, ModelChoice::Auto);
        assert!(s.purpose_levels.is_empty());
        let new =
            "studio_repo = \"/s\"\nmax_parallel = 4\ndefault_model = \"fast\"\n\n[purpose_levels]\nchat = \"deep\"\n";
        std::fs::write(&path, new).unwrap();
        let s = Settings::load_from(&path).unwrap();
        assert_eq!(s.default_model, ModelChoice::Level(Level::Fast));
        assert_eq!(s.purpose_levels["chat"], Level::Deep);
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), Some(s));
    }
}
