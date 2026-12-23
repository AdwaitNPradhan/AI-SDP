//! Pure UI helpers: no GPUI types, so they test without a window.

use sdp_agents::{AgentEvent, EngineUpdate};
use sdp_core::StageStatus;

pub fn stage_mark(s: StageStatus) -> &'static str {
    match s {
        StageStatus::NotStarted => "○",
        StageStatus::Active => "◐",
        StageStatus::GatePassed => "✓",
        StageStatus::Locked => "●",
        StageStatus::Stale => "⚠",
    }
}

/// Words for the mark, so the state never depends on the symbol alone.
pub fn status_name(s: StageStatus) -> &'static str {
    match s {
        StageStatus::NotStarted => "Not started",
        StageStatus::Active => "Active",
        StageStatus::GatePassed => "Gate passed",
        StageStatus::Locked => "Locked",
        StageStatus::Stale => "Stale",
    }
}

/// Merges neighbouring text deltas of one run, so a burst of tokens costs one redraw.
pub fn coalesce(updates: Vec<EngineUpdate>) -> Vec<EngineUpdate> {
    let mut out: Vec<EngineUpdate> = Vec::with_capacity(updates.len());
    for u in updates {
        if let (
            Some(EngineUpdate::Run { run_id: last_id, event: AgentEvent::Text(acc), .. }),
            EngineUpdate::Run { run_id, event: AgentEvent::Text(t), .. },
        ) = (out.last_mut(), &u)
            && *last_id == *run_id
        {
            acc.push_str(t);
            continue;
        }
        out.push(u);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdp_agents::{AgentEvent, EngineUpdate};
    use sdp_core::{StageKind, StageStatus};

    #[test]
    fn marks_are_distinct() {
        use StageStatus::*;
        let marks: std::collections::HashSet<_> =
            [NotStarted, Active, GatePassed, Locked, Stale].into_iter().map(stage_mark).collect();
        assert_eq!(marks.len(), 5);
        assert_eq!(stage_mark(Active), "◐");
    }

    fn text(run: &str, t: &str) -> EngineUpdate {
        EngineUpdate::Run {
            project: "p".into(),
            stage: StageKind::Discuss,
            run_id: run.into(),
            event: AgentEvent::Text(t.into()),
        }
    }

    #[test]
    fn coalesce_merges_text_runs() {
        let out = coalesce(vec![text("r1", "a"), text("r1", "b"), text("r2", "c"), text("r1", "d")]);
        let got: Vec<(String, String)> = out
            .into_iter()
            .map(|u| match u {
                EngineUpdate::Run { run_id, event: AgentEvent::Text(t), .. } => (run_id, t),
                other => panic!("{other:?}"),
            })
            .collect();
        let want = [("r1", "ab"), ("r2", "c"), ("r1", "d")].map(|(r, t)| (r.to_string(), t.to_string()));
        assert_eq!(got, want);
    }

    #[test]
    fn coalesce_keeps_other_updates_in_order() {
        let out = coalesce(vec![text("r1", "a"), EngineUpdate::ProjectsChanged, text("r1", "b")]);
        assert_eq!(out.len(), 3);
    }
}
