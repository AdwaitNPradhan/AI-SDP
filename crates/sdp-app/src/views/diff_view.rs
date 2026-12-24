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
    /// The rights before and after, when they changed: "100644" and "100755".
    pub mode: Option<(String, String)>,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<DiffLine>,
}

impl FileDiff {
    /// What changed in the file besides its lines.
    fn facts(&self) -> String {
        let from = self.from.as_ref().map(|from| format!(" (before: {from})")).unwrap_or_default();
        let binary = if self.binary { " · binary file" } else { "" };
        let mode = self.mode.as_ref().map(|(old, new)| format!(" · mode {old} → {new}")).unwrap_or_default();
        format!("{from}{binary}{mode}")
    }
}

/// Text of a diff for the screen and for a message: 1 line, with no sign that can hide or turn the text around it.
fn clean(text: &str) -> String {
    // The list of `is_hidden` in the reports of `sdp_core::work`, with the joiners and the line breaks of Unicode.
    let hidden = |c: char| {
        c.is_control()
            || matches!(c,
                '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
                | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
                | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
                | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
    };
    text.replace('\t', "    ").chars().map(|c| if hidden(c) { '\u{fffd}' } else { c }).collect()
}

/// A line for the screen: a long one is cut, and "␍" shows the line end of Windows.
fn shown(line: &str) -> String {
    let (body, end) = line.strip_suffix('\r').map_or((line, ""), |body| (body, "␍"));
    match body.char_indices().nth(MAX_CHARS) {
        Some((at, _)) => format!("{}…{end}", clean(&body[..at])),
        None => format!("{}{end}", clean(body)),
    }
}

/// A path behind the "a/" or "b/" of git.
fn path_of(raw: &str) -> String {
    let name = name_of(raw);
    name.strip_prefix("a/").or_else(|| name.strip_prefix("b/")).unwrap_or(&name).to_string()
}

/// Git writes a name with special signs as "\303\244.txt" in quotes.
fn name_of(raw: &str) -> String {
    let raw = raw.trim_end_matches('\t');
    match raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(quoted) => clean(&unquote(quoted)),
        None => clean(raw),
    }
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

fn too_long(text: &str) -> bool {
    text.split_terminator('\n').nth(MAX_LINES).is_some()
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

/// The files of the output of `git diff`. The caller must run git with
/// `--src-prefix=a/ --dst-prefix=b/ --no-color --no-ext-diff`: a config of the repo can change these forms.
/// A text of more than `MAX_LINES` lines gives its files and their counts, with no lines.
pub fn parse_diff(text: &str) -> Vec<FileDiff> {
    let keep = !too_long(text);
    let mut files: Vec<FileDiff> = vec![];
    // The next line numbers, and how many lines of the open part come. Only the counts tell "+++" in a file
    // from the "+++" of git.
    let [mut old, mut new] = [(0u32, 0u32); 2];
    for line in text.split_terminator('\n') {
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
            if keep {
                let text = if kind == LineKind::Info { line } else { line.get(1..).unwrap_or_default() };
                file.lines.push(DiffLine { kind, number, text: shown(text) });
            }
        } else if line.starts_with("@@ ") || line.starts_with('\\') {
            if let Some(parts) = hunk(line) {
                [old, new] = parts;
            }
            if keep {
                file.lines.push(DiffLine { kind: LineKind::Info, number: 0, text: shown(line) });
            }
        } else if let Some(mode) = line.strip_prefix("old mode ") {
            file.mode = Some((clean(mode), String::new()));
        } else if let Some(mode) = line.strip_prefix("new mode ") {
            file.mode = file.mode.take().map(|(old, _)| (old, clean(mode)));
        } else if line.starts_with("new file mode ") {
            file.change = Change::New;
        } else if line.starts_with("deleted file mode ") {
            file.change = Change::Removed;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            (file.change, file.from) = (Change::Renamed, Some(name_of(from)));
        } else if let Some(to) = line.strip_prefix("rename to ") {
            file.path = name_of(to);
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
    /// The number of the diff that the person saw: in a newer one, the same number is another line.
    pub round: u32,
}

impl NotePlace {
    /// `now`: the number of the diff on the screen.
    fn label(&self, now: u32) -> String {
        let removed = if self.removed { " (removed)" } else { "" };
        let earlier = if self.round == now { "" } else { ", earlier version" };
        format!("{}, line {}{removed}{earlier}", self.file, self.line)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    /// The line that the person saw.
    pub code: String,
}

pub type Notes = BTreeMap<NotePlace, Note>;

/// All notes as 1 message to the coder. `now`: the number of the diff on the screen.
pub fn notes_message(notes: &Notes, now: u32) -> String {
    let lines = notes.iter().map(|(at, note)| format!("- {}: {}\n  Line: {}", at.label(now), note.text, note.code));
    std::iter::once("Notes on your changes:".to_string()).chain(lines).collect::<Vec<_>>().join("\n")
}

pub enum DiffEvent {
    /// 1 message with all notes. They stay until the caller gives them to `sent`, so a send that fails loses nothing.
    Retry {
        message: String,
        notes: Notes,
    },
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
    code: String,
    input: Entity<InputState>,
    _sub: Subscription,
}

pub struct DiffView {
    files: Vec<FileDiff>,
    rows: Vec<Row>,
    /// The row with the longest text: the list is as wide as this one.
    widest: usize,
    /// The diff is too long to show.
    too_long: bool,
    /// Goes up with each new diff.
    round: u32,
    notes: Notes,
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
            too_long: false,
            round: 0,
            notes: BTreeMap::new(),
            editor: None,
            scroll: UniformListScrollHandle::new(),
        };
        view.take(diff);
        view
    }

    /// A newer diff of the same task. The notes and the open text stay, with the line that they are about.
    pub fn set_diff(&mut self, diff: &str, cx: &mut Context<Self>) {
        self.take(diff);
        cx.notify();
    }

    fn take(&mut self, diff: &str) {
        let files = parse_diff(diff);
        // The same diff again: the notes are still about these lines.
        self.round += u32::from(files != self.files);
        (self.files, self.too_long) = (files, too_long(diff));
        self.rows.clear();
        for (i, file) in self.files.iter().enumerate() {
            self.rows.push(Row::File(i));
            self.rows.extend((0..file.lines.len()).map(|line| Row::Line(i, line)));
        }
        let width = |row: &Row| match *row {
            Row::File(i) => self.files[i].path.chars().count(),
            Row::Line(i, line) => self.files[i].lines[line].text.chars().count(),
        };
        self.widest = (0..self.rows.len()).max_by_key(|i| width(&self.rows[*i])).unwrap_or(0);
    }

    pub fn notes(&self) -> &Notes {
        &self.notes
    }

    /// The message with these notes is on its way. A note that is new or changed since then stays.
    pub fn sent(&mut self, sent: &Notes, cx: &mut Context<Self>) {
        self.notes.retain(|place, note| sent.get(place) != Some(note));
        cx.notify();
    }

    /// Where a note on this line goes, and the line. None: it takes no note.
    fn place(&self, file: usize, line: usize) -> Option<(NotePlace, String)> {
        let file = self.files.get(file)?;
        let line = file.lines.get(line).filter(|l| l.kind != LineKind::Info)?;
        let removed = line.kind == LineKind::Removed;
        let place = NotePlace { file: file.path.clone(), line: line.number, removed, round: self.round };
        Some((place, line.text.clone()))
    }

    fn open_note(&mut self, place: NotePlace, code: String, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_note(cx); // the text of the line before
        let text = self.notes.get(&place).map(|note| note.text.clone()).unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text).placeholder("Your note"));
        input.update(cx, |s, cx| s.focus(window, cx));
        let sub = cx.subscribe(&input, |this, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { .. } => this.keep_note(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.editor = Some(Editor { place, code, input, _sub: sub });
        cx.notify();
    }

    /// Takes the open text as the note of its line. No text: the line has no note.
    fn keep_note(&mut self, cx: &mut Context<Self>) {
        let Some(Editor { place, code, input, .. }) = self.editor.take() else { return };
        match input.read(cx).value().trim() {
            "" => _ = self.notes.remove(&place),
            text => _ = self.notes.insert(place, Note { text: text.to_string(), code }),
        }
        cx.notify();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        self.keep_note(cx);
        if !self.notes.is_empty() {
            let message = notes_message(&self.notes, self.round);
            cx.emit(DiffEvent::Retry { message, notes: self.notes.clone() });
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
            .child(div().flex_1().min_w_0().truncate().child(format!("{}{}", file.path, file.facts())))
            .child(div().flex_none().text_color(t.accent).child(format!("+{}", file.added)))
            .child(div().flex_none().text_color(t.warn).child(format!("−{}", file.removed)))
    }

    fn row(&self, row: Row, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let base = h_flex().h(px(20.)).min_w_full().px_2().gap_2().whitespace_nowrap();
        let (i, at) = match row {
            Row::File(i) => {
                let file = &self.files[i];
                let name = format!("{}{}", file.path, file.facts());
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
        let text = line.text.clone();
        let base = base.when_some(bg, |d, bg| d.bg(bg)).text_color(color);
        let Some((place, code)) = self.place(i, at) else { return base.child(text).into_any_element() };
        let mark = if self.notes.contains_key(&place) { "●" } else { " " };
        base.id(("diff-line", (i << 32) | at))
            .debug_selector(move || format!("diff-line-{i}-{at}"))
            .role(Role::Button)
            .aria_label(format!("{}: {text}. Add a note", place.label(self.round)))
            .tab_index(0)
            .cursor_pointer()
            .hover(move |s| s.bg(t.soft))
            .focus_visible(move |s| s.bg(t.line))
            .on_click(cx.listener(move |this, _, window, cx| this.open_note(place.clone(), code.clone(), window, cx)))
            .child(div().w(px(10.)).flex_none().text_color(t.accent).child(mark))
            .child(div().w(px(44.)).flex_none().text_color(t.mute).child(line.number.to_string()))
            .child(div().w(px(10.)).flex_none().child(sign))
            .child(text)
            .into_any_element()
    }

    /// The open note, the other notes and the button that sends them all.
    fn notes_pane(&self, t: Tokens, cx: &mut Context<Self>) -> Div {
        let list = self.notes.iter().enumerate().map(|(i, (place, note))| {
            let (label, open, gone) = (place.label(self.round), place.clone(), place.clone());
            let code = note.code.clone();
            let button = |id: &'static str, name: &'static str| {
                let aria = format!("{name} the note on {label}");
                Button::new((id, i)).xsmall().ghost().label(name).accessibility_label(aria)
            };
            h_flex()
                .gap_2()
                .items_start()
                .child(div().flex_none().max_w(px(280.)).truncate().font_family(MONO).text_xs().child(label.clone()))
                .child(div().flex_1().min_w_0().child(note.text.clone()))
                .child(button("edit-note", "Edit").on_click(
                    cx.listener(move |this, _, window, cx| this.open_note(open.clone(), code.clone(), window, cx)),
                ))
                .child(button("remove-note", "Remove").on_click(cx.listener(move |this, _, _, cx| {
                    this.notes.remove(&gone);
                    cx.notify();
                })))
        });
        let list = v_flex().id("diff-notes").max_h(px(160.)).overflow_y_scroll().gap_1().children(list);
        let editor = self.editor.as_ref().map(|e| {
            v_flex()
                .gap_1()
                .child(div().font_family(MONO).text_xs().text_color(t.mute).child(e.place.label(self.round)))
                .child(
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
            true => {
                let text = format!("This diff has more than {MAX_LINES} lines, so the app shows only its files.");
                let folder = Button::new("open-folder")
                    .debug_selector(|| "open-folder".to_string())
                    .small()
                    .outline()
                    .label("Open folder")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffEvent::OpenFolder)));
                let line = h_flex().flex_none().p_3().gap_3().text_sm().child(text).child(folder);
                return root.child(line).child(body.child(files.size_full())).into_any_element();
            }
            false => {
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

    use super::{Change, DiffEvent, DiffView, LineKind, MAX_CHARS, MAX_LINES, clean, notes_message, parse_diff};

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
    fn a_change_that_shows_no_text_is_seen() {
        let files = parse_diff(
            "diff --git a/a/x.rs b/b/x.rs\nsimilarity index 100%\nrename from a/x.rs\nrename to b/x.rs\n\
             diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n\
             diff --git a/w.txt b/w.txt\n--- a/w.txt\n+++ b/w.txt\n@@ -1 +1 @@\n-one\r\n+one\n",
        );
        assert_eq!((files[0].path.as_str(), files[0].from.as_deref()), ("b/x.rs", Some("a/x.rs")));
        assert_eq!(files[2].lines[1].text, "one␍");
        assert_eq!(files[2].lines[2].text, "one");
        assert_eq!(files[1].facts(), " · mode 100644 → 100755");
        let long = parse_diff(&format!("diff --git a/x b/x\n@@ -0,0 +1 @@\n+{}\n", "y".repeat(MAX_CHARS + 9)));
        assert_eq!(long[0].lines[1].text, format!("{}…", "y".repeat(MAX_CHARS)));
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
        let hidden = "\u{61c}\u{3164}\u{115f}\u{1160}\u{ffa0}\u{fe00}\u{fe0f}\u{e0000}\u{e0fff}\u{ad}\u{34f}\u{180b}\u{180f}\
                      \u{2028}\u{2029}\u{fff9}\u{fffb}\u{200c}\u{200d}\u{2060}\u{feff}";
        assert!(clean(hidden).chars().all(|c| c == '\u{fffd}'), "{:?}", clean(hidden).escape_unicode().to_string());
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
                    DiffEvent::Retry { message, .. } => message.clone(),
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
        let message = "Notes on your changes:\n- gone.txt, line 1 (removed): Why?\n  Line: one\n\
                       - src/app.rs, line 2: Name it\n  Line: ++ counter;\n\
                       - src/app.rs, line 2 (removed): Keep this\n  Line: -- a comment of SQL";
        click("retry-with-notes", cx);
        assert_eq!(*events.borrow(), [message]);
        // The same diff again changes nothing. A newer one can have other code at the same number.
        view.update(cx, |v, cx| v.set_diff(DIFF, cx));
        view.read_with(cx, |v, _| assert_eq!(notes_message(v.notes(), v.round), message));
        let sent = view.read_with(cx, |v, _| v.notes().clone());
        view.update(cx, |v, cx| v.set_diff(&DIFF.replace("counter", "total"), cx));
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            let text = notes_message(v.notes(), v.round);
            assert!(text.contains("- src/app.rs, line 2, earlier version: Name it\n  Line: ++ counter;"), "{text}");
        });
        // A note on the same number of the new diff is another note. The message before did not have it.
        click("diff-line-0-3", cx);
        cx.simulate_input("New");
        cx.simulate_keystrokes("enter");
        view.update(cx, |v, cx| v.sent(&sent, cx));
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            let text = "Notes on your changes:\n- src/app.rs, line 2: New\n  Line: ++ total;";
            assert_eq!(notes_message(v.notes(), v.round), text);
        });
        // A note that changed after the message stays too.
        let sent = view.read_with(cx, |v, _| v.notes().clone());
        click("diff-line-0-3", cx);
        cx.simulate_input(" text");
        cx.simulate_keystrokes("enter");
        view.update(cx, |v, cx| v.sent(&sent, cx));
        view.read_with(cx, |v, _| assert_eq!(v.notes().len(), 1));
        let sent = view.read_with(cx, |v, _| v.notes().clone());
        view.update(cx, |v, cx| v.sent(&sent, cx));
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
        view.read_with(cx, |v, _| assert_eq!((v.files[0].added, v.files[0].lines.len()), (MAX_LINES - 3, 0)));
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
