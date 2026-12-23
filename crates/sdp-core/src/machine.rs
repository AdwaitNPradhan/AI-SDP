use std::collections::BTreeMap;

use chrono::{DateTime, Utc};

use crate::{StageKind, StageState, StageStatus};

/// A person's or the engine's request to change one stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageAction {
    Start,
    GateResult { passed: bool, score: Option<u8> },
    Lock { by: String, at: DateTime<Utc>, input_hashes: BTreeMap<String, String> },
    Reopen { by: String },
    MarkStale,
}

impl StageAction {
    fn name(&self) -> &'static str {
        match self {
            StageAction::Start => "start",
            StageAction::GateResult { .. } => "gate_result",
            StageAction::Lock { .. } => "lock",
            StageAction::Reopen { .. } => "reopen",
            StageAction::MarkStale => "mark_stale",
        }
    }
}

/// Project-wide facts a single stage's transition depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MachineCtx {
    pub feature_lock_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("cannot {action} a stage that is {from:?}")]
    NotAllowed { from: StageStatus, action: &'static str },
    #[error("Feature Lock is locked: scope changes now go through change requests")]
    ReopenAfterFeatureLock,
}

/// Applies one action. Agents only ever produce `GateResult`; `Lock` and `Reopen` come from a person.
pub fn apply(state: &StageState, action: StageAction, ctx: &MachineCtx) -> Result<StageState, Refusal> {
    use StageStatus::*;
    let refuse = Refusal::NotAllowed { from: state.status, action: action.name() };
    let mut next = state.clone();
    match (state.status, action) {
        (NotStarted | Stale, StageAction::Start) => next.status = Active,
        (Active | GatePassed, StageAction::GateResult { passed, score }) => {
            next.status = if passed { GatePassed } else { Active };
            next.score = score;
        }
        (GatePassed, StageAction::Lock { by, at, input_hashes }) => {
            next.status = Locked;
            next.locked_by = Some(by);
            next.locked_at = Some(at);
            next.input_hashes = input_hashes;
        }
        (Locked, StageAction::Reopen { .. }) => {
            if ctx.feature_lock_locked {
                return Err(Refusal::ReopenAfterFeatureLock);
            }
            next.status = Active;
            next.version += 1;
            next.locked_by = None;
            next.locked_at = None;
            next.input_hashes.clear();
        }
        (Active | GatePassed | Locked | Stale, StageAction::MarkStale) => next.status = Stale,
        _ => return Err(refuse),
    }
    Ok(next)
}

/// Later stages that have started and so must redo work after `reopened` changes.
pub fn stages_to_mark_stale(reopened: StageKind, states: &BTreeMap<StageKind, StageState>) -> Vec<StageKind> {
    states
        .iter()
        .filter(|(kind, s)| **kind > reopened && s.status != StageStatus::NotStarted)
        .map(|(kind, _)| *kind)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StageKind, StageState, StageStatus};
    use chrono::Utc;
    use std::collections::BTreeMap;

    fn ctx(feature_lock_locked: bool) -> MachineCtx {
        MachineCtx { feature_lock_locked }
    }
    fn st(status: StageStatus) -> StageState {
        StageState { status, ..Default::default() }
    }
    fn lock(by: &str) -> StageAction {
        let mut h = BTreeMap::new();
        h.insert("inputs/plan.md".to_string(), "sha256:00".to_string());
        StageAction::Lock { by: by.into(), at: Utc::now(), input_hashes: h }
    }
    fn gate_passed() -> StageState {
        st(StageStatus::GatePassed)
    }
    fn reopen() -> StageAction {
        StageAction::Reopen { by: "owner".into() }
    }

    #[test]
    fn start_from_not_started_and_stale() {
        for from in [StageStatus::NotStarted, StageStatus::Stale] {
            assert_eq!(apply(&st(from), StageAction::Start, &ctx(false)).unwrap().status, StageStatus::Active);
        }
        for from in [StageStatus::Active, StageStatus::GatePassed, StageStatus::Locked] {
            assert_eq!(
                apply(&st(from), StageAction::Start, &ctx(false)),
                Err(Refusal::NotAllowed { from, action: "start" })
            );
        }
    }

    #[test]
    fn gate_result_moves_between_active_and_gate_passed() {
        let r = apply(&st(StageStatus::Active), StageAction::GateResult { passed: true, score: Some(86) }, &ctx(false))
            .unwrap();
        assert_eq!((r.status, r.score), (StageStatus::GatePassed, Some(86)));
        let r = apply(&r, StageAction::GateResult { passed: true, score: Some(90) }, &ctx(false)).unwrap();
        assert_eq!((r.status, r.score), (StageStatus::GatePassed, Some(90)));
        for from in [StageStatus::NotStarted, StageStatus::Locked, StageStatus::Stale] {
            assert_eq!(
                apply(&st(from), StageAction::GateResult { passed: true, score: None }, &ctx(false)),
                Err(Refusal::NotAllowed { from, action: "gate_result" })
            );
        }
    }

    #[test]
    fn failed_gate_returns_to_active_and_keeps_score() {
        let r = apply(&gate_passed(), StageAction::GateResult { passed: false, score: Some(70) }, &ctx(false)).unwrap();
        assert_eq!((r.status, r.score), (StageStatus::Active, Some(70)));
    }

    #[test]
    fn lock_requires_gate_passed() {
        assert!(matches!(
            apply(&st(StageStatus::Active), lock("owner"), &ctx(false)),
            Err(Refusal::NotAllowed { from: StageStatus::Active, action: "lock" })
        ));
        let l = apply(&gate_passed(), lock("owner"), &ctx(false)).unwrap();
        assert_eq!(l.status, StageStatus::Locked);
        assert_eq!(l.locked_by.as_deref(), Some("owner"));
        assert!(l.locked_at.is_some());
        assert_eq!(l.input_hashes.len(), 1);
        assert_eq!(l.version, 1);
    }

    #[test]
    fn reopen_bumps_version_and_clears_lock() {
        let locked = apply(&gate_passed(), lock("owner"), &ctx(false)).unwrap();
        let r = apply(&locked, reopen(), &ctx(false)).unwrap();
        assert_eq!((r.status, r.version, r.locked_by.clone(), r.locked_at), (StageStatus::Active, 2, None, None));
        assert!(r.input_hashes.is_empty());
    }

    #[test]
    fn reopen_refused_after_feature_lock() {
        let locked = apply(&gate_passed(), lock("owner"), &ctx(false)).unwrap();
        assert_eq!(apply(&locked, reopen(), &ctx(true)), Err(Refusal::ReopenAfterFeatureLock));
        assert_eq!(
            apply(&st(StageStatus::Active), reopen(), &ctx(false)),
            Err(Refusal::NotAllowed { from: StageStatus::Active, action: "reopen" })
        );
    }

    #[test]
    fn mark_stale_from_started_states() {
        for from in [StageStatus::Active, StageStatus::GatePassed, StageStatus::Locked, StageStatus::Stale] {
            assert_eq!(apply(&st(from), StageAction::MarkStale, &ctx(false)).unwrap().status, StageStatus::Stale);
        }
    }

    #[test]
    fn not_started_cannot_go_stale() {
        assert_eq!(
            apply(&st(StageStatus::NotStarted), StageAction::MarkStale, &ctx(false)),
            Err(Refusal::NotAllowed { from: StageStatus::NotStarted, action: "mark_stale" })
        );
    }

    #[test]
    fn stale_marks_only_started_later_stages() {
        let mut states = BTreeMap::new();
        states.insert(StageKind::Discuss, st(StageStatus::Active));
        states.insert(StageKind::FeatureLock, st(StageStatus::Active));
        states.insert(StageKind::Prototype, st(StageStatus::NotStarted));
        assert_eq!(stages_to_mark_stale(StageKind::Discuss, &states), vec![StageKind::FeatureLock]);
        assert!(stages_to_mark_stale(StageKind::FeatureLock, &states).is_empty());
    }
}
