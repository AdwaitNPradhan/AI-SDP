//! The XP line of the sidebar, the page with the 8 badges, and the toast for a new badge.

use std::collections::BTreeSet;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use sdp_core::game::{Badge, Progress, level};

use super::parts::badge;
use super::workspace::Workspace;
use crate::theme::{MONO, Tokens};

/// The earned badges that the person has not seen yet.
pub fn new_badges<'a>(badges: &'a [Badge], seen: &BTreeSet<String>) -> Vec<&'a Badge> {
    badges.iter().filter(|b| b.earned.is_some() && !seen.contains(b.id)).collect()
}

pub fn toast_text(new: &[&Badge]) -> String {
    let titles: Vec<&str> = new.iter().map(|b| b.title).collect();
    format!("Badge{} unlocked: {}", if new.len() == 1 { "" } else { "s" }, titles.join(", "))
}

/// "Lv 2 · 420/600 XP · 4-day streak" of a project. None: of all projects together.
pub fn xp_line(p: &Progress, project: Option<&str>) -> String {
    let of = |(slug, xp): &(String, u32)| project.is_none_or(|s| s == slug).then_some(*xp);
    let now = level(p.projects.iter().filter_map(of).fold(0, u32::saturating_add));
    let mut line = format!("Lv {} · {}/{} XP", now.level, now.into, now.need);
    if p.streak > 0 {
        line.push_str(&format!(" · {}-day streak", p.streak));
    }
    line
}

/// The last lines of the sidebar.
pub fn render_xp(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> Option<Div> {
    let project = ws.selected.as_ref().map(|(slug, _)| slug.as_str());
    let line = xp_line(ws.progress.as_ref()?, project);
    Some(
        v_flex()
            .gap_1()
            .items_start()
            .child(div().px_2().text_xs().font_family(MONO).text_color(t.mute).child(line))
            .child(
                Button::new("achievements")
                    .xsmall()
                    .ghost()
                    .label("Achievements")
                    .on_click(cx.listener(|this, _, _, cx| this.show_achievements(!this.achievements_open(), cx))),
            ),
    )
}

pub fn render_achievements(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> AnyElement {
    let nothing = Progress::default();
    let p = ws.progress.as_ref().unwrap_or(&nothing);
    let earned = p.badges.iter().filter(|b| b.earned.is_some()).count();
    let state = |b: &Badge| match b.earned {
        Some(at) => format!("Earned {}", at.with_timezone(&chrono::Local).format("%-d %b %Y")),
        None if b.id == "streak-7" && p.streak > 0 => format!("Now {} of 7", p.streak),
        None => "Not yet".to_string(),
    };
    let mut grid = div().grid().grid_cols(2).gap_x_8().gap_y_6().pt_6();
    for b in &p.badges {
        grid = grid.child(badge(b, state(b), t));
    }
    let head = h_flex()
        .gap_3()
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Achievements"))
        .child(div().text_sm().font_family(MONO).text_color(t.mute).child(format!("{earned}/{}", p.badges.len())))
        .child(div().flex_1())
        .child(
            Button::new("close-achievements")
                .small()
                .ghost()
                .label("Close")
                .on_click(cx.listener(|this, _, _, cx| this.show_achievements(false, cx))),
        );
    let total = format!("All projects: {}", xp_line(p, None));
    div()
        .id("achievements-page")
        .size_full()
        .overflow_y_scroll()
        .child(
            h_flex().justify_center().px_6().py_6().child(
                v_flex()
                    .w_full()
                    .max_w(px(760.))
                    .child(head)
                    .child(div().pt_1().text_xs().font_family(MONO).text_color(t.mute).child(total))
                    .child(grid),
            ),
        )
        .into_any_element()
}

pub fn render_toast(text: String, t: Tokens) -> impl IntoElement {
    div()
        .absolute()
        // Under the header, so that it covers no button.
        .top(px(72.))
        .right_6()
        .px_4()
        .py_2()
        .rounded(t.radius_card)
        .bg(t.accent)
        .text_color(t.on_accent)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .shadow_md()
        .child(text)
        .with_animation("toast", Animation::new(std::time::Duration::from_millis(200)), |d, at| d.opacity(at))
}

#[cfg(test)]
mod tests {
    use super::{new_badges, toast_text, xp_line};
    use sdp_core::game::{Progress, achievements};

    fn badges(earned: &[&str]) -> Vec<sdp_core::game::Badge> {
        let mut all = achievements(&[], chrono::Local::now().fixed_offset().offset().to_owned());
        for b in &mut all {
            b.earned = earned.contains(&b.id).then(chrono::Utc::now);
        }
        all
    }

    #[test]
    fn new_badges_excludes_seen() {
        let all = badges(&["first-lock", "researcher"]);
        let ids = |seen: &[&str]| -> Vec<&str> {
            let seen = seen.iter().map(|s| s.to_string()).collect();
            new_badges(&all, &seen).iter().map(|b| b.id).collect()
        };
        assert_eq!(ids(&[]), ["first-lock", "researcher"]);
        assert_eq!(ids(&["first-lock", "gone-badge"]), ["researcher"]);
        assert_eq!(ids(&["first-lock", "researcher"]), Vec::<&str>::new());
    }

    #[test]
    fn toast_names_every_new_badge() {
        let all = badges(&["first-lock", "researcher"]);
        let new = new_badges(&all, &Default::default());
        assert_eq!(toast_text(&new[..1]), "Badge unlocked: First Lock");
        assert_eq!(toast_text(&new), "Badges unlocked: First Lock, Researcher");
    }

    #[test]
    fn xp_line_reads_like_the_spec() {
        let p = Progress { projects: vec![("acme-crm".into(), 420), ("b".into(), 10)], streak: 4, badges: vec![] };
        assert_eq!(xp_line(&p, Some("acme-crm")), "Lv 2 · 420/600 XP · 4-day streak");
        assert_eq!(xp_line(&Progress { streak: 0, ..p.clone() }, Some("b")), "Lv 1 · 10/200 XP");
        assert_eq!(xp_line(&p, None), "Lv 2 · 430/600 XP · 4-day streak", "no project: the total");
    }
}
