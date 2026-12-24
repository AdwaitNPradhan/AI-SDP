//! The stage thread: person messages, streaming run cards, the score card and system notes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{AgentEvent, Engine};
use sdp_core::{
    Chapter, PlanReview, Question, RowKey, RunPurpose, RunState, RunStatus, RunView, ThreadEntry, ThreadItem,
};
use sdp_core::{StageKind, WebAnswer};

use super::feature_table::{FeatureTable, FeatureTableEvent};
use super::question_cards::{QuestionCards, QuestionCardsEvent};
use super::rail::{Rail, render_rail};

use crate::state::is_image;
use crate::state::{CardStatus, LiveRun, Place, apply_run_event, purpose_label, score_rows, time_label};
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
    /// The shown chat; attachment paths are relative to the folder of its stage.
    place: Option<Place>,
    /// The chat that keeps the conversations of its agents, when the shown one does.
    keeper: Option<String>,
    /// Where the person stopped to read in the chats that are not on screen.
    tops: HashMap<Place, ListOffset>,
    /// What an empty chat says.
    hint: Option<&'static str>,
    /// The open questions of the latest review; drawn under the latest score card only.
    cards: Entity<QuestionCards>,
    /// The run id of the latest score card that holds a valid review.
    latest_score: Option<String>,
    /// The feature list; drawn under the latest run that writes it.
    table: Entity<FeatureTable>,
    latest_list: Option<String>,
    /// False when the stage is locked.
    open: bool,
    /// The row whose text was copied last.
    copied: Option<usize>,
    /// The score cards that show their criteria.
    open_criteria: HashSet<String>,
    chapters: Vec<Chapter>,
    chapters_open: bool,
    _subs: Vec<Subscription>,
}

pub enum ThreadEvent {
    /// The person wants an ended run to start again.
    Retry(String),
    /// The person sends the same message again.
    Resend(String),
    /// The person changes this message; the new text goes to a new chat.
    Edit { at: RowKey, text: String },
    /// A new chat goes on from this message.
    Fork(RowKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageAction {
    Copy,
    Retry,
    Edit,
    Fork,
}

impl EventEmitter<ThreadEvent> for ThreadView {}

impl ThreadView {
    pub fn new(engine: Arc<Engine>, cx: &mut Context<Self>) -> ThreadView {
        let cards = cx.new(|_| QuestionCards::new(engine.clone()));
        let sub = cx.subscribe(&cards, |this, _, ev: &QuestionCardsEvent, cx| {
            if let QuestionCardsEvent::Resized = ev {
                this.remeasure_run(this.latest_score.clone(), cx);
            }
        });
        let table = cx.new(|_| FeatureTable::new(engine.clone()));
        let table_sub = cx.subscribe(&table, |this, _, ev: &FeatureTableEvent, cx| {
            if let FeatureTableEvent::Resized = ev {
                this.remeasure_run(this.latest_list.clone(), cx);
            }
        });
        let scroller = cx.new(|cx| MessageScrollerState::new(0, cx));
        // The rail marks the chapter on screen.
        let scrolled = cx.observe(&scroller, |_, _, cx| cx.notify());
        ThreadView {
            engine,
            items: vec![],
            live: HashMap::new(),
            open_tools: HashSet::new(),
            scroller,
            score_bar: 80,
            research: (0, 0),
            place: None,
            keeper: None,
            tops: HashMap::new(),
            hint: None,
            cards,
            latest_score: None,
            table,
            latest_list: None,
            open: true,
            copied: None,
            open_criteria: HashSet::new(),
            chapters: vec![],
            chapters_open: false,
            _subs: vec![sub, table_sub, scrolled],
        }
    }

    pub fn cards(&self) -> Entity<QuestionCards> {
        self.cards.clone()
    }

    pub fn table(&self) -> Entity<FeatureTable> {
        self.table.clone()
    }

    /// The open questions and web answers of the shown stage, for the cards.
    pub fn set_questions(
        &mut self,
        questions: Vec<Question>,
        web: BTreeMap<String, WebAnswer>,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        self.open = enabled;
        // The questions belong to the stage: typed answers stay while the person looks at another chat.
        let place = self.place.as_ref().map(|p| (p.project.clone(), p.stage));
        self.cards.update(cx, |c, cx| c.set_data(place, questions, web, enabled, cx));
    }

    /// The stage cannot be read. The cards go away, and their typed answers stay for the next good read.
    pub fn hide_questions(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.cards.update(cx, |c, cx| c.set_data(None, vec![], Default::default(), false, cx));
    }

    fn find_latest_score(&self) -> Option<String> {
        let scored = |item: &ThreadItem| match item {
            ThreadItem::Run(r) if r.purpose == RunPurpose::Score && r.review().is_some() => Some(r.run_id.clone()),
            _ => None,
        };
        self.items.iter().rev().find_map(scored)
    }

    fn find_latest_list(&self) -> Option<String> {
        self.runs().rev().find(|r| r.purpose == RunPurpose::FeatureList).map(|r| r.run_id.clone())
    }

    /// The cards move to the newest score card, and the table to the newest list run: both rows
    /// change height.
    fn update_latest(&mut self, cx: &mut Context<Self>) {
        let (score, list) = (self.find_latest_score(), self.find_latest_list());
        if (&score, &list) != (&self.latest_score, &self.latest_list) {
            let rows = [self.latest_score.take(), self.latest_list.take(), score.clone(), list.clone()];
            (self.latest_score, self.latest_list) = (score, list);
            rows.into_iter().for_each(|id| self.remeasure_run(id, cx));
        }
    }

    fn remeasure_run(&mut self, run_id: Option<String>, cx: &mut Context<Self>) {
        if let Some(i) = run_id.and_then(|id| self.index_of(&id)) {
            self.remeasure(i, cx);
        }
    }

    #[cfg(test)]
    pub fn hint(&self) -> Option<&'static str> {
        self.hint
    }

    pub fn set_place(&mut self, place: Place, keeper: Option<String>, hint: Option<&'static str>, cx: &App) {
        (self.keeper, self.hint) = (keeper, hint);
        if self.place.as_ref() == Some(&place) {
            return;
        }
        if let Some(left) = self.place.replace(place) {
            let scroller = self.scroller.read(cx);
            // At the end, the chat opens at its end again: new lines can come.
            if !scroller.is_following_tail() {
                self.tops.insert(left, scroller.logical_scroll_top());
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn set_items(&mut self, items: Vec<ThreadItem>, cx: &mut Context<Self>) {
        self.items = items;
        (self.latest_score, self.latest_list) = (self.find_latest_score(), self.find_latest_list());
        self.copied = None;
        self.chapters = sdp_core::chapters(&self.items);
        self.chapters_open = false;
        let n = self.items.len();
        let top = self.place.as_ref().and_then(|p| self.tops.remove(p));
        self.scroller.update(cx, |s, cx| {
            s.reset(n, cx);
            if let Some(top) = top {
                s.scroll_to_offset(top, cx);
            }
        });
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
            ThreadEntry::RunStarted { ts, run_id, agent, purpose, level, model, .. } => {
                self.live.entry(run_id.clone()).or_default();
                let run = RunView {
                    run_id,
                    agent,
                    purpose,
                    state: RunState::Running,
                    text: String::new(),
                    structured: None,
                    started: ts,
                    ended: None,
                    level,
                    model,
                    usage: None,
                };
                self.push(ThreadItem::Run(run), cx);
                self.update_latest(cx);
            }
            ThreadEntry::RunEnded { ts, run_id, status, text, structured, model, usage } => {
                self.forget_live(&run_id, status, &text);
                if let Some(i) = self.index_of(&run_id) {
                    if let ThreadItem::Run(r) = &mut self.items[i] {
                        r.state = RunState::Ended(status);
                        r.ended = Some(ts);
                        r.text = text;
                        r.structured = structured;
                        r.usage = usage;
                        r.model = model.or(r.model.take());
                    }
                    self.remeasure(i, cx);
                    self.update_latest(cx);
                }
            }
        }
        self.chapters = sdp_core::chapters(&self.items);
    }

    pub fn show_chapters(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.chapters_open != open {
            self.chapters_open = open;
            cx.notify();
        }
    }

    /// Scrolls to the row where a chapter starts.
    pub fn go_to_chapter(&mut self, index: usize, cx: &mut Context<Self>) {
        self.chapters_open = false;
        self.scroller.update(cx, |s, cx| s.scroll_to_item(index, cx));
        cx.notify();
    }

    /// The chapter on screen: the last one that starts at or above the top row.
    fn chapter_now(&self, cx: &App) -> usize {
        let scroller = self.scroller.read(cx);
        let top = if scroller.is_following_tail() { usize::MAX } else { scroller.logical_scroll_top().item_ix };
        self.chapters.iter().rposition(|c| c.index <= top).unwrap_or(0)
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

    /// The state of a run. The run card, the circles and their hover text all read it here.
    pub fn status_of(&self, run: &RunView) -> CardStatus {
        match run.state {
            RunState::Ended(s) => CardStatus::from_ended(s, &run.text),
            RunState::Running => self.live.get(&run.run_id).map(|l| l.status.clone()).unwrap_or_default(),
        }
    }

    pub fn runs(&self) -> impl DoubleEndedIterator<Item = &RunView> {
        self.items.iter().filter_map(|i| match i {
            ThreadItem::Run(r) => Some(r),
            _ => None,
        })
    }

    /// No later run did the same work.
    fn is_latest(&self, run: &RunView) -> bool {
        let same = |r: &&RunView| r.agent == run.agent && r.purpose == run.purpose;
        self.runs().rev().find(same).is_some_and(|r| r.run_id == run.run_id)
    }

    /// A failed or interrupted run, when no later run did the same work.
    pub fn can_retry(&self, run: &RunView) -> bool {
        let RunState::Ended(status) = run.state else { return false };
        let unfinished = match run.purpose {
            // The brief is the first message of its chat: after that message it has no use.
            RunPurpose::ChatBrief => {
                (status != RunStatus::Done || run.text.trim().is_empty())
                    && !self.items.iter().any(|i| matches!(i, ThreadItem::Person { .. }))
            }
            _ => matches!(status, RunStatus::Failed | RunStatus::Interrupted),
        };
        unfinished && self.is_latest(run)
    }

    /// The actions under a message, and whether each is on. A run that is not over has none.
    pub fn actions(&self, i: usize) -> Vec<(MessageAction, bool)> {
        use MessageAction::*;
        // The agent can also work for another chat that shares its conversation.
        let busy = |agent: &str| {
            self.runs().any(|r| r.agent == agent && r.state == RunState::Running)
                || self
                    .place
                    .as_ref()
                    .is_some_and(|p| self.engine.agent_busy(&p.project, p.stage, self.keeper.as_deref(), agent))
        };
        let free = |agent: &str| self.open && !busy(agent);
        match self.items.get(i) {
            Some(ThreadItem::Person { to_agent, .. }) => {
                let free = to_agent.as_deref().map_or(self.open, free);
                vec![(Copy, true), (Retry, free), (Edit, self.open), (Fork, free)]
            }
            Some(ThreadItem::Run(r)) if r.state != RunState::Running => {
                let mut acts = vec![(Copy, true)];
                if r.purpose != RunPurpose::ChatBrief {
                    // A failed run has its Retry at the top of the card.
                    acts.extend((!self.can_retry(r)).then(|| (Retry, free(&r.agent))));
                    acts.push((Fork, free(&r.agent)));
                }
                acts
            }
            _ => vec![],
        }
    }

    fn act(&mut self, i: usize, action: MessageAction, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(i) else { return };
        let (text, run_id) = match item {
            ThreadItem::Person { text, .. } => (text.clone(), None),
            // The source text, not the drawn one.
            ThreadItem::Run(r) => {
                (r.review().map_or_else(|| r.text.clone(), |v| v.to_markdown()), Some(r.run_id.clone()))
            }
            ThreadItem::System { .. } => return,
        };
        match (action, run_id) {
            (MessageAction::Copy, _) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.copied = Some(i);
                cx.notify();
            }
            (MessageAction::Retry, Some(id)) => cx.emit(ThreadEvent::Retry(id)),
            (MessageAction::Retry, None) => cx.emit(ThreadEvent::Resend(text)),
            (MessageAction::Edit, _) => cx.emit(ThreadEvent::Edit { at: item.key(), text }),
            (MessageAction::Fork, _) => cx.emit(ThreadEvent::Fork(item.key())),
        }
    }

    /// The time and the actions of a message. The row keeps its height; the text shows on hover.
    fn render_actions(&self, i: usize, ts: DateTime<Utc>, me: &WeakEntity<ThreadView>, t: Tokens) -> Div {
        let group = SharedString::from(format!("row-{i}"));
        // Look checks: SDP_SEED_ACTS=1 shows the row without the mouse.
        let seen = cfg!(feature = "dev-seed") && std::env::var_os("SDP_SEED_ACTS").is_some();
        let rest = if seen { 1. } else { 0. };
        let shy = |d: Div| d.opacity(rest).group_hover(group.clone(), |s| s.opacity(1.));
        let mut row = h_flex()
            .h(px(20.))
            .gap_1p5()
            .text_xs()
            .text_color(t.mute)
            .child(shy(div()).font_family(MONO).child(time_label(ts, Utc::now())));
        for (action, on) in self.actions(i) {
            let me = me.clone();
            let label = match action {
                MessageAction::Copy if self.copied == Some(i) => "Copied",
                MessageAction::Copy => "Copy",
                MessageAction::Retry => "Retry",
                MessageAction::Edit => "Edit",
                MessageAction::Fork => "Fork",
            };
            let button = div()
                .id(SharedString::from(format!("act-{i}-{action:?}")))
                .debug_selector(|| format!("act-{i}-{action:?}"))
                .px_0p5()
                .rounded_sm()
                .opacity(if on { rest } else { rest * 0.45 })
                .group_hover(group.clone(), move |s| s.opacity(if on { 1. } else { 0.45 }))
                .child(label)
                .when(on, |d| {
                    d.cursor_pointer()
                        .tab_index(0)
                        .hover(move |s| s.text_color(t.ink))
                        .focus_visible(move |s| s.opacity(1.).bg(t.wash))
                        .on_click(move |_, _, cx| {
                            let _ = me.update(cx, |v, cx| v.act(i, action, cx));
                        })
                });
            row = row.child(shy(div()).child("·")).child(button);
        }
        row
    }

    #[cfg(test)]
    pub fn items_for_test(&self) -> &[ThreadItem] {
        &self.items
    }

    /// The latest run of each research.
    pub fn research_runs(&self) -> impl Iterator<Item = &RunView> {
        let research =
            |r: &&RunView| matches!(r.purpose, RunPurpose::Research { .. } | RunPurpose::QuestionResearch { .. });
        self.runs().filter(research).filter(|r| self.is_latest(r))
    }

    #[cfg(test)]
    pub fn top_row_for_test(&self, cx: &App) -> usize {
        self.scroller.read(cx).logical_scroll_top().item_ix
    }

    #[cfg(test)]
    pub fn scroll_to_row_for_test(&mut self, i: usize, cx: &mut Context<Self>) {
        self.scroller.update(cx, |s, cx| s.scroll_to_item(i, cx));
    }

    /// Adds a row, unless the read of the file was later than this news and holds it already.
    fn push(&mut self, item: ThreadItem, cx: &mut Context<Self>) {
        let key = item.key();
        if self.items.iter().rev().any(|i| i.is(&key)) {
            return;
        }
        self.items.push(item);
        self.scroller.update(cx, |s, cx| {
            s.append(1, cx);
        });
        cx.notify();
    }

    /// Brings a run card to the top. False when the thread has no such run.
    pub fn scroll_to_run(&mut self, run_id: &str, cx: &mut Context<Self>) -> bool {
        let Some(i) = self.index_of(run_id) else { return false };
        self.scroller.update(cx, |s, cx| s.scroll_to_item(i, cx))
    }

    /// Brings the question cards into view; they are part of the latest score card.
    pub fn scroll_to_questions(&mut self, cx: &mut Context<Self>) -> bool {
        self.latest_score.clone().is_some_and(|id| self.scroll_to_run(&id, cx))
    }

    /// Brings the feature table into view; it is part of the latest list run.
    pub fn scroll_to_features(&mut self, cx: &mut Context<Self>) -> bool {
        self.latest_list.clone().is_some_and(|id| self.scroll_to_run(&id, cx))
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
            ThreadItem::Person { ts, author, text, attachments, to_agent } => {
                let to = to_agent.as_ref().map(|a| format!(" → {}", self.engine.agent_name(a))).unwrap_or_default();
                v_flex()
                    .items_end()
                    .gap_1()
                    .child(
                        v_flex()
                            .max_w(px(560.))
                            .gap_1()
                            .px_4()
                            .py_2p5()
                            .rounded(t.radius_card)
                            .bg(t.soft)
                            .child(div().text_xs().text_color(t.mute).child(format!("{author}{to}")))
                            .child(div().text_sm().child(text.clone()))
                            .when_some(self.place.as_ref(), |d, place| {
                                // Thread files can come from teammates: draw only plain files inside this stage.
                                let images = attachments
                                    .iter()
                                    .filter(|a| is_image(a))
                                    .filter_map(|a| self.engine.input_path(&place.project, place.stage, a))
                                    .map(|p| {
                                        img(p).w(px(240.)).h(px(160.)).object_fit(ObjectFit::Contain).rounded_md()
                                    });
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
                    .child(self.render_actions(i, *ts, me, t))
            }
            ThreadItem::System { text, .. } => {
                h_flex().justify_center().child(div().text_xs().text_color(t.mute).child(text.clone()))
            }
            ThreadItem::Run(run) => {
                let latest = self.latest_score.as_deref() == Some(run.run_id.as_str());
                let cards = (latest && !self.cards.read(cx).is_empty()).then(|| self.cards.clone());
                let listed = self.latest_list.as_deref() == Some(run.run_id.as_str());
                let table = (listed && !self.table.read(cx).is_empty()).then(|| self.table.clone());
                let over = run.state != RunState::Running;
                v_flex()
                    .gap_1()
                    .child(self.render_card(run, cards, me, t))
                    .children(table)
                    .children(over.then(|| self.render_actions(i, run.started, me, t)))
            }
        };
        // One centred reading column, at most 760 px wide.
        let group = SharedString::from(format!("row-{i}"));
        h_flex().group(group).justify_center().px_6().py_1().child(row.w_full().max_w(px(760.))).into_any_element()
    }

    fn render_card(
        &self,
        run: &RunView,
        cards: Option<Entity<QuestionCards>>,
        me: &WeakEntity<ThreadView>,
        t: Tokens,
    ) -> Div {
        let live = self.live.get(&run.run_id).cloned().unwrap_or_default();
        let status = self.status_of(run);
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
            })
            .when(self.can_retry(run), |h| {
                let (me, id) = (me.clone(), run_id.clone());
                h.child(Button::new(SharedString::from(format!("retry-{run_id}"))).xsmall().label("Retry").on_click(
                    move |_, _, cx| {
                        let _ = me.update(cx, |_, cx| cx.emit(ThreadEvent::Retry(id.clone())));
                    },
                ))
            });

        // Level, model, time, tokens and cost of the run, as far as they are known.
        let line = crate::state::readout(run.level, run.model.as_deref(), run.usage.as_ref());
        let readout =
            (!line.is_empty()).then(|| div().text_xs().font_family(crate::theme::MONO).text_color(t.mute).child(line));

        let body: AnyElement = match &status {
            CardStatus::Waiting => div().text_sm().text_color(t.mute).child("Waiting to start…").into_any_element(),
            // Plain text while streaming: no Markdown parse on every chunk.
            CardStatus::Running => div().text_sm().child(live.text.clone()).into_any_element(),
            CardStatus::Failed(reason) => div().text_sm().text_color(t.danger).child(reason.clone()).into_any_element(),
            CardStatus::Done if run.purpose == RunPurpose::Score => match run.review() {
                Some(review) => self.render_score(&run.run_id, &review, me, t).into_any_element(),
                None => run_text(run).into_any_element(),
            },
            CardStatus::Done if run.purpose == RunPurpose::FeatureList => {
                let n = run.structured.as_ref().and_then(|s| s["features"].as_array()).map_or(0, Vec::len);
                let text = if n == 1 { "1 feature".to_string() } else { format!("{n} features") };
                div().text_sm().text_color(t.mute).child(text).into_any_element()
            }
            _ => run_text(run).into_any_element(),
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

        v_flex().w_full().gap_2().child(header).children(readout).children(tools).child(body).children(cards)
    }

    pub fn toggle_criteria(&mut self, run_id: &str, cx: &mut Context<Self>) {
        if !self.open_criteria.remove(run_id) {
            self.open_criteria.insert(run_id.to_string());
        }
        self.remeasure_run(Some(run_id.to_string()), cx);
        cx.notify();
    }

    /// The question cards own the questions of the latest score, also when all of them are sent.
    fn lists_questions(&self, run_id: &str) -> bool {
        self.latest_score.as_deref() != Some(run_id)
    }

    fn render_score(&self, run_id: &str, review: &PlanReview, me: &WeakEntity<ThreadView>, t: Tokens) -> Div {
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
                            .child(div().w(px(36.)).font_family(MONO).child(format!("{score}%"))),
                    )
                    .child(div().w_full().text_color(t.mute).child(reason)),
            );
        }
        let (done, n) = self.research;
        let open = self.open_criteria.contains(run_id);
        let asked = review.questions.len();
        let number = |n: String| div().font_family(MONO).child(n);
        let title = h_flex()
            .gap_1()
            .font_weight(FontWeight::SEMIBOLD)
            .child("Score")
            .child(number(total.to_string()).text_color(total_color))
            .when(asked > 0, |h| {
                h.child("·").child(number(asked.to_string())).child(if asked == 1 { "question" } else { "questions" })
            });
        let (me, id) = (me.clone(), run_id.to_string());
        let link = Button::new(SharedString::from(format!("criteria-{run_id}")))
            .xsmall()
            .link()
            .label(format!("{} {} criteria", if open { "Hide" } else { "Show" }, review.criteria.len()))
            .on_click(move |_, _, cx| {
                let _ = me.update(cx, |v, cx| v.toggle_criteria(&id, cx));
            });
        v_flex()
            .gap_2()
            .child(title)
            .child(div().text_sm().child(review.summary.clone()))
            .child(h_flex().child(link))
            .when(open, |d| d.child(rows))
            .when(self.lists_questions(run_id) && asked > 0, |d| {
                d.child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Questions that would raise the score"))
                    .children(review.questions.iter().map(|q| div().text_sm().child(format!("• {}", q.text))))
            })
            .child(div().text_xs().text_color(t.mute).child(if total >= self.score_bar {
                format!("Research {done}/{n}")
            } else {
                format!("Research starts when the score reaches {}.", self.score_bar)
            }))
    }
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
        // Lines of the app, such as "Inputs copied", do not start a talk: the text then stands under them.
        let hint = self.hint.filter(|_| self.items.iter().all(|i| matches!(i, ThreadItem::System { .. })));
        // Look checks: SDP_SEED_RAIL=1 shows the open list without the mouse.
        let seen = cfg!(feature = "dev-seed") && std::env::var_os("SDP_SEED_RAIL").is_some();
        // 1 chapter is no choice.
        let rail = (self.chapters.len() > 1).then(|| Rail {
            chapters: &self.chapters,
            rows: self.items.len(),
            now: self.chapter_now(cx),
            open: self.chapters_open || seen,
        });
        // The table is in the row of the run that wrote the list. A list that came with a sync has none.
        let main = self.place.as_ref().is_some_and(|p| p.stage == StageKind::FeatureLock && p.chat.is_none());
        let table = (main && self.latest_list.is_none() && !self.table.read(cx).is_empty()).then(|| {
            let table = div().w_full().max_w(px(760.)).child(self.table.clone());
            let row = h_flex().justify_center().px_6().py_1().child(table);
            div().id("lone-table").flex_none().max_h(relative(0.7)).overflow_y_scroll().child(row)
        });
        let hint = hint.filter(|_| table.is_none());
        let (hint, under) = if self.items.is_empty() { (hint, None) } else { (None, hint) };
        let chat = div()
            .flex_1()
            .min_h_0()
            .relative()
            .when_some(hint, |d, hint| {
                d.flex().items_center().justify_center().text_sm().text_color(t.mute).child(hint_box(hint))
            })
            .when(hint.is_none(), |d| d.child(rows))
            .children(rail.map(|r| render_rail(r, cx.weak_entity(), t)));
        let under = under.map(|text| {
            h_flex().flex_none().justify_center().pb_6().text_sm().text_color(t.mute).child(hint_box(text))
        });
        v_flex().size_full().child(chat).children(under).children(table)
    }
}

fn hint_box(hint: &'static str) -> Div {
    div().max_w(px(480.)).px_6().text_center().debug_selector(|| "chat-hint".into()).child(hint)
}

fn run_text(run: &RunView) -> TextView {
    markdown(SharedString::from(format!("md-{}", run.run_id)), run.text.clone())
}

/// The address that a link of an agent opens. None: it is drawn as plain text.
fn real_link(url: &str) -> Option<String> {
    sdp_core::safe_link(url).map(|l| l.href)
}

/// Text of an agent as Markdown. The label of a link is free text, so the tooltip names the host.
/// A picture shows its text only: its address could carry text of the project to another computer.
pub fn markdown(id: SharedString, text: String) -> TextView {
    let blocked = |_: &mut Window, _: &mut App| Some(Err(ImageCacheError::Asset("Pictures are not loaded.".into())));
    TextView::markdown(id, text)
        .image_source(move |_| ImageSource::from(blocked))
        .link(|l, _| Some(l.clone().url(real_link(&l.url)?)))
        .link_tooltip(|url, window, cx| {
            let host = sdp_core::safe_link(url).map_or_else(|| url.to_string(), |l| l.host);
            Tooltip::new(format!("Opens {host}")).build(window, cx)
        })
}

#[cfg(test)]
mod tests {
    use super::ThreadView;
    use crate::state::CardStatus;
    use gpui_kit::TestAppContext;
    use sdp_agents::AgentEvent;
    use sdp_core::{CriterionScore, FeatureBrief, PlanReview, RUBRIC, RunPurpose, RunStatus, ThreadEntry, ThreadItem};

    #[test]
    fn a_link_opens_the_parsed_address() {
        use super::real_link;
        assert_eq!(real_link("HTTPS://www.Stripe.com/a").as_deref(), Some("https://www.stripe.com/a"));
        for bad in ["https://stripe.com@evil.test/", "javascript:alert(1)", "file:///etc/passwd", "stripe.com"] {
            assert_eq!(real_link(bad), None, "{bad}");
        }
    }

    #[gpui_kit::test]
    fn only_earlier_scores_list_their_questions(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (view, cx) = cx.add_window_view(|_, cx| ThreadView::new(engine, cx));
        let ts = chrono::Utc::now();
        let score = |s: u8| CriterionScore { id: String::new(), score: s, reason: "ok".into() };
        let review = PlanReview {
            summary: "A CRM.".into(),
            criteria: RUBRIC.iter().map(|(id, _, _)| CriterionScore { id: id.to_string(), ..score(70) }).collect(),
            questions: vec![],
            features: vec![FeatureBrief { name: "Login".into(), summary: "Email login".into() }],
        };
        view.update(cx, |v, cx| {
            for id in ["r1", "r2"] {
                v.on_entry(ThreadEntry::run_started(ts, id, "critic", RunPurpose::Score), cx);
                let json = serde_json::to_value(&review).unwrap();
                v.on_entry(ThreadEntry::run_ended(ts, id, RunStatus::Done, "", Some(json)), cx);
            }
            // Also when every question is sent and no card is left.
            assert!(v.cards().read(cx).is_empty());
            assert_eq!((v.lists_questions("r1"), v.lists_questions("r2")), (true, false));
            assert!(v.open_criteria.is_empty(), "the criteria are closed at first");
            v.toggle_criteria("r2", cx);
            assert!(v.open_criteria.contains("r2"));
            v.toggle_criteria("r2", cx);
            assert!(v.open_criteria.is_empty());
        });
    }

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
            questions: vec![],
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
            v.on_entry(ThreadEntry::run_started(now, "r1", "lead", RunPurpose::Score), cx);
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
            v.on_entry(ThreadEntry::run_ended(now, "r1", RunStatus::Done, "", structured), cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            assert_eq!(v.latest_score.as_deref(), Some("r1"), "the question cards go under this card");
            assert_eq!(v.items.len(), 2);
            assert!(matches!(&v.items[1], ThreadItem::Run(r) if r.structured.is_some()));
            assert!(matches!(&v.items[1], ThreadItem::Run(r) if r.review().is_some() && r.ended.is_some()));
        });
    }
}
