//! Inputs, artifacts and runs of the stage, and Push to team.

use gpui_kit::component::button::Button;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::{PlanReview, RunView, StageKind, research_file};

use super::parts::run_dot;
use super::workspace::Workspace;
use crate::pages::settings::{ADD_REMOTE, push_label};
use crate::state::{CardStatus, dot_of, run_hint};
use crate::theme::Tokens;

pub fn render_right_panel(ws: &Workspace, slug: &str, stage: StageKind, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let section = |title: &'static str| div().pt_2().text_xs().text_color(t.mute).child(title);
    let file_rows = |sub: &'static str, files: &[String], review: Option<&PlanReview>| {
        let mut list = v_flex().gap_px();
        for f in files {
            let title = if sub == "artifacts" { artifact_title(f, review) } else { f.clone() };
            let (file, shown) = (f.clone(), title.clone());
            let (me, project) = (ws.me.clone(), slug.to_string());
            let is_table = stage == StageKind::FeatureLock && sub == "artifacts" && f == "estimate.json";
            list = list.child(
                div()
                    .id(SharedString::from(format!("{sub}-{f}")))
                    .text_sm()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .tab_index(0)
                    .hover(|d| d.bg(t.soft))
                    .focus_visible(move |d| d.bg(t.wash))
                    .truncate()
                    .child(shown)
                    .on_click(move |_, _, cx| {
                        // The list opens as the table that the person can change.
                        let _ = me.update(cx, |ws, cx| match is_table {
                            true => ws.show_features(&project, cx),
                            false => ws.open_file(sub, &file, &title, cx),
                        });
                    }),
            );
        }
        if files.is_empty() {
            list = list.child(div().text_sm().text_color(t.mute).child("None yet"));
        }
        list
    };
    let (inputs, artifacts, review) = match &ws.view {
        Some(v) => (v.inputs.clone(), v.artifacts.clone(), v.review.as_ref()),
        None => Default::default(),
    };
    let thread = ws.thread.read(cx);
    // 1 row for each agent, in the order of its first run; the newest run is on the right.
    let mut by_agent: Vec<(String, Vec<Stateful<Div>>)> = vec![];
    for run in thread.runs() {
        let dot = run_circle("panel", ws, slug, stage, run, &thread.status_of(run), t);
        match by_agent.iter_mut().find(|(agent, _)| *agent == run.agent) {
            Some((_, dots)) => dots.push(dot),
            None => by_agent.push((run.agent.clone(), vec![dot])),
        }
    }
    let mut run_list = v_flex().gap_1();
    if by_agent.is_empty() {
        run_list = run_list.child(div().text_sm().text_color(t.mute).child("None yet"));
    }
    for (agent, dots) in by_agent {
        run_list = run_list.child(
            h_flex()
                .gap_2()
                .items_start()
                .text_sm()
                .child(div().w(px(116.)).flex_none().truncate().child(ws.engine.agent_name(&agent)))
                .child(h_flex().flex_1().min_w_0().flex_wrap().pt(px(1.)).children(dots)),
        );
    }
    v_flex()
        .w(px(280.))
        .h_full()
        .flex_none()
        .border_l_1()
        .border_color(t.line)
        .bg(t.side)
        .p_3()
        .gap_1()
        .child(
            div()
                .id("right-lists")
                .flex_1()
                .overflow_y_scroll()
                .child(section("Inputs"))
                .child(file_rows("inputs", &inputs, None))
                .child(section("Artifacts"))
                .child(file_rows("artifacts", &artifacts, review))
                .child(section("Runs"))
                .child(run_list),
        )
        .children(ws.push_status.clone().map(|s| div().text_xs().text_color(t.mute).child(s)))
        .child(
            Button::new("push")
                .debug_selector(|| "push".to_string())
                .small()
                .label(push_label(ws.unpushed))
                .disabled(ws.no_remote)
                .when(ws.no_remote, |b| b.tooltip(ADD_REMOTE))
                .on_click(cx.listener(|this, _, _, cx| this.push_to_team(cx))),
        )
}

/// 1 run as a circle: the hover text says what it is, and a click goes to its card.
pub fn run_circle(
    place: &str,
    ws: &Workspace,
    slug: &str,
    stage: StageKind,
    run: &RunView,
    card: &CardStatus,
    t: Tokens,
) -> Stateful<Div> {
    let hint = SharedString::from(run_hint(&ws.engine.agent_name(&run.agent), run, card));
    let (me, slug, id) = (ws.me.clone(), slug.to_string(), run.run_id.clone());
    div()
        .id(SharedString::from(format!("{place}-dot-{id}")))
        .p(px(4.))
        .rounded(t.radius_btn)
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.bg(t.soft))
        .focus_visible(move |s| s.bg(t.wash))
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .on_click(move |_, _, cx| {
            let _ = me.update(cx, |ws, cx| ws.show_run(&slug, stage, &id, cx));
        })
        .child(run_dot(dot_of(card), t))
}

/// What a result file is about: the feature or the question of the review, not the file name.
pub fn artifact_title(file: &str, review: Option<&PlanReview>) -> String {
    let named = review.and_then(|r| {
        let feature = r.features.iter().find(|f| research_file(&f.name) == file).map(|f| f.name.clone());
        let id = file.strip_prefix("answers/").and_then(|f| f.strip_suffix(".json"));
        feature.or_else(|| r.questions.iter().find(|q| Some(q.id.as_str()) == id).map(|q| q.text.clone()))
    });
    named.unwrap_or_else(|| file.to_string())
}

#[cfg(test)]
mod tests {
    use super::artifact_title;
    use sdp_core::{FeatureBrief, PlanReview, Question};

    #[test]
    fn artifact_titles_use_names() {
        let review = PlanReview {
            summary: String::new(),
            criteria: vec![],
            questions: vec![Question {
                id: "r1-q2".into(),
                text: "Which payment provider?".into(),
                criterion: "integrations".into(),
                gain: 3,
                options: vec![],
                web: true,
            }],
            features: vec![FeatureBrief { name: "3D walkable Kolkata area".into(), summary: String::new() }],
        };
        let title = |file| artifact_title(file, Some(&review));
        assert_eq!(title("research/3d-walkable-kolkata-area-a7fe8e2d.md"), "3D walkable Kolkata area");
        assert_eq!(title("answers/r1-q2.json"), "Which payment provider?");
        assert_eq!(title("answers/r9-q9.json"), "answers/r9-q9.json");
        assert_eq!(title("plan-review.md"), "plan-review.md");
        assert_eq!(artifact_title("research/x.md", None), "research/x.md");
    }
}
