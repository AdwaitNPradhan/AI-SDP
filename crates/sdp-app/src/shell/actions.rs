//! The actions of the app: their keys and the menu bar, all from the shortcuts table.

use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::*;

use super::notifier::MuteChoice;
use super::pages::{Page, SettingsSection};
use super::shortcuts::{SHORTCUTS, ShortcutId, shortcut};
use crate::views::workspace::Workspace;

actions!(
    sdp,
    [
        SendMessage,
        NextStage,
        PrevStage,
        ToggleRightPanel,
        CloseSheet,
        OpenSettings,
        OpenAbout,
        MuteNotifications,
        MuteForOneHour,
        MuteUntilTomorrow,
        MuteUntilTurnedOn,
        Unmute,
        Hide,
        Quit,
        NewProject,
        PushToTeam,
        GoHome,
        GoOffice,
        GoAgents,
        CommandPalette,
        ShowShortcuts,
        GoBack,
    ]
);

fn binding(id: ShortcutId, keys: &'static str) -> KeyBinding {
    use ShortcutId as S;
    match id {
        S::Settings => KeyBinding::new(keys, OpenSettings, None),
        S::MuteNotifications => KeyBinding::new(keys, MuteNotifications, None),
        S::Hide => KeyBinding::new(keys, Hide, None),
        S::Quit => KeyBinding::new(keys, Quit, None),
        S::NewProject => KeyBinding::new(keys, NewProject, None),
        S::PushToTeam => KeyBinding::new(keys, PushToTeam, None),
        S::Home => KeyBinding::new(keys, GoHome, None),
        S::Office => KeyBinding::new(keys, GoOffice, None),
        S::Agents => KeyBinding::new(keys, GoAgents, None),
        S::CommandPalette => KeyBinding::new(keys, CommandPalette, None),
        S::NextStage => KeyBinding::new(keys, NextStage, None),
        S::PrevStage => KeyBinding::new(keys, PrevStage, None),
        S::RightPanel => KeyBinding::new(keys, ToggleRightPanel, None),
        S::KeyboardShortcuts => KeyBinding::new(keys, ShowShortcuts, None),
        S::SendMessage => KeyBinding::new(keys, SendMessage, None),
        S::Close => KeyBinding::new(keys, CloseSheet, None),
        S::Back => KeyBinding::new(keys, GoBack, None),
    }
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(SHORTCUTS.iter().filter_map(|s| Some(binding(s.id, s.keys?))));
}

/// False for a command that no task has built yet: no menu and no sheet shows it.
pub fn has_feature(id: ShortcutId) -> bool {
    id != ShortcutId::CommandPalette
}

fn menus() -> Vec<Menu> {
    use ShortcutId as S;
    let item = |id: ShortcutId, action: &dyn Action| MenuItem::Action {
        name: shortcut(id).label.into(),
        action: action.boxed_clone(),
        os_action: None,
        checked: false,
        disabled: false,
    };
    let menu = |name: &'static str, items: Vec<MenuItem>| Menu { name: name.into(), items, disabled: false };
    vec![
        menu(
            "AI-SDP",
            vec![
                MenuItem::action("About AI-SDP", OpenAbout),
                item(S::Settings, &OpenSettings),
                MenuItem::submenu(menu(
                    shortcut(S::MuteNotifications).label,
                    vec![
                        MenuItem::action(MuteChoice::Hour.label(), MuteForOneHour),
                        MenuItem::action(MuteChoice::Tomorrow.label(), MuteUntilTomorrow),
                        MenuItem::action(MuteChoice::On.label(), MuteUntilTurnedOn),
                        MenuItem::separator(),
                        MenuItem::action("Turn notifications on", Unmute),
                    ],
                )),
                MenuItem::separator(),
                item(S::Hide, &Hide),
                item(S::Quit, &Quit),
            ],
        ),
        menu("File", vec![item(S::NewProject, &NewProject), item(S::PushToTeam, &PushToTeam)]),
        menu(
            "Edit",
            vec![
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::os_action("Select all", SelectAll, OsAction::SelectAll),
            ],
        ),
        menu(
            "View",
            vec![
                item(S::Back, &GoBack),
                item(S::Home, &GoHome),
                item(S::Office, &GoOffice),
                item(S::Agents, &GoAgents),
                MenuItem::separator(),
                item(S::NextStage, &NextStage),
                item(S::PrevStage, &PrevStage),
                item(S::RightPanel, &ToggleRightPanel),
            ],
        ),
        menu("Help", vec![item(S::KeyboardShortcuts, &ShowShortcuts)]),
    ]
}

/// The menu bar, and the commands that work with no window content.
pub fn set_up_menu_bar(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.set_menus(menus());
}

/// The page commands of the main window.
pub fn on_page_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    let go = |page: Page, ws: &mut Workspace, cx: &mut Context<Workspace>| ws.open_page(page, cx);
    root.on_action(cx.listener(move |ws, _: &GoHome, _, cx| go(Page::Home, ws, cx)))
        .on_action(cx.listener(move |ws, _: &GoOffice, _, cx| go(Page::Office, ws, cx)))
        .on_action(cx.listener(move |ws, _: &GoAgents, _, cx| go(Page::Agents, ws, cx)))
        .on_action(cx.listener(move |ws, _: &OpenSettings, _, cx| go(Page::Settings(SettingsSection::General), ws, cx)))
        .on_action(cx.listener(move |ws, _: &OpenAbout, _, cx| go(Page::Settings(SettingsSection::About), ws, cx)))
        .on_action(cx.listener(|ws, _: &NewProject, window, cx| ws.open_new_project(window, cx)))
        .on_action(cx.listener(|ws, _: &PushToTeam, _, cx| ws.push_to_team(cx)))
        .on_action(cx.listener(|ws, _: &MuteNotifications, _, cx| ws.toggle_mute(cx)))
        .on_action(cx.listener(|ws, _: &MuteForOneHour, _, cx| ws.set_mute(MuteChoice::Hour.mute(), cx)))
        .on_action(cx.listener(|ws, _: &MuteUntilTomorrow, _, cx| ws.set_mute(MuteChoice::Tomorrow.mute(), cx)))
        .on_action(cx.listener(|ws, _: &MuteUntilTurnedOn, _, cx| ws.set_mute(MuteChoice::On.mute(), cx)))
        .on_action(cx.listener(|ws, _: &Unmute, _, cx| ws.set_mute(MuteChoice::Off.mute(), cx)))
        .on_action(cx.listener(|ws, _: &GoBack, _, cx| ws.go_back(cx)))
        .on_action(cx.listener(|ws, _: &ShowShortcuts, _, cx| ws.set_sheet_open(!ws.sheet_open, cx)))
}

#[cfg(test)]
mod tests {
    use super::{bind_keys, menus};
    use crate::shell::notifier::{MuteChoice, prefs};
    use crate::shell::shortcuts::SHORTCUTS;
    use crate::shell::store::SettingsStore;
    use crate::views::workspace::Workspace;
    use gpui_kit::MenuItem;
    use gpui_kit::{Keystroke, TestAppContext};
    use sdp_core::Mute;

    /// Only our keys: gpui_kit is not started here.
    fn bindings_per_key(cx: &mut TestAppContext) -> Vec<(&'static str, usize)> {
        cx.update(|cx| {
            bind_keys(cx);
            let keys = SHORTCUTS.iter().filter_map(|s| s.keys);
            keys.map(|k| (k, cx.all_bindings_for_input(&[Keystroke::parse(k).unwrap()]).len())).collect()
        })
    }

    /// Each item does the same from each start: only the shortcut changes between muted and not muted.
    #[gpui_kit::test]
    fn the_mute_menu_does_what_it_says(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_global(SettingsStore::open(te.dir.path().join("settings.toml")).0);
        });
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        let items = menus().remove(0).items.into_iter();
        let menu = items.filter_map(|item| if let MenuItem::Submenu(menu) = item { Some(menu) } else { None });
        let items: Vec<_> = menu
            .flat_map(|menu| menu.items)
            .filter_map(|item| match item {
                MenuItem::Action { name, action, .. } => Some((name.to_string(), action)),
                _ => None,
            })
            .collect();
        assert_eq!(items.len(), 4);
        for from in [MuteChoice::Off, MuteChoice::Hour] {
            for (name, action) in &items {
                ws.update(cx, |ws, cx| ws.set_mute(from.mute(), cx));
                cx.update(|window, cx| window.dispatch_action(action.boxed_clone(), cx));
                cx.run_until_parked();
                let mute = cx.update(|_, cx| prefs(cx).mute);
                let hour = chrono::Utc::now() + chrono::Duration::minutes(61);
                let right = match name.as_str() {
                    "For 1 hour" => matches!(mute, Mute::Until(at) if at < hour),
                    "Until tomorrow at 08:00" => mute == MuteChoice::Tomorrow.mute(),
                    "Until I turn it on" => mute == Mute::UntilTurnedOn,
                    "Turn notifications on" => mute == Mute::Off,
                    _ => panic!("{name}"),
                };
                assert!(right, "{name} from {from:?}: {mute:?}");
            }
        }
    }

    #[gpui_kit::test]
    fn every_key_of_the_table_has_an_action(cx: &mut TestAppContext) {
        for (keys, n) in bindings_per_key(cx) {
            assert!(n > 0, "{keys} has no action");
        }
    }

    #[gpui_kit::test]
    fn no_key_is_bound_twice(cx: &mut TestAppContext) {
        for (keys, n) in bindings_per_key(cx) {
            assert!(n < 2, "{keys} is bound {n} times");
        }
    }
}
