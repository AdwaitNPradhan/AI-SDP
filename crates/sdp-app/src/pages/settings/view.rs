//! How the Settings page draws.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::{Level, ModelChoice, Mute, NoteKind};

use super::fields::{Control, Field, Folder, Row, SECTIONS, key_text, shown};
use super::{ADD_REMOTE, SettingsPage, push_label};
use crate::pages::about::{privacy_button, render_about, with_commands};
use crate::settings::Settings;
use crate::shell::checks::{self, CheckState, needs_privacy};
use crate::shell::deliver::{Permission, SYSTEM_SETTINGS};
use crate::shell::notifier::{MuteChoice, mute_text};
use crate::shell::pages::{Page, SettingsSection};
use crate::shell::prefs::{OfficeMotion, ThemeChoice};
use crate::shell::store::SettingsStore;
use crate::theme::{MONO, Tokens};
use crate::views::workspace::Workspace;

const UNREAD: &str = "Could not be read";

/// The section on the screen.
fn section_of(page: &Page) -> SettingsSection {
    match page {
        Page::Settings(s) => *s,
        _ => SettingsSection::General,
    }
}

/// The page, with About beside its section list.
pub fn render_settings(ws: &mut Workspace, t: Tokens, window: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
    let page = match ws.settings_page.clone() {
        Some(page) => page,
        None => {
            let (me, engine) = (cx.entity(), ws.engine.clone());
            let page = cx.new(|cx| SettingsPage::new(&me, engine, window, cx));
            ws.settings_page.insert(page).clone()
        }
    };
    let about =
        section_of(&ws.page) == SettingsSection::About && page.read(cx).search.read(cx).value().trim().is_empty();
    let about = about.then(|| div().flex_1().min_w_0().h_full().child(render_about(ws, t, cx)));
    let page = div().h_full().map(|d| if about.is_some() { d.flex_none() } else { d.flex_1().min_w_0() }).child(page);
    h_flex().size_full().items_stretch().child(page).children(about).into_any_element()
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.loaded {
            self.load(cx);
        }
        self.sync(window, cx);
        self.save_left_box(window, cx);
        let t = Tokens::get(cx);
        let section = self.ws.upgrade().map_or(SettingsSection::General, |ws| section_of(&ws.read(cx).page));
        let search = self.search.read(cx).value().trim().to_string();
        let about = section == SettingsSection::About && search.is_empty();
        let nav = self.nav(section, &search, t, cx);
        let body = (!about).then(|| self.body(section, &search, t, cx));
        h_flex().size_full().items_stretch().child(nav).children(body)
    }
}

impl SettingsPage {
    fn nav(&self, section: SettingsSection, search: &str, t: Tokens, cx: &mut Context<Self>) -> Div {
        let items = SECTIONS.into_iter().enumerate().map(|(i, s)| {
            let selected = s == section && search.is_empty();
            div()
                .id(("section", i))
                .role(Role::Button)
                .aria_label(s.label())
                .tab_index(0)
                .track_focus(&self.section_focus[i])
                .px_2()
                .py_1()
                .rounded(t.radius_btn)
                .cursor_pointer()
                .when(selected, |d| d.bg(t.wash))
                .hover(move |d| d.bg(t.soft))
                .focus_visible(move |d| d.bg(t.wash))
                .on_click(cx.listener(move |this, _, window, cx| this.go_to(s, window, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    let next = match event.keystroke.key.as_str() {
                        "up" => i.saturating_sub(1),
                        "down" => (i + 1).min(SECTIONS.len() - 1),
                        _ => return,
                    };
                    cx.stop_propagation();
                    this.go_to(SECTIONS[next], window, cx);
                }))
                .child(s.label())
        });
        v_flex()
            .w(px(200.))
            .h_full()
            .flex_none()
            .p_3()
            .gap_0p5()
            .border_r_1()
            .border_color(t.line)
            .text_sm()
            .child(div().pb_2().child(Input::new(&self.search).small().aria_label("Search settings")))
            .children(items)
    }

    fn body(&mut self, section: SettingsSection, search: &str, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let title = if search.is_empty() { section.label() } else { "Search" };
        let head = h_flex()
            .flex_wrap()
            .justify_between()
            .gap_2()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().text_xs().text_color(t.mute).child("These settings are for this Mac."));
        // 1 card for each run of rows with the same heading.
        let mut cards: Vec<(String, Vec<AnyElement>)> = Vec::new();
        for row in &shown(section, search) {
            let heading = match (search.is_empty(), row.group) {
                (true, group) => group.to_string(),
                (false, "") => row.section.label().to_string(),
                (false, group) => format!("{} · {group}", row.section.label()),
            };
            let element = self.row(row, t, cx);
            match cards.last_mut() {
                Some((last, card)) if *last == heading => card.push(element),
                _ => cards.push((heading, vec![element])),
            }
        }
        let empty = cards.is_empty().then(|| div().text_color(t.mute).child("No setting has this text."));
        let cards = cards.into_iter().map(|(heading, rows)| {
            let rows = rows.into_iter().enumerate();
            let rows = rows.map(|(i, row)| div().when(i > 0, |d| d.border_t_1().border_color(t.line)).child(row));
            let card = v_flex().bg(t.card).border_1().border_color(t.line).rounded(t.radius_card).children(rows);
            v_flex()
                .gap_1()
                .children((!heading.is_empty()).then(|| div().text_xs().text_color(t.mute).child(heading)))
                .child(card)
        });
        let column = v_flex().w_full().max_w(px(760.)).mx_auto().p_6().gap_4().text_sm();
        div()
            .id("settings")
            .debug_selector(|| "settings".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .child(column.child(head).children(cards).children(empty))
            .into_any_element()
    }

    /// The label and the help at the left, the control at the right. A narrow window puts the control below.
    fn row(&mut self, row: &Row, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        let label = row.label;
        let help = match row.control {
            Control::Cost => self.cost.clone().unwrap_or_else(|| "Checking…".to_string()),
            Control::Push if self.no_remote(cx) => format!("{ADD_REMOTE} {}", row.help),
            Control::Push => match self.unpushed(cx) {
                0 => row.help.to_string(),
                1 => format!("1 commit is not pushed. {}", row.help),
                n => format!("{n} commits are not pushed. {}", row.help),
            },
            Control::MacOs => self.macos_text(row.help, cx),
            _ => row.help.to_string(),
        };
        let control = self.control(row, t, cx);
        let below = self.below(row, t, cx);
        let error = self.errors.get(label).map(|e| {
            let button = needs_privacy(e).then(|| h_flex().pt_1().child(privacy_button(format!("privacy-{label}"))));
            div().w_full().text_color(t.danger).child(e.clone()).children(button)
        });
        let needs_remote = matches!(row.control, Control::Push) && self.no_remote(cx);
        let name = v_flex()
            .when(needs_remote, |d| d.debug_selector(|| "push-needs-a-remote".to_string()))
            .flex_1()
            .min_w(px(220.))
            .child(label)
            .children((!help.is_empty()).then(|| div().text_xs().text_color(t.mute).child(help)));
        h_flex()
            .debug_selector(move || format!("row-{label}"))
            .flex_wrap()
            .items_center()
            .gap_3()
            .px_4()
            .py_2p5()
            .min_h(px(56.))
            .child(name)
            .children(control)
            .children(below)
            .children(error)
            .into_any_element()
    }

    fn no_remote(&self, cx: &App) -> bool {
        self.ws.upgrade().is_some_and(|ws| ws.read(cx).no_remote)
    }

    fn unpushed(&self, cx: &App) -> usize {
        self.ws.upgrade().map_or(0, |ws| ws.read(cx).unpushed)
    }

    fn control(&mut self, row: &Row, t: Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let label = row.label;
        let settings = SettingsStore::settings(cx);
        let mono = |text: String| div().min_w_0().font_family(MONO).text_xs().child(text).into_any_element();
        let unread = self.studio.as_ref().is_some_and(|s| s.unread);
        let from_git = |value: Option<&Option<String>>, none: &str| {
            let none = if unread { UNREAD } else { none };
            mono(value.map_or("Checking…".to_string(), |v| v.clone().unwrap_or_else(|| none.to_string())))
        };
        Some(match row.control {
            Control::Text(field) => self.text_control(field, cx),
            Control::Theme => {
                let options =
                    [(ThemeChoice::System, "System"), (ThemeChoice::Light, "Light"), (ThemeChoice::Dark, "Dark")];
                choice(label, &options, settings.prefs.theme, |v, s| s.prefs.theme = v, cx)
            }
            Control::OfficeMotion => {
                let options = [
                    (OfficeMotion::System, "System"),
                    (OfficeMotion::Reduced, "Reduced"),
                    (OfficeMotion::Full, "Full"),
                ];
                choice(label, &options, settings.prefs.office_motion, |v, s| s.prefs.office_motion = v, cx)
            }
            Control::DefaultModel => {
                let current = settings.default_model.clone();
                let mut options = vec![(ModelChoice::Auto, "Auto")];
                options.extend(Level::ALL.map(|l| (ModelChoice::Level(l), l.label())));
                // A model name that was put in the file by hand.
                let exact = match &current {
                    ModelChoice::Exact(name) => name.clone(),
                    _ => String::new(),
                };
                if !exact.is_empty() {
                    options.push((current.clone(), &exact));
                }
                choice(label, &options, current, |v, s| s.default_model = v, cx)
            }
            Control::Purpose(key) => {
                let mut options = vec![(None, "Auto")];
                options.extend(Level::ALL.map(|l| (Some(l), l.label())));
                let current = settings.purpose_levels.get(key).copied();
                let set = move |level: Option<Level>, s: &mut Settings| match level {
                    Some(level) => _ = s.purpose_levels.insert(key.to_string(), level),
                    None => _ = s.purpose_levels.remove(key),
                };
                choice(label, &options, current, set, cx)
            }
            Control::Busy => {
                let options = [(false, "Wait"), (true, "Use the next level down")];
                choice(label, &options, settings.prefs.busy_fallback, |v, s| s.prefs.busy_fallback = v, cx)
            }
            Control::LowerLevel => {
                let switch = Switch::new("lower-level")
                    .checked(settings.prefs.lower_level_near_limit)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        let on = *on;
                        this.save(label, |s| s.prefs.lower_level_near_limit = on, cx);
                    }));
                div().debug_selector(|| "switch-lower-level".to_string()).child(switch).into_any_element()
            }
            Control::MacOs => return self.macos_control(cx),
            Control::Mute => {
                let mute = settings.prefs.notifications.mute;
                // A time counts from the click, so the time of now is a row of its own.
                let now = match mute {
                    Mute::Until(_) => mute_text(mute),
                    _ => None,
                };
                let mut options: Vec<_> = MuteChoice::ALL.iter().map(|m| (Some(*m), m.label())).collect();
                if let Some(now) = &now {
                    options.push((None, now));
                }
                let current = match mute {
                    Mute::UntilTurnedOn => Some(MuteChoice::On),
                    _ if now.is_some() => None,
                    _ => Some(MuteChoice::Off),
                };
                let set = |choice: Option<MuteChoice>, s: &mut Settings| {
                    if let Some(choice) = choice {
                        s.prefs.notifications.mute = choice.mute();
                    }
                };
                choice(label, &options, current, set, cx)
            }
            Control::DockBadge => {
                let switch = Switch::new("dock-badge")
                    .checked(settings.prefs.notifications.dock_badge)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        let on = *on;
                        this.save(label, |s| s.prefs.notifications.dock_badge = on, cx);
                    }));
                div().debug_selector(|| "switch-dock-badge".to_string()).child(switch).into_any_element()
            }
            Control::Note(kind) => self.note_control(kind, cx),
            Control::Folder(folder) => self.folder_control(folder, cx),
            Control::CommitsAs => from_git(self.studio.as_ref().map(|s| &s.name), "Not set in git"),
            Control::Branch => from_git(self.studio.as_ref().map(|s| &s.branch), "No branch"),
            Control::Push => Button::new("settings-push")
                .debug_selector(|| "settings-push".to_string())
                .small()
                .outline()
                .label(push_label(self.unpushed(cx)))
                .disabled(self.no_remote(cx))
                .when(self.no_remote(cx), |b| b.tooltip(ADD_REMOTE))
                .on_click(cx.listener(|this, _, _, cx| {
                    let _ = this.ws.update(cx, |ws, cx| ws.push_to_team(cx));
                }))
                .into_any_element(),
            Control::Gate => div().text_color(t.mute).child("Deep (fixed)").into_any_element(),
            // The readout is the help text of its row.
            Control::Cost => return None,
            Control::Keys(keys) => div().font_family(MONO).text_color(t.mute).child(key_text(keys)).into_any_element(),
        })
    }

    fn macos(&self, cx: &App) -> (bool, Permission) {
        self.ws.upgrade().map_or((false, Permission::Unknown), |ws| {
            let notifier = &ws.read(cx).notifier;
            (notifier.deliver.bundled(), notifier.permission)
        })
    }

    pub(super) fn macos_text(&self, help: &str, cx: &App) -> String {
        match self.macos(cx) {
            (false, _) => "macOS notifications need the installed app, AI-SDP.app in Applications.".to_string(),
            (_, Permission::Unknown) => "Checking…".to_string(),
            (_, Permission::NotAsked) => {
                format!("Off. macOS shows nothing until you allow it. It asks you 1 time. {help}")
            }
            (_, Permission::Refused) => {
                "macOS does not allow notifications of AI-SDP. Turn them on in System Settings › \
                Notifications › AI-SDP. The notes in the app still work."
                    .to_string()
            }
            (_, Permission::Allowed) => help.to_string(),
        }
    }

    fn macos_control(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (bundled, permission) = self.macos(cx);
        if !bundled {
            return None;
        }
        let first = match permission {
            Permission::NotAsked => Some(
                small("allow-notes", "Allow notifications", "Allow notifications")
                    .on_click(cx.listener(|this, _, _, cx| this.ask_macos(cx))),
            ),
            Permission::Allowed => {
                Some(small("test-note", "Send a test notification", "Send a test notification").on_click(cx.listener(
                    |this, _, window, cx| {
                        let _ = this.ws.update(cx, |ws, cx| ws.send_test_note(window, cx));
                    },
                )))
            }
            _ => None,
        };
        let open = small("system-settings", "Open System Settings", "Open the notifications in System Settings")
            .on_click(|_, _, cx| cx.open_url(SYSTEM_SETTINGS));
        Some(h_flex().flex_wrap().gap_2().children(first).child(open).into_any_element())
    }

    /// macOS opens its dialog only when it has no answer yet.
    fn ask_macos(&mut self, cx: &mut Context<Self>) {
        let _ = self.ws.update(cx, |ws, cx| ws.read_permission(true, cx));
    }

    fn note_control(&mut self, kind: NoteKind, cx: &mut Context<Self>) -> AnyElement {
        // Without the permission no macOS note comes, so its switch must not look on.
        let (_, permission) = self.macos(cx);
        let allowed = !matches!(permission, Permission::NotAsked | Permission::Refused);
        let prefs = &SettingsStore::settings(cx).prefs.notifications;
        let in_app = kind.has_in_app().then(|| ("In app", !prefs.in_app_off.contains(&kind)));
        let macos = kind.has_system().then(|| ("macOS", allowed && !prefs.system_off.contains(&kind)));
        let switch = |(place, on): (&'static str, bool)| {
            let id = SharedString::from(format!("note-{kind:?}-{place}"));
            let selector = id.to_string();
            let name = format!("{}: {place}", kind.label());
            let switch = Switch::new(id).checked(on).label(place).accessibility_label(name).on_click(cx.listener(
                move |this, on: &bool, _, cx| {
                    let on = *on;
                    let system = place == "macOS";
                    let change = |s: &mut Settings| {
                        let prefs = &mut s.prefs.notifications;
                        let off = if system { &mut prefs.system_off } else { &mut prefs.in_app_off };
                        _ = if on { off.remove(&kind) } else { off.insert(kind) };
                    };
                    if this.save(kind.label(), change, cx) && on && system {
                        this.ask_macos(cx);
                    }
                },
            ));
            div().debug_selector(move || selector).child(switch)
        };
        h_flex().gap_4().children(in_app.map(&switch)).children(macos.map(&switch)).into_any_element()
    }

    fn text_control(&mut self, field: Field, cx: &mut Context<Self>) -> AnyElement {
        let width = match field {
            Field::Remote => 320.,
            Field::Claude => 220.,
            Field::Fast | Field::Balanced | Field::Deep => 200.,
            _ => 96.,
        };
        let input = Input::new(&self.inputs[&field]).small().aria_label(field.label());
        let mut line = h_flex().flex_wrap().min_w_0().gap_2().child(div().w(px(width)).child(input));
        match field {
            Field::Claude => {
                line = line
                    .child(
                        small("choose-claude", "Choose…", "Choose the Claude program")
                            .on_click(cx.listener(|this, _, _, cx| this.pick(None, cx))),
                    )
                    .child(
                        small("check-claude", "Check", "Check the Claude program")
                            .on_click(cx.listener(|this, _, _, cx| this.check_claude(cx))),
                    );
            }
            Field::Remote => {
                line = line.child(
                    small("save-remote", "Save", "Save the remote")
                        .on_click(cx.listener(|this, _, window, cx| this.save_remote(window, cx))),
                );
                if self.studio.as_ref().is_some_and(|s| s.remote.is_some()) {
                    line = line
                        .child(
                            small("test-remote", "Test", "Test the remote")
                                .on_click(cx.listener(|this, _, window, cx| this.test_remote(window, cx))),
                        )
                        .child(
                            small("remove-remote", "Remove", "Remove the remote")
                                .on_click(cx.listener(|this, _, _, cx| this.ask_remove(true, cx))),
                        );
                }
            }
            _ => {
                if let Some(default) = field.default_model() {
                    let name = format!("Reset the {}", field.label());
                    let reset =
                        small(field.reset_id(), "Reset", name).on_click(cx.listener(move |this, _, window, cx| {
                            let default = default.clone();
                            this.inputs[&field].update(cx, |s, cx| s.set_value(default, window, cx));
                            this.commit(field, cx);
                        }));
                    line = line.child(reset);
                }
            }
        }
        line.into_any_element()
    }

    fn folder_control(&mut self, folder: Folder, cx: &mut Context<Self>) -> AnyElement {
        let settings = SettingsStore::settings(cx);
        let (path, id, label, name) = match folder {
            Folder::Studio => {
                (Some(settings.studio_repo.clone()), "change-studio", "Change…", "Change the studio folder")
            }
            Folder::Agents => (settings.agents_dir.clone(), "change-agents", "Choose…", "Choose the agents folder"),
        };
        let text = path.as_ref().map_or("Bundled with the app".to_string(), |p| p.display().to_string());
        let change = small(id, label, name).on_click(cx.listener(move |this, _, _, cx| this.pick(Some(folder), cx)));
        let line = h_flex()
            .flex_wrap()
            .gap_2()
            .min_w_0()
            .child(div().min_w_0().font_family(MONO).text_xs().child(text))
            .child(change);
        let extra = path.map(|path| match folder {
            Folder::Studio => small("show-studio", "Show in Finder", "Show the studio folder in Finder")
                .on_click(move |_, _, cx| cx.reveal_path(&path)),
            Folder::Agents => small("bundled-agents", "Use bundled", "Use the bundled agents")
                .on_click(cx.listener(|this, _, _, cx| this.use_folder(Folder::Agents, None, cx))),
        });
        line.children(extra).into_any_element()
    }

    /// The path of the Claude program, when its box shows only a name, and the results of the check with no path.
    pub(super) fn claude_texts(&self, cx: &App) -> (Option<String>, Vec<(String, CheckState)>) {
        let path = checks::claude_program(cx).display().to_string();
        let found = self.claude.iter().flatten();
        let found = found.map(|check| (check.text.replace(&format!(" at {path}"), ""), check.state)).collect();
        (Some(path).filter(|path| *path != SettingsStore::settings(cx).prefs.claude_program), found)
    }

    /// What a row says on lines of its own.
    fn below(&mut self, row: &Row, t: Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Control::Text(field) = row.control else { return None };
        let line = |text: String, color: Hsla| div().w_full().text_xs().text_color(color).child(text);
        match field {
            Field::Remote => {
                let remote = match &self.studio {
                    None => "Checking…".to_string(),
                    Some(info) if info.unread => UNREAD.to_string(),
                    Some(info) => info.remote.as_ref().map_or("None".to_string(), |host| format!("Now: {host}")),
                };
                let status = self.remote_status.clone().map(|s| line(s, t.ink));
                let ask = self.asks_remove.then(|| {
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child("Remove the remote? Commits stay on this Mac.")
                        .child(
                            small("keep-remote", "Cancel", "Keep the remote")
                                .on_click(cx.listener(|this, _, _, cx| this.ask_remove(false, cx))),
                        )
                        .child(
                            small("remove-remote-yes", "Remove", "Yes, remove the remote")
                                .on_click(cx.listener(|this, _, window, cx| this.remove_remote(window, cx))),
                        )
                });
                let lines = v_flex().w_full().gap_1().child(line(remote, t.mute)).children(status).children(ask);
                Some(lines.into_any_element())
            }
            Field::Claude => {
                let (path, checks) = self.claude_texts(cx);
                let found = checks.into_iter().enumerate().map(|(i, (text, state))| {
                    let color = if state == CheckState::Bad { t.warn } else { t.mute };
                    with_commands(&format!("settings-claude-{i}"), &text, color, t).w_full().text_xs()
                });
                let waits = self.claude.is_none() && self.ws.upgrade().is_some_and(|ws| ws.read(cx).runner.is_some());
                let lines = v_flex()
                    .w_full()
                    .gap_1()
                    .children(path.map(|path| line(path, t.mute).font_family(MONO)))
                    .children(found)
                    .children(waits.then(|| line("Checking…".to_string(), t.mute)));
                Some(lines.into_any_element())
            }
            Field::Deep if self.deep_changed => {
                let warn = "Scores before and after this change cannot be compared.".to_string();
                Some(line(warn, t.warn).into_any_element())
            }
            _ => None,
        }
    }
}

fn small(id: &'static str, label: &'static str, name: impl Into<SharedString>) -> Button {
    Button::new(id).debug_selector(move || id.to_string()).small().outline().label(label).accessibility_label(name)
}

/// A button with a menu. A pick saves at once.
fn choice<V: Clone + PartialEq + 'static>(
    label: &'static str,
    options: &[(V, &str)],
    current: V,
    set: impl Fn(V, &mut Settings) + Copy + 'static,
    cx: &mut Context<SettingsPage>,
) -> AnyElement {
    let options: Vec<(V, String)> = options.iter().map(|(v, name)| (v.clone(), name.to_string())).collect();
    let now = options.iter().find(|(v, _)| *v == current).map(|(_, name)| name.clone()).unwrap_or_default();
    let me = cx.weak_entity();
    Button::new(label)
        .debug_selector(move || format!("menu-{label}"))
        .small()
        .outline()
        .label(now.clone())
        // A text sign: the arrow of the library is an icon by path, and it draws blank.
        .child(div().text_xs().text_color(Tokens::get(cx).mute).child("▾"))
        .accessibility_label(format!("{label}: {now}"))
        .dropdown_menu(move |mut menu, _, _| {
            for (value, name) in &options {
                let (me, value, checked) = (me.clone(), value.clone(), *value == current);
                menu = menu.item(PopupMenuItem::new(name.clone()).checked(checked).on_click(move |_, _, cx| {
                    let value = value.clone();
                    let _ = me.update(cx, |this, cx| this.save(label, |s| set(value, s), cx));
                }));
            }
            menu
        })
        .into_any_element()
}
