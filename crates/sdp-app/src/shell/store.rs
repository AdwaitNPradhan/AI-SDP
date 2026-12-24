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
    /// The settings of the newest edit by hand that came in while the app runs. A restart of the engine takes them.
    pub by_hand: Option<Settings>,
    /// The newest copy of a file that a write of this session made.
    pub copy: Option<PathBuf>,
    path: PathBuf,
    /// The whole file, with the keys that this version does not know. None: the file is not TOML.
    table: Option<Table>,
    /// The bytes of the file when the app read it or wrote it. None: it was not there, or it could not be read.
    disk: Option<Vec<u8>>,
}

impl Global for SettingsStore {}

impl SettingsStore {
    pub fn open(path: PathBuf) -> (SettingsStore, Loaded) {
        let file = read_file(&path);
        let missing = matches!(file, Ok(None));
        let disk = file.ok().flatten();
        let table = if missing { Some(Table::new()) } else { disk.as_deref().and_then(parse) };
        let (settings, problems) = Settings::read(table.as_ref().unwrap_or(&Table::new()));
        let loaded = if missing {
            Loaded::Missing
        } else if settings.studio_repo.as_os_str().is_empty() {
            Loaded::NoStudio { problems: problems.clone() }
        } else {
            Loaded::Read { settings: settings.clone(), problems: problems.clone() }
        };
        (SettingsStore { settings, problems, by_hand: None, copy: None, path, table, disk }, loaded)
    }

    pub fn settings(cx: &App) -> &Settings {
        &cx.global::<SettingsStore>().settings
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file is good, but it names no studio folder.
    pub fn only_lacks_studio(&self) -> bool {
        self.table.as_ref().is_some_and(|table| !table.contains_key("studio_repo"))
    }

    /// Reads the file again, so that an edit by hand stays, then writes only the keys that `edit` changes.
    /// After an error, the file is as it was and `edit` is not in the settings.
    pub fn change(cx: &mut App, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
        cx.global_mut::<SettingsStore>().save(edit).map_err(|e| {
            let path = cx.global::<SettingsStore>().path.display();
            format!("The settings could not be saved: {e}. Check the file {path}, then try again.")
        })
    }

    fn save(&mut self, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let now = read_file(&self.path).map_err(|e| e.to_string())?;
        // A file that is gone now is written again from memory.
        if let Some(bytes) = &now
            && now != self.disk
        {
            let table = parse(bytes).ok_or("the file changed and it is not valid TOML now")?;
            (self.settings, self.problems) = Settings::read(&table);
            (self.table, self.disk) = (Some(table), now.clone());
            self.by_hand = Some(self.settings.clone());
        }

        let mut settings = self.settings.clone();
        edit(&mut settings);
        settings.prefs = settings.prefs.clamped();
        let old = Table::try_from(&self.settings).map_err(|e| e.to_string())?;
        let new = Table::try_from(&settings).map_err(|e| e.to_string())?;
        let before = self.table.clone().unwrap_or_default();
        let mut table = before.clone();
        merge(&mut table, &old, &new);
        if table == before {
            return Ok(());
        }
        let bytes = toml::to_string(&table).map_err(|e| e.to_string())?.into_bytes();

        let loses = self.table.is_none() || self.problems.iter().any(|key| find(&before, key) != find(&table, key));
        let mut copy = None;
        if let Some(now) = now.filter(|_| loses) {
            let path = free_copy_path(&self.path);
            replace(&path, &now, &self.path)
                .map_err(|e| format!("no copy of the old file at {}: {e}", path.display()))?;
            copy = Some(path);
        }
        // A link stays: the write goes to the file that it names.
        let target = std::fs::canonicalize(&self.path).unwrap_or_else(|_| self.path.clone());
        replace(&target, &bytes, &target).map_err(|e| e.to_string())?;

        self.settings = settings;
        self.problems = Settings::read(&table).1;
        self.copy = copy.or(self.copy.take());
        self.table = Some(table);
        self.disk = Some(bytes);
        Ok(())
    }
}

/// None: there is no file. A link to a file that is not there is an error: the disk of that file can be away.
fn read_file(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => match std::fs::read_link(path) {
            Ok(target) => Err(io::Error::other(format!("it is a link, and {} is not there", target.display()))),
            Err(_) => Ok(None),
        },
        Err(e) => Err(e),
    }
}

fn parse(bytes: &[u8]) -> Option<Table> {
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

/// The value of a name of `problems`: `key`, or `key.sub`.
fn find<'a>(table: &'a Table, name: &str) -> Option<&'a Value> {
    match name.split_once('.') {
        Some((key, sub)) => table.get(key)?.get(sub),
        None => table.get(name),
    }
}

/// `settings.toml.bak`, then `.bak-2`, `.bak-3`: an older copy can be the only full original.
fn free_copy_path(path: &Path) -> PathBuf {
    let names = std::iter::once("bak".to_string()).chain((2..).map(|n| format!("bak-{n}")));
    let mut paths = names.map(|name| path.with_added_extension(name));
    paths.find(|p| p.symlink_metadata().is_err()).expect("the names do not end")
}

/// Writes the difference between `old` and `new` into `file`. Each other key of `file` stays as it is.
fn merge(file: &mut Table, old: &Table, new: &Table) {
    for key in old.keys().filter(|key| !new.contains_key(*key)) {
        file.remove(key);
    }
    for (key, value) in new.iter().filter(|(key, value)| old.get(*key) != Some(*value)) {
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
    let safe = store.disk.is_some()
        && store.table.is_some()
        && store.problems.is_empty()
        && std::fs::read(&store.path).ok() == store.disk;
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

    #[gpui_kit::test]
    fn seen_badges_are_optional(cx: &mut TestAppContext) {
        let (_d, path) = file(Some("studio_repo = \"/s\"\nmax_parallel = 4\n\n[purpose_levels]\nchat = \"deep\"\n"));
        open(&path, cx);
        assert!(read(&path).0.seen_badges.is_empty());
        change(cx, |s| _ = s.seen_badges.insert("first-lock".into())).unwrap();
        let (s, problems) = read(&path);
        assert!(s.seen_badges.contains("first-lock") && problems.is_empty());
        assert_eq!(s.purpose_levels["chat"], Level::Deep);
        let (_d, path) = file(Some("studio_repo = \"/s\"\nmax_parallel = 2\nseen_badges = 3\n"));
        let (s, problems) = read(&path);
        assert_eq!((s.seen_badges.len(), s.max_parallel, problems), (0, 2, vec!["seen_badges".to_string()]));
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
        assert!(!bak(&path).exists(), "nothing was lost, so there is no copy");
        assert_eq!(read(&path).1, ["max_parallel", "theme"], "what the app cannot read stays in the file");
        let before = text(&path);
        change(cx, |s| s.prefs.theme = ThemeChoice::Dark).unwrap();
        assert_eq!(text(&bak(&path)), before);
        let (s, problems) = read(&path);
        assert_eq!(
            (s.prefs.run_minutes, s.prefs.theme, problems),
            (50, ThemeChoice::Dark, vec!["max_parallel".into()])
        );
        change(cx, |s| s.max_parallel = 6).unwrap();
        assert_eq!(text(&bak(&path)), before, "a copy is never replaced");
        assert!(text(&path.with_file_name("settings.toml.bak-2")).contains("max_parallel = \"many\""));
        assert_eq!(read(&path).1, Vec::<String>::new());
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 3, "no temp file stays");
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
        use std::os::unix::fs::PermissionsExt as _;
        let (d, path) = file(None);
        let target = tempfile::tempdir().unwrap();
        let real = target.path().join("real.toml");
        std::fs::write(&real, BAD).unwrap();
        std::os::unix::fs::symlink(&real, &path).unwrap();
        open(&path, cx);
        // The real file could be written, but no copy fits next to the link.
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = change(cx, |s| s.prefs.theme = ThemeChoice::Dark);
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert_eq!(text(&real), BAD);
        cx.update(|cx| assert_eq!(SettingsStore::settings(cx).prefs.theme, ThemeChoice::System));
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "no temp file stays");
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

    /// The alert has the button "Show the file", so the person can correct the file while the app runs.
    #[gpui_kit::test]
    fn an_edit_by_hand_stays(cx: &mut TestAppContext) {
        let (_d, path) = file(Some(BAD));
        open(&path, cx);
        std::fs::write(&path, "studio_repo = \"/s\"\nmax_parallel = 7\ntheme = \"dark\"\n").unwrap();
        change(cx, |s| s.prefs.run_minutes = 50).unwrap();
        let (s, problems) = read(&path);
        assert_eq!((s.max_parallel, s.prefs.theme, s.prefs.run_minutes), (7, ThemeChoice::Dark, 50));
        assert!(problems.is_empty() && !bak(&path).exists());
        cx.update(|cx| assert_eq!(SettingsStore::settings(cx), &s));
    }

    #[gpui_kit::test]
    fn an_edit_by_hand_that_is_not_toml_is_not_replaced(cx: &mut TestAppContext) {
        let (_d, path) = file(Some("studio_repo = \"/s\"\n"));
        open(&path, cx);
        std::fs::write(&path, "studio_repo = = 3").unwrap();
        let error = change(cx, |s| s.prefs.run_minutes = 50).unwrap_err();
        assert!(error.contains(path.to_str().unwrap()), "{error}");
        assert_eq!(text(&path), "studio_repo = = 3");
        cx.update(|cx| assert_eq!(SettingsStore::settings(cx).prefs.run_minutes, 30));
    }

    #[gpui_kit::test]
    fn a_quit_changes_only_the_window_place(cx: &mut TestAppContext) {
        let start = "studio_repo = \"/s\"\nrun_minutes = 240\n[level_models]\nfast = \"new model\"\n";
        let (_d, path) = file(Some(start));
        open(&path, cx);
        let window = cx.add_window(|_, _| Empty);
        window.update(cx, |_, window, cx| keep_window(window, cx)).unwrap();
        let mut now: toml::Table = text(&path).parse().unwrap();
        assert!(now.remove("window").is_some());
        assert_eq!(now, start.parse::<toml::Table>().unwrap());
    }

    #[gpui_kit::test]
    fn a_dead_link_is_not_a_first_run(cx: &mut TestAppContext) {
        let (d, path) = file(None);
        let target = d.path().join("disk/real.toml");
        std::os::unix::fs::symlink(&target, &path).unwrap();
        assert!(matches!(open(&path, cx), Loaded::NoStudio { .. }));
        assert!(change(cx, |s| s.studio_repo = "/s".into()).is_err());
        assert!(path.is_symlink() && !target.exists());
        // The disk is there again.
        std::fs::create_dir(d.path().join("disk")).unwrap();
        std::fs::write(&target, "studio_repo = \"/s\"\nrun_minutes = 45\n").unwrap();
        change(cx, |s| s.prefs.theme = ThemeChoice::Dark).unwrap();
        assert_eq!(read(&path).0.prefs.run_minutes, 45);
    }

    #[gpui_kit::test]
    fn a_link_stays_a_link(cx: &mut TestAppContext) {
        let (d, path) = file(None);
        std::fs::create_dir(d.path().join("dotfiles")).unwrap();
        let target = d.path().join("dotfiles/real.toml");
        std::fs::write(&target, BAD).unwrap();
        std::os::unix::fs::symlink("dotfiles/real.toml", &path).unwrap();
        open(&path, cx);
        change(cx, |s| s.prefs.theme = ThemeChoice::Dark).unwrap();
        assert!(path.is_symlink());
        assert!(text(&target).contains("theme = \"dark\""));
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
