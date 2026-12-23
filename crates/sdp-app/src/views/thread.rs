//! The stage thread: person messages, streaming run cards, the score card and system notes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::button::Button;
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{AgentEvent, Engine};
use sdp_core::{PlanReview, RunPurpose, RunState, RunStatus, RunView, StageKind, ThreadEntry, ThreadItem};

use crate::state::is_image;
use crate::state::{CardStatus, LiveRun, apply_run_event, purpose_label, score_rows};
use crate::theme::{MONO, Tokens};

pub struct ThreadView {
    engine: Arc<Engine>,
    items: Vec<ThreadItem>,
    /// Every run seen this session, by id, so a card keeps its stream when the person switches stages.
    live: HashMap<String, LiveRun>,
    open_tools: HashSet<String>,
    scroller: Entity<MessageScrollerState>,
    score_bar: u8,
    research: (usize, usize),
    /// The shown project and stage; attachment paths are relative to its folder.
    place: Option<(String, StageKind)>,
}

impl ThreadView {
    pub fn new(engine: Arc<Engine>, cx: &mut Context<Self>) -> ThreadView {
        ThreadView {
            engine,
            items: vec![],
            live: HashMap::new(),
            open_tools: HashSet::new(),
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            score_bar: 80,
            research: (0, 0),
            place: None,
        }
    }

    pub fn set_place(&mut self, slug: String, stage: StageKind) {
        self.place = Some((slug, stage));
    }

    pub fn set_items(&mut self, items: Vec<ThreadItem>, cx: &mut Context<Self>) {
        self.items = items;
        let n = self.items.len();
        self.scroller.update(cx, |s, cx| s.reset(n, cx));
        cx.notify();
    }

    /// The score bar and `(researched, features)` for the score card.
    pub fn set_context(&mut self, score_bar: u8, research: (usize, usize), cx: &mut Context<Self>) {
        if (self.score_bar, self.research) != (score_bar, research) {
            (self.score_bar, self.research) = (score_bar, research);
            self.remeasure_where(|i| matches!(i, ThreadItem::Run(r) if r.purpose == RunPurpose::Score), cx);
        }
    }

    pub fn on_entry(&mut self, entry: ThreadEntry, cx: &mut Context<Self>) {
        match entry {
            ThreadEntry::Person { ts, author, text, attachments, to_agent } => {
                self.push(ThreadItem::Person { ts, author, text, attachments, to_agent }, cx)
            }
            ThreadEntry::System { ts, text } => self.push(ThreadItem::System { ts, text }, cx),
            ThreadEntry::RunStarted { ts, run_id, agent, purpose } => {
                self.live.entry(run_id.clone()).or_default();
                let run = RunView {
                    run_id,
                    agent,
                    purpose,
                    state: RunState::Running,
                    text: String::new(),
                    structured: None,
                    started: ts,
                };
                self.push(ThreadItem::Run(run), cx)
            }
            ThreadEntry::RunEnded { run_id, status, text, structured, .. } => {
                self.forget_live(&run_id, status, &text);
                if let Some(i) = self.index_of(&run_id) {
                    if let ThreadItem::Run(r) = &mut self.items[i] {
                        r.state = RunState::Ended(status);
                        r.text = text;
                        r.structured = structured;
                    }
                    self.remeasure(i, cx);
                }
            }
        }
    }

    /// A run of a stage that is not on screen ended: keep its final status for when it is shown.
    pub fn forget_live(&mut self, run_id: &str, status: RunStatus, text: &str) {
        if let Some(live) = self.live.get_mut(run_id) {
            live.status = CardStatus::from_ended(status, text);
        }
    }

    pub fn on_run_event(&mut self, run_id: &str, ev: AgentEvent, cx: &mut Context<Self>) {
        apply_run_event(self.live.entry(run_id.to_string()).or_default(), &ev);
        if let Some(i) = self.index_of(run_id) {
            self.remeasure(i, cx);
        }
    }

    /// Runs of this stage that have started and not ended.
    pub fn live_count(&self) -> usize {
        self.items.iter().filter(|i| matches!(i, ThreadItem::Run(r) if r.state == RunState::Running)).count()
    }

    fn push(&mut self, item: ThreadItem, cx: &mut Context<Self>) {
        self.items.push(item);
        self.scroller.update(cx, |s, cx| {
            s.append(1, cx);
        });
        cx.notify();
    }

    fn index_of(&self, run_id: &str) -> Option<usize> {
        self.items.iter().rposition(|i| matches!(i, ThreadItem::Run(r) if r.run_id == run_id))
    }

    /// Only the row that changed is measured again.
    fn remeasure(&mut self, i: usize, cx: &mut Context<Self>) {
        self.scroller.update(cx, |s, cx| {
            s.remeasure_items(i..i + 1, cx);
        });
        cx.notify();
    }

    fn remeasure_where(&mut self, pred: impl Fn(&ThreadItem) -> bool, cx: &mut Context<Self>) {
        let rows: Vec<usize> = self.items.iter().enumerate().filter(|(_, i)| pred(i)).map(|(n, _)| n).collect();
        for i in rows {
            self.remeasure(i, cx);
        }
    }

    fn toggle_tools(&mut self, run_id: &str, cx: &mut Context<Self>) {
        if !self.open_tools.remove(run_id) {
            self.open_tools.insert(run_id.to_string());
        }
        if let Some(i) = self.index_of(run_id) {
            self.remeasure(i, cx);
        }
    }

    fn render_row(&self, i: usize, me: &WeakEntity<ThreadView>, cx: &App) -> AnyElement {
        let t = Tokens::get(cx);
        let Some(item) = self.items.get(i) else { return div().into_any_element() };
        let row = match item {
            ThreadItem::Person { author, text, attachments, to_agent, .. } => {
                let to = to_agent.as_ref().map(|a| format!(" → {}", self.engine.agent_name(a))).unwrap_or_default();
                h_flex().justify_end().child(
                    v_flex()
                        .max_w(px(560.))
                        .gap_1()
                        .px_4()
                        .py_2p5()
                        .rounded(t.radius_card)
                        .bg(t.soft)
                        .child(div().text_xs().text_color(t.mute).child(format!("{author}{to}")))
                        .child(div().text_sm().child(text.clone()))
                        .when_some(self.place.as_ref(), |d, (slug, stage)| {
                            // Thread files can come from teammates: draw only plain files inside this stage.
                            let images = attachments
                                .iter()
                                .filter(|a| is_image(a))
                                .filter_map(|a| self.engine.input_path(slug, *stage, a))
                                .map(|p| img(p).w(px(240.)).h(px(160.)).object_fit(ObjectFit::Contain).rounded_md());
                            d.child(h_flex().gap_2().flex_wrap().children(images))
                        })
                        .when(attachments.iter().any(|a| !is_image(a)), |d| {
                            let files: Vec<&str> =
                                attachments.iter().filter(|a| !is_image(a)).map(String::as_str).collect();
                            d.child(
                                div().text_xs().text_color(t.mute).child(format!("Attached: {}", files.join(", "))),
                            )
                        }),
                )
            }
            ThreadItem::System { text, .. } => {
                h_flex().justify_center().child(div().text_xs().text_color(t.mute).child(text.clone()))
            }
            ThreadItem::Run(run) => h_flex().child(self.render_card(run, me, t)),
        };
        // One centred reading column, at most 760 px wide.
        h_flex().justify_center().px_6().py_2().child(row.w_full().max_w(px(760.))).into_any_element()
    }

    fn render_card(&self, run: &RunView, me: &WeakEntity<ThreadView>, t: Tokens) -> Div {
        let live = self.live.get(&run.run_id).cloned().unwrap_or_default();
        let status = match &run.state {
            RunState::Ended(s) => CardStatus::from_ended(*s, &run.text),
            RunState::Running => live.status.clone(),
        };
        let status_color = match status {
            CardStatus::Done => t.accent,
            CardStatus::Failed(_) | CardStatus::Interrupted => t.danger,
            CardStatus::Cancelled => t.mute,
            CardStatus::Waiting | CardStatus::Running => t.accent,
        };
        let run_id = run.run_id.clone();
        let header = h_flex()
            .gap_2()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(self.engine.agent_name(&run.agent)))
            .child(div().text_xs().text_color(t.mute).child(purpose_label(&run.purpose)))
            .child(div().flex_1())
            .child(div().text_xs().text_color(status_color).child(status.label()))
            .when(status.is_live(), |h| {
                let engine = self.engine.clone();
                let id = run_id.clone();
                h.child(
                    Button::new(SharedString::from(format!("cancel-{run_id}")))
                        .xsmall()
                        .label("Cancel")
                        .on_click(move |_, _, _| engine.cancel_run(&id)),
                )
            });

        let body: AnyElement = match &status {
            CardStatus::Waiting => div().text_sm().text_color(t.mute).child("Waiting to start…").into_any_element(),
            // Plain text while streaming: no Markdown parse on every chunk.
            CardStatus::Running => div().text_sm().child(live.text.clone()).into_any_element(),
            CardStatus::Failed(reason) => div().text_sm().text_color(t.danger).child(reason.clone()).into_any_element(),
            CardStatus::Done if run.purpose == RunPurpose::Score => match valid_review(run) {
                Some(review) => self.render_score(&review, t).into_any_element(),
                None => markdown(run).into_any_element(),
            },
            _ => markdown(run).into_any_element(),
        };

        let tools = (live.tool_calls > 0).then(|| {
            let open = self.open_tools.contains(&run.run_id);
            let me = me.clone();
            let id = run.run_id.clone();
            v_flex()
                .gap_1()
                .child(
                    div()
                        .id(SharedString::from(format!("tools-{}", run.run_id)))
                        .text_xs()
                        .text_color(t.mute)
                        .cursor_pointer()
                        .child(format!(
                            "{} {} tool call{}",
                            if open { "▾" } else { "▸" },
                            live.tool_calls,
                            if live.tool_calls == 1 { "" } else { "s" }
                        ))
                        .on_click(move |_, _, cx| {
                            let _ = me.update(cx, |v, cx| v.toggle_tools(&id, cx));
                        }),
                )
                .when(open, |d| d.child(div().text_xs().text_color(t.mute).child(live.tool_names.join(", "))))
        });

        v_flex().w_full().gap_2().child(header)
            .children(tools)
            .child(body)
    }

    fn render_score(&self, review: &PlanReview, t: Tokens) -> Div {
        let total = review.total();
        let total_color = if total >= self.score_bar { t.accent } else { t.warn };
        let mut rows = v_flex().gap_1();
        for (label, weight, score, reason) in score_rows(review) {
            // The reason gets its own line: in the bar row it could not wrap and ran past the card.
            rows = rows.child(
                v_flex()
                    .text_xs()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().w(px(220.)).child(format!("{label} ({weight})")))
                            .child(
                                div()
                                    .w(px(100.))
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(t.line)
                                    .child(div().h_full().rounded_full().bg(t.accent).w(px(f32::from(score)))),
                            )
                            .child(div().w(px(28.)).font_family(MONO).child(score.to_string())),
                    )
                    .child(div().w_full().text_color(t.mute).child(reason)),
            );
        }
        let (done, n) = self.research;
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .font_family(MONO)
                            .text_2xl()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(total_color)
                            .child(total.to_string()),
                    )
                    .child(div().text_sm().text_color(t.mute).child(format!("of 100 · bar {}", self.score_bar))),
            )
            .child(div().text_sm().child(review.summary.clone()))
            .child(rows)
            .when(!review.missing_questions.is_empty(), |d| {
                d.child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Questions that would raise the score"))
                    .children(review.missing_questions.iter().map(|q| div().text_sm().child(format!("• {q}"))))
            })
            .child(div().text_xs().text_color(t.mute).child(if total >= self.score_bar {
                format!("Research {done}/{n}")
            } else {
                format!("Research starts when the score reaches {}.", self.score_bar)
            }))
    }
}

fn valid_review(run: &RunView) -> Option<PlanReview> {
    let review: PlanReview = serde_json::from_value(run.structured.clone()?).ok()?;
    review.validate().ok().map(|_| review)
}

impl Render for ThreadView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.weak_entity();
        let t = Tokens::get(cx);
        let rows = MessageScroller::new("thread", self.scroller.clone(), move |i, _, cx| {
            let me2 = me.clone();
            me.upgrade().map_or_else(|| div().into_any_element(), |v| v.read(cx).render_row(i, &me2, cx))
        })
        .jump_button(true)
        .with_bottom_fade(t.bg);
        div().size_full().child(rows)
    }
}

/// Run text as Markdown; links that are not http(s) are drawn as plain text.
fn markdown(run: &RunView) -> TextView {
    TextView::markdown(SharedString::from(format!("md-{}", run.run_id)), run.text.clone())
        .link(|l, _| crate::state::web_link(&l.url).then(|| l.clone()))
}

#[cfg(test)]
mod tests {
    use super::ThreadView;
    use crate::state::CardStatus;
    use gpui_kit::TestAppContext;
    use sdp_agents::AgentEvent;
    use sdp_core::{CriterionScore, FeatureBrief, PlanReview, RUBRIC, RunPurpose, RunStatus, ThreadEntry, ThreadItem};

    #[gpui_kit::test]
    fn a_score_run_streams_then_ends(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (view, cx) = cx.add_window_view(|_, cx| ThreadView::new(engine, cx));
        let now = chrono::Utc::now();
        let review = PlanReview {
            summary: "A CRM.".into(),
            criteria: RUBRIC
                .iter()
                .map(|(id, _, _)| CriterionScore { id: id.to_string(), score: 90, reason: "ok".into() })
                .collect(),
            missing_questions: vec!["Who signs off?".into()],
            features: vec![FeatureBrief { name: "Login".into(), summary: "Email login".into() }],
        };
        view.update(cx, |v, cx| {
            v.set_context(80, (0, 1), cx);
            v.on_entry(
                ThreadEntry::Person {
                    ts: now,
                    author: "Ana".into(),
                    text: "Plan".into(),
                    attachments: vec!["inputs/plan.md".into()],
                    to_agent: None,
                },
                cx,
            );
            v.on_entry(
                ThreadEntry::RunStarted {
                    ts: now,
                    run_id: "r1".into(),
                    agent: "lead".into(),
                    purpose: RunPurpose::Score,
                },
                cx,
            );
            v.on_run_event("r1", AgentEvent::Spawned { pid: 1 }, cx);
            v.on_run_event("r1", AgentEvent::Text("thinking".into()), cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            assert_eq!(v.live["r1"].status, CardStatus::Running);
            assert_eq!(v.live["r1"].text, "thinking");
        });
        view.update(cx, |v, cx| {
            v.on_run_event("r1", AgentEvent::Done { result: String::new(), structured: None }, cx);
            let structured = Some(serde_json::to_value(&review).unwrap());
            v.on_entry(
                ThreadEntry::RunEnded {
                    ts: now,
                    run_id: "r1".into(),
                    status: RunStatus::Done,
                    text: String::new(),
                    structured,
                },
                cx,
            );
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            assert_eq!(v.items.len(), 2);
            assert!(matches!(&v.items[1], ThreadItem::Run(r) if r.structured.is_some()));
            assert!(
                super::valid_review(match &v.items[1] {
                    ThreadItem::Run(r) => r,
                    _ => unreachable!(),
                })
                .is_some()
            );
        });
    }
}
