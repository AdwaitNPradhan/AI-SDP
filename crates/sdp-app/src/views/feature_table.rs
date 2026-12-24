//! The Feature Lock table. The person changes any cell, and Save writes the next version. The line
//! above the table says what the gate still needs, with the changes that are not saved yet.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::Engine;
use sdp_core::{BuiltIn, Estimate, FeatureEstimate, GateReport, Risk, Size, StageKind, feature_lock_checks};

use super::parts::gate_line;
use crate::theme::{MONO, Tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Name,
    Size,
    Effort,
    Order,
    DependsOn,
    Risk,
    BuiltIn,
    Days,
    Summary,
    ScopeIn,
    ScopeOut,
    Approach,
    RiskNote,
}

impl Column {
    pub const TABLE: [Column; 8] = [
        Column::Name,
        Column::Size,
        Column::Effort,
        Column::Order,
        Column::DependsOn,
        Column::Risk,
        Column::BuiltIn,
        Column::Days,
    ];
    /// The long texts, which show when the person opens a row.
    pub const DETAILS: [Column; 5] =
        [Column::Summary, Column::ScopeIn, Column::ScopeOut, Column::Approach, Column::RiskNote];

    fn label(self) -> &'static str {
        match self {
            Column::Name => "Feature",
            Column::Size => "Size",
            Column::Effort => "Effort",
            Column::Order => "Order",
            Column::DependsOn => "Depends on",
            Column::Risk => "Risk",
            Column::BuiltIn => "Built in",
            Column::Days => "Days",
            Column::Summary => "Summary",
            Column::ScopeIn => "In scope",
            Column::ScopeOut => "Out of scope",
            Column::Approach => "Approach",
            Column::RiskNote => "Risk note",
        }
    }

    /// The feature name takes the rest of the row.
    fn width(self) -> f32 {
        match self {
            Column::Size => 56.,
            Column::Effort => 58.,
            Column::Order => 50.,
            Column::DependsOn => 92.,
            Column::Risk => 80.,
            Column::BuiltIn => 92.,
            _ => 58.,
        }
    }

    /// The values of a cell that takes a choice.
    fn choices(self) -> &'static [&'static str] {
        match self {
            Column::Size => &["S", "M", "L", "XL"],
            Column::Risk => &["Low", "Medium", "High"],
            Column::BuiltIn => &["Prototype", "Build"],
            _ => &[],
        }
    }
}

/// The text of a cell. `apply_edit` reads the same text back.
pub fn cell_value(f: &FeatureEstimate, col: Column) -> String {
    let number = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    match col {
        Column::Name => f.name.clone(),
        Column::Size => f.size.map(|s| format!("{s:?}")).unwrap_or_default(),
        Column::Effort => f.effort_hours.map(|h| format!("{h} h")).unwrap_or_default(),
        Column::Order => number(f.order),
        Column::DependsOn => f.depends_on.join(", "),
        Column::Risk => f.risk.map(|r| format!("{r:?}")).unwrap_or_default(),
        Column::BuiltIn => f.built_in.map(|b| format!("{b:?}")).unwrap_or_default(),
        Column::Days => match (f.start_day, f.end_day) {
            (Some(a), Some(b)) if a != b => format!("{a}-{b}"),
            (a, b) => number(a.or(b)),
        },
        Column::Summary => f.summary.clone(),
        Column::ScopeIn => f.scope_in.clone(),
        Column::ScopeOut => f.scope_out.clone(),
        Column::Approach => f.approach.clone(),
        Column::RiskNote => f.risk_note.clone(),
    }
}

/// None for an empty cell: the value is taken out.
fn number(value: &str, what: &str) -> Result<Option<u32>, String> {
    match value.trim() {
        "" => Ok(None),
        v => match v.parse() {
            Ok(n @ 1..=9999) => Ok(Some(n)),
            _ => Err(format!("{what} must be a whole number from 1 to 9999.")),
        },
    }
}

/// Puts the text of a cell into the list. A value that it cannot read changes nothing.
pub fn apply_edit(e: &mut Estimate, row: usize, col: Column, value: &str) -> Result<(), String> {
    let value = value.trim();
    let one_of = |col: Column| match col.choices().iter().position(|c| c.eq_ignore_ascii_case(value)) {
        None if !value.is_empty() => Err(format!("{} must be {}.", col.label(), col.choices().join(", "))),
        i => Ok(i),
    };
    let ids: Vec<String> = e.features.iter().map(|f| f.id.clone()).collect();
    let f = e.features.get_mut(row).ok_or("This feature is not in the list any more.")?;
    match col {
        Column::Name if value.is_empty() => return Err("A feature needs a name.".to_string()),
        Column::Name => f.name = value.to_string(),
        Column::Size => f.size = one_of(col)?.map(|i| [Size::S, Size::M, Size::L, Size::XL][i]),
        Column::Risk => f.risk = one_of(col)?.map(|i| [Risk::Low, Risk::Medium, Risk::High][i]),
        Column::BuiltIn => f.built_in = one_of(col)?.map(|i| [BuiltIn::Prototype, BuiltIn::Build][i]),
        Column::Effort => f.effort_hours = number(value.trim_end_matches(['h', 'H']), "Effort")?,
        Column::Order => f.order = number(value, "Order")?,
        Column::Days => {
            let (first, last) = value.split_once(['-', '–']).unwrap_or((value, value));
            let (first, last) = (number(first, "A day")?, number(last, "A day")?);
            if first.is_some() != last.is_some() {
                return Err("Write the days as 3 or 3-5.".to_string());
            }
            if first > last {
                return Err("The last day comes before the first day.".to_string());
            }
            (f.start_day, f.end_day) = (first, last);
        }
        Column::DependsOn => {
            let wanted: Vec<&str> = value.split([',', ' ']).filter(|d| !d.is_empty()).collect();
            let find =
                |d: &&str| ids.iter().find(|id| id.eq_ignore_ascii_case(d)).cloned().ok_or_else(|| d.to_string());
            let found: Result<Vec<String>, String> = wanted.iter().map(find).collect();
            f.depends_on = found.map_err(|_| "Use the ids of features in this list, such as f1, f2.")?;
        }
        Column::Summary => f.summary = value.to_string(),
        Column::ScopeIn => f.scope_in = value.to_string(),
        Column::ScopeOut => f.scope_out = value.to_string(),
        Column::Approach => f.approach = value.to_string(),
        Column::RiskNote => f.risk_note = value.to_string(),
    }
    Ok(())
}

/// The gate needs this cell, and it has no usable value.
pub fn is_missing(f: &FeatureEstimate, col: Column) -> bool {
    match col {
        Column::Size => f.size.is_none(),
        Column::Effort => f.effort_hours.is_none(),
        Column::Order => f.order.is_none(),
        Column::Risk => f.risk.is_none(),
        Column::Days => !f.days_ok(),
        Column::Approach => f.approach.trim().is_empty(),
        _ => false,
    }
}

/// The text colour of a cell, and its background when the person must fill it.
pub fn cell_colors(f: &FeatureEstimate, col: Column, t: Tokens) -> (Hsla, Option<Hsla>) {
    if is_missing(f, col) { (t.warn, Some(t.warn_bg)) } else { (t.ink, None) }
}

/// Adds an empty feature at the end, with the next free id and the next order.
pub fn add_feature(e: &mut Estimate) {
    let number = |f: &FeatureEstimate| f.id.strip_prefix('f').and_then(|n| n.parse::<u32>().ok());
    let last = u64::from(e.features.iter().filter_map(number).max().unwrap_or(0));
    let taken = |id: &String| e.features.iter().any(|f| f.id == *id);
    let id = (last + 1..).map(|n| format!("f{n}")).find(|id| !taken(id)).expect("unbounded range");
    let order = e.features.iter().filter_map(|f| f.order).max().unwrap_or(0).saturating_add(1);
    let new = FeatureEstimate { id, name: "New feature".to_string(), order: Some(order), ..Default::default() };
    e.features.push(new);
}

/// Takes a feature out. The other features do not wait for it any more.
pub fn remove_feature(e: &mut Estimate, row: usize) {
    if row < e.features.len() {
        let gone = e.features.remove(row).id;
        e.features.iter_mut().for_each(|f| f.depends_on.retain(|d| *d != gone));
    }
}

pub enum FeatureTableEvent {
    Notice(String),
    /// The height of the table changed: the thread must measure its row again.
    Resized,
}

struct Editing {
    row: usize,
    col: Column,
    input: Entity<InputState>,
    /// What the box showed at first. It takes line breaks out, so this can differ from the list.
    before: SharedString,
    _sub: Subscription,
}

/// What the person left in another project: the list, and the cell whose text the list refused.
struct Left {
    draft: Estimate,
    editing: Option<Editing>,
    only_cell: bool,
    error: Option<String>,
}

pub struct FeatureTable {
    engine: Arc<Engine>,
    project: Option<String>,
    saved: Estimate,
    /// What the table shows. Its `version` is the one that the changes started from.
    draft: Estimate,
    /// Changes that are not saved, in the projects that are not on screen.
    drafts: HashMap<String, Left>,
    versions: Vec<u32>,
    editing: Option<Editing>,
    /// A newer list came in while the text of the open cell was the only change. When the person
    /// gives that text up, the table takes the newer list.
    only_cell: bool,
    /// The feature whose long texts are open.
    open: Option<String>,
    /// Why the last value was refused.
    error: Option<String>,
    /// False when the stage is locked.
    enabled: bool,
}

impl EventEmitter<FeatureTableEvent> for FeatureTable {}

impl FeatureTable {
    pub fn new(engine: Arc<Engine>) -> FeatureTable {
        FeatureTable {
            engine,
            project: None,
            saved: Estimate::default(),
            draft: Estimate::default(),
            drafts: HashMap::new(),
            versions: vec![],
            editing: None,
            only_cell: false,
            open: None,
            error: None,
            enabled: false,
        }
    }

    /// The saved list of the shown project. Changes that the person did not save stay.
    pub fn set_data(&mut self, project: &str, saved: Estimate, enabled: bool, cx: &mut Context<Self>) {
        if self.project.as_deref() != Some(project) {
            // The text of the open cell goes into the list. A text that the list refuses stays in its cell.
            self.commit(cx);
            if let Some(left) = self.project.replace(project.to_string())
                && self.is_dirty(cx)
            {
                let only_cell = self.only_cell || self.draft.features == self.saved.features;
                let (draft, editing, error) = (self.draft.clone(), self.editing.take(), self.error.take());
                self.drafts.insert(left, Left { draft, editing, only_cell, error });
            }
            self.open = None;
            let new = || Left { draft: saved.clone(), editing: None, only_cell: false, error: None };
            let left = self.drafts.remove(project).unwrap_or_else(new);
            (self.draft, self.editing, self.only_cell, self.error) =
                (left.draft, left.editing, left.only_cell, left.error);
        } else if !self.is_dirty(cx) {
            if self.draft != saved {
                self.editing = None;
            }
            self.draft = saved.clone();
        } else {
            self.only_cell |= self.draft.features == self.saved.features;
        }
        self.versions = self.engine.estimate_versions(project).unwrap_or_default();
        (self.saved, self.enabled) = (saved, enabled);
        if !enabled {
            self.give_text_back(cx);
        }
        self.changed(cx);
    }

    /// The table takes no text now, so the person gets the text of the open cell to copy.
    fn give_text_back(&mut self, cx: &mut Context<Self>) {
        let Some(Editing { row, col, input, before, .. }) = &self.editing else { return };
        let text = input.read(cx).value();
        if text != *before {
            let feature = self.draft.features.get(*row).map_or("", |f| &f.name);
            let notice = format!("Your text in {feature}, {} was not saved: {text}", col.label());
            cx.emit(FeatureTableEvent::Notice(notice));
        }
        self.close_cell();
    }

    pub fn is_empty(&self) -> bool {
        self.project.is_none() || (self.saved.version == 0 && self.draft.version == 0)
    }

    /// There are changes that are not saved. The text of an open cell counts too.
    pub fn is_dirty(&self, cx: &App) -> bool {
        let typed = |e: &Editing| e.input.read(cx).value() != e.before;
        self.draft.features != self.saved.features || self.editing.as_ref().is_some_and(typed)
    }

    /// The project with changes that are not saved. A new engine would lose them.
    pub fn unsaved(&self, cx: &App) -> Option<&str> {
        let shown = self.project.as_deref().filter(|_| self.is_dirty(cx));
        shown.or_else(|| self.drafts.keys().next().map(String::as_str))
    }

    /// A newer list came in while the person had changes.
    pub fn is_behind(&self, cx: &App) -> bool {
        self.is_dirty(cx) && self.draft.version != self.saved.version
    }

    #[cfg(test)]
    pub fn saved_for_test(&self) -> &Estimate {
        &self.saved
    }

    #[cfg(test)]
    pub fn open_text_for_test(&self, cx: &App) -> Option<String> {
        self.editing.as_ref().map(|e| e.input.read(cx).value().to_string())
    }

    #[cfg(test)]
    pub fn draft_for_test(&self) -> &Estimate {
        &self.draft
    }

    fn changed(&self, cx: &mut Context<Self>) {
        cx.emit(FeatureTableEvent::Resized);
        cx.notify();
    }

    /// Opens a cell for text.
    pub fn edit(&mut self, row: usize, col: Column, window: &mut Window, cx: &mut Context<Self>) {
        // A value that is not right stays open, so the person can correct it.
        if !self.enabled || !self.commit(cx) {
            return;
        }
        let Some(f) = self.draft.features.get(row) else { return };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(cell_value(f, col)));
        input.update(cx, |s, cx| s.focus(window, cx));
        let sub = cx.subscribe(&input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.commit(cx);
            }
        });
        let before = input.read(cx).value();
        self.editing = Some(Editing { row, col, input, before, _sub: sub });
        self.changed(cx);
    }

    /// Takes the text of the open cell. False when the text is not right.
    fn commit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Editing { row, col, input, before, .. }) = &self.editing else { return true };
        let value = input.read(cx).value();
        let old = self.draft.features.clone();
        if value != *before {
            self.error = apply_edit(&mut self.draft, *row, *col, &value).err();
        }
        if value == *before || (self.error.is_none() && self.draft.features == old) {
            self.close_cell();
        } else if self.error.is_none() {
            (self.editing, self.only_cell) = (None, false);
        }
        self.changed(cx);
        self.error.is_none()
    }

    /// Closes the cell without its text.
    fn close_cell(&mut self) {
        (self.editing, self.error) = (None, None);
        if std::mem::take(&mut self.only_cell) {
            self.draft = self.saved.clone();
        }
    }

    pub fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        self.close_cell();
        self.changed(cx);
    }

    /// Changes the list outside of the open cell.
    fn change(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Estimate) -> Result<(), String>) {
        if self.enabled && self.commit(cx) {
            self.error = f(&mut self.draft).err();
            self.changed(cx);
        }
    }

    pub fn set_cell(&mut self, row: usize, col: Column, value: &str, cx: &mut Context<Self>) {
        self.change(cx, |e| apply_edit(e, row, col, value));
    }

    pub fn discard(&mut self, cx: &mut Context<Self>) {
        self.draft = self.saved.clone();
        self.cancel_edit(cx);
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone().filter(|_| self.enabled) else { return };
        if !self.commit(cx) || !self.is_dirty(cx) {
            return;
        }
        match self.engine.save_estimate(&project, self.draft.clone()) {
            Ok(version) => self.now_saved(version, self.draft.clone()),
            Err(e) => cx.emit(FeatureTableEvent::Notice(format!("The feature list is not saved: {e}"))),
        }
        self.changed(cx);
    }

    /// Makes an earlier version the newest one. Changes that are not saved are never thrown away here.
    pub fn restore(&mut self, version: u32, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone().filter(|_| self.enabled) else { return };
        if !self.commit(cx) {
            return;
        }
        if self.is_dirty(cx) {
            cx.emit(FeatureTableEvent::Notice("Save or discard your changes first.".to_string()));
            return;
        }
        let restored = self.engine.restore_estimate(&project, version).and_then(|n| {
            let list = self.engine.stage_view(&project, StageKind::FeatureLock)?.estimate;
            Ok((n, list.unwrap_or_default()))
        });
        match restored {
            Ok((n, list)) => {
                self.draft = list.clone();
                self.now_saved(n, list);
            }
            Err(e) => cx.emit(FeatureTableEvent::Notice(format!("Version {version} is not restored: {e}"))),
        }
        self.changed(cx);
    }

    fn now_saved(&mut self, version: u32, list: Estimate) {
        self.saved = list;
        (self.saved.version, self.draft.version) = (version, version);
        self.versions.push(version);
    }

    fn render_cell(&self, row: usize, f: &FeatureEstimate, col: Column, t: Tokens, cx: &Context<Self>) -> AnyElement {
        if let Some(e) = self.editing.as_ref().filter(|e| (e.row, e.col) == (row, col)) {
            return Input::new(&e.input).xsmall().into_any_element();
        }
        let id = SharedString::from(format!("cell-{row}-{col:?}"));
        let value = cell_value(f, col);
        let (color, bg) = cell_colors(f, col, t);
        let empty = value.is_empty();
        let shown = match () {
            _ if !empty => value.clone(),
            _ if bg.is_some() => "Pick".to_string(),
            _ => "None".to_string(),
        };
        if !col.choices().is_empty() && self.enabled {
            let me = cx.weak_entity();
            let button = Button::new(id)
                .xsmall()
                .ghost()
                .px_1p5()
                .text_color(color)
                .when_some(bg, |b, bg| b.bg(bg))
                .label(shown)
                .dropdown_menu(move |mut menu, _, _| {
                    for choice in col.choices() {
                        let me = me.clone();
                        let item = PopupMenuItem::new(*choice).checked(*choice == value);
                        menu = menu.item(item.on_click(move |_, _, cx| {
                            let _ = me.update(cx, |this, cx| this.set_cell(row, col, choice, cx));
                        }));
                    }
                    menu
                });
            // In a row, the button is as wide as its text, so the text stays under the heading.
            return h_flex().child(button).into_any_element();
        }
        let number = matches!(col, Column::Effort | Column::Order | Column::Days | Column::DependsOn);
        let long = Column::DETAILS.contains(&col);
        div()
            .id(id)
            .w_full()
            .min_w_0()
            .px_1p5()
            .py_0p5()
            .rounded(px(6.))
            .text_color(if empty && bg.is_none() { t.mute } else { color })
            .when_some(bg, |d, bg| d.bg(bg))
            .when(number, |d| d.font_family(MONO).text_xs())
            .when(!long, |d| d.truncate())
            .when(self.enabled, |d| {
                d.cursor_pointer()
                    .tab_index(0)
                    .hover(move |s| s.bg(t.soft))
                    .focus_visible(move |s| s.bg(t.wash))
                    .on_click(cx.listener(move |this, _, window, cx| this.edit(row, col, window, cx)))
            })
            .child(if empty && bg.is_some() { "Add".to_string() } else { shown })
            .into_any_element()
    }

    pub fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        self.open = if self.open.as_deref() == Some(id) { None } else { Some(id.to_string()) };
        self.changed(cx);
    }

    fn render_feature(&self, row: usize, f: &FeatureEstimate, t: Tokens, cx: &Context<Self>) -> Div {
        let open = self.open.as_ref() == Some(&f.id);
        let id = f.id.clone();
        let name = h_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                div()
                    .id(SharedString::from(format!("open-{row}")))
                    .flex_none()
                    .px_1()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .tab_index(0)
                    .hover(move |s| s.bg(t.soft))
                    .focus_visible(move |s| s.bg(t.wash))
                    .text_xs()
                    .text_color(t.mute)
                    .child(
                        h_flex()
                            .gap_1()
                            .child(if open { "▾" } else { "▸" })
                            .child(div().font_family(MONO).child(id.clone())),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(&id, cx))),
            )
            .child(div().flex_1().min_w_0().font_weight(FontWeight::MEDIUM).child(self.render_cell(
                row,
                f,
                Column::Name,
                t,
                cx,
            )))
            // The approach has no column of its own, so a closed row must say that it is missing.
            .when(!open && is_missing(f, Column::Approach), |d| {
                d.child(div().px_1p5().rounded(px(6.)).bg(t.warn_bg).text_xs().text_color(t.warn).child("Approach"))
            });
        let mut line = h_flex().w_full().py_1().gap_1().text_sm().child(name);
        for col in Column::TABLE.into_iter().skip(1) {
            line = line.child(div().w(px(col.width())).flex_none().child(self.render_cell(row, f, col, t, cx)));
        }
        let details = open.then(|| {
            let mut block = v_flex().pl(px(28.)).pb_3().gap_1().text_sm();
            for col in Column::DETAILS {
                block = block.child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .child(div().w(px(96.)).flex_none().py_0p5().text_xs().text_color(t.mute).child(col.label()))
                        .child(div().flex_1().min_w_0().child(self.render_cell(row, f, col, t, cx))),
                );
            }
            block.when(self.enabled, |b| {
                b.child(h_flex().child(
                    Button::new(SharedString::from(format!("remove-{row}"))).xsmall().label("Remove feature").on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.change(cx, |e| {
                                remove_feature(e, row);
                                Ok(())
                            })
                        }),
                    ),
                ))
            })
        });
        v_flex().w_full().border_t_1().border_color(t.line).child(line).children(details)
    }

    fn render_versions(&self, cx: &Context<Self>) -> impl IntoElement {
        let (me, versions, now) = (cx.weak_entity(), self.versions.clone(), self.saved.version);
        Button::new("feature-versions")
            .xsmall()
            .ghost()
            .label(format!("Version {now}"))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for v in versions.iter().rev().copied() {
                    let me = me.clone();
                    let label = if v == now { format!("Version {v} (now)") } else { format!("Restore version {v}") };
                    let item = PopupMenuItem::new(label).checked(v == now).disabled(v == now);
                    menu = menu.item(item.on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| this.restore(v, cx));
                    }));
                }
                menu
            })
    }
}

impl Render for FeatureTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let mut checks = feature_lock_checks(Some(&self.draft));
        checks.sort_by_key(|c| c.ok);
        let report = GateReport { passed: checks.iter().all(|c| c.ok), checks };
        let dirty = self.is_dirty(cx);

        let title = h_flex()
            .py_2()
            .gap_3()
            .child(gate_line(&report, t).flex_1().min_w_0())
            .children((self.enabled && !self.versions.is_empty()).then(|| self.render_versions(cx)));
        let mut head = h_flex().w_full().py_1().gap_1().text_xs().text_color(t.mute);
        for col in Column::TABLE {
            let cell = div().px_1p5().child(col.label());
            head = head.child(match col {
                Column::Name => cell.flex_1().min_w_0(),
                _ => cell.w(px(col.width())).flex_none(),
            });
        }
        let rows: Vec<Div> =
            self.draft.features.iter().enumerate().map(|(i, f)| self.render_feature(i, f, t, cx)).collect();
        let behind = (self.enabled && self.is_behind(cx)).then(|| {
            let text = format!(
                "Version {} came in while you changed version {}. Save keeps your list as the next version.",
                self.saved.version, self.draft.version
            );
            div().text_xs().text_color(t.warn).child(text)
        });
        let notes = Some(self.saved.notes.trim()).filter(|n| !n.is_empty()).map(str::to_string);
        // A lock can come in while there are changes: the person must be able to give them up.
        let bar = (self.enabled || dirty).then(|| {
            h_flex()
                .pt_2()
                .gap_2()
                .border_t_1()
                .border_color(t.line)
                .when(self.enabled, |d| {
                    d.child(Button::new("add-feature").small().label("Add feature").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.change(cx, |e| {
                                add_feature(e);
                                Ok(())
                            })
                        },
                    )))
                })
                .child(div().flex_1())
                .when(dirty, |d| {
                    d.child(
                        div().debug_selector(|| "discard-features".to_string()).child(
                            Button::new("discard-features")
                                .small()
                                .ghost()
                                .label("Discard changes")
                                .on_click(cx.listener(|this, _, _, cx| this.discard(cx))),
                        ),
                    )
                })
                .when(self.enabled, |d| {
                    d.child(
                        div().debug_selector(|| "save-features".to_string()).child(
                            Button::new("save-features")
                                .small()
                                .primary()
                                .label("Save")
                                .disabled(!dirty)
                                .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                        ),
                    )
                })
        });
        v_flex()
            .w_full()
            .px_4()
            .pb_3()
            .rounded(t.radius_card)
            .bg(t.card)
            .border_1()
            .border_color(t.line)
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.editing.is_some() {
                    cx.stop_propagation();
                    this.cancel_edit(cx);
                }
            }))
            .child(title)
            .children(notes.map(|n| div().pb_2().text_sm().text_color(t.mute).child(n)))
            .child(head)
            .children(rows)
            .children(self.error.clone().map(|e| div().py_1().text_xs().text_color(t.warn).child(e)))
            .children(behind)
            .children(bar)
    }
}

#[cfg(test)]
mod tests {
    use super::{Column, add_feature, apply_edit, cell_value, is_missing, remove_feature};
    use sdp_core::{BuiltIn, Estimate, FeatureEstimate, Risk, Size, feature_lock_checks};

    fn two() -> Estimate {
        let f = |id: &str, deps: &[&str]| FeatureEstimate {
            id: id.into(),
            name: format!("Feature {id}"),
            depends_on: deps.iter().map(|d| d.to_string()).collect(),
            ..Default::default()
        };
        Estimate { version: 1, notes: String::new(), features: vec![f("f1", &[]), f("f2", &["f1"])] }
    }

    #[test]
    fn edit_parses_values() {
        let mut e = two();
        let mut set = |col, value: &str| apply_edit(&mut e, 0, col, value);
        set(Column::Size, "L").unwrap();
        set(Column::Risk, "high").unwrap();
        set(Column::BuiltIn, "Prototype").unwrap();
        set(Column::Effort, " 24 h").unwrap();
        set(Column::Order, "2").unwrap();
        set(Column::Days, "3 - 5").unwrap();
        set(Column::Approach, "Use the framework.").unwrap();
        for (col, bad) in [
            (Column::Effort, "x"),
            (Column::Effort, "0"),
            (Column::Order, "-1"),
            (Column::Size, "huge"),
            (Column::Days, "5-3"),
            (Column::Days, "1-2-3"),
            (Column::DependsOn, "f9"),
            (Column::Name, "  "),
        ] {
            let said = set(col, bad).unwrap_err();
            assert!(!said.is_empty() && said.len() < 90, "{said}");
        }
        let f = e.features[0].clone();
        assert_eq!((f.size, f.risk, f.built_in), (Some(Size::L), Some(Risk::High), Some(BuiltIn::Prototype)));
        assert_eq!((f.effort_hours, f.order, f.start_day, f.end_day), (Some(24), Some(2), Some(3), Some(5)));
        assert_eq!(f.name, "Feature f1", "a refused value changes nothing");
        assert!(feature_lock_checks(Some(&Estimate { features: vec![f], ..e.clone() })).iter().all(|c| c.ok));
        // What a cell shows is what it reads back.
        let mut again = e.clone();
        for col in Column::TABLE.into_iter().chain(Column::DETAILS) {
            apply_edit(&mut again, 0, col, &cell_value(&e.features[0], col)).unwrap();
            apply_edit(&mut again, 1, col, &cell_value(&e.features[1], col)).unwrap();
        }
        assert_eq!(again, e);
        // An empty value takes the old one out; a list of features takes commas.
        apply_edit(&mut e, 0, Column::Size, "").unwrap();
        apply_edit(&mut e, 0, Column::Days, "7").unwrap();
        apply_edit(&mut e, 1, Column::DependsOn, "").unwrap();
        assert_eq!((e.features[0].size, e.features[0].start_day, e.features[0].end_day), (None, Some(7), Some(7)));
        assert!(e.features[1].depends_on.is_empty());
        assert!(apply_edit(&mut e, 9, Column::Name, "x").is_err());
    }

    #[test]
    fn missing_cells_use_warn_colour() {
        let mut e = two();
        let missing = |e: &Estimate| -> Vec<Column> {
            Column::TABLE.into_iter().chain(Column::DETAILS).filter(|c| is_missing(&e.features[0], *c)).collect()
        };
        use Column::*;
        assert_eq!(missing(&e), [Size, Effort, Order, Risk, Days, Approach], "what the gate asks for");
        apply_edit(&mut e, 0, Size, "S").unwrap();
        assert!(!missing(&e).contains(&Size));
        let t = crate::theme::Tokens::light();
        assert_eq!(super::cell_colors(&e.features[0], Risk, t), (t.warn, Some(t.warn_bg)));
        assert_eq!(super::cell_colors(&e.features[0], Size, t), (t.ink, None));
    }

    #[test]
    fn rows_come_and_go() {
        let mut e = two();
        e.features[1].order = Some(4);
        add_feature(&mut e);
        assert_eq!((e.features[2].id.as_str(), e.features[2].order), ("f3", Some(5)));
        remove_feature(&mut e, 0);
        assert!(e.features[0].id == "f2" && e.features[0].depends_on.is_empty(), "no feature waits for a gone one");
        add_feature(&mut e);
        assert_eq!(e.features[2].id, "f4", "an id does not come back in the same list");
        remove_feature(&mut e, 9);
        assert_eq!(e.features.len(), 3);
        // The file comes from a shared repo: a very large number must not stop the app.
        e.features[2].id = format!("f{}", u32::MAX);
        e.features[2].order = Some(u32::MAX);
        add_feature(&mut e);
        add_feature(&mut e);
        assert_ne!(e.features[3].id, e.features[4].id);
        assert!(e.features[..3].iter().all(|f| f.id != e.features[3].id));
    }
}
