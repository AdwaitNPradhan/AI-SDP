//! The scroll rail: 1 dash for each chapter of the thread, and the list that opens from it.

use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::Chapter;

use super::thread::ThreadView;
use crate::theme::Tokens;

const RAIL_WIDTH: f32 = 34.;
const LIST_WIDTH: f32 = 280.;

pub struct Rail<'a> {
    pub chapters: &'a [Chapter],
    /// The number of rows in the thread.
    pub rows: usize,
    /// The chapter on screen.
    pub now: usize,
    pub open: bool,
}

/// The dashes stand where their chapters are in the thread. A hover, a click or Enter opens the list.
pub fn render_rail(rail: Rail, me: WeakEntity<ThreadView>, t: Tokens) -> Stateful<Div> {
    let Rail { chapters, rows, now, open } = rail;
    let dash = |(i, c): (usize, &Chapter)| {
        let (width, color) = if i == now { (20., t.ink) } else { (12., t.mute.opacity(0.45)) };
        let top = relative(c.index as f32 / rows.max(1) as f32);
        div().absolute().left(px(10.)).top(top).w(px(width)).h(px(2.)).rounded_full().bg(color)
    };
    let list = |me: &WeakEntity<ThreadView>| {
        let rows = chapters.iter().enumerate().map(|(i, c)| {
            let (me, index) = (me.clone(), c.index);
            h_flex()
                .id(("chapter", i))
                .debug_selector(|| format!("chapter-{i}"))
                .px_3()
                .py_1()
                .text_sm()
                .text_color(if i == now { t.ink } else { t.mute })
                .cursor_pointer()
                .tab_index(0)
                .hover(move |s| s.bg(t.wash).text_color(t.ink))
                .focus_visible(move |s| s.bg(t.wash))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = me.update(cx, |v, cx| v.go_to_chapter(index, cx));
                })
                .child(div().truncate().child(c.title.clone()))
        });
        div()
            .id("chapters")
            .absolute()
            .left(px(RAIL_WIDTH))
            .top(px(12.))
            .w(px(LIST_WIDTH - 12.))
            .max_h(relative(0.8))
            .overflow_y_scroll()
            .py_1()
            .bg(t.card)
            .border_1()
            .border_color(t.line)
            .rounded(t.radius_card)
            .shadow_md()
            .children(rows)
    };
    let (on_hover, on_click) = (me.clone(), me.clone());
    div()
        .id("rail")
        .debug_selector(|| "rail".into())
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        // The open list is a part of the rail, so the mouse can go to it.
        .w(px(if open { RAIL_WIDTH + LIST_WIDTH } else { RAIL_WIDTH }))
        .tab_index(0)
        .focus_visible(move |s| s.bg(t.wash))
        .on_hover(move |inside, _, cx| {
            let _ = on_hover.update(cx, |v, cx| v.show_chapters(*inside, cx));
        })
        .on_click(move |_, _, cx| {
            let _ = on_click.update(cx, |v, cx| v.show_chapters(true, cx));
        })
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(16.))
                .bottom(px(24.))
                .w(px(RAIL_WIDTH))
                .children(chapters.iter().enumerate().map(dash)),
        )
        .when(open, |d| d.child(list(&me)))
}
