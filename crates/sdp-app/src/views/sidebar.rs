//! Projects, stages and chats. The selected project is open; the others show their six stage dots.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::{Memory, StageKind};

use super::achievements::render_xp;
use super::parts::stage_dots;
use super::workspace::Workspace;
use crate::shell::notifier::prefs;
use crate::shell::pages::{Page, SettingsSection, page_title};
use crate::state::{current_stage, stage_mark, status_name};
use crate::theme::{MONO, Tokens};

pub fn render_sidebar(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> impl IntoElement {
    let on_stage = ws.page == Page::Stage;
    let muted = prefs(cx).muted_projects;
    let mut list = v_flex().gap_2();
    for p in &ws.projects {
        let slug = p.config.slug.clone();
        let shown = ws.selected.as_ref().filter(|(s, _)| *s == slug).map(|(_, k)| *k);
        let active = shown.unwrap_or_else(|| current_stage(&p.stages));
        let dots: Vec<_> = p.stages.iter().map(|(k, s)| (*k, s.status, s.score)).collect();
        let head_slug = slug.clone();
        let mut block = v_flex().gap_px().child(
            h_flex()
                .id(SharedString::from(format!("project-{slug}")))
                .gap_2()
                .px_2()
                .py_1p5()
                .rounded(t.radius_btn)
                .cursor_pointer()
                .hover(|d| d.bg(t.soft))
                .on_click(cx.listener(move |this, _, _, cx| this.select(head_slug.clone(), active, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(if shown.is_some() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                        .text_color(if shown.is_some() { t.ink } else { t.mute })
                        .child(p.config.name.clone()),
                )
                .children(muted.contains(&slug).then(|| div().text_xs().text_color(t.mute).child("Muted")))
                .child(stage_dots(&dots, active, t))
                .child(row_menu(&slug, &p.config.name, muted.contains(&slug), cx)),
        );
        if shown.is_some() {
            for (stage, state) in &p.stages {
                let selected = shown == Some(*stage);
                let (row_slug, row_stage) = (slug.clone(), *stage);
                let status = status_name(state.status);
                block = block.child(
                    h_flex()
                        .id(SharedString::from(format!("stage-{slug}-{}", stage.dir_name())))
                        .gap_2()
                        .pl_4()
                        .pr_2()
                        .py_1p5()
                        .rounded(t.radius_btn)
                        .cursor_pointer()
                        .text_sm()
                        .text_color(if selected && on_stage { t.ink } else { t.mute })
                        .when(selected && on_stage, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .hover(|d| d.bg(t.soft))
                        .on_click(cx.listener(move |this, _, _, cx| this.select(row_slug.clone(), row_stage, cx)))
                        .tooltip(move |window, cx| Tooltip::new(status).build(window, cx))
                        .child(div().w(px(14.)).text_xs().child(stage_mark(state.status)))
                        .child(div().flex_1().child(stage.label()))
                        .children(state.score.map(|s| div().font_family(MONO).text_xs().child(s.to_string()))),
                );
                if selected {
                    block = block.child(render_chats(ws, &slug, *stage, t, cx));
                }
            }
        }
        list = list.child(block);
    }
    if ws.projects.is_empty() {
        let (name, text) = match ws.home.read(cx).unreadable() {
            true => ("projects-refused", "The projects cannot be read."),
            false => ("no-projects", "No projects yet."),
        };
        let line = div().debug_selector(|| name.to_string()).px_2().text_sm().text_color(t.mute).child(text);
        list = list.child(line);
    }
    v_flex()
        .w(px(248.))
        .h_full()
        .flex_none()
        .bg(t.side)
        .p_3()
        .gap_3()
        .child(v_flex().gap_px().child(page_row(ws, Page::Home, waits_on_you(ws, cx), t, cx)).child(page_row(
            ws,
            Page::Office,
            0,
            t,
            cx,
        )))
        .child(
            h_flex().justify_between().px_2().child(div().text_xs().text_color(t.mute).child("Projects")).child(
                Button::new("new-project")
                    .xsmall()
                    .ghost()
                    .label("+")
                    .accessibility_label("New project")
                    .tooltip("New project")
                    .on_click(cx.listener(|this, _, window, cx| this.open_new_project(window, cx))),
            ),
        )
        .child(div().id("project-list").flex_1().overflow_y_scroll().child(list))
        .child(v_flex().gap_px().child(page_row(ws, Page::Agents, 0, t, cx)).child(page_row(
            ws,
            Page::Settings(SettingsSection::General),
            0,
            t,
            cx,
        )))
        .children(render_xp(ws, t, cx))
}

/// The menu of a project row.
fn row_menu(slug: &str, name: &str, muted: bool, cx: &mut Context<Workspace>) -> impl IntoElement {
    let (me, slug) = (cx.weak_entity(), slug.to_string());
    let id = format!("project-menu-{slug}");
    let button = Button::new(SharedString::from(&id))
        .xsmall()
        .ghost()
        .label("⋯")
        .accessibility_label(format!("Menu of {name}"))
        .dropdown_menu(move |menu, _, _| {
            let (me, slug) = (me.clone(), slug.clone());
            menu.item(PopupMenuItem::new("Mute notifications").checked(muted).on_click(move |_, _, cx| {
                let _ = me.update(cx, |ws, cx| ws.toggle_project_mute(&slug, cx));
            }))
        });
    // The row below opens the project at a click.
    div()
        .id(SharedString::from(format!("{id}-box")))
        .debug_selector(move || id)
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(button)
}

/// The things that need the person: the rows of "Needs you" on Home.
pub fn waits_on_you(ws: &Workspace, cx: &App) -> usize {
    ws.alerts.len() + ws.home.read(cx).data.as_ref().map_or(0, |d| d.needs.len())
}

/// A row that opens a page; the open page looks like the open chat. `count`: a number at its right, not for 0.
fn page_row(ws: &Workspace, page: Page, count: usize, t: Tokens, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let label = page_title(&page);
    let open = ws.new_project.is_none() && std::mem::discriminant(&ws.page) == std::mem::discriminant(&page);
    h_flex()
        .id(label)
        .role(Role::Button)
        .aria_label(match count {
            0 => label.to_string(),
            1 => format!("{label}, 1 thing needs you"),
            n => format!("{label}, {n} things need you"),
        })
        .tab_index(0)
        .justify_between()
        .px_2()
        .py_1p5()
        .rounded(t.radius_btn)
        .cursor_pointer()
        .text_sm()
        .text_color(if open { t.ink } else { t.mute })
        .hover(move |s| s.bg(t.soft))
        .focus_visible(move |s| s.bg(t.wash))
        .when(open, |d| d.bg(t.card).shadow_xs().font_weight(FontWeight::MEDIUM))
        .child(label)
        .children((count > 0).then(|| div().font_family(MONO).text_xs().text_color(t.mute).child(count.to_string())))
        .on_click(cx.listener(move |this, _, _, cx| this.open_page(page.clone(), cx)))
}

/// The chats of the shown stage, and how to start another one.
fn render_chats(ws: &Workspace, slug: &str, stage: StageKind, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let row = |id: &str| {
        h_flex()
            .id(SharedString::from(format!("chat-{id}")))
            .gap_2()
            .px_2()
            .py_1()
            .rounded(t.radius_btn)
            .cursor_pointer()
            .text_sm()
            .tab_index(0)
            .hover(move |s| s.bg(t.soft))
            .focus_visible(move |s| s.bg(t.wash))
    };
    let mut list = v_flex().ml(px(30.)).pb_1().gap_px();
    for chat in &ws.chats {
        let (id, place) = (chat.id.clone(), chat.place().map(str::to_string));
        let title = div().flex_1().min_w_0().truncate().child(chat.title.clone());
        if let Some(picked) = &ws.picked {
            let on = picked.contains(&id);
            list = list.child(
                row(&id)
                    .when(on, |d| d.bg(t.wash))
                    .child(div().w(px(12.)).text_xs().text_color(t.accent).child(if on { "✓" } else { "" }))
                    .child(title)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_pick(&id, cx))),
            );
            continue;
        }
        let open = ws.page == Page::Stage && ws.chat == place;
        let slug = slug.to_string();
        let memory = match chat.memory {
            Memory::Shared => "Shared memory",
            Memory::Separate => "Separate memory",
        };
        list = list.child(
            row(&id)
                .text_color(if open { t.ink } else { t.mute })
                .when(open, |d| d.bg(t.card).shadow_xs().font_weight(FontWeight::MEDIUM))
                .tooltip(move |window, cx| Tooltip::new(memory).build(window, cx))
                .child(title)
                .on_click(cx.listener(move |this, _, _, cx| this.open_chat(slug.clone(), stage, place.clone(), cx))),
        );
    }
    if let Some(picked) = &ws.picked {
        return list.child(div().px_2().pt_1().text_xs().text_color(t.mute).child("Pick 2 chats to sum up.")).child(
            h_flex()
                .gap_1()
                .px_1()
                .child(
                    Button::new("pick-start")
                        .xsmall()
                        .primary()
                        .label("Start")
                        .disabled(picked.len() != 2)
                        .on_click(cx.listener(|this, _, _, cx| this.start_brief_chat(cx))),
                )
                .child(
                    Button::new("pick-cancel")
                        .xsmall()
                        .ghost()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.close_picker(cx))),
                ),
        );
    }
    let button = Button::new("new-chat").xsmall().ghost().label("+ New chat");
    if !ws.stage_open() {
        return list.child(h_flex().child(button.disabled(true).tooltip("This stage is locked.")));
    }
    let (me, enough) = (ws.me.clone(), ws.chats.len() > 1);
    list.child(h_flex().child(button.dropdown_menu(move |menu, _, _| {
        let start = |label: &'static str, memory: Memory| {
            let me = me.clone();
            PopupMenuItem::new(label).on_click(move |_, window, cx| {
                let _ = me.update(cx, |ws, cx| {
                    ws.new_chat(memory, None, cx);
                    ws.composer.clone().update(cx, |c, cx| c.focus(window, cx));
                });
            })
        };
        let pick = me.clone();
        menu.item(start("Shared memory", Memory::Shared)).item(start("Separate memory", Memory::Separate)).item(
            PopupMenuItem::new("From 2 chats…").disabled(!enough).on_click(move |_, _, cx| {
                let _ = pick.update(cx, |ws, cx| ws.pick_chats(cx));
            }),
        )
    })))
}
