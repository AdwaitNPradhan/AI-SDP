//! The text of the hover card. Pure. It holds fixed words, run facts and the text of a next step.
//! It never holds plan text or answer text.

use sdp_core::office::{Dot, Person, RunInfo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardText {
    /// The emoji and the name.
    pub title: String,
    pub role: String,
    pub lines: Vec<String>,
}

/// "10:41" in UTC.
/// Real data uses `adapter::local_clock`.
pub fn utc_clock(ms: i64) -> String {
    let minutes = ms.div_euclid(60_000).rem_euclid(24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn card_text(p: &Person, clock: fn(i64) -> String) -> CardText {
    let mut lines = Vec::new();
    if let Some(run) = &p.live {
        // A live run shows no cost and no running time: the card has no clock that ticks.
        let state = match run.state {
            Dot::Running => "Working",
            _ if run.held => "Waits for the usage limit",
            _ => "In the queue",
        };
        lines.push(state.to_string());
        lines.push(run.label.clone());
        let how: Vec<&str> = [run.level.as_deref(), run.model.as_deref()].into_iter().flatten().collect();
        if !how.is_empty() {
            lines.push(how.join(" · "));
        }
        // The app stores the time when the run came into the queue. A run that waits has not started.
        let since = if run.state == Dot::Running { "started" } else { "waits since" };
        lines.push(format!("{since} {}", clock(run.started_at)));
    } else {
        match &p.wait_text {
            Some(step) => lines.extend(["Waits on you".to_string(), step.clone()]),
            None => lines.push("Idle".to_string()),
        }
        lines.extend(p.last.as_ref().map(|run| last_line(run, clock)));
    }
    let title = format!("{} {}", p.emoji, p.name).trim().to_string();
    CardText { title, role: p.role.clone(), lines }
}

/// "Plan review · done at 10:42 · 41 s · $0.18": the label and the numbers of the run card.
fn last_line(run: &RunInfo, clock: fn(i64) -> String) -> String {
    let result = match run.state {
        Dot::Done => "done",
        Dot::Failed => "failed",
        Dot::Cancelled => "cancelled",
        Dot::Interrupted => "interrupted",
        Dot::Waiting | Dot::Running => "started",
    };
    let mut parts = vec![run.label.clone(), format!("{result} at {}", clock(run.ended_at.unwrap_or(run.started_at)))];
    if let Some(ms) = run.duration_ms {
        let secs = ms / 1000;
        parts.push(if secs < 60 { format!("{secs} s") } else { format!("{} min {} s", secs / 60, secs % 60) });
    }
    parts.extend(run.cost_usd.filter(|c| *c > 0.0).map(|c| format!("${c:.2}")));
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::super::demo;
    use super::*;
    use sdp_core::office::{Scene, map, scene};

    fn card(s: &Scene, id: &str) -> CardText {
        card_text(s.people.iter().find(|p| p.id == id).unwrap(), utc_clock)
    }

    #[test]
    fn the_clock_gives_hours_and_minutes() {
        assert_eq!(utc_clock(demo::T0), "10:41");
        assert_eq!(utc_clock(0), "00:00");
        assert_eq!(utc_clock(-60_000), "23:59");
    }

    #[test]
    fn the_card_shows_only_fixed_lines_and_run_facts() {
        let s = scene(&demo::input(), map::CAPACITY);
        let working = card(&s, "03-prototype/run/r12");
        assert_eq!(working.title, "🎨 UI Designer");
        assert_eq!(working.role, "Designs the screens.");
        assert_eq!(working.lines, ["Working", "Research: Billing", "balanced · sonnet", "started 10:43"]);

        assert_eq!(card(&s, "03-prototype/frontend-developer").lines, ["In the queue", "Chat", "waits since 10:44"]);
        assert_eq!(
            card(&s, "02-feature-lock/product-manager").lines,
            ["Waits on you", "Answer 3 questions", "Feature list · done at 10:40 · 1 min 5 s · $0.42"]
        );
        assert_eq!(card(&s, "03-prototype/ux-architect").lines, ["Idle", "Research: Login · failed at 10:38 · 9 s"]);
        assert_eq!(card(&s, "01-discuss/plan-critic").lines, ["Idle", "Plan review · done at 10:37 · 41 s · $0.18"]);
        assert_eq!(card(&s, "01-discuss/product-manager").lines, ["Idle"]);
    }

    #[test]
    fn a_live_run_shows_no_cost_and_no_running_time() {
        let mut input = demo::input();
        for run in &mut input.runs {
            run.cost_usd = Some(9.99);
            run.duration_ms = Some(125_000);
        }
        let s = scene(&input, map::CAPACITY);
        let live: Vec<_> = s.people.iter().filter(|p| p.live.is_some()).collect();
        assert_eq!(live.len(), 9);
        for p in live {
            let lines = card_text(p, utc_clock).lines;
            let last = &lines[lines.len() - 1];
            assert!(last.starts_with("started ") || last.starts_with("waits since "), "{lines:?}");
            assert!(lines.iter().all(|l| !l.contains('$') && !l.contains("min") && !l.ends_with(" s")), "{lines:?}");
        }
    }
}
