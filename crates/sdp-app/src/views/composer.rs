//! The message box: text, dropped files, model choice, Send.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{Engine, PersonMessage};
use sdp_core::StageKind;

use crate::theme::Tokens;

const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];

pub enum ComposerEvent {
    Notice(String),
}

pub struct Composer {
    engine: Arc<Engine>,
    input: Entity<TextareaState>,
    attachments: Vec<PathBuf>,
    model: String,
    target: Option<(String, StageKind)>,
    enabled: bool,
    _subs: Vec<Subscription>,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    pub fn new(engine: Arc<Engine>, window: &mut Window, cx: &mut Context<Self>) -> Composer {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder("Paste the plan, ask a question, or @agent …  (⌘↩ sends)")
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { secondary: true, .. } = ev {
                this.send(window, cx);
            }
        });
        let model = engine.default_model().to_string();
        Composer { engine, input, attachments: vec![], model, target: None, enabled: true, _subs: vec![sub] }
    }

    pub fn set_target(&mut self, target: Option<(String, StageKind)>, enabled: bool, cx: &mut Context<Self>) {
        if self.target != target {
            self.attachments.clear();
        }
        (self.target, self.enabled) = (target, enabled);
        cx.notify();
    }

    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.target.clone().filter(|_| self.enabled) else { return };
        let mut text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() && self.attachments.is_empty() {
            return;
        }
        if text.is_empty() {
            text = "See the attached files.".to_string();
        }
        // The default goes as None, so a model set per agent in project.toml still applies.
        let model = (self.model != self.engine.default_model()).then(|| self.model.clone());
        let msg = PersonMessage { text, attachments: self.attachments.clone(), model };
        match self.engine.send_message(&slug, stage, msg) {
            Ok(()) => {
                self.attachments.clear();
                self.input.update(cx, |s, cx| s.set_value("", window, cx));
            }
            Err(e) => cx.emit(ComposerEvent::Notice(format!("Message not sent: {e}"))),
        }
        cx.notify();
    }

    #[cfg(test)]
    pub fn input_for_test(&self) -> Entity<TextareaState> {
        self.input.clone()
    }

    #[cfg(test)]
    pub fn enabled_for_test(&self) -> bool {
        self.enabled && self.target.is_some()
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let mut chips = h_flex().gap_1().flex_wrap();
        for (i, path) in self.attachments.iter().enumerate() {
            let name =
                path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            chips = chips.child(
                h_flex()
                    .gap_1()
                    .px_2()
                    .rounded_md()
                    .bg(t.panel)
                    .border_1()
                    .border_color(t.border)
                    .text_xs()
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
        let mut models = h_flex().gap_1();
        for m in MODELS {
            let b = Button::new(SharedString::from(format!("model-{m}"))).xsmall().label(format!("Claude · {m}"));
            let b = if self.model == m { b.primary() } else { b.ghost() };
            models = models.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.model = m.to_string();
                cx.notify();
            })));
        }
        let enabled = self.enabled && self.target.is_some();
        v_flex()
            .id("composer")
            .gap_2()
            .p_3()
            .border_t_1()
            .border_color(t.border)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.add_paths(paths.paths());
                cx.notify();
            }))
            .when(!self.attachments.is_empty(), |d| d.child(chips))
            .child(if enabled {
                div().child(Textarea::new(&self.input).h(px(96.)))
            } else {
                div()
                    .h(px(96.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .border_1()
                    .border_color(t.border)
                    .text_sm()
                    .text_color(t.muted)
                    .child("Stage locked")
            })
            .child(
                h_flex().gap_2().child(models).child(div().flex_1()).child(
                    Button::new("send")
                        .primary()
                        .label("Send")
                        .disabled(!enabled)
                        .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                ),
            )
    }
}
