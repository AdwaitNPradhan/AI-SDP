use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The six SDLC stages, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageKind {
    Discuss,
    FeatureLock,
    Prototype,
    PrototypeLock,
    Build,
    Ship,
}

impl StageKind {
    pub const ALL: [StageKind; 6] = [
        StageKind::Discuss,
        StageKind::FeatureLock,
        StageKind::Prototype,
        StageKind::PrototypeLock,
        StageKind::Build,
        StageKind::Ship,
    ];

    pub fn dir_name(self) -> &'static str {
        match self {
            StageKind::Discuss => "01-discuss",
            StageKind::FeatureLock => "02-feature-lock",
            StageKind::Prototype => "03-prototype",
            StageKind::PrototypeLock => "04-prototype-lock",
            StageKind::Build => "05-build",
            StageKind::Ship => "06-ship",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StageKind::Discuss => "Discuss",
            StageKind::FeatureLock => "Feature Lock",
            StageKind::Prototype => "Prototype",
            StageKind::PrototypeLock => "Prototype Lock",
            StageKind::Build => "Build",
            StageKind::Ship => "Ship & Care",
        }
    }

    /// The place in the order of the stages, from 0.
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).expect("listed in ALL")
    }

    pub fn next(self) -> Option<StageKind> {
        Self::ALL.get(self.index() + 1).copied()
    }

    pub fn prev(self) -> Option<StageKind> {
        self.index().checked_sub(1).map(|i| Self::ALL[i])
    }

    pub fn from_dir_name(s: &str) -> Option<StageKind> {
        Self::ALL.into_iter().find(|k| k.dir_name() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageStatus {
    NotStarted,
    Active,
    GatePassed,
    Locked,
    Stale,
}

/// Contents of `stages/NN-*/state.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageState {
    pub status: StageStatus,
    pub score: Option<u8>,
    pub version: u32,
    pub locked_by: Option<String>,
    pub locked_at: Option<DateTime<Utc>>,
    /// Relative path -> "sha256:<hex>" of every input used at lock time.
    #[serde(default)]
    pub input_hashes: BTreeMap<String, String>,
    /// Agent id -> CLI session id, so each (stage, agent) pair resumes one conversation.
    #[serde(default)]
    pub sessions: BTreeMap<String, String>,
    /// The latest score round failed twice, so the stored score is not current.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub score_failed: bool,
}

impl Default for StageState {
    fn default() -> Self {
        Self {
            status: StageStatus::NotStarted,
            score: None,
            version: 1,
            locked_by: None,
            locked_at: None,
            input_hashes: BTreeMap::new(),
            sessions: BTreeMap::new(),
            score_failed: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_order_and_names() {
        assert_eq!(StageKind::Discuss.dir_name(), "01-discuss");
        assert_eq!(StageKind::Ship.label(), "Ship & Care");
        assert_eq!(StageKind::Discuss.next(), Some(StageKind::FeatureLock));
        assert_eq!(StageKind::Ship.next(), None);
        assert_eq!(StageKind::FeatureLock.prev(), Some(StageKind::Discuss));
        assert_eq!(StageKind::from_dir_name("04-prototype-lock"), Some(StageKind::PrototypeLock));
        assert_eq!(StageKind::from_dir_name("07-nope"), None);
        for s in StageKind::ALL {
            assert_eq!(StageKind::from_dir_name(s.dir_name()), Some(s));
        }
    }

    #[test]
    fn stage_state_toml_round_trip() {
        let st = StageState::default();
        assert_eq!(st.status, StageStatus::NotStarted);
        assert_eq!(st.version, 1);
        let back: StageState = toml::from_str(&toml::to_string(&st).unwrap()).unwrap();
        assert_eq!(back, st);
    }
}
