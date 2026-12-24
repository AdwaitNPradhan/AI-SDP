//! `studio.toml`: agent switches, tunings and stage defaults that the team shares.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::store::write_atomic;
use crate::{StageKind, StoreError, Tuning, default_agents};

pub const STUDIO_FILE: &str = "studio.toml";

/// The largest `studio.toml` that `load` reads and `save` writes.
const MAX_STUDIO_FILE_BYTES: u64 = 1_048_576;
const TOO_LARGE: &str = "is larger than 1 MB.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StudioConfig {
    #[serde(default, skip_serializing_if = "AgentsSection::is_empty")]
    pub agents: AgentsSection,
    /// Key: stage dir name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stages: BTreeMap<String, StageDefaults>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AgentsSection {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tuning: BTreeMap<String, Tuning>,
}

impl AgentsSection {
    fn is_empty(&self) -> bool {
        *self == AgentsSection::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StageDefaults {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "Tuning::is_empty")]
    pub tuning: Tuning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigProblem {
    pub place: String,
    pub text: String,
}

/// `Io` shows its text as it is.
fn refuse<T>(why: &str) -> Result<T, StoreError> {
    Err(std::io::Error::other(format!("{STUDIO_FILE} {why}")).into())
}

impl StudioConfig {
    /// Reads `<studio_root>/studio.toml`. A missing file is the default config. The file can come from a
    /// teammate through git, so a link, a non-file and a file over 1 MB are refused before the read.
    pub fn load(studio_root: &Path) -> Result<StudioConfig, StoreError> {
        let path = studio_root.join(STUDIO_FILE);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(StudioConfig::default()),
            Err(e) => return Err(e.into()),
        };
        if meta.is_symlink() {
            return refuse("is a link. Make it a real file.");
        }
        if !meta.is_file() {
            return refuse("is not a file.");
        }
        if meta.len() > MAX_STUDIO_FILE_BYTES {
            return refuse(TOO_LARGE);
        }
        let text = std::fs::read_to_string(&path)?;
        toml::from_str(&text).map_err(|e| StoreError::Toml(format!("{STUDIO_FILE}: {e}")))
    }

    /// Writes the file. Removes the file when the config is the default.
    pub fn save(&self, studio_root: &Path) -> Result<(), StoreError> {
        let path = studio_root.join(STUDIO_FILE);
        if *self == StudioConfig::default() {
            return match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            };
        }
        let text = toml::to_string(self).map_err(|e| StoreError::Toml(format!("{STUDIO_FILE}: {e}")))?;
        if text.len() as u64 > MAX_STUDIO_FILE_BYTES {
            return refuse(TOO_LARGE);
        }
        write_atomic(&path, text.as_bytes())?;
        Ok(())
    }

    /// The config with every bad value dropped, and 1 problem for each dropped value.
    pub fn cleaned(&self, agent_exists: &dyn Fn(&str) -> bool) -> (StudioConfig, Vec<ConfigProblem>) {
        // The walk goes in the order of the places, so the list comes out sorted.
        let mut clean = self.clone();
        let mut problems = Vec::new();
        let mut add = |place: &str, text: String| problems.push(ConfigProblem { place: place.to_string(), text });
        let missing = |id: &str| format!("Agent `{id}` does not exist.");

        for id in clean.agents.off.iter().filter(|id| !agent_exists(id)) {
            add("agents.off", missing(id));
        }
        clean.agents.tuning.retain(|id, tuning| {
            let place = format!("agents.tuning.{id}");
            if !agent_exists(id) {
                add(&place, missing(id));
            }
            let (checked, texts) = tuning.cleaned();
            *tuning = checked;
            texts.into_iter().for_each(|text| add(&place, text));
            !tuning.is_empty()
        });
        clean.stages.retain(|key, stage| {
            if StageKind::from_dir_name(key).is_none() {
                add(&format!("stages.{key}"), "This stage does not exist.".to_string());
                return false;
            }
            for id in stage.agents.iter().filter(|id| !agent_exists(id)) {
                add(&format!("stages.{key}.agents"), missing(id));
            }
            let (checked, texts) = stage.tuning.cleaned();
            stage.tuning = checked;
            texts.into_iter().for_each(|text| add(&format!("stages.{key}.tuning"), text));
            true
        });
        (clean, problems)
    }

    pub fn is_off(&self, agent_id: &str) -> bool {
        self.agents.off.contains(agent_id)
    }

    /// `None` when missing or empty.
    pub fn agent_tuning(&self, agent_id: &str) -> Option<&Tuning> {
        self.agents.tuning.get(agent_id).filter(|tuning| !tuning.is_empty())
    }

    /// `None` when missing or empty.
    pub fn stage_tuning(&self, stage: StageKind) -> Option<&Tuning> {
        self.stages.get(stage.dir_name()).map(|s| &s.tuning).filter(|tuning| !tuning.is_empty())
    }

    /// Agents of a stage for a new project: the listed agents that exist, else `default_agents(stage)`.
    pub fn stage_agents(&self, stage: StageKind, agent_exists: &dyn Fn(&str) -> bool) -> Vec<String> {
        let listed = self.stages.get(stage.dir_name()).map(|s| s.agents.as_slice()).unwrap_or_default();
        let found: Vec<String> = listed.iter().filter(|id| agent_exists(id)).cloned().collect();
        if found.is_empty() {
            return default_agents(stage).iter().map(|id| id.to_string()).collect();
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Effort, ProjectConfig, Track};

    const EXAMPLE: &str = r#"
[agents]
off = ["sales-outbound-strategist"]

[agents.tuning.engineering-code-reviewer]
model = "deep"
effort = "high"
instructions = "Name the file and the line for each finding."
tools_off = ["WebFetch"]
max_usd = 2.0
max_minutes = 20

[stages.01-discuss]
agents = ["specialized-master-plan-architect", "product-trend-researcher"]

[stages.01-discuss.tuning]
model = "balanced"
"#;
    fn all_exist(_: &str) -> bool {
        true
    }

    #[test]
    fn example_of_the_spec_loads_and_round_trips() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(STUDIO_FILE), EXAMPLE).unwrap();
        let c = StudioConfig::load(d.path()).unwrap();
        assert!(c.is_off("sales-outbound-strategist") && !c.is_off("engineering-code-reviewer"));
        let t = c.agent_tuning("engineering-code-reviewer").unwrap();
        assert_eq!(
            (t.model.as_deref(), t.effort, t.max_usd, t.max_minutes),
            (Some("deep"), Some(Effort::High), Some(2.0), Some(20))
        );
        assert_eq!(c.stage_tuning(StageKind::Discuss).unwrap().model.as_deref(), Some("balanced"));
        assert_eq!(c.stage_tuning(StageKind::Build), None);
        assert_eq!(
            c.stage_agents(StageKind::Discuss, &all_exist),
            ["specialized-master-plan-architect", "product-trend-researcher"]
        );
        c.save(d.path()).unwrap();
        assert_eq!(StudioConfig::load(d.path()).unwrap(), c);
        assert!(c.cleaned(&all_exist).1.is_empty());
    }

    #[test]
    fn a_missing_file_is_the_default_and_the_default_writes_no_file() {
        let d = tempfile::tempdir().unwrap();
        let c = StudioConfig::load(d.path()).unwrap();
        assert_eq!(c, StudioConfig::default());
        assert!(!c.is_off("x"));
        assert_eq!(c.stage_agents(StageKind::Ship, &all_exist), default_agents(StageKind::Ship));
        std::fs::write(d.path().join(STUDIO_FILE), "[agents]\noff = [\"a\"]\n").unwrap();
        c.save(d.path()).unwrap();
        assert!(!d.path().join(STUDIO_FILE).exists());
    }

    #[test]
    fn stage_agents_skip_missing_agents_and_fall_back() {
        let mut c = StudioConfig::default();
        c.stages.insert(
            "01-discuss".into(),
            StageDefaults { agents: vec!["gone".into(), "product-manager".into()], ..Default::default() },
        );
        let exists = |id: &str| id != "gone";
        assert_eq!(c.stage_agents(StageKind::Discuss, &exists), ["product-manager"]);
        c.stages.get_mut("01-discuss").unwrap().agents = vec!["gone".into()];
        assert_eq!(c.stage_agents(StageKind::Discuss, &exists), default_agents(StageKind::Discuss));
    }

    #[test]
    fn unknown_keys_and_bad_values_do_not_fail() {
        let d = tempfile::tempdir().unwrap();
        let text = format!(
            "future_key = 1\n[agents]\noff = [\"gone\"]\n[agents.tuning.gone]\nmodel = \"deep\"\n\
             [agents.tuning.product-manager]\nmodel = \"-x\"\ninstructions = \"{}\"\n\
             [stages.99-nothing]\nagents = [\"product-manager\"]\n[stages.02-feature-lock]\nagents = [\"gone\"]\n\
             [stages.02-feature-lock.tuning]\nmax_minutes = 500\n",
            "y".repeat(4001)
        );
        std::fs::write(d.path().join(STUDIO_FILE), text).unwrap();
        let raw = StudioConfig::load(d.path()).unwrap();
        let (clean, problems) = raw.cleaned(&|id| id != "gone");
        assert_eq!(clean.agent_tuning("product-manager"), None);
        assert!(!clean.stages.contains_key("99-nothing"));
        assert_eq!(clean.stage_tuning(StageKind::FeatureLock), None);
        let texts: Vec<(&str, &str)> = problems.iter().map(|p| (p.place.as_str(), p.text.as_str())).collect();
        assert_eq!(
            texts,
            [
                ("agents.off", "Agent `gone` does not exist."),
                ("agents.tuning.gone", "Agent `gone` does not exist."),
                ("agents.tuning.product-manager", "Model name `-x` is not valid."),
                ("agents.tuning.product-manager", "Extra instructions are longer than 4,000 characters."),
                ("stages.02-feature-lock.agents", "Agent `gone` does not exist."),
                ("stages.02-feature-lock.tuning", "Time limit must be from 5 to 120 minutes."),
                ("stages.99-nothing", "This stage does not exist."),
            ]
        );
    }

    #[test]
    fn broken_toml_is_an_error_with_the_file_name() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(STUDIO_FILE), "[agents\noff = 3").unwrap();
        let err = StudioConfig::load(d.path()).unwrap_err().to_string();
        assert!(err.contains("studio.toml"), "{err}");
    }

    #[test]
    fn a_link_is_refused_and_its_target_does_not_show() {
        let d = tempfile::tempdir().unwrap();
        let secret = d.path().join("secret.txt");
        std::fs::write(&secret, "hunter2 = [").unwrap();
        std::os::unix::fs::symlink(&secret, d.path().join(STUDIO_FILE)).unwrap();
        let err = StudioConfig::load(d.path()).unwrap_err().to_string();
        assert!(!err.contains("hunter2"), "{err}");
        assert_eq!(err, "studio.toml is a link. Make it a real file.");
    }

    #[test]
    fn a_folder_is_refused() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join(STUDIO_FILE)).unwrap();
        let err = StudioConfig::load(d.path()).unwrap_err().to_string();
        assert_eq!(err, "studio.toml is not a file.");
    }

    #[test]
    fn a_file_over_1_mb_is_refused() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(STUDIO_FILE), "#".repeat(1_048_576)).unwrap();
        assert_eq!(StudioConfig::load(d.path()).unwrap(), StudioConfig::default());
        std::fs::write(d.path().join(STUDIO_FILE), "#".repeat(1_048_577)).unwrap();
        let err = StudioConfig::load(d.path()).unwrap_err().to_string();
        assert_eq!(err, "studio.toml is larger than 1 MB.");
    }

    #[test]
    fn many_tunings_save_and_a_text_over_1_mb_keeps_the_old_file() {
        let d = tempfile::tempdir().unwrap();
        let mut c = StudioConfig::default();
        for i in 0..20 {
            let tuning = Tuning { instructions: Some("y".repeat(4000)), ..Default::default() };
            c.agents.tuning.insert(format!("agent-{i}"), tuning);
        }
        c.save(d.path()).unwrap();
        assert_eq!(StudioConfig::load(d.path()).unwrap(), c);
        let old = std::fs::read(d.path().join(STUDIO_FILE)).unwrap();
        c.agents.off.insert("y".repeat(1_048_576));
        assert_eq!(c.save(d.path()).unwrap_err().to_string(), "studio.toml is larger than 1 MB.");
        assert_eq!(std::fs::read(d.path().join(STUDIO_FILE)).unwrap(), old);
    }

    #[test]
    fn save_replaces_a_link_and_keeps_its_target() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("other.txt");
        std::fs::write(&target, "keep").unwrap();
        std::os::unix::fs::symlink(&target, d.path().join(STUDIO_FILE)).unwrap();
        let mut c = StudioConfig::default();
        c.agents.off.insert("a".into());
        c.save(d.path()).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
        assert!(std::fs::symlink_metadata(d.path().join(STUDIO_FILE)).unwrap().is_file());
        assert_eq!(StudioConfig::load(d.path()).unwrap(), c);
    }

    #[test]
    fn default_agents_match_a_new_project() {
        let p = ProjectConfig::new("X", "Y", Track::Fixed);
        for stage in StageKind::ALL {
            let ids: Vec<&str> = p.agents[stage.dir_name()].iter().map(|a| a.agent.as_str()).collect();
            assert_eq!(ids, default_agents(stage));
        }
    }

    #[test]
    fn save_replaces_an_existing_file_and_leaves_no_other_file() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(STUDIO_FILE), EXAMPLE).unwrap();
        let mut c = StudioConfig::default();
        c.agents.off.insert("a".into());
        c.save(d.path()).unwrap();
        assert_eq!(StudioConfig::load(d.path()).unwrap(), c);
        let names: Vec<_> = std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, [STUDIO_FILE]);
        StudioConfig::default().save(d.path()).unwrap();
        StudioConfig::default().save(d.path()).unwrap();
    }
}
