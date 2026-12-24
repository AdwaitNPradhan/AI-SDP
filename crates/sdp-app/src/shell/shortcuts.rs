//! The one table of keyboard shortcuts.

/// A command of the app that the shortcuts table lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutId {
    Settings,
    MuteNotifications,
    Hide,
    Quit,
    NewProject,
    PushToTeam,
    Home,
    Office,
    Agents,
    CommandPalette,
    NextStage,
    PrevStage,
    RightPanel,
    KeyboardShortcuts,
    SendMessage,
    Close,
    Back,
}

/// A section of the shortcuts sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutGroup {
    General,
    GoTo,
    Stage,
    Chat,
}

impl ShortcutGroup {
    pub const ALL: [ShortcutGroup; 4] = [Self::General, Self::GoTo, Self::Stage, Self::Chat];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::GoTo => "Go to",
            Self::Stage => "Stage",
            Self::Chat => "Chat",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub id: ShortcutId,
    /// A GPUI keystroke. `None`: the command has no key.
    pub keys: Option<&'static str>,
    pub label: &'static str,
    pub group: ShortcutGroup,
}

const fn row(id: ShortcutId, keys: Option<&'static str>, label: &'static str, group: ShortcutGroup) -> Shortcut {
    Shortcut { id, keys, label, group }
}

pub const SHORTCUTS: &[Shortcut] = &[
    row(ShortcutId::Settings, Some("cmd-,"), "Settings", ShortcutGroup::General),
    row(ShortcutId::MuteNotifications, Some("cmd-shift-m"), "Mute notifications", ShortcutGroup::General),
    row(ShortcutId::CommandPalette, Some("cmd-k"), "Command palette", ShortcutGroup::General),
    row(ShortcutId::KeyboardShortcuts, Some("cmd-/"), "Keyboard shortcuts", ShortcutGroup::General),
    row(ShortcutId::NewProject, Some("cmd-n"), "New project", ShortcutGroup::General),
    row(ShortcutId::PushToTeam, None, "Push to team", ShortcutGroup::General),
    row(ShortcutId::Hide, Some("cmd-h"), "Hide AI-SDP", ShortcutGroup::General),
    row(ShortcutId::Quit, Some("cmd-q"), "Quit AI-SDP", ShortcutGroup::General),
    row(ShortcutId::Close, Some("escape"), "Close", ShortcutGroup::General),
    row(ShortcutId::Back, Some("cmd-alt-left"), "Back", ShortcutGroup::GoTo),
    row(ShortcutId::Home, Some("cmd-1"), "Home", ShortcutGroup::GoTo),
    row(ShortcutId::Office, Some("cmd-2"), "Office", ShortcutGroup::GoTo),
    row(ShortcutId::Agents, Some("cmd-3"), "Agents", ShortcutGroup::GoTo),
    row(ShortcutId::NextStage, Some("cmd-]"), "Next stage", ShortcutGroup::Stage),
    row(ShortcutId::PrevStage, Some("cmd-["), "Previous stage", ShortcutGroup::Stage),
    row(ShortcutId::RightPanel, Some("cmd-i"), "Right panel", ShortcutGroup::Stage),
    row(ShortcutId::SendMessage, Some("cmd-enter"), "Send the message", ShortcutGroup::Chat),
];

pub fn shortcut(id: ShortcutId) -> &'static Shortcut {
    SHORTCUTS.iter().find(|s| s.id == id).expect("every shortcut id has a row in the table")
}

/// "cmd-shift-m" -> "⇧⌘M", "cmd-enter" -> "⌘↩", "cmd-," -> "⌘,".
pub fn display_keys(keys: &str) -> String {
    // The key is the last part. In "cmd--" the last part is empty: the key is `-` itself.
    let (modifiers, key) = match keys.rsplit_once('-') {
        Some((modifiers, "")) => (modifiers, "-"),
        Some(parts) => parts,
        None => ("", keys),
    };
    let mut out = String::new();
    for (name, symbol) in [("ctrl", '⌃'), ("alt", '⌥'), ("shift", '⇧'), ("cmd", '⌘')] {
        if modifiers.split('-').any(|m| m == name) {
            out.push(symbol);
        }
    }
    match key {
        "enter" => out.push('↩'),
        "escape" => out.push_str("Esc"),
        // Upper case changes a letter only. A digit or a sign stays.
        k if k.chars().count() == 1 => out.push_str(&k.to_uppercase()),
        k => out.push_str(k),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_once_and_no_key_twice() {
        use std::collections::HashSet;
        let ids: HashSet<ShortcutId> = SHORTCUTS.iter().map(|s| s.id).collect();
        assert_eq!((ids.len(), SHORTCUTS.len()), (17, 17));
        let keys: Vec<&str> = SHORTCUTS.iter().filter_map(|s| s.keys).collect();
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len(), "a key is used twice");
        assert_eq!(keys.len(), 16);
        assert_eq!(shortcut(ShortcutId::Back).keys, Some("cmd-alt-left"));
        assert_eq!(
            (shortcut(ShortcutId::Office).keys, shortcut(ShortcutId::Agents).keys),
            (Some("cmd-2"), Some("cmd-3"))
        );
        for g in ShortcutGroup::ALL {
            assert!(SHORTCUTS.iter().any(|s| s.group == g), "{g:?} is empty");
        }
        assert_eq!(shortcut(ShortcutId::Settings).keys, Some("cmd-,"));
        assert_eq!(shortcut(ShortcutId::PushToTeam).keys, None);
        assert_eq!(ShortcutGroup::ALL.map(ShortcutGroup::label), ["General", "Go to", "Stage", "Chat"]);
    }

    #[test]
    fn keys_for_display() {
        assert_eq!(display_keys("cmd-,"), "⌘,");
        assert_eq!(display_keys("cmd-shift-m"), "⇧⌘M");
        assert_eq!(display_keys("cmd-enter"), "⌘↩");
        assert_eq!(display_keys("cmd-]"), "⌘]");
        assert_eq!(display_keys("ctrl-alt-shift-cmd-k"), "⌃⌥⇧⌘K");
        assert_eq!(display_keys("cmd--"), "⌘-");
        assert_eq!(display_keys("cmd-1"), "⌘1");
    }
}
