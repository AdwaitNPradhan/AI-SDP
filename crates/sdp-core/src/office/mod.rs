//! The office view rules: which characters exist, where each one is, and in which state.
//! Pure: no files, no clock, no UI. The input types are plain, so an adapter in the app fills them.

mod hue;
pub mod map;
mod scene;

pub use hue::{Hue, hue};
pub use scene::scene;

use crate::{StageKind, StageStatus};

/// Everything that the office shows for 1 project.
#[derive(Debug, Clone, PartialEq)]
pub struct OfficeInput {
    /// 6 rooms, in stage order.
    pub rooms: Vec<RoomInput>,
    /// Every run of the project, live and ended.
    pub runs: Vec<OfficeRun>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInput {
    pub stage: StageKind,
    pub status: StageStatus,
    pub score: Option<u32>,
    /// The first missing gate check, or "".
    pub needs: String,
    /// The agents of the stage. The lead is first.
    /// The agent ids in 1 room are unique.
    pub agents: Vec<AgentFace>,
    /// The first next step of the stage that needs the person.
    pub wait: Option<WaitNote>,
}

/// How 1 agent looks. `color` is the raw value of the agent file. `role` is the first sentence of its description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentFace {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub color: String,
    pub role: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfficeRun {
    pub id: String,
    pub stage: StageKind,
    pub agent: Option<String>,
    /// The chat that shows the run. None is Main.
    pub chat: Option<String>,
    /// The text of the run on its run card, for example "Research: Billing".
    pub label: String,
    pub state: Dot,
    /// A Waiting run that waits for the usage limit, not for a free place.
    pub held: bool,
    /// Unix time in milliseconds.
    pub started_at: i64,
    /// Unix time in milliseconds. Set for a run that has ended.
    pub ended_at: Option<i64>,
    pub level: Option<String>,
    pub model: Option<String>,
    pub cost_usd: Option<f64>,
    pub duration_ms: Option<u64>,
}

/// The state of 1 run: the 6 states of a run dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}

/// A next step of a stage that needs the person. `text` is the full text of the step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitNote {
    pub kind: WaitKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitKind {
    Questions,
    WebAnswers,
    Lock,
    Pass,
    Retry,
    Rescore,
    Other,
}

impl WaitKind {
    /// The fixed short text that the map draws. The map draws no other text of a step.
    pub fn label(self) -> &'static str {
        match self {
            WaitKind::Questions => "Questions",
            WaitKind::WebAnswers => "Answers to check",
            WaitKind::Lock => "Ready to lock",
            WaitKind::Pass => "Ready to pass",
            WaitKind::Retry => "Retry",
            WaitKind::Rescore => "Score again",
            WaitKind::Other => "Needs you",
        }
    }
}

/// How many people 1 room can show. The map gives `map::CAPACITY`. Each room also has 1 front spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    pub desks: usize,
    pub extra: usize,
    pub queue: usize,
}

impl Capacity {
    /// For the list view: every agent and every live run gets a person.
    pub const NO_LIMIT: Capacity = Capacity { desks: usize::MAX, extra: usize::MAX, queue: usize::MAX };
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub rooms: Vec<RoomView>,
    pub people: Vec<Person>,
    pub counts: Counts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomView {
    pub stage: StageKind,
    pub status: StageStatus,
    pub score: Option<u32>,
    pub needs: String,
    /// The "waits on you" label, when the lead cannot stand at the front.
    pub plate_note: Option<&'static str>,
    /// Runs at work that have no seat: the "+N" mark at the back wall.
    pub more_working: u32,
    /// Runs that wait past the queue spots: the "+N" mark at the door.
    pub more_queued: u32,
    /// How many of the waiting runs of the stage wait for the usage limit.
    pub held: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    /// `<stage>/<agent id>` for the character of an agent, `<stage>/run/<run id>` for the character of 1 run.
    pub id: String,
    pub stage: StageKind,
    /// True for the character of 1 run. False for the character of an agent.
    pub own_run: bool,
    pub name: String,
    pub emoji: String,
    pub role: String,
    pub hue: Hue,
    pub place: Place,
    pub state: PersonState,
    /// The fixed label of the "waits on you" note.
    pub note: Option<&'static str>,
    /// The full text of the step that waits. Only the hover card and the list show it.
    pub wait_text: Option<String>,
    /// Up to 5 run states: ended runs oldest first, then the live run.
    pub dots: Vec<Dot>,
    pub live: Option<RunInfo>,
    pub last: Option<RunInfo>,
    pub open: Open,
}

/// The facts of 1 run for the hover card and the list. A live run has no end, no duration and no cost.
#[derive(Debug, Clone, PartialEq)]
pub struct RunInfo {
    pub run_id: String,
    pub label: String,
    pub state: Dot,
    pub held: bool,
    pub level: Option<String>,
    pub model: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub duration_ms: Option<u64>,
    pub cost_usd: Option<f64>,
}

/// Where a person is. The order of the values is the order of the people of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Desk(usize),
    Extra(usize),
    Queue(usize),
    Front,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonState {
    Idle,
    Queued,
    Working,
    WaitsOnYou,
    Failed,
}

/// What a click on a person opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    Run { stage: StageKind, chat: Option<String>, run_id: String },
    Stage(StageKind),
}

/// The numbers of the top strip. They count runs and rooms, never drawn characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub working: u32,
    pub queued: u32,
    /// How many of the `queued` runs wait for the usage limit.
    pub held: u32,
    pub waiting_stages: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wait_kind_has_a_fixed_label() {
        let labels = [
            (WaitKind::Questions, "Questions"),
            (WaitKind::WebAnswers, "Answers to check"),
            (WaitKind::Lock, "Ready to lock"),
            (WaitKind::Pass, "Ready to pass"),
            (WaitKind::Retry, "Retry"),
            (WaitKind::Rescore, "Score again"),
            (WaitKind::Other, "Needs you"),
        ];
        for (kind, label) in labels {
            assert_eq!(kind.label(), label);
        }
    }
}
