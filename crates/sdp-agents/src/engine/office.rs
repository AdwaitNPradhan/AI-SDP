//! What the office view shows of 1 project.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use sdp_core::{AgentDef, Level, RunBrief, RunUsage, StageKind, StageLine, Step, active_stage};

use super::{Engine, EngineError, stage_agents};

pub type BrokenChats = Vec<(StageKind, String)>;

#[derive(Debug, Clone, PartialEq)]
pub struct OfficeData {
    /// The 6 stages, in order.
    pub rooms: Vec<OfficeRoom>,
    /// Every run of the project, live and ended.
    pub runs: Vec<RunRecord>,
    /// The chats that cannot be read, with their stage: the title, or the folder when that is damaged too.
    pub broken: BrokenChats,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfficeRoom {
    pub line: StageLine,
    /// What to do next in the stage.
    pub steps: Vec<Step>,
    /// The lead first. Each agent is there 1 time.
    pub agents: Vec<AgentDef>,
}

/// A run with the times and the numbers of its run card.
#[derive(Debug, Clone, PartialEq)]
pub struct RunRecord {
    pub brief: RunBrief,
    /// It waits for the usage limit, not for a free place.
    pub held: bool,
    /// When the app made the run. It is the same while the run waits, while it works and after its end.
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    pub level: Option<Level>,
    pub model: Option<String>,
    pub usage: Option<RunUsage>,
}

impl Engine {
    /// Reads every chat of the project: call it off the UI thread.
    pub fn office(&self, project: &str) -> Result<OfficeData, EngineError> {
        // 1 read of the runs, so the counts, the steps and the runs agree with each other.
        let (runs, broken) = self.run_records(project)?;
        let flow = self.flow_with(project, runs.iter().map(|r| r.brief.clone()).collect())?;
        let input = flow.input();
        // Today's cost is not in the office, so it is not read.
        let lines = sdp_core::summary(&input, active_stage(&flow.stages), 0.0).stages;
        let rooms = lines.into_iter().map(|line| OfficeRoom {
            steps: sdp_core::next_steps(line.stage, &input),
            agents: self.office_agents(&flow.cfg, line.stage),
            line,
        });
        Ok(OfficeData { rooms: rooms.collect(), runs, broken })
    }

    fn office_agents(&self, cfg: &sdp_core::ProjectConfig, stage: StageKind) -> Vec<AgentDef> {
        let mut seen = HashSet::new();
        let ids = stage_agents(cfg, stage).iter().map(|a| &a.agent).filter(|id| seen.insert(*id));
        // An agent with no file keeps its place.
        let unknown = |id: &String| AgentDef { id: id.clone(), name: id.clone(), ..Default::default() };
        ids.map(|id| self.library.get(id).cloned().unwrap_or_else(|| unknown(id))).collect()
    }
}

/// The time in a run id. A held run has no line in its chat, and it keeps its id when it starts.
pub(super) fn made_at(run_id: &str) -> Option<DateTime<Utc>> {
    let (secs, nanos) = uuid::Uuid::parse_str(run_id).ok()?.get_timestamp()?.to_unix();
    DateTime::from_timestamp(secs.try_into().ok()?, nanos)
}

#[cfg(test)]
mod tests {
    use super::super::lock;
    use sdp_core::{ProjectConfig, Track};

    /// Writes wait for the `io` lock. The read of the office must not.
    #[test]
    fn the_read_does_not_take_the_lock_of_the_writes() {
        let (engine, _dir, _rt) = super::super::home::tests::engine();
        engine.create_project(ProjectConfig::new("Acme", "Client", Track::Fixed)).unwrap();
        let _io = lock(&engine.io);
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = engine.clone();
        std::thread::spawn(move || tx.send(reader.office("acme").is_ok()));
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(10)), Ok(true));
    }
}
