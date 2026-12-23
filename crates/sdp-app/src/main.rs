//! Spike window: proves the GPUI and gpui-component APIs this app needs exist in 0.3 / 1.1.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::text::TextView;
use gpui_kit::component::v_flex;
use gpui_kit::*;

struct Spike {
    input: Entity<TextareaState>,
    scroller: Entity<MessageScrollerState>,
}

impl Spike {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            input: cx.new(|cx| TextareaState::new(window, cx).placeholder("Type here")),
            scroller: cx.new(|cx| MessageScrollerState::new(3, cx)),
        }
    }
}

impl Render for Spike {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("spike")
            .size_full()
            .gap_2()
            .p_4()
            .on_drop(|paths: &ExternalPaths, _, _| println!("dropped: {:?}", paths.paths()))
            .child(TextView::markdown("md", "# AI-SDP\n\nSpike **window**."))
            .child(
                div().h(px(120.)).child(MessageScroller::new("rows", self.scroller.clone(), |i, _, _| {
                    div().child(format!("row {i}"))
                })),
            )
            .child(Textarea::new(&self.input))
            .child(Button::new("pick").primary().label("Pick folder").on_click(|_, _, cx| {
                let rx = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: None,
                });
                cx.background_spawn(async move {
                    println!("picked: {:?}", rx.await);
                })
                .detach();
            }))
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions { title: Some("AI-SDP".into()), ..Default::default() }),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| Spike::new(window, cx)),
        )
        .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::Spike;
    use gpui_kit::{AppContext as _, TestAppContext};

    #[gpui_kit::test]
    fn spike_opens(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (_view, _cx) = cx.add_window_view(|window, cx| Spike::new(window, cx));
    }
}
