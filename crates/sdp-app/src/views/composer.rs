//! The message box: text, attached or pasted files, model choice, Send.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Paste, Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{Engine, PersonMessage};
use sdp_core::StageKind;

use crate::state::{is_image, save_pasted_image};
use crate::theme::Tokens;

const MODELS: [(&str, &str); 3] = [("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")];

/// Pasted images wait here until they are sent; the engine copies them into the stage inputs.
fn pasted_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("AI-SDP").join("pasted")
}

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
            TextareaState::new(window, cx)
                .placeholder("Paste a plan or ask a question. Use @name to ask one agent. ⌘↩ sends.")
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
                let pasted = pasted_dir();
                for p in self.attachments.drain(..) {
                    if p.starts_with(&pasted) {
                        let _ = std::fs::remove_file(&p);
                    }
                }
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
        let mut models = h_flex().gap_1();
        for (m, label) in MODELS {
            let b = Button::new(SharedString::from(format!("model-{m}"))).xsmall().label(label);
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
            .capture_action(cx.listener(|this, _: &Paste, _, cx| this.paste_image(cx)))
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
                    .child("This stage is locked.")
            })
            .child(
                h_flex()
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
                            .primary()
                            .label("Send")
                            .disabled(!enabled)
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                    ),
            )
    }
}
