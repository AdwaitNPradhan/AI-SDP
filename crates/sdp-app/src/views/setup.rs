//! First run: choose the studio repo and the agents folder.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::settings::Settings;
use crate::theme::Tokens;

pub struct SetupDone(pub Settings);

#[derive(Clone, Copy)]
enum Which {
    Studio,
    Agents,
}

pub struct SetupView {
    studio: Option<PathBuf>,
    agents: Option<PathBuf>,
    error: Option<String>,
}

impl EventEmitter<SetupDone> for SetupView {}

impl SetupView {
    pub fn new(error: Option<String>) -> SetupView {
        let agents = std::env::current_dir().ok().map(|d| d.join(".claude/agents")).filter(|p| p.is_dir());
        SetupView { studio: None, agents, error }
    }

    fn pick(&mut self, which: Which, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = rx.await else { return };
            let Some(path) = paths.pop() else { return };
            let _ = this.update(cx, |this, cx| {
                match which {
                    Which::Studio => {
                        let agents = path.join(".claude/agents");
                        if this.agents.is_none() && agents.is_dir() {
                            this.agents = Some(agents);
                        }
                        this.studio = Some(path);
                    }
                    Which::Agents => this.agents = Some(path),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let (Some(studio), Some(agents)) = (self.studio.clone(), self.agents.clone()) else {
            self.error = Some("Choose both folders first.".to_string());
            cx.notify();
            return;
        };
        let settings = Settings::new(studio, agents);
        match settings.save() {
            Ok(()) => cx.emit(SetupDone(settings)),
            Err(e) => {
                self.error = Some(format!("Could not save settings to {}: {e}", Settings::path().display()));
                cx.notify();
            }
        }
    }
}

fn row(t: Tokens, id: &'static str, label: &'static str, value: &Option<PathBuf>) -> Div {
    let shown = value.as_ref().map_or("Not chosen".to_string(), |p| p.display().to_string());
    v_flex()
        .gap_1()
        .child(div().text_sm().text_color(t.muted).child(label))
        .child(h_flex().gap_2().child(div().id(id).flex_1().text_sm().child(shown)))
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(t.bg)
            .text_color(t.text)
            .child(
                v_flex()
                    .w(px(520.))
                    .gap_4()
                    .p_6()
                    .rounded_lg()
                    .border_1()
                    .border_color(t.border)
                    .bg(t.panel)
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("Set up AI-SDP"))
                    .child(div().text_sm().text_color(t.muted).child(
                        "The studio repo holds every project's plans and state. The agents folder holds the agent files.",
                    ))
                    .child(row(t, "studio-path", "Studio repo", &self.studio).child(
                        Button::new("pick-studio").label("Choose studio repo…").on_click(
                            cx.listener(|this, _, _, cx| this.pick(Which::Studio, cx)),
                        ),
                    ))
                    .child(row(t, "agents-path", "Agents folder", &self.agents).child(
                        Button::new("pick-agents").label("Choose agents folder…").on_click(
                            cx.listener(|this, _, _, cx| this.pick(Which::Agents, cx)),
                        ),
                    ))
                    .children(self.error.clone().map(|e| div().text_sm().text_color(t.danger).child(e)))
                    .child(
                        h_flex().justify_end().child(
                            Button::new("save-settings")
                                .primary()
                                .label("Save")
                                .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                        ),
                    ),
            )
    }
}
