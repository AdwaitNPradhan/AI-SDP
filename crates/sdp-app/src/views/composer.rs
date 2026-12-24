//! The message box: text, attached or pasted files, model choice, Send.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Enter, Escape, InputEvent, MoveDown, MoveUp, Paste, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{Engine, PersonMessage};
use sdp_core::{Level, ModelChoice, RowKey};

use super::popups::{COMMANDS, Command, Popup, Row, Trigger, filter_agents, parse_command, render_popup, trigger};
use crate::state::{Place, is_image, save_pasted_image};
use crate::theme::Tokens;

fn choice_label(choice: &ModelChoice) -> &str {
    match choice {
        ModelChoice::Auto => "Auto",
        ModelChoice::Level(level) => level.label(),
        ModelChoice::Exact(name) => name,
    }
}

/// Pasted images wait here until they are sent; the engine copies them into the stage inputs.
fn pasted_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("AI-SDP").join("pasted")
}

pub enum ComposerEvent {
    Notice(String),
    /// A message went out.
    Sent,
    /// The sent text is in a new chat, with this id.
    Opened(String),
    /// A `/` command that the workspace runs.
    Command(Command),
}

/// What the person typed and attached, while something else is in the box.
#[derive(Default)]
struct Draft {
    text: String,
    attachments: Vec<PathBuf>,
    model: ModelChoice,
    edit: Option<Box<Edit>>,
}

/// The box holds an earlier message. Send puts the new text in a new chat; the old chat stays.
struct Edit {
    at: RowKey,
    before: Draft,
}

pub struct Composer {
    engine: Arc<Engine>,
    input: Entity<TextareaState>,
    attachments: Vec<PathBuf>,
    /// The person's choice for the next message. It goes back to Auto after a send.
    model: ModelChoice,
    edit: Option<Box<Edit>>,
    /// Some when the typed message goes to the critic: its level, which the person cannot change.
    fixed: Option<Level>,
    target: Option<Place>,
    drafts: HashMap<Place, Draft>,
    /// A text for the box that waits for the window: only the window can write into the box.
    load: Option<String>,
    /// The chats whose brief is already in the box or in a draft.
    briefed: HashSet<Place>,
    /// The open list of agents or commands.
    popup: Option<Popup>,
    /// Why the box takes no text. None: it is open.
    closed: Option<&'static str>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    pub fn new(engine: Arc<Engine>, window: &mut Window, cx: &mut Context<Self>) -> Composer {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Paste a plan or ask a question. @ for agents, / for commands. ⌘↩ sends.")
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { secondary: true, .. } => this.send(window, cx),
            InputEvent::Change => {
                this.update_fixed(cx);
                this.update_popup(cx);
            }
            _ => {}
        });
        Composer {
            engine,
            input,
            attachments: vec![],
            model: ModelChoice::Auto,
            edit: None,
            fixed: None,
            target: None,
            drafts: HashMap::new(),
            load: None,
            briefed: HashSet::new(),
            popup: None,
            closed: None,
            _subs: vec![sub],
        }
    }

    /// The first word of the message decides who gets it, and so whether the level is fixed.
    fn update_fixed(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let level = |p: &Place| self.engine.fixed_level(&p.project, p.stage, p.chat.as_deref(), text.trim());
        // An edit goes to a separate chat, and no message there is a score.
        let fixed = self.target.as_ref().filter(|_| self.edit.is_none()).and_then(level);
        if fixed != self.fixed {
            self.fixed = fixed;
            cx.notify();
        }
    }

    fn update_popup(&mut self, cx: &mut Context<Self>) {
        let was = self.popup.take().is_some();
        let input = self.input.read(cx);
        let text = input.value();
        if let (Some((kind, at)), Some(place)) = (trigger(&text, input.cursor()), &self.target) {
            let query = &text[at.start + 1..at.end];
            let rows = match kind {
                Trigger::Agents => {
                    let stage = self.engine.stage_agents(&place.project, place.stage);
                    let lead = stage.first().cloned().unwrap_or_default();
                    filter_agents(query, &stage, &lead, self.engine.agents()).into_iter().map(Row::Agent).collect()
                }
                Trigger::Commands => {
                    let named = COMMANDS.into_iter().filter(|(name, _)| name[1..].starts_with(query));
                    named.map(|(name, about)| Row::Command(name, about)).collect()
                }
            };
            self.popup = Popup::new(rows, self.engine.agents().count());
        }
        if was || self.popup.is_some() {
            cx.notify();
        }
    }

    /// Puts the row in the box. A command that needs no more words runs at once.
    pub fn pick(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.popup.take().and_then(|p| p.rows.into_iter().nth(row)) else { return };
        let (text, cursor) = (self.input.read(cx).value(), self.input.read(cx).cursor());
        // The cursor can be somewhere else by now.
        if let Some((_, at)) = trigger(&text, cursor) {
            let word = match &row {
                Row::Agent(a) => format!("@{} ", a.id),
                Row::Command(name, _) => format!("{name} "),
            };
            // A command that runs takes the whole text out of the box: it must not take a message with it.
            let alone = text[at.end..].trim().is_empty();
            let (before, after) = (format!("{}{word}", &text[..at.start]), text[at.end..].trim_start().to_string());
            self.input.update(cx, |s, cx| {
                // `insert` leaves the cursor behind the new text.
                s.set_value(after, window, cx);
                s.insert(before, window, cx);
                s.focus(window, cx);
            });
            self.update_fixed(cx);
            if matches!(row, Row::Command(name, _) if alone && !["/research", "/model", "/features"].contains(&name)) {
                self.send(window, cx);
            }
        }
        cx.notify();
    }

    fn run_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if !self.cancel_edit(cx) {
            self.load = Some(String::new());
        }
        self.settle(window, cx);
        match command {
            Command::Model(choice) => self.choose_model(choice, cx),
            // An edit is over now, and the draft before it is back in the box.
            Command::Help if !self.text(cx).is_empty() => {
                let names = COMMANDS.map(|(name, _)| name).join(" ");
                cx.emit(ComposerEvent::Notice(format!("Commands: {names}")));
            }
            Command::Help => {
                self.input.update(cx, |s, cx| s.insert("/", window, cx));
                self.update_popup(cx);
            }
            command => cx.emit(ComposerEvent::Command(command)),
        }
        cx.notify();
    }

    pub fn text(&self, cx: &App) -> String {
        self.load.clone().unwrap_or_else(|| self.input.read(cx).value().to_string())
    }

    /// Puts a draft in the box and gives back what was there.
    fn swap(&mut self, next: Draft, cx: &App) -> Draft {
        let text = self.text(cx);
        self.load = Some(next.text);
        Draft {
            text,
            attachments: std::mem::replace(&mut self.attachments, next.attachments),
            model: std::mem::replace(&mut self.model, next.model),
            edit: std::mem::replace(&mut self.edit, next.edit),
        }
    }

    /// The person changes a message of the thread. Their draft waits.
    pub fn begin_edit(&mut self, at: RowKey, text: String, cx: &mut Context<Self>) {
        self.cancel_edit(cx);
        let before = self.swap(Draft { text, ..Default::default() }, cx);
        self.edit = Some(Box::new(Edit { at, before }));
        self.update_fixed(cx);
        cx.notify();
    }

    /// False when no edit is open.
    pub fn cancel_edit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(edit) = self.edit.take() else { return false };
        self.swap(edit.before, cx);
        self.update_fixed(cx);
        cx.notify();
        true
    }

    /// What the closed box still holds, on 1 line. Without a way to give it up, it stops each restart.
    fn closed_draft(&self, cx: &App) -> Option<String> {
        let text = self.text(cx).split_whitespace().collect::<Vec<_>>().join(" ");
        let holds = !text.is_empty() || !self.attachments.is_empty();
        (self.closed.is_some() && self.edit.is_none() && holds).then_some(text)
    }

    fn discard(&mut self, cx: &mut Context<Self>) {
        self.swap(Draft::default(), cx);
        self.update_fixed(cx);
        cx.notify();
    }

    /// Writes a waiting text into the box. Every use of the box with a window starts here.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.load.take() {
            self.set_text(&text, window, cx);
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let handle = self.input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// The brief of a new chat goes below what the person typed there, once.
    pub fn offer_brief(&mut self, place: Place, brief: &str, cx: &mut Context<Self>) {
        if !self.briefed.insert(place.clone()) {
            return;
        }
        let below = |text: &str| if text.is_empty() { brief.to_string() } else { format!("{text}\n\n{brief}") };
        if self.target.as_ref() == Some(&place) {
            self.load = Some(below(self.text(cx).trim_end()));
            self.update_fixed(cx);
            cx.notify();
        } else {
            let draft = self.drafts.entry(place).or_default();
            draft.text = below(draft.text.trim_end());
        }
    }

    /// The place of a message that is not sent. A new engine would lose it.
    pub fn unsent(&self, cx: &App) -> Option<Place> {
        if !self.text(cx).trim().is_empty() || !self.attachments.is_empty() || self.edit.is_some() {
            return self.target.clone();
        }
        let draft = |d: &Draft| !d.text.trim().is_empty() || !d.attachments.is_empty() || d.edit.is_some();
        self.drafts.iter().find(|(_, d)| draft(d)).map(|(place, _)| place.clone())
    }

    /// Puts text in the box. The library sends no change event for this, so the target is read here.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.load = None;
        self.input.update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        self.update_fixed(cx);
    }

    pub fn choose_model(&mut self, choice: ModelChoice, cx: &mut Context<Self>) {
        self.model = choice;
        cx.notify();
    }

    /// The choice that goes with the next message. None: the app decides.
    pub fn asked_model(&self) -> Option<ModelChoice> {
        (self.fixed.is_none() && self.model != ModelChoice::Auto).then(|| self.model.clone())
    }

    pub fn model_label(&self) -> String {
        match self.fixed {
            Some(level) => format!("critic: {} (fixed)", level.label()),
            None => choice_label(&self.model).to_string(),
        }
    }

    pub fn set_target(&mut self, target: Option<Place>, closed: Option<&'static str>, cx: &mut Context<Self>) {
        if self.target != target {
            self.popup = None;
            let next = target.as_ref().and_then(|t| self.drafts.remove(t)).unwrap_or_default();
            let left = self.swap(next, cx);
            if let Some(place) = self.target.take() {
                self.drafts.insert(place, left);
            }
        }
        (self.target, self.closed) = (target, closed);
        self.update_fixed(cx);
        cx.notify();
    }

    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        let Some(place) = self.target.clone().filter(|_| self.closed.is_none()) else { return };
        let mut text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() && self.attachments.is_empty() {
            return;
        }
        self.popup = None;
        match parse_command(&text) {
            Some(Ok(command)) => return self.run_command(command, window, cx),
            Some(Err(help)) => {
                cx.emit(ComposerEvent::Notice(help));
                return cx.notify();
            }
            None => {}
        }
        if text.is_empty() {
            text = "See the attached files.".to_string();
        }
        self.update_fixed(cx);
        // Auto goes as None, so a model set per agent in project.toml still applies.
        let (attachments, model) = (self.attachments.clone(), self.asked_model());
        let msg = PersonMessage { text, attachments, model, chat: place.chat.clone() };
        let (project, stage) = (place.project.as_str(), place.stage);
        let done = match &self.edit {
            None => self.engine.send_message(project, stage, msg).map(|()| None),
            Some(edit) => self.engine.fork_chat(project, stage, place.chat.clone(), &edit.at, Some(msg)).map(Some),
        };
        match done {
            Ok(fork) => {
                cx.emit(ComposerEvent::Sent);
                let before = self.edit.take().map(|e| e.before).unwrap_or_default();
                let sent = self.swap(before, cx);
                self.settle(window, cx);
                if let Some(fork) = &fork
                    && !fork.from.is_empty()
                {
                    // A brief of the earlier messages is on its way: the person sends the text with it.
                    self.drafts.insert(Place { chat: Some(fork.id.clone()), ..place }, sent);
                } else {
                    let pasted = pasted_dir();
                    for p in sent.attachments.iter().filter(|p| p.starts_with(&pasted)) {
                        let _ = std::fs::remove_file(p);
                    }
                }
                if let Some(fork) = fork {
                    cx.emit(ComposerEvent::Opened(fork.id));
                }
            }
            Err(e) => cx.emit(ComposerEvent::Notice(format!("Message not sent: {e}"))),
        }
        cx.notify();
    }

    #[cfg(test)]
    pub fn input_for_test(&self) -> Entity<TextareaState> {
        self.input.clone()
    }

    #[cfg(any(test, feature = "dev-seed"))]
    pub fn type_for_look(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(window, cx);
        self.input.update(cx, |s, cx| s.insert(text.to_string(), window, cx));
        self.update_popup(cx);
    }

    #[cfg(test)]
    pub fn popup_for_test(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    #[cfg(test)]
    pub fn enabled_for_test(&self) -> bool {
        self.closed.is_none() && self.target.is_some()
    }

    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let rx =
            cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.add_paths(&paths);
                cx.notify();
            });
        })
        .detach();
    }

    fn step_popup(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(popup) = &mut self.popup {
            popup.step(down);
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// ⌘V with a picture and no text on the clipboard attaches the picture. Text always pastes
    /// as text, because rich text from other apps often carries a picture of itself too.
    fn paste_image(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        if item.text().is_some_and(|t| !t.trim().is_empty()) {
            return;
        }
        let image = item.entries().iter().find_map(|e| match e {
            ClipboardEntry::Image(i) => Some(i.clone()),
            _ => None,
        });
        let Some(image) = image else { return };
        cx.stop_propagation();
        match save_pasted_image(&pasted_dir(), image.format, &image.bytes) {
            Ok(Some(path)) => self.attachments.push(path),
            Ok(None) => cx.emit(ComposerEvent::Notice("Paste PNG, JPEG, GIF or WebP images.".to_string())),
            Err(e) => cx.emit(ComposerEvent::Notice(format!("Could not keep the pasted image: {e}"))),
        }
        cx.notify();
    }

    fn add_paths(&mut self, paths: &[PathBuf]) {
        for p in paths {
            if p.is_file() && !self.attachments.contains(p) {
                self.attachments.push(p.clone());
            }
        }
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle(window, cx);
        let t = Tokens::get(cx);
        let mut chips = h_flex().gap_1().flex_wrap();
        for (i, path) in self.attachments.iter().enumerate() {
            let name =
                path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            chips = chips.child(
                h_flex()
                    .gap_1()
                    .px_2()
                    .rounded(t.radius_btn)
                    .bg(t.soft)
                    .text_xs()
                    .when(is_image(&name), |c| c.child(img(path.clone()).size(px(28.)).rounded_sm()))
                    .child(name)
                    .child(
                        Button::new(SharedString::from(format!("unattach-{i}"))).xsmall().ghost().label("×").on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.attachments.remove(i);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        let enabled = self.closed.is_none() && self.target.is_some();
        let model_button = Button::new("model").xsmall().ghost().label(self.model_label());
        let models = if self.fixed.is_some() || !enabled {
            model_button.disabled(true).into_any_element()
        } else {
            let (me, current) = (cx.entity().downgrade(), self.model.clone());
            let choices = [ModelChoice::Auto].into_iter().chain(Level::ALL.map(ModelChoice::Level));
            let choices: Vec<ModelChoice> = choices.collect();
            model_button
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for choice in &choices {
                        let (me, picked) = (me.clone(), choice.clone());
                        let item = PopupMenuItem::new(choice_label(choice).to_string()).checked(*choice == current);
                        menu = menu.item(item.on_click(move |_, _, cx| {
                            let _ = me.update(cx, |this, cx| this.choose_model(picked.clone(), cx));
                        }));
                    }
                    menu
                })
                .into_any_element()
        };
        let bar = h_flex()
            .gap_2()
            .child(
                Button::new("attach")
                    .xsmall()
                    .ghost()
                    .label("Attach files…")
                    .disabled(!enabled)
                    .on_click(cx.listener(|this, _, _, cx| this.pick_files(cx))),
            )
            .child(models)
            .child(div().flex_1())
            .child(
                Button::new("send")
                    .small()
                    .primary()
                    .label("Send")
                    .disabled(!enabled)
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
            );
        let field = v_flex()
            .id("composer")
            .relative()
            .w_full()
            .max_w(px(760.))
            .gap_2()
            .p_2()
            .rounded(t.radius_card)
            .border_1()
            .border_color(t.line)
            .bg(t.card)
            .capture_action(cx.listener(|this, _: &Paste, _, cx| this.paste_image(cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.step_popup(true, cx)))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.step_popup(false, cx)))
            .capture_action(cx.listener(|this, enter: &Enter, window, cx| {
                if let Some(now) = this.popup.as_ref().map(|p| p.now).filter(|_| !enter.secondary && !enter.shift) {
                    cx.stop_propagation();
                    this.pick(now, window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.popup.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .children(self.popup.as_ref().map(|p| render_popup(p, t, cx)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.add_paths(paths.paths());
                cx.notify();
            }))
            .when(self.edit.is_some(), |d| {
                d.child(
                    h_flex()
                        .gap_2()
                        .px_2()
                        .text_xs()
                        .text_color(t.mute)
                        .child("You edit an earlier message. Send puts it in a new chat; this chat stays as it is.")
                        .child(div().flex_1())
                        .child(Button::new("cancel-edit").xsmall().ghost().label("Cancel").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.cancel_edit(cx);
                            },
                        ))),
                )
            })
            .when(!self.attachments.is_empty(), |d| d.child(chips))
            .child(if enabled {
                div().child(Textarea::new(&self.input).appearance(false).h(px(72.)))
            } else {
                let draft = self.closed_draft(cx).map(|text| {
                    let discard = Button::new("discard-draft").xsmall().ghost().label("Discard draft");
                    h_flex()
                        .max_w_full()
                        .gap_2()
                        .text_xs()
                        .child(div().min_w_0().truncate().child(format!("Not sent: {text}")))
                        .child(
                            div()
                                .flex_none()
                                .debug_selector(|| "discard-draft".to_string())
                                .child(discard.on_click(cx.listener(|this, _, _, cx| this.discard(cx)))),
                        )
                });
                div()
                    .h(px(72.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(t.mute)
                    .children(self.closed)
                    .children(draft)
            })
            .child(bar);
        h_flex().flex_none().justify_center().px_6().pt_2().pb_4().child(field)
    }
}
