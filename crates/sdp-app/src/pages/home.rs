//! Home: what needs the person, what works now, where each project is, and what happened.

use chrono::{DateTime, Local, Utc};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{HomeData, HomeProject, RecentLine, WorkingRun};
use sdp_core::{NeedItem, StageLine, StageStatus};

use crate::shell::alerts::{Alert, AlertId, alert_buttons, alert_close, alert_text};
use crate::state::time_label;
use crate::theme::{MONO, Tokens};
use crate::views::parts::{run_dot, stage_dots};
use crate::views::workspace::Workspace;

/// The rows of "Needs you" before "and 4 more".
const NEEDS_SHOWN: usize = 6;

pub fn render_home(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> AnyElement {
    let model = ws.home.read(cx);
    let (data, error, all, more) = (model.data.clone(), model.error.clone(), model.all_needs, model.has_more_recent());
    let recent = model.recent.clone();
    let start = data.as_ref().is_some_and(|d| d.projects.is_empty() && d.problems.is_empty());
    let problems = data.iter().flat_map(|d| d.problems.clone()).chain(error);
    let mut page = v_flex()
        .w_full()
        .max_w(px(760.))
        .mx_auto()
        .p_6()
        .gap_8()
        .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("Home"))
        .children(problems.map(|text| div().text_sm().text_color(t.warn).child(text)));
    let needs = data.as_ref().map_or(&[][..], |d| &d.needs);
    if !ws.alerts.is_empty() || (data.is_some() && !start) {
        page = page.child(needs_section(ws, needs, all, t, cx));
    }
    if start {
        page = page.child(start_block(t, cx));
    } else if let Some(data) = &data {
        if !data.working.is_empty() || data.waiting > 0 {
            page = page.child(working_section(data, t, cx));
        }
        page = page.child(project_section(&data.projects, t, cx)).child(recent_section(&recent, more, t, cx));
    }
    div().id("home").size_full().overflow_y_scroll().child(page).into_any_element()
}

fn heading(title: &str, note: Option<String>, t: Tokens) -> Div {
    h_flex()
        .gap_2()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .children(note.map(|n| div().font_family(MONO).text_xs().text_color(t.mute).child(n)))
}

/// A row that a click, Enter or Space opens.
fn link_row(id: String, label: String, t: Tokens) -> Stateful<Div> {
    h_flex()
        .id(SharedString::from(id))
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .gap_3()
        .px_2()
        .py_1p5()
        .rounded(t.radius_btn)
        .cursor_pointer()
        .text_sm()
        .hover(move |s| s.bg(t.soft))
        .focus_visible(move |s| s.bg(t.wash))
}

/// The first column of a row: "Acme CRM · Discuss".
fn place(name: &str, stage: &str, t: Tokens) -> Div {
    h_flex()
        .w(px(230.))
        .flex_none()
        .gap_1()
        .min_w_0()
        .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(name.to_string()))
        .child(div().flex_none().text_color(t.mute).child(format!("· {stage}")))
}

fn needs_section(
    ws: &Workspace,
    needs: &[NeedItem],
    all: bool,
    t: Tokens,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let alerts: Vec<Alert> = ws.alerts.iter().cloned().collect();
    let total = alerts.len() + needs.len();
    let shown = if all { total } else { total.min(NEEDS_SHOWN) };
    let mut rows = v_flex().gap_px();
    for alert in alerts.iter().take(shown) {
        rows = rows.child(alert_row(alert, ws.shown_in_full.as_deref(), t, cx));
    }
    for (i, item) in needs.iter().take(shown.saturating_sub(alerts.len())).enumerate() {
        let item = item.clone();
        let label = format!("{}, {}: {}", item.project_name, item.stage.label(), item.text);
        rows = rows.child(
            link_row(format!("need-{i}"), label, t)
                .child(place(&item.project_name, item.stage.label(), t))
                .child(div().flex_1().min_w_0().child(item.text.clone()))
                .child(div().text_color(t.mute).child("›"))
                .on_click(cx.listener(move |ws, _, _, cx| ws.open_need(item.clone(), cx))),
        );
    }
    v_flex()
        .gap_2()
        .child(heading("Needs you", (total > 0).then(|| total.to_string()), t))
        .child(rows)
        .when(total == 0, |d| d.child(div().px_2().text_sm().text_color(t.mute).child("Nothing waits on you.")))
        .when(total > shown, |d| {
            d.child(h_flex().child(
                Button::new("needs-more").xsmall().link().label(format!("and {} more", total - shown)).on_click(
                    cx.listener(|ws, _, _, cx| {
                        ws.home.update(cx, |home, cx| home.show_all_needs(cx));
                    }),
                ),
            ))
        })
}

/// An alert with the text and the buttons of the alert line.
fn alert_row(alert: &Alert, full: Option<&str>, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let of = match alert.id {
        AlertId::Push | AlertId::GitIdentity | AlertId::StudioFolder | AlertId::StudioFile => "Studio",
        AlertId::Claude => "Claude",
        AlertId::SettingsFile => "Settings",
        AlertId::Limit => "Limit",
        AlertId::Budget => "Budget",
    };
    h_flex()
        .gap_3()
        .px_2()
        .py_1p5()
        .items_start()
        .rounded(t.radius_btn)
        .bg(t.warn_bg)
        .text_sm()
        .text_color(t.warn)
        .child(div().w(px(230.)).flex_none().font_weight(FontWeight::MEDIUM).child(of))
        .child(alert_text(alert, full, t, cx))
        .children(alert_buttons(alert, cx))
        .child(alert_close(alert.id, cx))
}

fn start_block(t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    v_flex()
        .debug_selector(|| "home-start".to_string())
        .items_center()
        .gap_3()
        .py_8()
        .child(div().text_2xl().text_color(t.accent).child("◔"))
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Start your first project"))
        .child(div().text_sm().text_color(t.mute).child("A project takes an idea through 6 stages, to a shipped app."))
        .child(new_project_button(cx))
}

pub(super) fn new_project_button(cx: &mut Context<Workspace>) -> Button {
    Button::new("home-new-project")
        .small()
        .label("New project")
        .on_click(cx.listener(|ws, _, window, cx| ws.open_new_project(window, cx)))
}

/// "0:41": minutes and seconds.
fn elapsed(since: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let s = (now - since).num_seconds().max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

fn waiting_line(waiting: usize, until: Option<DateTime<Utc>>) -> String {
    let (runs, wait) = if waiting == 1 { ("run", "waits") } else { ("runs", "wait") };
    match until {
        Some(at) => format!("{waiting} {runs} {wait} for the limit ({}).", at.with_timezone(&Local).format("%H:%M")),
        None => format!("{waiting} {runs} {wait} for a free place."),
    }
}

fn working_section(data: &HomeData, t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let now = Utc::now();
    let mut rows = v_flex().gap_px();
    for run in &data.working {
        rows = rows.child(working_row(run, now, t, cx));
    }
    let count = format!("{} of {}", data.working.len(), data.slots);
    v_flex().gap_2().child(heading("Working now", Some(count), t)).child(rows).when(data.waiting > 0, |d| {
        d.child(div().px_2().text_xs().text_color(t.mute).child(waiting_line(data.waiting, data.waits_until)))
    })
}

fn working_row(run: &WorkingRun, now: DateTime<Utc>, t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let WorkingRun { project, project_name, stage, run_id, agent, title, since } = run.clone();
    let label = format!("{project_name}, {}: {agent} works", stage.label());
    let stop_id = run_id.clone();
    link_row(format!("work-{run_id}"), label, t)
        .child(run_dot(sdp_core::RunDot::Running, t))
        .child(place(&project_name, stage.label(), t))
        .child(div().flex_none().child(agent))
        .child(div().flex_1().min_w_0().truncate().text_color(t.mute).children(title))
        .child(div().font_family(MONO).text_xs().text_color(t.mute).child(elapsed(since, now)))
        .child(Button::new(SharedString::from(format!("stop-{run_id}"))).xsmall().outline().label("Stop").on_click(
            cx.listener(move |ws, _, _, cx| {
                cx.stop_propagation(); // the row under the button must not open
                ws.engine.cancel_run(&stop_id);
                ws.refocus = true;
            }),
        ))
        .on_click(cx.listener(move |ws, _, _, cx| ws.show_run(&project, stage, &run_id, cx)))
}

/// What the list says about the current stage.
fn stage_state(line: &StageLine, bar: u8) -> String {
    let state = match (line.status, line.score, &line.first_missing) {
        (StageStatus::Stale, ..) => "out of date".to_string(),
        (StageStatus::GatePassed, ..) => "ready to lock".to_string(),
        (StageStatus::Locked, ..) => "locked".to_string(),
        (_, Some(score), _) => format!("{score} of {bar}"),
        (_, None, Some(missing)) => format!("needs {missing}"),
        (_, None, None) => return line.stage.label().to_string(),
    };
    format!("{} · {state}", line.stage.label())
}

fn project_section(projects: &[HomeProject], t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let now = Utc::now();
    let mut rows = v_flex().gap_px();
    for p in projects {
        let dots: Vec<_> = p.stages.iter().map(|(k, s)| (*k, s.status, s.score)).collect();
        let (slug, stage) = (p.slug.clone(), p.current.stage);
        let state = stage_state(&p.current, p.score_bar);
        rows = rows.child(
            link_row(format!("home-project-{slug}"), format!("{}, {state}", p.name), t)
                .child(
                    h_flex()
                        .w(px(230.))
                        .flex_none()
                        .gap_2()
                        .min_w_0()
                        .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(p.name.clone()))
                        .child(div().min_w_0().truncate().text_xs().text_color(t.mute).child(p.client.clone())),
                )
                .child(stage_dots(&dots, stage, t))
                .child(div().flex_1().min_w_0().truncate().child(state))
                .child(h_flex().gap_1().children(p.runs.iter().map(|r| run_dot(*r, t))))
                .children(p.last_activity.map(|ts| div().text_xs().text_color(t.mute).child(time_label(ts, now))))
                .on_click(cx.listener(move |ws, _, _, cx| ws.select(slug.clone(), stage, cx))),
        );
    }
    v_flex()
        .debug_selector(|| "home-projects".to_string())
        .gap_2()
        .child(h_flex().justify_between().child(heading("Projects", None, t)).child(new_project_button(cx)))
        .child(rows)
}

fn day_label(ts: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let (day, today) = (ts.with_timezone(&Local).date_naive(), now.with_timezone(&Local).date_naive());
    if day == today {
        "Today".to_string()
    } else if Some(day) == today.pred_opt() {
        "Yesterday".to_string()
    } else {
        day.format("%-d %b").to_string()
    }
}

fn recent_section(recent: &[RecentLine], more: bool, t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let now = Utc::now();
    let mut rows = v_flex().gap_px();
    let mut shown_day = String::new();
    for (i, line) in recent.iter().enumerate() {
        let day = day_label(line.ts, now);
        if day != shown_day {
            rows = rows.child(div().px_2().pt_2().text_xs().text_color(t.mute).child(day.clone()));
            shown_day = day;
        }
        let time = line.ts.with_timezone(&Local).format("%H:%M").to_string();
        let label = format!("{}, {}: {}", line.project_name, line.stage.label(), line.text);
        let RecentLine { project, stage, run_id, .. } = line.clone();
        rows = rows.child(
            link_row(format!("recent-{i}"), label, t)
                .child(div().w(px(44.)).flex_none().font_family(MONO).text_xs().text_color(t.mute).child(time))
                .child(place(&line.project_name, line.stage.label(), t))
                .child(div().flex_1().min_w_0().truncate().child(line.text.clone()))
                .on_click(cx.listener(move |ws, _, _, cx| match &run_id {
                    Some(run_id) => ws.show_run(&project, stage, run_id, cx),
                    None => ws.select(project.clone(), stage, cx),
                })),
        );
    }
    v_flex()
        .gap_2()
        .child(heading("Recent", None, t))
        .child(rows)
        .when(recent.is_empty(), |d| d.child(div().px_2().text_sm().text_color(t.mute).child("Nothing happened yet.")))
        .when(more, |d| {
            d.child(h_flex().child(Button::new("recent-more").xsmall().link().label("Show more").on_click(
                cx.listener(|ws, _, _, cx| {
                    ws.home.update(cx, |home, cx| home.show_more(cx));
                }),
            )))
        })
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};
    use sdp_core::{NeedItem, ProjectConfig, StageKind, StageStatus, StepAction, Track};

    use crate::shell::pages::Page;
    use crate::views::workspace::{Confirm, Workspace, bind_keys};

    type Shown<'a> = (crate::test_util::TestEngine, Entity<Workspace>, &'a mut VisualTestContext);

    fn start<'a>(cx: &'a mut TestAppContext, projects: &[&str]) -> Shown<'a> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let te = crate::test_util::test_engine();
        for name in projects {
            te.engine.create_project(ProjectConfig::new(name, "Client", Track::Fixed)).unwrap();
        }
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        cx.run_until_parked();
        (te, ws, cx)
    }

    fn need(project: &str, action: StepAction) -> NeedItem {
        NeedItem {
            project: project.into(),
            project_name: project.into(),
            stage: StageKind::Discuss,
            text: "x".into(),
            action,
        }
    }

    #[gpui_kit::test]
    fn a_need_opens_its_stage(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx, &["Acme", "Beta"]);
        ws.update(cx, |ws, cx| ws.open_need(need("beta", StepAction::AnswerQuestions), cx));
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.page, Page::Stage);
            assert_eq!(ws.selected, Some(("beta".into(), StageKind::Discuss)));
        });
    }

    #[gpui_kit::test]
    fn lock_on_home_asks_first(cx: &mut TestAppContext) {
        let (te, ws, cx) = start(cx, &["Acme"]);
        ws.update(cx, |ws, cx| ws.open_need(need("acme", StepAction::Lock(StageKind::Discuss)), cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.confirm, Some(Confirm::Lock)));
        let state = te.engine.stage_view("acme", StageKind::Discuss).unwrap().state;
        assert_eq!(state.status, StageStatus::Active, "a click alone locks nothing");
    }

    #[gpui_kit::test]
    fn no_projects_shows_the_start_text(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx, &[]);
        ws.read_with(cx, |ws, cx| assert!(ws.home.read(cx).data.as_ref().unwrap().projects.is_empty()));
        assert!(cx.debug_bounds("home-start").is_some());
        assert!(cx.debug_bounds("home-projects").is_none());
    }

    #[gpui_kit::test]
    fn home_shows_the_projects_and_recent(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx, &["Acme"]);
        assert!(cx.debug_bounds("home-projects").is_some());
        assert!(cx.debug_bounds("home-start").is_none());
        ws.read_with(cx, |ws, cx| {
            let home = ws.home.read(cx);
            assert_eq!(home.recent.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Started Discuss"]);
        });
    }

    #[gpui_kit::test]
    fn updates_during_a_read_give_one_more_read(cx: &mut TestAppContext) {
        let (_te, ws, cx) = start(cx, &["Acme"]);
        let home = ws.read_with(cx, |ws, _| ws.home.clone());
        let before = home.read_with(cx, |home, _| home.reads);
        home.update(cx, |home, cx| {
            home.refresh(cx);
            home.refresh(cx);
            home.refresh(cx);
        });
        cx.run_until_parked();
        home.read_with(cx, |home, _| assert_eq!(home.reads, before + 2));
    }
}
