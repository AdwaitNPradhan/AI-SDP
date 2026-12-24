//! What to do next: the step chips above the composer, and the Summary sheet over the thread.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::{RunDot, StageLine, StageStatus, Step, StepAction, Summary};

use super::parts::{chip, run_dot};
use super::workspace::Workspace;
use crate::state::{purpose_label, status_name, usage_note};
use crate::theme::{MONO, Tokens};

/// More chips than this push the message box down.
const MAX_CHIPS: usize = 3;

fn step_text(step: &Step) -> String {
    match step.gain {
        Some(gain) => format!("{} · about +{gain}", step.label),
        None => step.label.clone(),
    }
}

/// "Active · 72 of 80", or "Active · score 90 · needs research 2 of 5" when the score is enough.
fn stage_text(line: &StageLine, bar: u8) -> String {
    let mut parts = vec![status_name(line.status).to_string()];
    parts.extend(line.score.map(|s| if s < bar { format!("{s} of {bar}") } else { format!("score {s}") }));
    if line.status != StageStatus::NotStarted {
        parts.extend(line.first_missing.as_ref().filter(|m| !m.starts_with("score")).map(|m| format!("needs {m}")));
    }
    parts.join(" · ")
}

fn dot_name(state: RunDot) -> &'static str {
    match state {
        RunDot::Waiting => "Waiting",
        RunDot::Running => "Running",
        RunDot::Done => "Done",
        RunDot::Failed => "Failed",
        RunDot::Cancelled => "Cancelled",
        RunDot::Interrupted => "Interrupted",
    }
}

/// The first steps of the shown stage. A step with no action is plain text, not a chip.
pub fn render_chips(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> Option<Div> {
    let held = ws.view.as_ref().map_or(0, |v| v.held);
    if ws.steps.is_empty() && held == 0 {
        return None;
    }
    let mut row = h_flex().w_full().max_w(px(760.)).gap_2().flex_wrap().items_center();
    for (i, step) in ws.steps.iter().take(MAX_CHIPS).enumerate() {
        let text = step_text(step);
        row = if step.action == StepAction::None {
            row.child(div().px_2().text_xs().text_color(t.mute).child(text))
        } else {
            let action = step.action.clone();
            row.child(
                chip(SharedString::from(format!("step-{i}")), &text, t)
                    .on_click(cx.listener(move |this, _, _, cx| this.run_step(action.clone(), cx))),
            )
        };
    }
    if held > 0 {
        let text = if held == 1 { "Cancel the waiting run".to_string() } else { format!("Cancel {held} waiting runs") };
        row = row.child(chip("cancel-held", &text, t).on_click(cx.listener(|this, _, _, cx| this.cancel_held(cx))));
    }
    Some(h_flex().flex_none().justify_center().px_6().pt_2().child(row))
}

type Line = Stateful<Div>;

fn line(id: String, t: Tokens) -> Line {
    h_flex()
        .id(SharedString::from(id))
        .w_full()
        .gap_3()
        .px_2()
        .py_1p5()
        .rounded(t.radius_btn)
        .text_sm()
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.bg(t.soft))
        .focus_visible(move |s| s.bg(t.wash))
}

fn part(title: &str, lines: Vec<Line>, empty: &str, t: Tokens) -> Div {
    let none = lines.is_empty();
    v_flex()
        .gap_0p5()
        .child(div().px_2().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .children(lines)
        .when(none, |d| d.child(div().px_2().text_sm().text_color(t.mute).child(empty.to_string())))
}

fn step_line(id: String, text: String, action: StepAction, t: Tokens, cx: &mut Context<Workspace>) -> Line {
    line(id, t).child(text).on_click(cx.listener(move |this, _, _, cx| this.run_step(action.clone(), cx)))
}

/// Covers the center column. Every line goes to its place.
pub fn render_sheet(
    ws: &Workspace,
    summary: &Summary,
    slug: &str,
    bar: u8,
    t: Tokens,
    cx: &mut Context<Workspace>,
) -> Div {
    let stages = summary.stages.iter().map(|s| {
        let (slug, stage, idle) = (slug.to_string(), s.stage, s.status == StageStatus::NotStarted);
        line(format!("sum-{}", stage.dir_name()), t)
            .when(idle, |l| l.text_color(t.mute))
            .child(div().flex_1().child(stage.label()))
            .child(stage_text(s, bar))
            .on_click(cx.listener(move |this, _, _, cx| this.select(slug.clone(), stage, cx)))
    });
    let stages: Vec<Line> = stages.collect();
    // The runs of one agent stand together, in the order of the agents' first runs.
    let mut runs = vec![];
    for (agent, _) in summary.runs_by_agent() {
        for run in summary.runs.iter().filter(|r| r.agent == agent) {
            let (slug, stage, id) = (slug.to_string(), run.stage, run.run_id.clone());
            runs.push(
                line(format!("sum-run-{id}"), t)
                    .child(run_dot(run.state, t))
                    .child(div().flex_1().child(ws.engine.agent_name(&agent)))
                    .child(div().text_color(t.mute).child(format!(
                        "{} · {}",
                        purpose_label(&run.purpose),
                        dot_name(run.state)
                    )))
                    .on_click(cx.listener(move |this, _, _, cx| this.show_run(&slug, stage, &id, cx))),
            );
        }
    }
    let person = summary.next.iter().filter(|s| s.action.waits_on_person());
    let waiting: Vec<Line> = summary
        .waiting_on_you
        .iter()
        .zip(person)
        .enumerate()
        .map(|(i, (text, step))| step_line(format!("sum-wait-{i}"), text.clone(), step.action.clone(), t, cx))
        .collect();
    let mut next = vec![];
    for (i, step) in summary.next.iter().enumerate() {
        let text = format!("{}. {}", i + 1, step_text(step));
        next.push(if step.action == StepAction::None {
            h_flex()
                .id(SharedString::from(format!("sum-next-{i}")))
                .px_2()
                .py_1p5()
                .text_sm()
                .text_color(t.mute)
                .child(text)
        } else {
            step_line(format!("sum-next-{i}"), text, step.action.clone(), t, cx)
        });
    }
    // The top bar has room for the limit or the cost of today; here both stand.
    let limit = usage_note(summary.limit.as_ref(), 0.0);
    let mut usage: Vec<(String, bool)> = limit.into_iter().collect();
    if summary.cost_today > 0.0 {
        usage.push((format!("Today ${:.2}", summary.cost_today), false));
    }
    let usage = usage.into_iter().map(|(text, warn)| {
        div().text_xs().font_family(MONO).text_color(if warn { t.warn } else { t.mute }).child(text)
    });
    let head = h_flex()
        .px_2()
        .gap_3()
        .items_center()
        .child(div().flex_1().text_lg().font_weight(FontWeight::SEMIBOLD).child("Summary"))
        .children(usage)
        .child(
            Button::new("summary-close")
                .small()
                .ghost()
                .label("Close")
                .tooltip("Close the Summary (Esc)")
                .on_click(cx.listener(|this, _, _, cx| this.set_summary_open(false, cx))),
        );
    let body = v_flex()
        .w_full()
        .max_w(px(760.))
        .gap_6()
        .py_4()
        .child(head)
        .child(part("Stages", stages, "", t))
        .child(part("Runs", runs, "No run is live.", t))
        .child(part("Waiting on you", waiting, "Nothing waits for you.", t))
        .child(part("Next steps", next, "No automated steps for this stage.", t));
    div().absolute().inset_0().bg(t.bg).occlude().child(
        div()
            .id("summary-sheet")
            .size_full()
            .overflow_y_scroll()
            .child(h_flex().items_start().justify_center().px_6().child(body)),
    )
}

#[cfg(test)]
mod tests {
    use super::{stage_text, step_text};
    use sdp_core::{StageKind, StageLine, StageStatus, Step, StepAction};

    #[test]
    fn lines_say_state_score_and_need() {
        let line = |status, score, missing: Option<&str>| StageLine {
            stage: StageKind::Discuss,
            status,
            score,
            first_missing: missing.map(Into::into),
        };
        let active = line(StageStatus::Active, Some(90), Some("research 2 of 5"));
        assert_eq!(stage_text(&active, 80), "Active · score 90 · needs research 2 of 5");
        let low = line(StageStatus::Active, Some(72), Some("score 80 (now 72)"));
        assert_eq!(stage_text(&low, 80), "Active · 72 of 80");
        assert_eq!(stage_text(&line(StageStatus::NotStarted, None, Some("score 80")), 80), "Not started");
        let step = |gain| Step { label: "Answer 2 questions".into(), gain, action: StepAction::AnswerQuestions };
        assert_eq!(step_text(&step(Some(9))), "Answer 2 questions · about +9");
        assert_eq!(step_text(&step(None)), "Answer 2 questions");
    }
}
