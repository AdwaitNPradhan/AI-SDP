//! App settings, kept outside the studio repo: `<data dir>/AI-SDP/settings.toml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sdp_core::{Level, ModelChoice};
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use crate::shell::prefs::ShellPrefs;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Settings {
    /// Empty: no studio is chosen yet.
    #[serde(skip_serializing_if = "is_empty")]
    pub studio_repo: PathBuf,
    /// None: the agents that ship with the app. Some: a folder the person chose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agents_dir: Option<PathBuf>,
    pub max_parallel: usize,
    /// What a run gets when nothing else chooses its model: "auto", a level, or one model name.
    pub default_model: ModelChoice,
    /// A level for one purpose, for example `chat = "deep"`. Gate runs do not use it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub purpose_levels: BTreeMap<String, Level>,
    /// The keys of the app shell, at the top level of the file.
    #[serde(flatten)]
    pub prefs: ShellPrefs,
}

fn is_empty(path: &Path) -> bool {
    path.as_os_str().is_empty()
}

impl Settings {
    pub fn new(studio_repo: PathBuf) -> Settings {
        Settings {
            studio_repo,
            agents_dir: None,
            max_parallel: 4,
            default_model: ModelChoice::Auto,
            purpose_levels: BTreeMap::new(),
            prefs: ShellPrefs::default(),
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

    /// Reads key by key: a key that cannot be read gets its default. Returns the names of those keys, sorted.
    pub fn read(file: &Table) -> (Settings, Vec<String>) {
        let (prefs, mut problems) = ShellPrefs::read_lenient(file);
        let mut s = Settings { prefs: prefs.clamped(), ..Settings::new(PathBuf::new()) };
        take(file, "studio_repo", &mut s.studio_repo, &mut problems);
        take(file, "agents_dir", &mut s.agents_dir, &mut problems);
        take(file, "max_parallel", &mut s.max_parallel, &mut problems);
        take(file, "default_model", &mut s.default_model, &mut problems);
        // "opus" was the fixed default of the first version, so it reads as Auto. Use "deep" to get it.
        if s.default_model == ModelChoice::Exact("opus".to_string()) {
            s.default_model = ModelChoice::Auto;
        }
        match file.get("purpose_levels") {
            Some(Value::Table(levels)) => {
                for (purpose, level) in levels {
                    match level.clone().try_into() {
                        Ok(level) => _ = s.purpose_levels.insert(purpose.clone(), level),
                        Err(_) => problems.push(format!("purpose_levels.{purpose}")),
                    }
                }
            }
            Some(_) => problems.push("purpose_levels".into()),
            None => {}
        }
        problems.sort();
        (s, problems)
    }
}

fn take<T: DeserializeOwned>(file: &Table, key: &str, into: &mut T, problems: &mut Vec<String>) {
    match file.get(key).map(|value| value.clone().try_into()) {
        Some(Ok(value)) => *into = value,
        Some(Err(_)) => problems.push(key.into()),
        None => {}
    }
}
