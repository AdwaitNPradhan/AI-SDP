//! The settings keys that the app shell adds to `settings.toml`.

use chrono::NaiveDate;
use sdp_core::{MAX_RUN_MINUTES, MAX_RUN_USD, MIN_RUN_MINUTES, MIN_RUN_USD, NotifyPrefs, valid_model_name};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HomeView {
    #[default]
    List,
    Board,
}

/// The walks and the typing of the people in the office view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OfficeMotion {
    /// What the computer says in its "Reduce motion" setting.
    #[default]
    System,
    Reduced,
    Full,
}

/// The model name of each level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelModels {
    pub fast: String,
    pub balanced: String,
    pub deep: String,
}

impl Default for LevelModels {
    fn default() -> Self {
        Self { fast: "haiku".into(), balanced: "sonnet".into(), deep: "opus".into() }
    }
}

/// The place and size of the app window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The settings keys that the app shell adds to `settings.toml`. Every key has a default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellPrefs {
    pub theme: ThemeChoice,
    pub home_view: HomeView,
    pub office_motion: OfficeMotion,
    pub new_project_score_bar: u8,
    pub claude_program: String,
    pub busy_fallback: bool,
    pub run_minutes: u32,
    pub run_usd: Option<f64>,
    pub day_warn_usd: Option<f64>,
    /// The day of the last warning about the cost: 1 for each day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day_warned_on: Option<NaiveDate>,
    pub day_pause_usd: Option<f64>,
    /// The person used or closed the hint about the notifications.
    pub notes_hint_done: bool,
    pub question_research_max: u8,
    pub lower_level_near_limit: bool,
    // The table values are last: TOML writes plain keys before tables.
    pub level_models: LevelModels,
    pub notifications: NotifyPrefs,
    pub window: Option<WindowPlace>,
}

impl Default for ShellPrefs {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            home_view: HomeView::List,
            office_motion: OfficeMotion::System,
            new_project_score_bar: 80,
            claude_program: "claude".into(),
            busy_fallback: false,
            run_minutes: 30,
            run_usd: None,
            day_warn_usd: None,
            day_warned_on: None,
            day_pause_usd: None,
            notes_hint_done: false,
            question_research_max: 5,
            lower_level_near_limit: true,
            level_models: LevelModels::default(),
            notifications: NotifyPrefs::default(),
            window: None,
        }
    }
}

impl ShellPrefs {
    /// The same settings with every value inside its range.
    pub fn clamped(mut self) -> ShellPrefs {
        let amount = |usd: Option<f64>| usd.filter(|v| v.is_finite() && *v > 0.0);
        self.new_project_score_bar = self.new_project_score_bar.clamp(1, 100);
        self.run_minutes = self.run_minutes.clamp(MIN_RUN_MINUTES, MAX_RUN_MINUTES);
        self.run_usd = amount(self.run_usd).map(|v| v.clamp(MIN_RUN_USD, MAX_RUN_USD));
        self.day_warn_usd = amount(self.day_warn_usd);
        self.day_pause_usd = amount(self.day_pause_usd);
        self.question_research_max = self.question_research_max.min(5);
        self.claude_program = self.claude_program.trim().to_string();
        if self.claude_program.is_empty() {
            self.claude_program = ShellPrefs::default().claude_program;
        }
        let default = LevelModels::default();
        let models = &mut self.level_models;
        for (name, fallback) in [
            (&mut models.fast, default.fast),
            (&mut models.balanced, default.balanced),
            (&mut models.deep, default.deep),
        ] {
            if !valid_model_name(name) {
                *name = fallback;
            }
        }
        let big_enough = |side: f32| side.is_finite() && side >= 200.0;
        self.window = self.window.filter(|w| big_enough(w.width) && big_enough(w.height));
        self
    }

    /// Reads the shell keys from the table of a whole settings file. A key that cannot be read gets its
    /// default. Returns the settings and the names of the keys that got their default, sorted.
    /// A name is `key`, or `key.sub` for a key inside a table. Other keys of the file are ignored.
    pub fn read_lenient(file: &toml::Table) -> (ShellPrefs, Vec<String>) {
        if let Some(prefs) = read(file.clone()) {
            return (prefs, Vec::new());
        }
        let mut kept = toml::Table::new();
        let mut bad = Vec::new();
        for (key, value) in file {
            if reads_alone(key, value.clone()) {
                kept.insert(key.clone(), value.clone());
                continue;
            }
            let Some(table) = value.as_table() else {
                bad.push(key.clone());
                continue;
            };
            let (mut good, mut dropped) = (toml::Table::new(), Vec::new());
            for (sub, value) in table {
                let one = toml::Table::from_iter([(sub.clone(), value.clone())]);
                if reads_alone(key, one.into()) {
                    good.insert(sub.clone(), value.clone());
                } else {
                    dropped.push(format!("{key}.{sub}"));
                }
            }
            if reads_alone(key, good.clone().into()) {
                kept.insert(key.clone(), good.into());
                bad.append(&mut dropped);
            } else {
                bad.push(key.clone());
            }
        }
        bad.sort();
        // Each kept key reads alone and every field has a default, so the kept keys read together.
        (read(kept).unwrap_or_default(), bad)
    }
}

fn read(table: toml::Table) -> Option<ShellPrefs> {
    toml::Value::Table(table).try_into().ok()
}

fn reads_alone(key: &str, value: toml::Value) -> bool {
    read(toml::Table::from_iter([(key.to_owned(), value)])).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    /// Stands for `Settings` after part 2: the old keys and the new keys in 1 file.
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct File {
        studio_repo: std::path::PathBuf,
        max_parallel: usize,
        default_model: String,
        #[serde(flatten)]
        shell: ShellPrefs,
    }

    fn t(text: &str) -> toml::Table {
        text.parse::<toml::Table>().unwrap()
    }

    #[test]
    fn defaults() {
        let p = ShellPrefs::default();
        assert_eq!(
            (p.theme, p.new_project_score_bar, p.claude_program.as_str(), p.busy_fallback),
            (ThemeChoice::System, 80, "claude", false)
        );
        assert_eq!((p.run_minutes, p.run_usd, p.day_warn_usd, p.day_pause_usd), (30, None, None, None));
        assert_eq!((p.question_research_max, p.lower_level_near_limit, p.window), (5, true, None));
        assert_eq!(
            (p.level_models.fast.as_str(), p.level_models.balanced.as_str(), p.level_models.deep.as_str()),
            ("haiku", "sonnet", "opus")
        );
        assert_eq!(p.notifications, sdp_core::NotifyPrefs::default());
        assert_eq!((p.home_view, p.office_motion), (HomeView::List, OfficeMotion::System));
        assert_eq!(p.clone().clamped(), p);
    }

    #[test]
    fn an_old_settings_file_loads_with_defaults() {
        let old = "studio_repo = \"/tmp/studio\"\nmax_parallel = 4\ndefault_model = \"opus\"\n";
        let f: File = toml::from_str(old).unwrap();
        assert_eq!(f.shell, ShellPrefs::default());
        assert_eq!(f.max_parallel, 4);
    }

    #[test]
    fn all_keys_round_trip_in_one_file() {
        let mut shell = ShellPrefs {
            theme: ThemeChoice::Dark,
            home_view: HomeView::Board,
            office_motion: OfficeMotion::Reduced,
            new_project_score_bar: 70,
            run_usd: Some(1.5),
            day_pause_usd: Some(10.0),
            window: Some(WindowPlace { x: 10.0, y: 20.0, width: 1200.0, height: 800.0 }),
            ..Default::default()
        };
        shell.level_models.deep = "opus-next".into();
        shell.notifications.muted_projects.insert("acme".into());
        shell.notifications.dock_badge = false;
        let f = File { studio_repo: "/tmp/studio".into(), max_parallel: 2, default_model: "auto".into(), shell };
        let text = toml::to_string(&f).unwrap();
        assert!(
            text.contains("theme = \"dark\"")
                && text.contains("home_view = \"board\"")
                && text.contains("office_motion = \"reduced\"")
                && text.contains("[notifications]")
                && text.contains("[level_models]"),
            "{text}"
        );
        assert_eq!(toml::from_str::<File>(&text).unwrap(), f);
    }

    #[test]
    fn values_out_of_range_are_clamped_and_unknown_keys_do_not_fail() {
        let text = "studio_repo = \"/s\"\nmax_parallel = 4\ndefault_model = \"auto\"\nfuture_key = true\n\
            new_project_score_bar = 250\nrun_minutes = 0\nrun_usd = 900.0\nday_warn_usd = -1.0\nquestion_research_max = 40\nclaude_program = \"\"\n\
            [level_models]\nfast = \"--bare\"\n[window]\nx = 0.0\ny = 0.0\nwidth = 5.0\nheight = 700.0\n";
        let p = toml::from_str::<File>(text).unwrap().shell.clamped();
        assert_eq!((p.new_project_score_bar, p.run_minutes, p.run_usd, p.day_warn_usd), (100, 5, Some(50.0), None));
        assert_eq!(
            (p.question_research_max, p.claude_program.as_str(), p.level_models.fast.as_str(), p.window),
            (5, "claude", "haiku", None)
        );
        let low = ShellPrefs { new_project_score_bar: 0, run_minutes: 999, run_usd: Some(0.01), ..Default::default() }
            .clamped();
        assert_eq!((low.new_project_score_bar, low.run_minutes, low.run_usd), (1, 120, Some(0.10)));
        assert_eq!(ShellPrefs { run_usd: Some(f64::NAN), ..Default::default() }.clamped().run_usd, None);
    }

    #[test]
    fn a_bad_key_gets_its_default_and_the_other_keys_stay() {
        let file = t(
            "studio_repo = \"/tmp/studio\"\nmax_parallel = 4\ntheme = \"dark\"\nrun_minutes = \"long\"\nnew_project_score_bar = 70\n",
        );
        let (p, bad) = ShellPrefs::read_lenient(&file);
        assert_eq!((p.theme, p.run_minutes, p.new_project_score_bar), (ThemeChoice::Dark, 30, 70));
        assert_eq!(bad, ["run_minutes"]);
    }

    #[test]
    fn a_name_from_a_newer_version_drops_only_its_key() {
        let file = t(
            "theme = \"sepia\"\n[notifications]\ndock_badge = false\nin_app_off = [\"run_failed\", \"from_the_future\"]\n[level_models]\ndeep = \"opus-next\"\n",
        );
        let (p, bad) = ShellPrefs::read_lenient(&file);
        assert_eq!(p.theme, ThemeChoice::System);
        assert!(!p.notifications.dock_badge);
        assert!(p.notifications.in_app_off.is_empty());
        assert_eq!(p.level_models.deep, "opus-next");
        assert_eq!(bad, ["notifications.in_app_off", "theme"]);
    }

    #[test]
    fn a_table_that_is_not_complete_gets_its_default_as_a_whole() {
        let file = t("home_view = \"board\"\n[window]\nx = 1.0\ny = 2.0\nwidth = \"wide\"\nheight = 600.0\n");
        let (p, bad) = ShellPrefs::read_lenient(&file);
        assert_eq!((p.home_view, p.window), (HomeView::Board, None));
        assert_eq!(bad, ["window"]);
    }

    #[test]
    fn a_good_file_reads_the_same_as_the_strict_way() {
        let mut shell = ShellPrefs { theme: ThemeChoice::Light, run_usd: Some(2.0), ..Default::default() };
        shell.notifications.muted_projects.insert("acme".into());
        let file = t(&toml::to_string(&shell).unwrap());
        assert_eq!(ShellPrefs::read_lenient(&file), (shell, vec![]));
        assert_eq!(ShellPrefs::read_lenient(&toml::Table::new()), (ShellPrefs::default(), vec![]));
    }

    #[test]
    fn the_program_name_is_trimmed() {
        let name = |p: &str| ShellPrefs { claude_program: p.into(), ..Default::default() }.clamped().claude_program;
        assert_eq!((name("   ").as_str(), name(" /opt/claude ").as_str()), ("claude", "/opt/claude"));
    }
}
