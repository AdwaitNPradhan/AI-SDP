//! What goes to macOS: a notification, its permission and the badge. A test puts its own `Deliver` here.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, SharedString, Task, Window};
use sdp_core::{Note, note_tag};

use super::dock_badge;

/// Opens the place of a note.
pub type OpenPlace = Rc<dyn Fn(&mut Window, &mut App)>;

/// Where a refused permission can change.
pub const SYSTEM_SETTINGS: &str = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Permission {
    /// The answer of macOS is not there yet, or the app does not run from a bundle.
    #[default]
    Unknown,
    NotAsked,
    Refused,
    Allowed,
}

pub trait Deliver {
    /// macOS takes notifications only from an app bundle.
    fn bundled(&self) -> bool;
    /// With `ask`, macOS opens its dialog when it has no answer yet. Call that only after a click of the person.
    fn permission(&self, ask: bool, cx: &App) -> Task<Permission>;
    /// Call it only with the permission: macOS asks at the first notification without an answer.
    fn send(&self, note: &Note, open: OpenPlace, window: &mut Window, cx: &mut App);
    fn set_badge(&self, count: usize);
}

pub struct MacOs;

/// What the app asks macOS for. macOS shows its dialog 1 time, so all of it must be in the first question.
#[cfg(target_os = "macos")]
const ASKED: objc2_user_notifications::UNAuthorizationOptions = objc2_user_notifications::UNAuthorizationOptions::Alert
    .union(objc2_user_notifications::UNAuthorizationOptions::Badge);

/// The type of our notifications for the library. With the tag of a note it is the id of the notification.
struct NoteId;

impl Deliver for MacOs {
    fn bundled(&self) -> bool {
        !cfg!(test) && has_bundle()
    }

    fn permission(&self, ask: bool, cx: &App) -> Task<Permission> {
        // The notification center aborts a program that has no bundle.
        if !self.bundled() {
            return Task::ready(Permission::Unknown);
        }
        cx.background_executor().spawn(ask_macos(ask))
    }

    fn send(&self, note: &Note, open: OpenPlace, window: &mut Window, cx: &mut App) {
        if !self.bundled() {
            return;
        }
        // The library brings the app and the window to the front, then it calls `on_click`.
        let shown = Notification::new()
            .id1::<NoteId>(SharedString::from(note_tag(note)))
            .title(note.title.clone())
            .message(note.body.clone())
            .on_click(move |_, window, cx| open(window, cx))
            .system();
        window.push_notification(shown, cx);
    }

    fn set_badge(&self, count: usize) {
        dock_badge::set_badge(count);
    }
}

#[cfg(target_os = "macos")]
fn has_bundle() -> bool {
    objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_some()
}

#[cfg(target_os = "macos")]
async fn ask_macos(ask: bool) -> Permission {
    let (tx, rx) = tokio::sync::oneshot::channel();
    request(ask, tx);
    rx.await.unwrap_or_default()
}

/// macOS answers on a thread of its own.
#[cfg(target_os = "macos")]
fn request(ask: bool, tx: tokio::sync::oneshot::Sender<Permission>) {
    use objc2_user_notifications::{UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter};
    let tx = std::sync::Mutex::new(Some(tx));
    let answer = move |permission| {
        if let Some(tx) = tx.lock().ok().and_then(|mut tx| tx.take()) {
            let _ = tx.send(permission);
        }
    };
    let center = UNUserNotificationCenter::currentNotificationCenter();
    if ask {
        let done = block2::RcBlock::new(move |granted: objc2::runtime::Bool, _: *mut objc2_foundation::NSError| {
            answer(if granted.as_bool() { Permission::Allowed } else { Permission::Refused })
        });
        center.requestAuthorizationWithOptions_completionHandler(ASKED, &done);
    } else {
        let done = block2::RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
            // SAFETY: macOS keeps the settings alive during the call.
            answer(match unsafe { settings.as_ref() }.authorizationStatus() {
                UNAuthorizationStatus::NotDetermined => Permission::NotAsked,
                UNAuthorizationStatus::Denied => Permission::Refused,
                _ => Permission::Allowed,
            })
        });
        center.getNotificationSettingsWithCompletionHandler(&done);
    }
}

#[cfg(not(target_os = "macos"))]
fn has_bundle() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
async fn ask_macos(_: bool) -> Permission {
    Permission::Unknown
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use objc2_user_notifications::UNAuthorizationOptions;

    /// Without the badge, the number on the Dock icon can stay hidden.
    #[test]
    fn the_app_asks_for_notes_and_for_the_badge() {
        assert!(super::ASKED.contains(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Badge));
    }
}

/// Keeps what would go to macOS.
#[cfg(test)]
pub mod fake {
    use std::cell::{Cell, RefCell};

    use super::*;

    pub struct Fake {
        pub bundled: bool,
        /// What macOS says now, and what the person says in the dialog.
        pub permission: Cell<Permission>,
        pub answer: Permission,
        pub asked: Cell<usize>,
        pub sent: RefCell<Vec<(Note, OpenPlace)>>,
        pub badge: Cell<Option<usize>>,
    }

    impl Fake {
        pub fn new(bundled: bool, permission: Permission, answer: Permission) -> Rc<Fake> {
            let (permission, asked) = (Cell::new(permission), Cell::new(0));
            Rc::new(Fake { bundled, permission, answer, asked, sent: RefCell::default(), badge: Cell::new(None) })
        }

        pub fn lines(&self) -> Vec<String> {
            self.sent.borrow().iter().map(|(note, _)| crate::shell::notifier::line(note)).collect()
        }
    }

    impl Deliver for Fake {
        fn bundled(&self) -> bool {
            self.bundled
        }

        fn permission(&self, ask: bool, _: &App) -> Task<Permission> {
            if ask {
                self.asked.set(self.asked.get() + 1);
                self.permission.set(self.answer);
            }
            Task::ready(self.permission.get())
        }

        fn send(&self, note: &Note, open: OpenPlace, _: &mut Window, _: &mut App) {
            self.sent.borrow_mut().push((note.clone(), open));
        }

        fn set_badge(&self, count: usize) {
            self.badge.set(Some(count));
        }
    }
}
