//! The agent files ship inside the app and are written to its data folder on each start.

use std::path::{Path, PathBuf};

// `(file name, text)` of every agent in the repo's `.claude/agents`, sorted by name.
include!(concat!(env!("OUT_DIR"), "/bundled_agents.rs"));

/// `<data dir>/AI-SDP/agents`: the app's own copy of the bundled agents.
pub fn default_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("AI-SDP").join("agents")
}

/// Writes each bundled agent whose file is missing or different. Other files in `dir` stay.
pub fn install(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in BUNDLED {
        let path = dir.join(name);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(*text) {
            std::fs::write(&path, text)?;
        }
    }
    Ok(())
}

/// Why the engine cannot use the agents of a folder. Reads every file: call it off the UI thread.
pub fn check_folder(dir: &Path) -> Result<(), String> {
    if let Some(why) = crate::shell::checks::refusal(dir) {
        return Err(why);
    }
    match sdp_core::AgentLibrary::load(dir) {
        Ok(agents) if agents.is_empty() => Err("This folder has no agent files.".to_string()),
        Ok(_) => Ok(()),
        Err(e) => Err(format!("This folder cannot be used. {e}. Correct it, or choose another folder.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_agents_install_and_load() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("agents");
        install(&dir).unwrap();
        assert!(BUNDLED.len() > 200, "{}", BUNDLED.len());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), BUNDLED.len());
        let lib = sdp_core::AgentLibrary::load(&dir).unwrap();
        assert_eq!(lib.len(), BUNDLED.len());
        assert!(lib.get("specialized-master-plan-architect").is_some());
    }

    #[test]
    fn install_restores_bundled_files_and_keeps_others() {
        let d = tempfile::tempdir().unwrap();
        install(d.path()).unwrap();
        let (name, text) = BUNDLED[0];
        std::fs::write(d.path().join(name), "changed").unwrap();
        std::fs::write(d.path().join("my-own-agent.md"), "mine").unwrap();
        install(d.path()).unwrap();
        assert_eq!(std::fs::read_to_string(d.path().join(name)).unwrap(), text);
        assert_eq!(std::fs::read_to_string(d.path().join("my-own-agent.md")).unwrap(), "mine");
    }
}
