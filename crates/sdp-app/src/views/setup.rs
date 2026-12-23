//! First run: choose the studio repo. The agents ship with the app.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::v_flex;
use gpui_kit::*;

use crate::settings::Settings;
use crate::theme::Tokens;

pub struct SetupDone(pub Settings);

pub struct SetupView {
    studio: Option<PathBuf>,
    error: Option<String>,
}

impl EventEmitter<SetupDone> for SetupView {}

impl SetupView {
    pub fn new(error: Option<String>) -> SetupView {
        SetupView { studio: None, error }
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        let rx =
            cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = rx.await else { return };
            let Some(path) = paths.pop() else { return };
            let _ = this.update(cx, |this, cx| {
                this.studio = Some(path);
                this.error = None;
                cx.notify();
            });
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(studio) = self.studio.clone() else {
            self.error = Some("Choose a folder first.".to_string());
            cx.notify();
            return;
        };
        let settings = Settings::new(studio);
        match settings.save() {
            Ok(()) => cx.emit(SetupDone(settings)),
            Err(e) => {
                self.error = Some(format!("Could not save settings to {}: {e}", Settings::path().display()));
                cx.notify();
            }
        }
    }
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let shown = self.studio.as_ref().map_or("No folder chosen".to_string(), |p| p.display().to_string());
        v_flex().size_full().items_center().justify_center().bg(t.bg).text_color(t.text).child(
            v_flex()
                .w(px(520.))
                .gap_4()
                .p_6()
                .rounded_lg()
                .border_1()
                .border_color(t.border)
                .bg(t.panel)
                .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("Welcome to AI-SDP"))
                .child(
                    div()
                        .text_sm()
                        .text_color(t.muted)
                        .child("Choose a folder for your projects. AI-SDP keeps plans and chats there, in git."),
                )
                .child(div().id("studio-path").text_sm().child(shown))
                .child(
                    Button::new("pick-studio")
                        .label("Choose folder…")
                        .on_click(cx.listener(|this, _, _, cx| this.pick(cx))),
                )
                .children(self.error.clone().map(|e| div().text_sm().text_color(t.danger).child(e)))
                .child(
                    v_flex().items_end().child(
                        Button::new("save-settings")
                            .primary()
                            .label("Start")
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
                ),
        )
    }
}
