//! Question cards under the latest plan review. The person picks a suggested answer, writes
//! another, or skips; one button sends every answer and starts the next score round.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::Engine;
use sdp_core::{Answer, Question, RUBRIC, StageKind, WebAnswer, safe_link};

use super::parts::chip;
use crate::theme::{MONO, Tokens};

/// What the person did with one card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardState {
    /// The picked suggested answer, as an index into `card_options`.
    pub choice: Option<usize>,
    /// The text of "Other…". It wins over a picked answer.
    pub other: String,
    pub skipped: bool,
    /// The person accepted the answer that question research found.
    pub web_checked: bool,
}

/// The suggested answers of a card: from the web when research found some, else from the critic.
pub fn card_options<'a>(q: &'a Question, web: Option<&'a WebAnswer>) -> &'a [String] {
    match web {
        Some(w) if !w.options.is_empty() => &w.options,
        _ => &q.options,
    }
}

/// The answer of a card. None when the card is skipped, has no pick and no "Other…" text, or
/// is a web card that the person has not checked.
pub fn card_answer(q: &Question, web: Option<&WebAnswer>, s: &CardState) -> Option<String> {
    if s.skipped {
        return None;
    }
    let other = s.other.trim();
    if !other.is_empty() {
        return Some(other.to_string());
    }
    if let Some(i) = s.choice {
        return card_options(q, web).get(i).cloned();
    }
    web.filter(|_| s.web_checked).map(|w| w.answer.clone())
}

/// The answer text came from question research: the person accepted it or picked one of its options.
fn from_web(web: Option<&WebAnswer>, s: &CardState) -> bool {
    let Some(w) = web else { return false };
    let picked_web_option = s.choice.is_some() && !w.options.is_empty();
    s.other.trim().is_empty() && (picked_web_option || (s.choice.is_none() && s.web_checked))
}

/// The points that the open questions are worth, about.
pub fn total_gain(qs: &[Question], answered: &BTreeSet<String>) -> u32 {
    qs.iter().filter(|q| !answered.contains(&q.id)).map(|q| u32::from(q.gain)).sum()
}

pub enum QuestionCardsEvent {
    Notice(String),
    /// The height of the block changed: the thread must measure its row again.
    Resized,
}

pub struct QuestionCards {
    engine: Arc<Engine>,
    place: Option<(String, StageKind)>,
    /// The open questions of the latest review.
    questions: Vec<Question>,
    web: BTreeMap<String, WebAnswer>,
    states: BTreeMap<String, CardState>,
    /// The "Other…" fields that are open, by question id.
    inputs: HashMap<String, (Entity<InputState>, Subscription)>,
    /// Web answers that this view already reported as checked.
    marked: HashSet<String>,
    /// False when the stage takes no messages (locked).
    enabled: bool,
}

impl EventEmitter<QuestionCardsEvent> for QuestionCards {}

impl QuestionCards {
    pub fn new(engine: Arc<Engine>) -> QuestionCards {
        QuestionCards {
            engine,
            place: None,
            questions: vec![],
            web: BTreeMap::new(),
            states: BTreeMap::new(),
            inputs: HashMap::new(),
            marked: HashSet::new(),
            enabled: true,
        }
    }

    /// The open questions of the shown stage. Card states of questions that stay are kept.
    pub fn set_data(
        &mut self,
        place: Option<(String, StageKind)>,
        questions: Vec<Question>,
        web: BTreeMap<String, WebAnswer>,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        if self.place != place {
            self.states.clear();
            self.inputs.clear();
            self.marked.clear();
        }
        let ids: BTreeSet<&str> = questions.iter().map(|q| q.id.as_str()).collect();
        self.states.retain(|id, _| ids.contains(id.as_str()));
        self.inputs.retain(|id, _| ids.contains(id.as_str()));
        // A pick approves the text that was on screen. When the question or its web answer changed
        // (a new score, a new research result), the pick no longer points at that text: drop it.
        for q in &questions {
            let same_question = self.questions.iter().any(|old| old == q);
            if !(same_question && self.web.get(&q.id) == web.get(&q.id)) {
                if let Some(s) = self.states.get_mut(&q.id) {
                    (s.choice, s.web_checked) = (None, false);
                }
                self.marked.remove(&q.id);
            }
        }
        if (&self.place, &self.questions, &self.web, self.enabled) == (&place, &questions, &web, enabled) {
            return;
        }
        (self.place, self.questions, self.web, self.enabled) = (place, questions, web, enabled);
        cx.emit(QuestionCardsEvent::Resized);
        cx.notify();
    }

    pub fn is_empty(&self) -> bool {
        self.questions.is_empty()
    }

    #[cfg(test)]
    pub fn open_ids(&self) -> Vec<&str> {
        self.questions.iter().map(|q| q.id.as_str()).collect()
    }

    /// The card state with the text of its "Other…" field.
    fn state(&self, id: &str, cx: &App) -> CardState {
        let mut s = self.states.get(id).cloned().unwrap_or_default();
        if let Some((input, _)) = self.inputs.get(id) {
            s.other = input.read(cx).value().to_string();
        }
        s
    }

    fn answers(&self, cx: &App) -> Vec<Answer> {
        let answer = |q: &Question| {
            let (web, s) = (self.web.get(&q.id), self.state(&q.id, cx));
            card_answer(q, web, &s).map(|text| Answer {
                question_id: q.id.clone(),
                criterion: q.criterion.clone(),
                question: q.text.clone(),
                text,
                from_web: from_web(web, &s),
            })
        };
        self.questions.iter().filter_map(answer).collect()
    }

    pub fn can_send(&self, cx: &App) -> bool {
        self.enabled && !self.answers(cx).is_empty()
    }

    /// Picks a suggested answer; a second click on it removes the pick.
    pub fn choose(&mut self, id: &str, i: usize, cx: &mut Context<Self>) {
        let s = self.states.entry(id.to_string()).or_default();
        s.choice = if s.choice == Some(i) { None } else { Some(i) };
        s.skipped = false;
        if s.choice.is_some() && self.web.get(id).is_some_and(|w| !w.options.is_empty()) {
            self.mark_checked(id);
        }
        cx.notify();
    }

    /// Accepts the answer that question research found; a second click takes it back.
    pub fn accept_web(&mut self, id: &str, cx: &mut Context<Self>) {
        let s = self.states.entry(id.to_string()).or_default();
        s.web_checked = !s.web_checked;
        s.choice = None;
        s.skipped = false;
        if s.web_checked {
            self.mark_checked(id);
        }
        cx.notify();
    }

    pub fn skip(&mut self, id: &str, cx: &mut Context<Self>) {
        let s = self.states.entry(id.to_string()).or_default();
        s.skipped = !s.skipped;
        cx.emit(QuestionCardsEvent::Resized);
        cx.notify();
    }

    /// Tells the engine once for each question. The event only feeds the progress record, so an
    /// error (no web answer on disk any more) is not shown.
    fn mark_checked(&mut self, id: &str) {
        if self.marked.insert(id.to_string())
            && let Some((slug, stage)) = &self.place
        {
            let _ = self.engine.mark_web_checked(slug, *stage, id);
        }
    }

    fn ensure_input(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some((input, _)) = self.inputs.get(id) {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Your answer"));
        // The Send button follows what the person types.
        let sub = cx.observe(&input, |_, _, cx| cx.notify());
        self.inputs.insert(id.to_string(), (input.clone(), sub));
        input
    }

    fn open_other(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.ensure_input(id, window, cx);
        input.update(cx, |s, cx| s.focus(window, cx));
        self.states.entry(id.to_string()).or_default().skipped = false;
        cx.emit(QuestionCardsEvent::Resized);
        cx.notify();
    }

    /// Sends every answered card, then the critic scores the plan again.
    pub fn send(&mut self, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.place.clone().filter(|_| self.enabled) else { return };
        let answers = self.answers(cx);
        if answers.is_empty() {
            return;
        }
        let sent: BTreeSet<String> = answers.iter().map(|a| a.question_id.clone()).collect();
        match self.engine.submit_answers(&slug, stage, answers) {
            Ok(()) => {
                self.questions.retain(|q| !sent.contains(&q.id));
                self.states.clear();
                self.inputs.clear();
                cx.emit(QuestionCardsEvent::Resized);
            }
            Err(e) => cx.emit(QuestionCardsEvent::Notice(format!("Answers not sent: {e}"))),
        }
        cx.notify();
    }

    fn option_chip(id: String, label: &str, on: bool, t: Tokens) -> Button {
        if on {
            Button::new(SharedString::from(id)).small().primary().rounded(ButtonRounded::Large).label(label.to_string())
        } else {
            chip(SharedString::from(id), label, t)
        }
    }

    fn render_card(&self, n: usize, q: &Question, t: Tokens, cx: &Context<Self>) -> Div {
        let id = q.id.clone();
        let web = self.web.get(&q.id);
        let s = self.state(&q.id, cx);
        let answered = card_answer(q, web, &s).is_some();
        let typed = !s.other.trim().is_empty();
        let criterion = RUBRIC.iter().find(|(rid, _, _)| *rid == q.criterion).map(|(_, label, _)| *label);

        let head = h_flex()
            .gap_2p5()
            .items_start()
            .child(div().w(px(22.)).pt_0p5().font_family(MONO).text_xs().text_color(t.mute).child(format!("Q{n}")))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(q.text.clone()))
                    .when_some(criterion, |d, label| d.child(div().text_xs().text_color(t.mute).child(label))),
            )
            .when(web.is_some(), |h| {
                let (label, bg, fg) = if answered {
                    ("From web, checked", t.wash, t.accent)
                } else {
                    ("From web, check", t.warn_bg, t.warn)
                };
                h.child(div().px_2().rounded_md().bg(bg).text_color(fg).text_xs().whitespace_nowrap().child(label))
            })
            .when(q.gain > 0, |h| {
                h.child(div().font_family(MONO).text_xs().text_color(t.accent).child(format!("+{}", q.gain)))
            });

        let skip = |label: &'static str| {
            let id = id.clone();
            Button::new(SharedString::from(format!("skip-{id}")))
                .xsmall()
                .ghost()
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.skip(&id, cx)))
        };
        if s.skipped {
            let row = h_flex().pl(px(32.)).gap_2().items_center();
            let note = div().text_xs().text_color(t.mute).child("Skipped. It stays open.");
            return v_flex()
                .py_2p5()
                .gap_1p5()
                .border_t_1()
                .border_color(t.line)
                .child(head)
                .child(row.child(note).child(skip("Undo")));
        }

        let mut row = h_flex().pl(px(32.)).gap_1p5().flex_wrap().items_center();
        if web.is_some() {
            let on = s.web_checked && s.choice.is_none() && !typed;
            let wid = id.clone();
            row = row.child(
                Self::option_chip(format!("web-{id}"), "Use this answer", on, t)
                    .on_click(cx.listener(move |this, _, _, cx| this.accept_web(&wid, cx))),
            );
        }
        for (i, option) in card_options(q, web).iter().enumerate() {
            let on = s.choice == Some(i) && !typed;
            let oid = id.clone();
            row = row.child(
                Self::option_chip(format!("opt-{id}-{i}"), option, on, t)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(&oid, i, cx))),
            );
        }
        row = match self.inputs.get(&q.id) {
            Some((input, _)) => row.child(div().w(px(260.)).child(Input::new(input).small())),
            None => {
                let oid = id.clone();
                row.child(
                    chip(SharedString::from(format!("other-{id}")), "Other…", t)
                        .on_click(cx.listener(move |this, _, window, cx| this.open_other(&oid, window, cx))),
                )
            }
        };
        row = row.child(skip("Skip"));

        let found = web.map(|w| {
            let mut line = h_flex().pl(px(32.)).gap_1p5().flex_wrap().items_center().text_xs().text_color(t.mute);
            // The link text is the host that the link really opens, never the title from the web.
            let links: Vec<_> = w.sources.iter().filter_map(|s| safe_link(&s.url)).take(3).collect();
            if !links.is_empty() {
                line = line.child("Source:");
            }
            for (i, link) in links.into_iter().enumerate() {
                line = line.child(
                    Button::new(SharedString::from(format!("src-{id}-{i}")))
                        .xsmall()
                        .link()
                        .label(link.host)
                        .on_click(move |_, _, cx| cx.open_url(&link.href)),
                );
            }
            // Web text is untrusted: plain text, never Markdown.
            v_flex().gap_1().child(div().pl(px(32.)).text_sm().child(w.answer.clone())).child(line)
        });

        v_flex().py_2p5().gap_1p5().border_t_1().border_color(t.line).child(head).children(found).child(row)
    }
}

impl Render for QuestionCards {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        if self.questions.is_empty() {
            return div();
        }
        // A card with no suggested answer shows its text field at once.
        let bare: Vec<String> = self
            .questions
            .iter()
            .filter(|q| !self.web.contains_key(&q.id) && q.options.is_empty())
            .map(|q| q.id.clone())
            .collect();
        for id in bare {
            self.ensure_input(&id, window, cx);
        }
        let n = self.questions.len();
        let gain = total_gain(&self.questions, &BTreeSet::new());
        let title = h_flex()
            .py_2p5()
            .gap_1()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().font_family(MONO).child(n.to_string()))
            .child(if n == 1 { "question" } else { "questions" })
            .when(gain > 0, |h| h.child("· about").child(div().font_family(MONO).child(format!("+{gain}"))));
        let mut block = v_flex()
            .w_full()
            .px_4()
            .pb_3()
            .rounded(t.radius_card)
            .bg(t.card)
            .border_1()
            .border_color(t.line)
            .child(title);
        for (i, q) in self.questions.iter().enumerate() {
            block = block.child(self.render_card(i + 1, q, t, cx));
        }
        block.child(
            h_flex().justify_end().pt_2().border_t_1().border_color(t.line).child(
                Button::new("send-answers")
                    .small()
                    .primary()
                    .label("Send answers and re-score")
                    .disabled(!self.can_send(cx))
                    .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use gpui_kit::TestAppContext;
    use sdp_core::{ProjectConfig, Question, StageKind, Track, WebAnswer};

    use super::{CardState, QuestionCards, card_answer, total_gain};

    fn question(id: &str, web: bool, options: &[&str]) -> Question {
        Question {
            id: id.into(),
            text: format!("Question {id}?"),
            criterion: "acceptance".into(),
            gain: 4,
            options: options.iter().map(|o| o.to_string()).collect(),
            web,
        }
    }

    fn web(answer: &str) -> WebAnswer {
        WebAnswer { answer: answer.into(), options: vec![], sources: vec![] }
    }

    fn three() -> (Vec<Question>, BTreeMap<String, WebAnswer>) {
        let qs = vec![
            question("r1-q1", false, &["Client PM", "You", "Both"]),
            question("r1-q2", true, &["Stripe", "Adyen"]),
            question("r1-q3", false, &[]),
        ];
        (qs, BTreeMap::from([("r1-q2".to_string(), web("Stripe"))]))
    }

    #[test]
    fn web_card_needs_a_check() {
        let q = question("r1-q2", true, &["Stripe", "Adyen"]);
        let w = web("Stripe");
        assert_eq!(card_answer(&q, Some(&w), &CardState::default()), None);
        let checked = CardState { web_checked: true, ..Default::default() };
        assert_eq!(card_answer(&q, Some(&w), &checked).as_deref(), Some("Stripe"));
        let picked = CardState { choice: Some(1), ..Default::default() };
        assert_eq!(card_answer(&q, Some(&w), &picked).as_deref(), Some("Adyen"));
    }

    #[test]
    fn other_text_wins_and_skip_clears() {
        let q = question("r1-q1", false, &["Client PM", "You", "Both"]);
        let pick = CardState { choice: Some(2), ..Default::default() };
        assert_eq!(card_answer(&q, None, &pick).as_deref(), Some("Both"));
        let other = CardState { other: " Legal ".into(), ..pick.clone() };
        assert_eq!(card_answer(&q, None, &other).as_deref(), Some("Legal"));
        assert_eq!(card_answer(&q, None, &CardState { skipped: true, ..pick }), None);
        assert_eq!(card_answer(&q, None, &CardState { choice: Some(9), ..Default::default() }), None);
    }

    #[test]
    fn gain_counts_open_questions_only() {
        let (qs, _) = three();
        assert_eq!(total_gain(&qs, &BTreeSet::new()), 12);
        assert_eq!(total_gain(&qs, &BTreeSet::from(["r1-q2".to_string()])), 8);
    }

    #[gpui_kit::test]
    fn send_enabled_after_one_answer(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (view, cx) = cx.add_window_view(|_, _| QuestionCards::new(engine));
        let (qs, webs) = three();
        view.update(cx, |v, cx| v.set_data(None, qs, webs, true, cx));
        cx.run_until_parked();
        view.read_with(cx, |v, cx| assert!(!v.can_send(cx)));
        view.update(cx, |v, cx| v.choose("r1-q1", 0, cx));
        cx.run_until_parked();
        view.read_with(cx, |v, cx| assert!(v.can_send(cx)));
        view.update(cx, |v, cx| v.skip("r1-q1", cx));
        cx.run_until_parked();
        view.read_with(cx, |v, cx| assert!(!v.can_send(cx)));
    }

    /// A pick is an approval of the text on screen. New text under it needs a new pick.
    #[gpui_kit::test]
    fn a_changed_answer_resets_the_pick(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (view, cx) = cx.add_window_view(|_, _| QuestionCards::new(engine));
        let (qs, webs) = three();
        view.update(cx, |v, cx| {
            v.set_data(None, qs.clone(), webs.clone(), true, cx);
            v.accept_web("r1-q2", cx);
            v.choose("r1-q1", 0, cx);
        });
        view.read_with(cx, |v, cx| assert_eq!(v.answers(cx).len(), 2));
        // The same data again keeps the picks.
        view.update(cx, |v, cx| v.set_data(None, qs.clone(), webs.clone(), true, cx));
        view.read_with(cx, |v, cx| assert_eq!(v.answers(cx).len(), 2));
        // New research text for q2, and new options for q1: both picks are gone.
        let mut qs2 = qs.clone();
        qs2[0].options = vec!["Nobody".into(), "Client PM".into()];
        let webs2 = BTreeMap::from([("r1-q2".to_string(), web("Pay with something else"))]);
        view.update(cx, |v, cx| v.set_data(None, qs2, webs2, true, cx));
        view.read_with(cx, |v, cx| assert!(v.answers(cx).is_empty()));
    }

    #[gpui_kit::test]
    fn a_locked_stage_cannot_send(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (view, cx) = cx.add_window_view(|_, _| QuestionCards::new(engine));
        let (qs, webs) = three();
        view.update(cx, |v, cx| {
            v.set_data(None, qs, webs, false, cx);
            v.choose("r1-q1", 0, cx);
        });
        view.read_with(cx, |v, cx| assert!(!v.can_send(cx)));
    }

    #[gpui_kit::test]
    fn send_saves_answers_and_removes_the_cards(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = te.engine.clone();
        let (view, cx) = cx.add_window_view(|_, _| QuestionCards::new(engine));
        let (qs, webs) = three();
        let place = Some(("acme-crm".to_string(), StageKind::Discuss));
        view.update(cx, |v, cx| {
            v.set_data(place, qs, webs, true, cx);
            v.choose("r1-q1", 2, cx);
            v.accept_web("r1-q2", cx);
            v.send(cx);
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| assert_eq!(v.open_ids(), ["r1-q3"]));
        let stage = te.dir.path().join("studio/projects/acme-crm/stages").join(StageKind::Discuss.dir_name());
        let md = std::fs::read_to_string(stage.join("inputs/answers.md")).unwrap();
        assert!(md.contains("- Q (acceptance, r1-q1): Question r1-q1?\n  A: Both"), "{md}");
        assert!(md.contains("- Q (acceptance, r1-q2, from web, checked): Question r1-q2?\n  A: Stripe"), "{md}");
    }
}
