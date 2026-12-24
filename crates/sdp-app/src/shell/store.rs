//! The settings in memory and their file. It keeps what this version cannot read.

use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use gpui_kit::{App, Bounds, Global, Pixels, Window, point, px, size};
use toml::{Table, Value};

use super::prefs::WindowPlace;
use crate::settings::Settings;

/// What a settings file holds.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // made 1 time for each start
pub enum Loaded {
    /// There is no file: the first run.
    Missing,
    /// `problems`: the keys that got their default.
    Read { settings: Settings, problems: Vec<String> },
    /// There is a file, but no studio folder that the app can read.
    NoStudio { problems: Vec<String> },
}

impl Settings {
    pub fn load_from(path: &Path) -> Loaded {
        SettingsStore::open(path.to_path_buf()).1
    }
}

/// An empty `studio_repo` means that no studio is chosen yet.
pub struct SettingsStore {
    pub settings: Settings,
    pub problems: Vec<String>,
    path: PathBuf,
    /// The whole file, with the keys that this version does not know.
    table: Table,
    /// The bytes that a write can replace with no copy: the app read all of them, or wrote them.
    known: Option<Vec<u8>>,
}

impl Global for SettingsStore {}

impl SettingsStore {
    pub fn open(path: PathBuf) -> (SettingsStore, Loaded) {
        let read = std::fs::read(&path);
        let missing = read.as_ref().is_err_and(|e| e.kind() == ErrorKind::NotFound);
        let bytes = read.ok();
        let parsed: Option<Table> =
            bytes.as_deref().and_then(|b| std::str::from_utf8(b).ok()).and_then(|text| text.parse().ok());
        let in_full = parsed.is_some();
        let table = parsed.unwrap_or_default();
        let (settings, problems) = Settings::read(&table);
        let loaded = if missing {
            Loaded::Missing
        } else if settings.studio_repo.as_os_str().is_empty() {
            Loaded::NoStudio { problems: problems.clone() }
        } else {
            Loaded::Read { settings: settings.clone(), problems: problems.clone() }
        };
        let known = bytes.filter(|_| in_full && problems.is_empty());
        (SettingsStore { settings, problems, path, table, known }, loaded)
    }

    pub fn settings(cx: &App) -> &Settings {
        &cx.global::<SettingsStore>().settings
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Changes the settings in memory and on disk. After an error, both are as they were.
    pub fn change(cx: &mut App, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
        cx.global_mut::<SettingsStore>().save(edit)
    }

    fn save(&mut self, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let failed = |e: String| {
            format!("The settings could not be saved: {e}. Check the file {}, then try again.", self.path.display())
        };
        let mut settings = self.settings.clone();
        edit(&mut settings);
        settings.prefs = settings.prefs.clamped();

        let mut table = self.table.clone();
        for name in &self.problems {
            match name.split_once('.') {
                Some((key, sub)) => _ = table.get_mut(key).and_then(Value::as_table_mut).and_then(|t| t.remove(sub)),
                None => _ = table.remove(name),
            }
        }
        let old = Table::try_from(&self.settings).map_err(|e| failed(e.to_string()))?;
        let new = Table::try_from(&settings).map_err(|e| failed(e.to_string()))?;
        merge(&mut table, &old, &new);
        let bytes = toml::to_string(&table).map_err(|e| failed(e.to_string()))?.into_bytes();

        match std::fs::read(&self.path) {
            Ok(now) if self.known.as_ref() != Some(&now) => {
                let copy = self.path.with_added_extension("bak");
                replace(&copy, &now, &self.path)
                    .map_err(|e| failed(format!("no copy of the old file at {}: {e}", copy.display())))?;
            }
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(failed(e.to_string())),
            _ => {}
        }
        // A link stays: the write goes to the file that it names, also when that file is not there yet.
        let mut target = self.path.clone();
        while let Ok(link) = std::fs::read_link(&target) {
            target = target.parent().unwrap_or(Path::new("/")).join(link);
        }
        replace(&target, &bytes, &target).map_err(|e| failed(e.to_string()))?;

        self.settings = settings;
        self.problems.clear();
        self.table = table;
        self.known = Some(bytes);
        Ok(())
    }
}

/// Writes `new` over `file`. A key that is only in `old` goes away. A key that is in neither stays.
fn merge(file: &mut Table, old: &Table, new: &Table) {
    for key in old.keys().filter(|key| !new.contains_key(*key)) {
        file.remove(key);
    }
    for (key, value) in new {
        match (file.get_mut(key), value) {
            (Some(Value::Table(file)), Value::Table(new)) => {
                merge(file, old.get(key).and_then(Value::as_table).unwrap_or(&Table::new()), new)
            }
            _ => _ = file.insert(key.clone(), value.clone()),
        }
    }
}

/// Writes a temp file in the same folder, then renames it: the file is always the old one or the new one.
/// `like`: the file that gives the permissions, when it is there.
fn replace(path: &Path, bytes: &[u8], like: &Path) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&temp); // left by a run that stopped
    let write = || {
        let mut file = std::fs::File::create_new(&temp)?;
        if let Ok(meta) = std::fs::metadata(like) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    };
    write().inspect_err(|_| _ = std::fs::remove_file(&temp))
}

/// Keeps the place of the window for the next start. The person did not ask for this write, so it never
/// replaces a file that the app did not read in full, and it does not make a file before the first run ends.
pub fn keep_window(window: &Window, cx: &mut App) {
    let bounds = window.window_bounds().get_bounds();
    let place = WindowPlace {
        x: bounds.origin.x.into(),
        y: bounds.origin.y.into(),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    };
    let store = cx.global::<SettingsStore>();
    let safe = store.known.is_some() && std::fs::read(&store.path).ok() == store.known;
    if safe
        && store.settings.prefs.window != Some(place)
        && let Err(e) = SettingsStore::change(cx, |s| s.prefs.window = Some(place))
    {
        eprintln!("window place not saved: {e}");
    }
}

/// The saved place, when enough of the title bar is on `screen` to move the window.
/// shortcut: the place has no screen id, so a window of a second screen opens on the main screen;
/// add the id to `WindowPlace` when a person asks for it.
pub fn usable_place(place: Option<WindowPlace>, screen: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
    let p = place.filter(|p| [p.x, p.y, p.width, p.height].iter().all(|v| v.is_finite()))?;
    let bounds = Bounds::new(point(px(p.x), px(p.y)), size(px(p.width), px(p.height)));
    let title_bar = Bounds::new(bounds.origin, size(bounds.size.width, px(48.)));
    let seen = title_bar.intersect(&screen).size;
    (seen.width >= px(200.) && seen.height >= px(40.)).then_some(bounds)
}

#[cfg(test)]
mod tests {
    use super::{Loaded, SettingsStore, keep_window, usable_place};
    use crate::settings::Settings;
    use crate::shell::prefs::{ShellPrefs, ThemeChoice, WindowPlace};
    use gpui_kit::{Bounds, Empty, TestAppContext, point, px, size};
    use sdp_core::{Level, ModelChoice};
    use std::path::{Path, PathBuf};

    /// A settings file in a temp folder. None: there is no file.
    fn file(text: Option<&str>) -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("settings.toml");
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        (d, path)
    }

    fn open(path: &Path, cx: &mut TestAppContext) -> Loaded {
        let (store, loaded) = SettingsStore::open(path.to_path_buf());
        cx.update(|cx| cx.set_global(store));
        loaded
    }

    fn change(cx: &mut TestAppContext, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
        cx.update(|cx| SettingsStore::change(cx, edit))
    }

    fn read(path: &Path) -> (Settings, Vec<String>) {
        match Settings::load_from(path) {
            Loaded::Read { settings, problems } => (settings, problems),
            other => panic!("not read: {other:?}"),
        }
    }

    fn text(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn bak(path: &Path) -> PathBuf {
        path.with_file_name("settings.toml.bak")
    }

    const BAD: &str = "studio_repo = \"/s\"\nmax_parallel = \"many\"\ntheme = \"sepia\"\nrun_minutes = 45\n";

    #[test]
    fn an_old_file_loads_with_defaults() {
        let (_d, path) =
            file(Some("studio_repo = \"/s\"\nagents_dir = \"/a\"\nmax_parallel = 2\ndefault_model = \"opus\"\n"));
        let (s, problems) = read(&path);
        assert_eq!((s.studio_repo.as_path(), s.agents_dir.as_deref()), (Path::new("/s"), Some(Path::new("/a"))));
        // "opus" was the fixed default of the first version: it now means Auto.
        assert_eq!((s.max_parallel, s.default_model, s.prefs), (2, ModelChoice::Auto, ShellPrefs::default()));
        assert!(s.purpose_levels.is_empty() && problems.is_empty());
    }

    #[test]
    fn one_bad_value_keeps_the_others() {
        let (_d, path) = file(Some(BAD));
        let (s, problems) = read(&path);
        assert_eq!((s.studio_repo.as_path(), s.max_parallel, s.prefs.run_minutes), (Path::new("/s"), 4, 45));
        assert_eq!(problems, ["max_parallel", "theme"]);
    }

    #[test]
    fn a_newer_level_name_gets_the_default_and_a_problem() {
        let (_d, path) = file(Some(
            "studio_repo = \"/s\"\ndefault_model = \"fast\"\n[purpose_levels]\nchat = \"ultra\"\nresearch = \"deep\"\n",
        ));
        let (s, problems) = read(&path);
        assert_eq!(s.purpose_levels.into_iter().collect::<Vec<_>>(), [("research".to_string(), Level::Deep)]);
        assert_eq!(s.default_model, ModelChoice::Level(Level::Fast));
        assert_eq!(problems, ["purpose_levels.chat"]);
    }

    #[test]
    fn text_that_is_not_toml_is_not_a_first_run() {
        let (_d, path) = file(Some("studio_repo = = 3"));
        assert!(matches!(Settings::load_from(&path), Loaded::NoStudio { .. }));
        let (_d, path) = file(Some("studio_repo = 3\n"));
        assert_eq!(Settings::load_from(&path), Loaded::NoStudio { problems: vec!["studio_repo".into()] });
        let (_d, path) = file(Some("theme = \"dark\"\n"));
        assert_eq!(Settings::load_from(&path), Loaded::NoStudio { problems: vec![] });
        let (_d, path) = file(None);
        assert_eq!(Settings::load_from(&path), Loaded::Missing);
    }

    #[gpui_kit::test]
    fn the_first_write_makes_a_copy(cx: &mut TestAppContext) {
        let (_d, path) = file(Some(BAD));
        open(&path, cx);
        assert!(!bak(&path).exists() && text(&path) == BAD, "a start writes nothing");
        change(cx, |s| s.prefs.run_minutes = 50).unwrap();
        assert_eq!(text(&bak(&path)), BAD);
        let (s, problems) = read(&path);
        assert_eq!((s.prefs.run_minutes, s.max_parallel, problems), (50, 4, vec![]));
        change(cx, |s| s.prefs.run_minutes = 55).unwrap();
        assert_eq!(text(&bak(&path)), BAD, "the second write keeps the copy");
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 2, "no temp file stays");
    }

    #[gpui_kit::test]
    fn text_that_is_not_toml_is_copied_too(cx: &mut TestAppContext) {
        let (_d, path) = file(Some("studio_repo = = 3"));
        open(&path, cx);
        change(cx, |s| s.studio_repo = "/new".into()).unwrap();
        assert_eq!(text(&bak(&path)), "studio_repo = = 3");
        assert_eq!(read(&path).0.studio_repo, Path::new("/new"));
    }

    #[gpui_kit::test]
    fn no_copy_means_no_write(cx: &mut TestAppContext) {
        let (_d, path) = file(Some(BAD));
        std::fs::create_dir(bak(&path)).unwrap();
        open(&path, cx);
        assert!(change(cx, |s| s.prefs.run_minutes = 50).is_err());
        assert_eq!(text(&path), BAD);
        cx.update(|cx| assert_eq!(SettingsStore::settings(cx).prefs.run_minutes, 45));
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 2, "no temp file stays");
    }

    #[gpui_kit::test]
    fn unknown_keys_stay_in_the_file(cx: &mut TestAppContext) {
        let start = "future = [1, 2]\nstudio_repo = \"/s\"\nagents_dir = \"/a\"\nrun_usd = 2.0\n\
            [notifications]\nsound = \"bell\"\n[later]\na = 1\n";
        let (_d, path) = file(Some(start));
        open(&path, cx);
        change(cx, |s| {
            s.agents_dir = None;
            s.prefs.run_usd = None;
            s.prefs.notifications.dock_badge = false;
        })
        .unwrap();
        let now: toml::Table = text(&path).parse().unwrap();
        assert_eq!(now["future"].as_array().unwrap().len(), 2);
        assert_eq!(now["later"]["a"].as_integer(), Some(1));
        assert_eq!(now["notifications"]["sound"].as_str(), Some("bell"));
        assert_eq!(now["notifications"]["dock_badge"].as_bool(), Some(false));
        assert!(!now.contains_key("agents_dir") && !now.contains_key("run_usd"), "a value that was removed is gone");
        assert!(!bak(&path).exists(), "nothing was lost, so there is no copy");
    }

    #[gpui_kit::test]
    fn the_last_of_two_changes_is_on_disk(cx: &mut TestAppContext) {
        let (d, _) = file(None);
        let path = d.path().join("new/settings.toml");
        assert_eq!(open(&path, cx), Loaded::Missing);
        change(cx, |s| s.studio_repo = "/s".into()).unwrap();
        change(cx, |s| s.prefs.theme = ThemeChoice::Light).unwrap();
        change(cx, |s| s.prefs.theme = ThemeChoice::Dark).unwrap();
        let (s, problems) = read(&path);
        assert_eq!((s.studio_repo.as_path(), s.prefs.theme, problems), (Path::new("/s"), ThemeChoice::Dark, vec![]));
        cx.update(|cx| assert_eq!(SettingsStore::settings(cx), &s));
    }

    /// The alert has the button "Show file", so the person can correct the file while the app runs.
    #[gpui_kit::test]
    fn an_edit_by_hand_is_copied_before_a_write(cx: &mut TestAppContext) {
        let (_d, path) = file(Some("studio_repo = \"/s\"\n"));
        open(&path, cx);
        let by_hand = "studio_repo = \"/by-hand\"\n";
        std::fs::write(&path, by_hand).unwrap();
        change(cx, |s| s.prefs.run_minutes = 50).unwrap();
        assert_eq!(text(&bak(&path)), by_hand);
    }

    #[gpui_kit::test]
    fn a_link_stays_a_link(cx: &mut TestAppContext) {
        let (d, path) = file(None);
        std::fs::create_dir(d.path().join("dotfiles")).unwrap();
        let target = d.path().join("dotfiles/real.toml");
        std::fs::write(&target, BAD).unwrap();
        std::os::unix::fs::symlink("dotfiles/real.toml", &path).unwrap();
        open(&path, cx);
        change(cx, |s| s.prefs.run_minutes = 50).unwrap();
        assert!(path.is_symlink());
        assert!(text(&target).contains("run_minutes = 50"));
        assert_eq!(text(&bak(&path)), BAD);
    }

    #[gpui_kit::test]
    fn the_window_place_is_kept_only_in_a_file_that_was_read_in_full(cx: &mut TestAppContext) {
        let by_hand = "studio_repo = \"/by-hand\"\n";
        for (start, later) in [(Some(BAD), None), (None, None), (Some("studio_repo = \"/s\"\n"), Some(by_hand))] {
            let (_d, path) = file(start);
            open(&path, cx);
            if let Some(later) = later {
                std::fs::write(&path, later).unwrap();
            }
            let window = cx.add_window(|_, _| Empty);
            window.update(cx, |_, window, cx| keep_window(window, cx)).unwrap();
            assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), later.or(start));
            assert!(!bak(&path).exists());
        }
        let (_d, path) = file(Some("studio_repo = \"/s\"\n"));
        open(&path, cx);
        let window = cx.add_window(|_, _| Empty);
        let bounds = window
            .update(cx, |_, window, cx| {
                keep_window(window, cx);
                window.window_bounds().get_bounds()
            })
            .unwrap();
        let saved = read(&path).0.prefs.window.unwrap();
        assert_eq!((px(saved.x), px(saved.width)), (bounds.origin.x, bounds.size.width));
    }

    #[test]
    fn a_window_place_that_is_nan_is_not_used() {
        let screen = Bounds::new(point(px(0.), px(30.)), size(px(1500.), px(900.)));
        let good = WindowPlace { x: 100.0, y: 60.0, width: 1200.0, height: 800.0 };
        let used = |place: WindowPlace| usable_place(Some(place), screen).is_some();
        assert!(used(good));
        assert!(used(WindowPlace { y: 30.0, ..good }));
        assert!(!used(WindowPlace { x: f32::NAN, ..good }) && !used(WindowPlace { width: f32::NAN, ..good }));
        assert!(!used(WindowPlace { y: f32::INFINITY, ..good }));
        // The title bar is not on the screen, so the person could not move the window back.
        assert!(!used(WindowPlace { x: 1490.0, ..good }) && !used(WindowPlace { x: -1190.0, ..good }));
        assert!(!used(WindowPlace { y: -500.0, ..good }) && !used(WindowPlace { y: 925.0, ..good }));
        assert_eq!(usable_place(None, screen), None);
    }
}
