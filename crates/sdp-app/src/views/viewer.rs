//! The viewer: a result opens in a wide pane on the right, with its outline, sources and actions.

use std::collections::HashSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use sdp_core::{SafeLink, WebAnswer, safe_link};

use super::thread::markdown;
use super::workspace::Workspace;
use crate::theme::{MONO, Tokens};

/// A longer text makes the window slow, so another app opens it.
pub const MAX_BYTES: u64 = 500_000;
/// Limits for a file with very many links: characters of a link text, and links in the list.
const MAX_TITLE: usize = 300;
const MAX_SOURCES: usize = 200;

/// A heading and the text up to the next one. `text` holds the heading line too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// 1 to 6. 0: the text before the first heading.
    pub level: u8,
    pub title: String,
    pub text: String,
}

fn heading(line: &str) -> Option<(u8, String)> {
    let rest = line.trim_start_matches('#');
    let level = line.len() - rest.len();
    let title = rest.trim().trim_end_matches('#').replace(['*', '`'], "");
    let title = title.trim();
    ((1..=6).contains(&level) && rest.starts_with([' ', '\t']) && !title.is_empty())
        .then(|| (level as u8, title.to_string()))
}

/// Splits a document at its headings, and never inside a code block.
pub fn sections(md: &str) -> Vec<Section> {
    let mut out: Vec<Section> = vec![];
    let mut fence: Option<&str> = None;
    for line in md.split_inclusive('\n') {
        let start = line.trim_start();
        let mark = ["```", "~~~"].into_iter().find(|m| start.starts_with(m));
        let title = heading(line).filter(|_| fence.is_none());
        match (fence, mark) {
            (None, Some(m)) => fence = Some(m),
            (Some(open), Some(m)) if open == m => fence = None,
            _ => {}
        }
        match title {
            Some((level, title)) => out.push(Section { level, title, text: line.to_string() }),
            None => match out.last_mut() {
                Some(section) => section.text.push_str(line),
                None => out.push(Section { level: 0, title: String::new(), text: line.to_string() }),
            },
        }
    }
    out
}

/// The headings of a document: level and text.
#[cfg(test)]
pub fn outline(md: &str) -> Vec<(u8, String)> {
    sections(md).into_iter().filter(|s| s.level > 0).map(|s| (s.level, s.title)).collect()
}

/// The text of the link whose "](" ends `before`. A longer text than this counts as no text.
fn link_title(before: &str) -> Option<String> {
    let inside = before.strip_suffix("](")?;
    let mut depth = 0;
    for (i, c) in inside.char_indices().rev().take(MAX_TITLE) {
        match c {
            ']' => depth += 1,
            '[' if depth == 0 => return Some(inside[i + 1..].trim().to_string()).filter(|t| !t.is_empty()),
            '[' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The first web links of a document, each once: title and URL. A bare URL is its own title.
pub fn sources(md: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut seen = HashSet::new();
    let mut from = 0;
    while out.len() < MAX_SOURCES
        && let Some(at) = md[from..].find("http").map(|i| from + i)
    {
        let mut depth = 0;
        let end = md[at..].find(|c: char| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth -= 1;
                depth < 0
            }
            c => c.is_whitespace() || "<>[]\"`|".contains(c),
        });
        let raw = &md[at..end.map_or(md.len(), |e| at + e)];
        from = at + raw.len().max(4);
        let title = link_title(&md[..at]);
        // In a sentence, the last signs are not part of the address.
        let url =
            if title.is_some() { raw } else { raw.trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_', '\'']) };
        let web = url.starts_with("http://") || url.starts_with("https://");
        if web && safe_link(url).is_some() && seen.insert(url) {
            out.push((title.unwrap_or_else(|| url.to_string()), url.to_string()));
        }
    }
    out
}

/// "## Sources" or "## 4. References:", with at least 1 link.
fn lists_sources(part: &Section) -> bool {
    let title = part.title.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
    ["sources", "references"].contains(&title.as_str()) && !sources(&part.text).is_empty()
}

/// What the pane draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Document(Vec<Section>),
    /// The answer of question research. Web text is untrusted: plain text, never Markdown.
    Answer {
        text: String,
        options: Vec<String>,
        links: Vec<(String, String)>,
    },
}

/// None: this file opens in another app.
pub fn body_of(file: &str, bytes: &[u8]) -> Option<Body> {
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    if file.starts_with("answers/") {
        let answer: WebAnswer = serde_json::from_slice(bytes).ok()?;
        answer.validate().ok()?;
        let links =
            sdp_core::clickable_sources(&answer).into_iter().map(|s| (s.title.clone(), s.url.clone())).collect();
        return Some(Body::Answer { text: answer.answer, options: answer.options, links });
    }
    let text = std::str::from_utf8(bytes).ok().filter(|_| file.to_ascii_lowercase().ends_with(".md"))?;
    Some(Body::Document(sections(text)))
}

/// The start of a question about a file, in front of what the person already typed.
pub fn ask_text(title: &str, draft: &str) -> String {
    format!("@product-trend-researcher about \"{}\": {draft}", title.replace('"', "'"))
}

/// The open file.
pub struct Viewer {
    /// "inputs" or "artifacts".
    pub sub: &'static str,
    pub file: String,
    pub title: String,
    pub text: String,
    pub body: Body,
    pub sources: Vec<(String, String)>,
    pub scroll: ScrollHandle,
    copied: bool,
}

impl Viewer {
    pub fn new(sub: &'static str, file: &str, title: &str, bytes: &[u8]) -> Option<Viewer> {
        let body = body_of(file, bytes)?;
        let (text, sources) = match &body {
            Body::Document(_) => {
                let text = String::from_utf8_lossy(bytes).into_owned();
                // A report with a list of its own shows it once.
                let has_list = matches!(&body, Body::Document(parts) if parts.iter().any(lists_sources));
                let links = if has_list { vec![] } else { sources(&text) };
                (text, links)
            }
            Body::Answer { text, links, .. } => (text.clone(), links.clone()),
        };
        let (file, title) = (file.to_string(), title.to_string());
        Some(Viewer { sub, file, title, text, body, sources, scroll: ScrollHandle::new(), copied: false })
    }

    pub fn copy(&mut self, cx: &mut App) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.text.clone()));
        self.copied = true;
    }
}

pub fn render_viewer(v: &Viewer, t: Tokens, cx: &mut Context<Workspace>) -> Div {
    let action = |id: &'static str, label: &'static str| Button::new(id).small().ghost().label(label);
    let bar = h_flex()
        .flex_none()
        .h(px(64.))
        .px_5()
        .gap_1()
        .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(v.title.clone()))
        .child(
            action("ask-file", "Ask in chat")
                .on_click(cx.listener(|this, _, window, cx| this.ask_about_file(window, cx))),
        )
        .child(action("copy-file", if v.copied { "Copied" } else { "Copy" }).on_click(cx.listener(|this, _, _, cx| {
            if let Some(v) = &mut this.viewer {
                v.copy(cx);
            }
            cx.notify();
        })))
        .child(action("find-file", "Open in Finder").on_click(cx.listener(|this, _, _, _| this.show_in_finder())))
        .child(action("close-file", "Close").on_click(cx.listener(|this, _, _, cx| {
            this.viewer = None;
            cx.notify();
        })));

    let mut text = v_flex().id("viewer-text").flex_1().min_h_0().overflow_y_scroll().track_scroll(&v.scroll).px_5();
    let mut outline = v_flex().gap_1();
    let mut rows = 0;
    match &v.body {
        Body::Document(parts) => {
            for (i, part) in parts.iter().enumerate() {
                let id = SharedString::from(format!("view-{}-{i}", v.file));
                text = text.child(div().pb_3().text_sm().child(markdown(id, part.text.clone())));
                if part.level == 0 {
                    continue;
                }
                let scroll = v.scroll.clone();
                rows += 1;
                outline = outline.child(
                    div()
                        .id(SharedString::from(format!("outline-{i}")))
                        .pl(px(10. * f32::from(part.level.min(4) - 1)))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .tab_index(0)
                        .truncate()
                        .hover(move |s| s.text_color(t.ink))
                        .focus_visible(move |s| s.bg(t.wash))
                        .child(part.title.clone())
                        .on_click(move |_, _, _| scroll.scroll_to_top_of_item(i)),
                );
            }
        }
        Body::Answer { text: answer, options, .. } => {
            text = text
                .child(div().pb_3().text_sm().child(answer.clone()))
                .children(options.iter().map(|o| div().text_sm().text_color(t.mute).child(format!("• {o}"))));
        }
    }
    if !v.sources.is_empty() {
        let mut list = v_flex().pt_2().pb_5().gap_1().text_xs().text_color(t.mute).child("Sources");
        for (i, (title, url)) in v.sources.iter().enumerate() {
            // The link text is the host that the link really opens, never the title from the web.
            let Some(SafeLink { host, href }) = safe_link(url) else { continue };
            let title = Some(title).filter(|t| *t != url).cloned();
            list = list.child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("source-{i}")))
                            .xsmall()
                            .link()
                            .label(host)
                            .on_click(move |_, _, cx| cx.open_url(&href)),
                    )
                    .children(title.map(|title| div().flex_1().min_w_0().truncate().child(title))),
            );
        }
        text = text.child(list);
    }
    // 1 heading is no choice.
    let outline = (rows > 1).then(|| {
        div()
            .id("viewer-outline")
            .flex_none()
            .max_h(px(180.))
            .overflow_y_scroll()
            .px_5()
            .pb_3()
            .text_xs()
            .text_color(t.mute)
            .child(outline)
    });
    let kind = div().px_5().pb_2().text_xs().font_family(MONO).text_color(t.mute).truncate().child(v.file.clone());
    v_flex().size_full().bg(t.bg).border_l_1().border_color(t.line).child(bar).child(kind).children(outline).child(text)
}

#[cfg(test)]
mod tests {
    use super::{Body, Viewer, ask_text, body_of, outline, sections, sources};

    #[test]
    fn outline_skips_code() {
        assert_eq!(outline("# A\n```\n# not\n```\n## B"), vec![(1, "A".into()), (2, "B".into())]);
        assert_eq!(outline("~~~\n# not\n```\n# not\n~~~\n### **C** `x` ##"), vec![(3, "C x".into())]);
        assert_eq!(outline("#tag\n####### seven\n#\ntext # no"), vec![], "no heading");
    }

    #[test]
    fn sources_only_web_and_unique() {
        let s = sources(
            "[Stripe](https://stripe.com) [x](javascript:alert(1)) https://stripe.com [f](file:///etc/passwd) see https://adyen.com.",
        );
        assert_eq!(
            s,
            vec![
                ("Stripe".into(), "https://stripe.com".into()),
                ("https://adyen.com".into(), "https://adyen.com".into())
            ]
        );
    }

    #[test]
    fn sources_keep_the_whole_address() {
        let urls = |md: &str| -> Vec<String> { sources(md).into_iter().map(|(_, url)| url).collect() };
        assert_eq!(urls("(see https://a.io/x)."), ["https://a.io/x"]);
        assert_eq!(
            urls("[W](https://en.wikipedia.org/wiki/Rust_(language))"),
            ["https://en.wikipedia.org/wiki/Rust_(language)"]
        );
        assert_eq!(
            urls("[T](https://a.io/t \"Title\") <https://b.io/>, **https://c.io/c**"),
            ["https://a.io/t", "https://b.io/", "https://c.io/c"]
        );
        assert_eq!(urls("https://stripe.com@evil.test/x and https://"), Vec::<String>::new());
        assert_eq!(sources("[ü [b]](https://a.io)"), [("ü [b]".to_string(), "https://a.io".to_string())]);
    }

    /// Web research can hold thousands of links. The window must not wait for them.
    #[test]
    fn a_link_heavy_file_has_a_limit() {
        let many: String = (0..300).map(|i| format!("[T{i}](https://a.io/{i}) ")).collect();
        let found = sources(&many);
        assert_eq!((found.len(), found[199].0.as_str()), (200, "T199"));
        let far = format!("[{}](https://a.io/x)", "t".repeat(400));
        assert_eq!(sources(&far), [("https://a.io/x".to_string(), "https://a.io/x".to_string())]);
    }

    #[test]
    fn a_document_splits_at_its_headings() {
        let md = "Intro\n\n# A\nOne\n```\n# not\n```\n## B\nTwo";
        let parts = sections(md);
        assert_eq!(parts.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["", "A", "B"]);
        assert_eq!(parts.iter().map(|s| s.text.as_str()).collect::<String>(), md, "no text gets lost");
        assert_eq!(sections("# A\nOne").len(), 1, "no empty first part");
        assert_eq!(sections("").len(), 0);
    }

    #[test]
    fn only_readable_files_open_here() {
        assert!(matches!(body_of("research/x.md", b"# A"), Some(Body::Document(parts)) if parts.len() == 1));
        let web = br#"{"answer":"**Stripe**","options":["Stripe","Adyen"],"sources":[{"title":"S","url":"https://stripe.com"},{"title":"x","url":"javascript:1"}]}"#;
        let Some(Body::Answer { text, options, links }) = body_of("answers/r1-q2.json", web) else { panic!() };
        assert_eq!((text.as_str(), options.len(), links.len()), ("**Stripe**", 2, 1));
        assert!(body_of("answers/r1-q2.json", b"{}").is_none());
        assert!(body_of("plan-review.json", b"{}").is_none());
        assert!(body_of("research/x.md", b"\xff\xfe").is_none(), "not text");
        assert!(body_of("research/x.md", &vec![b'x'; 600_000]).is_none(), "too long to draw");
    }

    #[test]
    fn a_report_with_its_own_sources_shows_them_once() {
        let shown = |md: &str| Viewer::new("artifacts", "research/x.md", "X", md.as_bytes()).unwrap().sources.len();
        assert_eq!(shown("# A\nUse [S](https://a.io)."), 1);
        assert_eq!(shown("# A\nUse [S](https://a.io).\n## Sources\n- https://a.io"), 0);
        assert_eq!(shown("# A\nUse [S](https://a.io).\n## 4. References:\n- https://a.io"), 0);
        assert_eq!(shown("# A\nUse [S](https://a.io).\n## Sources\nSee above."), 1, "a section with no link");
        assert_eq!(shown("# A\n## Source code\n[S](https://a.io)"), 1);
    }

    #[test]
    fn ask_keeps_the_draft() {
        assert_eq!(ask_text("Billing \"EU\"", ""), "@product-trend-researcher about \"Billing 'EU'\": ");
        assert_eq!(ask_text("Billing", "why?"), "@product-trend-researcher about \"Billing\": why?");
    }
}
