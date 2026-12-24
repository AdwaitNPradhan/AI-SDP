//! The diff of a task: its files, its lines, and the notes of the person on the lines.
//! The text of a diff is untrusted: it is plain text, never Markdown, so no link or image comes from it.
#![allow(dead_code)] // task C4 (board and task detail) opens this view and removes this line

use std::collections::BTreeMap;
use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{MONO, Tokens};

/// A longer diff shows only its files.
pub const MAX_LINES: usize = 5000;
/// A longer line is cut on the screen: a file without line breaks makes the window slow.
const MAX_CHARS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Added,
    Removed,
    Same,
    /// "@@ … @@", or a word of git about the file. It takes no note.
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// The line number in the new file. For a removed line: in the old file.
    pub number: u32,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Change {
    #[default]
    Edited,
    New,
    Removed,
    Renamed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDiff {
    pub path: String,
    /// The earlier name of a renamed file.
    pub from: Option<String>,
    pub change: Change,
    pub binary: bool,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<DiffLine>,
}

/// Text of a diff for the screen and for a message: 1 line, with no sign that can hide or turn the text around it.
fn clean(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    text.replace('\t', "    ").chars().map(|c| if hidden(c) { '\u{fffd}' } else { c }).collect()
}

/// A path of git without its "a/" or "b/". Git writes a name with special signs as "\303\244.txt" in quotes.
fn path_of(raw: &str) -> String {
    let raw = raw.trim_end_matches('\t');
    let name = match raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(quoted) => unquote(quoted),
        None => raw.to_string(),
    };
    clean(name.strip_prefix("a/").or_else(|| name.strip_prefix("b/")).unwrap_or(&name))
}

fn unquote(text: &str) -> String {
    let mut out: Vec<u8> = vec![];
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        rest = tail;
        if *first != b'\\' {
            out.push(*first);
            continue;
        }
        let digits = rest.iter().take(3).take_while(|b| matches!(b, b'0'..=b'7')).count();
        if digits == 3 {
            out.push(rest[..3].iter().fold(0u8, |n, b| n.wrapping_mul(8).wrapping_add(b - b'0')));
            rest = &rest[3..];
        } else if let [sign, tail @ ..] = rest {
            out.push(match sign {
                b'n' => b'\n',
                b't' => b'\t',
                b'r' => b'\r',
                other => *other,
            });
            rest = tail;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The name in "a/x b/x". A rename has its names in lines of their own.
fn header_path(both: &str) -> String {
    let half = both.get(both.len().div_ceil(2)..).unwrap_or(both);
    path_of(half.trim_start())
}

/// "@@ -3,2 +4 @@": the first line and the count of the old and of the new part.
fn hunk(line: &str) -> Option<[(u32, u32); 2]> {
    let (old, rest) = line.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    let part = |text: &str| match text.split_once(',') {
        Some((at, count)) => Some((at.parse().ok()?, count.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    };
    Some([part(old)?, part(new)?])
}

/// The files of the output of `git diff`.
pub fn parse_diff(text: &str) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = vec![];
    // The next line numbers, and how many lines of the open part come. Only the counts tell "+++" in a file
    // from the "+++" of git.
    let [mut old, mut new] = [(0u32, 0u32); 2];
    for line in text.lines() {
        // A diff that was cut ends inside a part: each line of a part starts with 1 of these signs.
        if !line.is_empty() && !line.starts_with([' ', '+', '-', '\\']) {
            (old.1, new.1) = (0, 0);
        }
        if let Some(both) = line.strip_prefix("diff --git ") {
            files.push(FileDiff { path: header_path(both), ..Default::default() });
            continue;
        }
        let Some(file) = files.last_mut() else { continue };
        if (old.1, new.1) != (0, 0) {
            let (kind, number) = match line.chars().next() {
                Some('+') => (LineKind::Added, new.0),
                Some('-') => (LineKind::Removed, old.0),
                Some('\\') => (LineKind::Info, 0),
                _ => (LineKind::Same, new.0),
            };
            let step = |part: &mut (u32, u32)| *part = (part.0.saturating_add(1), part.1.saturating_sub(1));
            if matches!(kind, LineKind::Removed | LineKind::Same) {
                step(&mut old);
            }
            if matches!(kind, LineKind::Added | LineKind::Same) {
                step(&mut new);
            }
            file.added += usize::from(kind == LineKind::Added);
            file.removed += usize::from(kind == LineKind::Removed);
            let text = if kind == LineKind::Info { line } else { line.get(1..).unwrap_or_default() };
            file.lines.push(DiffLine { kind, number, text: clean(text) });
        } else if let Some(parts) = hunk(line) {
            [old, new] = parts;
            file.lines.push(DiffLine { kind: LineKind::Info, number: 0, text: clean(line) });
        } else if line.starts_with('\\') {
            file.lines.push(DiffLine { kind: LineKind::Info, number: 0, text: clean(line) });
        } else if line.starts_with("new file mode ") {
            file.change = Change::New;
        } else if line.starts_with("deleted file mode ") {
            file.change = Change::Removed;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            (file.change, file.from) = (Change::Renamed, Some(path_of(from)));
        } else if let Some(to) = line.strip_prefix("rename to ") {
            file.path = path_of(to);
        } else if let Some(path) = line.strip_prefix("--- ").or_else(|| line.strip_prefix("+++ ")) {
            if path != "/dev/null" {
                file.path = path_of(path);
            }
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            file.binary = true;
        }
    }
    files
}

/// Where a note is. `removed`: the number counts in the old file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NotePlace {
    pub file: String,
    pub line: u32,
    pub removed: bool,
}

impl NotePlace {
    fn label(&self) -> String {
        let removed = if self.removed { " (removed)" } else { "" };
        format!("{}, line {}{removed}", self.file, self.line)
    }
}

/// All notes as 1 message to the coder.
pub fn notes_message(notes: &BTreeMap<NotePlace, String>) -> String {
    let lines = notes.iter().map(|(place, text)| format!("- {}: {text}", place.label()));
    std::iter::once("Notes on your changes:".to_string()).chain(lines).collect::<Vec<_>>().join("\n")
}

pub enum DiffEvent {
    /// 1 message with all notes. The notes stay until `sent`, so a send that fails loses nothing.
    Retry(String),
    OpenFolder,
}

/// A row of the list: the head of a file, or 1 of its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    File(usize),
    Line(usize, usize),
}

struct Editor {
    place: NotePlace,
    input: Entity<InputState>,
    _sub: Subscription,
}

pub struct DiffView {
    files: Vec<FileDiff>,
    rows: Vec<Row>,
    /// The row with the longest text: the list is as wide as this one.
    widest: usize,
    /// The number of lines of a diff that is too long to show.
    too_long: Option<usize>,
    notes: BTreeMap<NotePlace, String>,
    editor: Option<Editor>,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<DiffEvent> for DiffView {}

impl DiffView {
    pub fn new(diff: &str) -> DiffView {
        let mut view = DiffView {
            files: vec![],
            rows: vec![],
            widest: 0,
            too_long: None,
            notes: BTreeMap::new(),
            editor: None,
            scroll: UniformListScrollHandle::new(),
        };
        view.take(diff);
        view
    }

    /// A newer diff of the same task. The notes and the open text stay.
    pub fn set_diff(&mut self, diff: &str, cx: &mut Context<Self>) {
        self.take(diff);
        cx.notify();
    }

    fn take(&mut self, diff: &str) {
        self.files = parse_diff(diff);
        self.too_long = Some(diff.lines().count()).filter(|n| *n > MAX_LINES);
        self.rows.clear();
        for (i, file) in self.files.iter_mut().enumerate() {
            self.rows.push(Row::File(i));
            if self.too_long.is_some() {
                file.lines = vec![];
            }
            self.rows.extend((0..file.lines.len()).map(|line| Row::Line(i, line)));
        }
        let width = |row: &Row| match *row {
            Row::File(i) => self.files[i].path.chars().count(),
            Row::Line(i, line) => self.files[i].lines[line].text.chars().count().min(MAX_CHARS),
        };
        self.widest = (0..self.rows.len()).max_by_key(|i| width(&self.rows[*i])).unwrap_or(0);
    }

    pub fn notes(&self) -> &BTreeMap<NotePlace, String> {
        &self.notes
    }

    /// The message is on its way.
    pub fn sent(&mut self, cx: &mut Context<Self>) {
        self.notes.clear();
        cx.notify();
    }

    fn place(&self, file: usize, line: usize) -> Option<NotePlace> {
        let file = self.files.get(file)?;
        let line = file.lines.get(line).filter(|l| l.kind != LineKind::Info)?;
        Some(NotePlace { file: file.path.clone(), line: line.number, removed: line.kind == LineKind::Removed })
    }

    fn open_note(&mut self, place: NotePlace, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_note(cx); // the text of the line before
        let text = self.notes.get(&place).cloned().unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text).placeholder("Your note"));
        input.update(cx, |s, cx| s.focus(window, cx));
        let sub = cx.subscribe(&input, |this, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { .. } => this.keep_note(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.editor = Some(Editor { place, input, _sub: sub });
        cx.notify();
    }

    /// Takes the open text as the note of its line. No text: the line has no note.
    fn keep_note(&mut self, cx: &mut Context<Self>) {
        let Some(Editor { place, input, .. }) = self.editor.take() else { return };
        match input.read(cx).value().trim() {
            "" => _ = self.notes.remove(&place),
            text => _ = self.notes.insert(place, text.to_string()),
        }
        cx.notify();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        self.keep_note(cx);
        if !self.notes.is_empty() {
            cx.emit(DiffEvent::Retry(notes_message(&self.notes)));
        }
    }

    fn has_text(&self, cx: &App) -> bool {
        let open = self.editor.as_ref().is_some_and(|e| !e.input.read(cx).value().trim().is_empty());
        open || !self.notes.is_empty()
    }

    fn go_to(&mut self, file: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.iter().position(|r| *r == Row::File(file)) {
            self.scroll.scroll_to_item_strict(row, ScrollStrategy::Top);
            cx.notify();
        }
    }

    /// A row of the file list. A click shows the file.
    fn file_row(&self, i: usize, t: Tokens, cx: &mut Context<Self>) -> Stateful<Div> {
        let file = &self.files[i];
        let sign = match file.change {
            Change::Edited => "M",
            Change::New => "A",
            Change::Removed => "D",
            Change::Renamed => "R",
        };
        h_flex()
            .id(("diff-file", i))
            .debug_selector(move || format!("diff-file-{i}"))
            .role(Role::Button)
            .aria_label(format!("{}, {} lines added, {} removed", file.path, file.added, file.removed))
            .tab_index(0)
            .w_full()
            .h(px(24.))
            .px_2()
            .gap_2()
            .cursor_pointer()
            .hover(move |s| s.bg(t.soft))
            .focus_visible(move |s| s.bg(t.wash))
            .on_click(cx.listener(move |this, _, _, cx| this.go_to(i, cx)))
            .child(div().flex_none().text_color(t.mute).child(sign))
            .child(div().flex_1().min_w_0().truncate().child(file.path.clone()))
            .child(div().flex_none().text_color(t.accent).child(format!("+{}", file.added)))
            .child(div().flex_none().text_color(t.warn).child(format!("−{}", file.removed)))
    }

    fn row(&self, row: Row, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let base = h_flex().h(px(20.)).min_w_full().px_2().gap_2().whitespace_nowrap();
        let (i, at) = match row {
            Row::File(i) => {
                let file = &self.files[i];
                let from = file.from.as_ref().map(|from| format!(" (before: {from})")).unwrap_or_default();
                let binary = if file.binary { " · binary file" } else { "" };
                let name = format!("{}{from}{binary}", file.path);
                return base.bg(t.soft).font_weight(FontWeight::MEDIUM).child(name).into_any_element();
            }
            Row::Line(i, at) => (i, at),
        };
        let line = &self.files[i].lines[at];
        let (sign, color, bg) = match line.kind {
            LineKind::Added => ("+", t.accent, Some(t.wash)),
            LineKind::Removed => ("−", t.warn, Some(t.warn_bg)),
            LineKind::Same => (" ", t.ink, None),
            LineKind::Info => (" ", t.mute, None),
        };
        let mut text: String = line.text.chars().take(MAX_CHARS).collect();
        if text.len() < line.text.len() {
            text.push('…');
        }
        let base = base.when_some(bg, |d, bg| d.bg(bg)).text_color(color);
        let Some(place) = self.place(i, at) else { return base.child(text).into_any_element() };
        let mark = if self.notes.contains_key(&place) { "●" } else { " " };
        base.id(("diff-line", (i << 32) | at))
            .debug_selector(move || format!("diff-line-{i}-{at}"))
            .role(Role::Button)
            .aria_label(format!("{}: {text}. Add a note", place.label()))
            .tab_index(0)
            .cursor_pointer()
            .hover(move |s| s.bg(t.soft))
            .focus_visible(move |s| s.bg(t.line))
            .on_click(cx.listener(move |this, _, window, cx| this.open_note(place.clone(), window, cx)))
            .child(div().w(px(10.)).flex_none().text_color(t.accent).child(mark))
            .child(div().w(px(44.)).flex_none().text_color(t.mute).child(line.number.to_string()))
            .child(div().w(px(10.)).flex_none().child(sign))
            .child(text)
            .into_any_element()
    }

    /// The open note, the other notes and the button that sends them all.
    fn notes_pane(&self, t: Tokens, cx: &mut Context<Self>) -> Div {
        let list = self.notes.iter().enumerate().map(|(i, (place, text))| {
            let (label, open, gone) = (place.label(), place.clone(), place.clone());
            let button = |id: &'static str, name: &'static str| {
                let aria = format!("{name} the note on {label}");
                Button::new((id, i)).xsmall().ghost().label(name).accessibility_label(aria)
            };
            h_flex()
                .gap_2()
                .items_start()
                .child(div().flex_none().max_w(px(280.)).truncate().font_family(MONO).text_xs().child(label.clone()))
                .child(div().flex_1().min_w_0().child(text.clone()))
                .child(
                    button("edit-note", "Edit")
                        .on_click(cx.listener(move |this, _, window, cx| this.open_note(open.clone(), window, cx))),
                )
                .child(button("remove-note", "Remove").on_click(cx.listener(move |this, _, _, cx| {
                    this.notes.remove(&gone);
                    cx.notify();
                })))
        });
        let list = v_flex().id("diff-notes").max_h(px(160.)).overflow_y_scroll().gap_1().children(list);
        let editor = self.editor.as_ref().map(|e| {
            v_flex().gap_1().child(div().font_family(MONO).text_xs().text_color(t.mute).child(e.place.label())).child(
                h_flex().gap_2().child(div().flex_1().child(Input::new(&e.input).small())).child(
                    Button::new("keep-note")
                        .debug_selector(|| "keep-note".to_string())
                        .small()
                        .outline()
                        .label("Add note")
                        .on_click(cx.listener(|this, _, _, cx| this.keep_note(cx))),
                ),
            )
        });
        v_flex()
            .flex_none()
            .p_3()
            .gap_2()
            .border_t_1()
            .border_color(t.line)
            .text_sm()
            .child(list)
            .children(editor)
            .child(
                h_flex().justify_end().child(
                    Button::new("retry-with-notes")
                        .debug_selector(|| "retry-with-notes".to_string())
                        .small()
                        .primary()
                        .label("Retry with notes")
                        .disabled(!self.has_text(cx))
                        .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                ),
            )
    }
}

impl Render for DiffView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let files = uniform_list(
            "diff-files",
            self.files.len(),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range.map(|i| this.file_row(i, t, cx).into_any_element()).collect::<Vec<_>>()
            }),
        );
        let root = v_flex()
            .size_full()
            .bg(t.bg)
            .text_color(t.ink)
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.editor.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .children(self.files.is_empty().then(|| div().p_3().text_sm().text_color(t.mute).child("No changes.")));
        let body = h_flex().flex_1().min_h_0().items_start().font_family(MONO).text_xs();
        let body = match self.too_long {
            Some(lines) => {
                let text = format!("This diff has {lines} lines. The app shows at most {MAX_LINES}.");
                let folder = Button::new("open-folder")
                    .debug_selector(|| "open-folder".to_string())
                    .small()
                    .outline()
                    .label("Open folder")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffEvent::OpenFolder)));
                let line = h_flex().flex_none().p_3().gap_3().text_sm().child(text).child(folder);
                return root.child(line).child(body.child(files.size_full())).into_any_element();
            }
            None => {
                let rows = uniform_list(
                    "diff-rows",
                    self.rows.len(),
                    cx.processor(move |this, range: Range<usize>, _, cx| {
                        range.map(|i| this.row(this.rows[i], t, cx)).collect::<Vec<_>>()
                    }),
                );
                let rows = rows
                    .with_width_from_item(Some(self.widest))
                    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                    .track_scroll(&self.scroll);
                body.child(
                    div().w(px(240.)).h_full().flex_none().border_r_1().border_color(t.line).child(files.size_full()),
                )
                .child(div().flex_1().min_w_0().h_full().child(rows.size_full()))
            }
        };
        let notes = self.editor.is_some() || !self.notes.is_empty();
        root.child(body).when(notes, |d| d.child(self.notes_pane(t, cx))).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{Entity, TestAppContext, VisualTestContext};

    use super::{Change, DiffEvent, DiffView, LineKind, MAX_LINES, clean, notes_message, parse_diff};

    const DIFF: &str = r#"diff --git a/src/app.rs b/src/app.rs
index 1111111..2222222 100644
--- a/src/app.rs
+++ b/src/app.rs
@@ -1,4 +1,5 @@ fn main() {
 use std::io;
--- a comment of SQL
+++ counter;
+![x](http://example.invalid/x.png) [link](http://example.invalid)
 fn main() {}
\ No newline at end of file
@@ -20 +21 @@
-old
+new
diff --git a/new file.txt b/new file.txt
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/new file.txt	
@@ -0,0 +1 @@
+hello
diff --git a/gone.txt b/gone.txt
deleted file mode 100644
index 3333333..0000000
--- a/gone.txt
+++ /dev/null
@@ -1,2 +0,0 @@
-one
-two
diff --git a/old name.rs b/new name.rs
similarity index 100%
rename from old name.rs
rename to new name.rs
diff --git a/logo.png b/logo.png
index 4444444..5555555 100644
Binary files a/logo.png and b/logo.png differ
diff --git "a/\303\244.txt" "b/\303\244.txt"
new file mode 100644
index 0000000..e69de29
"#;

    #[test]
    fn a_diff_has_files_and_lines() {
        let files = parse_diff(DIFF);
        let heads: Vec<_> =
            files.iter().map(|f| (f.path.as_str(), f.change, f.binary, f.added, f.removed, f.lines.len())).collect();
        assert_eq!(
            heads,
            [
                ("src/app.rs", Change::Edited, false, 3, 2, 10),
                ("new file.txt", Change::New, false, 1, 0, 2),
                ("gone.txt", Change::Removed, false, 0, 2, 3),
                ("new name.rs", Change::Renamed, false, 0, 0, 0),
                ("logo.png", Change::Edited, true, 0, 0, 0),
                ("ä.txt", Change::New, false, 0, 0, 0),
            ]
        );
        assert_eq!(files[3].from.as_deref(), Some("old name.rs"));
        let line = |i: usize| {
            let l = &files[0].lines[i];
            (l.kind, l.number, l.text.as_str())
        };
        assert_eq!(line(2), (LineKind::Removed, 2, "-- a comment of SQL"));
        assert_eq!(line(3), (LineKind::Added, 2, "++ counter;"), "a line of the file, not a head of git");
        assert_eq!(line(5), (LineKind::Same, 4, "fn main() {}"));
        assert_eq!((line(8), line(9)), ((LineKind::Removed, 20, "old"), (LineKind::Added, 21, "new")));
    }

    #[test]
    fn text_that_is_not_a_good_diff_does_no_harm() {
        assert!(parse_diff("").is_empty() && parse_diff("+++ b/x\n@@ -1 +1 @@\n+a").is_empty());
        // Cut inside a part: the next file is still a file.
        let files = parse_diff("diff --git a/x b/x\n@@ -1,9 +1,9 @@\n+a\ndiff --git a/y b/y\n@@ -x +y @@\n\u{e4}\n");
        assert_eq!(files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["x", "y"]);
        for bad in
            ["diff --git", "diff --git ", "diff --git \u{e4}", "diff --git \"\\", "diff --git \"a\\30\" \"b\\777\""]
        {
            parse_diff(bad);
        }
        // Signs that hide a text, or turn its direction, are seen.
        assert_eq!(clean("a\u{202e}b\u{200b}\tc\u{1b}[0m"), "a\u{fffd}b\u{fffd}    c\u{fffd}[0m");
    }

    type Shown<'a> = (Entity<DiffView>, Rc<RefCell<Vec<String>>>, &'a mut VisualTestContext);

    fn open<'a>(diff: &str, cx: &'a mut TestAppContext) -> Shown<'a> {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|_, _| DiffView::new(diff));
        let events = Rc::new(RefCell::new(vec![]));
        let seen = events.clone();
        cx.update(|_, cx| {
            cx.subscribe(&view, move |_, ev: &DiffEvent, _| {
                seen.borrow_mut().push(match ev {
                    DiffEvent::Retry(text) => text.clone(),
                    DiffEvent::OpenFolder => "folder".to_string(),
                })
            })
            .detach()
        });
        cx.run_until_parked();
        (view, events, cx)
    }

    fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
        cx.simulate_click(bounds.center(), Default::default());
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn all_notes_go_out_as_1_message(cx: &mut TestAppContext) {
        let (view, events, cx) = open(DIFF, cx);
        assert!(cx.debug_bounds("retry-with-notes").is_none());
        click("diff-line-0-3", cx);
        cx.simulate_input("Name it");
        cx.simulate_keystrokes("enter");
        click("diff-line-0-2", cx);
        cx.simulate_input("Keep this");
        // Another line: the open text becomes a note. Escape throws away only the open text.
        click("diff-line-1-1", cx);
        cx.simulate_input("half");
        cx.simulate_keystrokes("escape");
        click("diff-line-2-1", cx);
        cx.simulate_input("Why?");
        let message = "Notes on your changes:\n- gone.txt, line 1 (removed): Why?\n- src/app.rs, line 2: Name it\n- \
                       src/app.rs, line 2 (removed): Keep this";
        click("retry-with-notes", cx);
        assert_eq!(*events.borrow(), [message]);
        // The send can fail, and a newer diff can come: the notes keep their file and line.
        view.update(cx, |v, cx| v.set_diff("", cx));
        view.read_with(cx, |v, _| assert_eq!(notes_message(v.notes()), message));
        view.update(cx, |v, cx| v.sent(cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("retry-with-notes").is_none());
    }

    #[gpui_kit::test]
    fn a_note_can_change_and_go_away(cx: &mut TestAppContext) {
        let (view, events, cx) = open(DIFF, cx);
        for (text, notes) in [("one", 1), ("", 0)] {
            click("diff-line-0-3", cx);
            cx.simulate_keystrokes("cmd-a backspace");
            cx.simulate_input(text);
            click("keep-note", cx);
            view.read_with(cx, |v, _| assert_eq!(v.notes().len(), notes));
        }
        assert!(events.borrow().is_empty());
    }

    /// A link or an image in a diff is only text: a click on it opens the note.
    #[gpui_kit::test]
    fn a_link_in_a_diff_is_text(cx: &mut TestAppContext) {
        let (view, _, cx) = open(DIFF, cx);
        view.read_with(cx, |v, _| {
            let text = "![x](http://example.invalid/x.png) [link](http://example.invalid)";
            assert_eq!(v.files[0].lines[4].text, text);
        });
        click("diff-line-0-4", cx);
        assert_eq!(cx.opened_url(), None);
        view.read_with(cx, |v, _| assert_eq!(v.editor.as_ref().unwrap().place.line, 3));
    }

    #[gpui_kit::test]
    fn a_long_diff_shows_only_its_files(cx: &mut TestAppContext) {
        let long = |lines: usize| {
            let head = "diff --git a/big.txt b/big.txt\n--- a/big.txt\n+++ b/big.txt\n";
            // 4 lines are the heads.
            format!("{head}@@ -0,0 +1,{0} @@\n{1}", lines - 4, "+x\n".repeat(lines - 4))
        };
        let (view, events, cx) = open(&long(MAX_LINES), cx);
        assert!(cx.debug_bounds("diff-line-0-1").is_some() && cx.debug_bounds("open-folder").is_none());
        view.update(cx, |v, cx| v.set_diff(&long(MAX_LINES + 1), cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("diff-line-0-1").is_none() && cx.debug_bounds("diff-file-0").is_some());
        view.read_with(cx, |v, _| assert_eq!(v.files[0].added, MAX_LINES - 3));
        click("open-folder", cx);
        assert_eq!(*events.borrow(), ["folder"]);
    }

    /// A click on a file goes to its first line, also when it is far down.
    #[gpui_kit::test]
    fn a_click_on_a_file_goes_to_it(cx: &mut TestAppContext) {
        let many = format!("diff --git a/a b/a\n@@ -0,0 +1,900 @@\n{}{DIFF}", "+x\n".repeat(900));
        let (_, _, cx) = open(&many, cx);
        assert!(cx.debug_bounds("diff-line-1-3").is_none());
        click("diff-file-1", cx);
        assert!(cx.debug_bounds("diff-line-1-3").is_some());
    }
}
