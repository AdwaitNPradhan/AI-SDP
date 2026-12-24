//! The new project form, shown in the main area.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use sdp_core::{ProjectConfig, Track, slugify};

use crate::shell::store::SettingsStore;
use crate::theme::Tokens;

pub enum NewProjectEvent {
    Create(ProjectConfig),
    Cancel,
}

pub struct NewProjectForm {
    name: Entity<InputState>,
    client: Entity<InputState>,
    score_bar: Entity<InputState>,
    /// The score that the form started with.
    first_score: String,
    stack: Entity<TextareaState>,
    track: Track,
    error: Option<String>,
}

impl EventEmitter<NewProjectEvent> for NewProjectForm {}

impl NewProjectForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> NewProjectForm {
        let score = cx.try_global::<SettingsStore>().map_or(80, |s| s.settings.prefs.new_project_score_bar);
        NewProjectForm {
            name: cx.new(|cx| InputState::new(window, cx).placeholder("Acme CRM")),
            client: cx.new(|cx| InputState::new(window, cx).placeholder("Acme Ltd")),
            first_score: score.to_string(),
            score_bar: cx.new(|cx| InputState::new(window, cx).default_value(score.to_string())),
            stack: cx.new(|cx| TextareaState::new(window, cx).placeholder("Rust, Postgres, React … (optional)")),
            track: Track::Fixed,
            error: None,
        }
    }

    pub fn focus_name(&self, window: &mut Window, cx: &mut App) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    /// The person typed something here. A new engine would lose it.
    pub fn has_text(&self, cx: &App) -> bool {
        let typed = |text: &str| !text.trim().is_empty();
        typed(&self.name.read(cx).value())
            || typed(&self.client.read(cx).value())
            || typed(&self.stack.read(cx).value())
            || self.score_bar.read(cx).value().trim() != self.first_score
    }

    #[cfg(test)]
    pub fn name_text(&self, cx: &App) -> String {
        self.name.read(cx).value().to_string()
    }

    #[cfg(test)]
    pub fn score_text(&self, cx: &App) -> String {
        self.score_bar.read(cx).value().to_string()
    }

    pub fn set_error(&mut self, error: String, cx: &mut Context<Self>) {
        self.error = Some(error);
        cx.notify();
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_string();
        let client = self.client.read(cx).value().trim().to_string();
        if slugify(&name).is_empty() {
            return self.set_error("Give the project a name with at least one letter or digit.".to_string(), cx);
        }
        let bar = self.score_bar.read(cx).value().trim().parse::<u8>().ok().filter(|b| (1..=100).contains(b));
        let Some(score_bar) = bar else {
            return self.set_error("Use a number from 1 to 100 for the score.".to_string(), cx);
        };
        let mut cfg = ProjectConfig::new(&name, &client, self.track);
        cfg.score_bar = score_bar;
        cfg.stack_brief = self.stack.read(cx).value().trim().to_string();
        cx.emit(NewProjectEvent::Create(cfg));
    }
}

fn field(t: Tokens, label: &'static str, input: impl IntoElement) -> Div {
    v_flex().gap_1().child(div().text_sm().text_color(t.mute).child(label)).child(input)
}

impl Render for NewProjectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let track_button = |id: &'static str, label: &'static str, track: Track, current: Track| {
            let b = Button::new(id).label(label);
            let b = if track == current { b.primary() } else { b };
            b.on_click(cx.listener(move |this, _, _, cx| {
                this.track = track;
                cx.notify();
            }))
        };
        v_flex()
            .w(px(560.))
            .gap_4()
            .p_6()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("New project"))
            .child(field(t, "Name", Input::new(&self.name)))
            .child(field(t, "Client", Input::new(&self.client)))
            .child(field(
                t,
                "Billing",
                h_flex()
                    .gap_2()
                    .child(track_button("track-fixed", "One-time payment", Track::Fixed, self.track))
                    .child(track_button("track-retainer", "Monthly", Track::Retainer, self.track)),
            ))
            .child(field(t, "Score needed to pass (1–100)", Input::new(&self.score_bar)))
            .child(field(t, "Stack brief", Textarea::new(&self.stack)))
            .children(self.error.clone().map(|e| div().text_sm().text_color(t.danger).child(e)))
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("cancel-project")
                            .label("Cancel")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(NewProjectEvent::Cancel))),
                    )
                    .child(
                        Button::new("create-project")
                            .primary()
                            .label("Create")
                            .on_click(cx.listener(|this, _, _, cx| this.create(cx))),
                    ),
            )
    }
}
