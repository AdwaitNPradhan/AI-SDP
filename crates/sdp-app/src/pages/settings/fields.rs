//! The rows of the Settings page, and the rules of its text fields.

use sdp_core::{MAX_RUN_MINUTES, MAX_RUN_USD, MIN_RUN_MINUTES, MIN_RUN_USD, NoteKind, valid_model_name};

use crate::settings::Settings;
use crate::shell::actions::has_feature;
use crate::shell::pages::SettingsSection;
use crate::shell::prefs::LevelModels;
use crate::shell::shortcuts::{SHORTCUTS, display_keys};

/// The sections of the list.
pub const SECTIONS: [SettingsSection; 8] = [
    SettingsSection::General,
    SettingsSection::Look,
    SettingsSection::Studio,
    SettingsSection::Models,
    SettingsSection::Limits,
    SettingsSection::Notifications,
    SettingsSection::Shortcuts,
    SettingsSection::About,
];

/// A text box of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    ScoreBar,
    Remote,
    Claude,
    Fast,
    Balanced,
    Deep,
    Parallel,
    Minutes,
    RunUsd,
    DayWarn,
    DayPause,
    Questions,
}

impl Field {
    pub const ALL: [Field; 12] = [
        Self::ScoreBar,
        Self::Remote,
        Self::Claude,
        Self::Fast,
        Self::Balanced,
        Self::Deep,
        Self::Parallel,
        Self::Minutes,
        Self::RunUsd,
        Self::DayWarn,
        Self::DayPause,
        Self::Questions,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ScoreBar => "Score needed to pass, for new projects",
            Self::Remote => "Remote",
            Self::Claude => "Claude program",
            Self::Fast => "Fast model",
            Self::Balanced => "Balanced model",
            Self::Deep => "Deep model",
            Self::Parallel => "Runs at the same time",
            Self::Minutes => "Time limit for one run",
            Self::RunUsd => "Dollar limit for one run",
            Self::DayWarn => "Warn me when today's cost passes",
            Self::DayPause => "Pause automatic runs when today's cost passes",
            Self::Questions => "Web questions to research for each score",
        }
    }

    /// The text that the box shows for the saved value. The URL of the remote never shows.
    pub fn show(self, s: &Settings) -> String {
        let p = &s.prefs;
        let usd = |v: Option<f64>| v.map_or("Off".to_string(), |v| format!("${v:.2}"));
        match self {
            Self::ScoreBar => p.new_project_score_bar.to_string(),
            Self::Remote => String::new(),
            Self::Claude => p.claude_program.clone(),
            Self::Fast => p.level_models.fast.clone(),
            Self::Balanced => p.level_models.balanced.clone(),
            Self::Deep => p.level_models.deep.clone(),
            Self::Parallel => s.max_parallel.to_string(),
            Self::Minutes => format!("{} min", p.run_minutes),
            Self::RunUsd => usd(p.run_usd),
            Self::DayWarn => usd(p.day_warn_usd),
            Self::DayPause => usd(p.day_pause_usd),
            Self::Questions => p.question_research_max.to_string(),
        }
    }

    /// Puts the typed text into the settings. An error is the rule that the text breaks.
    pub fn set(self, text: &str, s: &mut Settings) -> Result<(), &'static str> {
        let text = text.trim();
        let number = |min: u32, max: u32, rule: &'static str| {
            text.trim_end_matches("min").trim().parse::<u32>().ok().filter(|v| (min..=max).contains(v)).ok_or(rule)
        };
        let usd = |ok: fn(f64) -> bool, rule: &'static str| {
            if text.is_empty() || text.eq_ignore_ascii_case("off") {
                return Ok(None);
            }
            let value = text.trim_start_matches('$').parse::<f64>().ok();
            value.filter(|v| v.is_finite() && ok(*v)).map(Some).ok_or(rule)
        };
        let model = || {
            let rule = "Use letters, digits and . _ : [ ] - only. Do not start with -.";
            valid_model_name(text).then(|| text.to_string()).ok_or(rule)
        };
        let day = "Use an amount of $0.01 or more, or Off.";
        let p = &mut s.prefs;
        match self {
            Self::ScoreBar => p.new_project_score_bar = number(1, 100, "Use a number from 1 to 100.")? as u8,
            Self::Remote => {}
            Self::Claude if text.is_empty() => return Err("Type the name or the full path of the Claude program."),
            Self::Claude => p.claude_program = text.to_string(),
            Self::Fast => p.level_models.fast = model()?,
            Self::Balanced => p.level_models.balanced = model()?,
            Self::Deep => p.level_models.deep = model()?,
            Self::Parallel => s.max_parallel = number(1, 8, "Use a number from 1 to 8.")? as usize,
            Self::Minutes => {
                let rule = "Use a number of minutes from 5 to 120.";
                p.run_minutes = number(MIN_RUN_MINUTES, MAX_RUN_MINUTES, rule)?
            }
            Self::RunUsd => {
                p.run_usd =
                    usd(|v| (MIN_RUN_USD..=MAX_RUN_USD).contains(&v), "Use an amount from $0.10 to $50, or Off.")?
            }
            Self::DayWarn => p.day_warn_usd = usd(|v| v >= 0.01, day)?,
            Self::DayPause => p.day_pause_usd = usd(|v| v >= 0.01, day)?,
            Self::Questions => p.question_research_max = number(0, 5, "Use a number from 0 to 5.")? as u8,
        }
        Ok(())
    }

    /// The id of the Reset button of a model.
    pub fn reset_id(self) -> &'static str {
        match self {
            Self::Fast => "reset-Fast model",
            Self::Balanced => "reset-Balanced model",
            _ => "reset-Deep model",
        }
    }

    pub fn default_model(self) -> Option<String> {
        let models = LevelModels::default();
        match self {
            Self::Fast => Some(models.fast),
            Self::Balanced => Some(models.balanced),
            Self::Deep => Some(models.deep),
            _ => None,
        }
    }
}

/// A folder that the engine is built with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    Studio,
    Agents,
}

impl Folder {
    pub fn label(self) -> &'static str {
        match self {
            Folder::Studio => "Studio folder",
            Folder::Agents => "Agents folder",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Control {
    Text(Field),
    Theme,
    OfficeMotion,
    Folder(Folder),
    CommitsAs,
    Branch,
    Push,
    DefaultModel,
    /// The key of the purpose in the settings.
    Purpose(&'static str),
    Gate,
    Busy,
    Cost,
    LowerLevel,
    /// The permission of macOS.
    MacOs,
    Mute,
    DockBadge,
    /// The switches "In app" and "macOS" of 1 kind.
    Note(NoteKind),
    Keys(&'static str),
}

pub struct Row {
    pub section: SettingsSection,
    /// The heading above the card. Empty: none.
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub control: Control,
}

pub fn rows() -> Vec<Row> {
    use Control as C;
    use SettingsSection as S;
    let row = |section, group, label, help, control| Row { section, group, label, help, control };
    let text = |section, group, field: Field, help| row(section, group, field.label(), help, C::Text(field));
    let purpose = |label, key| {
        row(S::Models, "Level for each purpose", label, "Auto lets the app choose the level.", C::Purpose(key))
    };
    let model = |field, help| text(S::Models, "Model for each level", field, help);
    let mut rows = vec![
        text(S::General, "", Field::ScoreBar, "1 to 100. The New project form starts with it."),
        row(S::Look, "", "Theme", "System, Light or Dark.", C::Theme),
        row(
            S::Look,
            "",
            "Office motion",
            "Reduced: people do not walk or type. System: as in the macOS setting Reduce motion.",
            C::OfficeMotion,
        ),
        row(
            S::Studio,
            "Folder",
            "Studio folder",
            "A change restarts the engine. The app refuses it while runs are live.",
            C::Folder(Folder::Studio),
        ),
        row(S::Studio, "Folder", "Commits as", "Read from git. The app never sets the git name.", C::CommitsAs),
        row(S::Studio, "Folder", "Branch", "Read from git.", C::Branch),
        text(S::Studio, "Team remote", Field::Remote, "Where a push sends the studio repo."),
        row(S::Studio, "Team remote", "Push", "AI-SDP pushes only when you click.", C::Push),
        row(
            S::Models,
            "",
            "Agents folder",
            "Bundled with the app, or a folder that you choose.",
            C::Folder(Folder::Agents),
        ),
        text(S::Models, "", Field::Claude, "A name or a full path. Press Enter to save it."),
        row(S::Models, "", "Default model", "The last fallback before Auto.", C::DefaultModel),
        purpose("Chat", "chat"),
        purpose("Research", "research"),
        purpose("Question research", "question_research"),
        purpose("Chat brief", "chat_brief"),
        row(S::Models, "Level for each purpose", "Score and Feature list", "A gate run always uses Deep.", C::Gate),
        model(Field::Fast, "Reset gives haiku."),
        model(Field::Balanced, "Reset gives sonnet."),
        model(Field::Deep, "Reset gives opus."),
        row(S::Models, "Model for each level", "If the model is busy", "Never for gate runs.", C::Busy),
        text(S::Limits, "", Field::Parallel, "1 to 8."),
        text(S::Limits, "", Field::Minutes, "5 to 120 minutes."),
        text(S::Limits, "", Field::RunUsd, "$0.10 to $50, or Off. A score and a feature list have a time limit only."),
        row(S::Limits, "", "Today and the last 7 days", "", C::Cost),
        text(S::Limits, "", Field::DayWarn, "$0.01 or more, or Off. An alert and a notification, once a day."),
        text(
            S::Limits,
            "",
            Field::DayPause,
            "Automatic runs are the research runs that the app starts by itself after a score.",
        ),
        text(S::Limits, "", Field::Questions, "0 to 5. 0 turns it off."),
        row(
            S::Limits,
            "",
            "When the limit is near, Auto uses a lower level",
            "The limit is the usage limit of your Claude plan.",
            C::LowerLevel,
        ),
        row(S::Notifications, "", "macOS notifications", "They show while another app is in front.", C::MacOs),
        row(
            S::Notifications,
            "",
            "Mute notifications",
            "Alerts, Home and the Dock badge stay. To mute 1 project, use its menu in the sidebar.",
            C::Mute,
        ),
        row(S::Notifications, "", "Number on the Dock icon", "It counts the things that wait on you.", C::DockBadge),
    ];
    let help = |kind: NoteKind| match kind {
        NoteKind::RunFailed | NoteKind::RunsDone => "1 for each stage, when its last run ends.",
        NoteKind::GatePassed => "The stage is ready to lock.",
        NoteKind::WaitsOnYou => "A new row in \"Needs you\" on Home.",
        NoteKind::PushFailed | NoteKind::Limit => "In the app, this is an alert under the top bar.",
        NoteKind::Badge => "In the app only.",
    };
    rows.extend(
        NoteKind::ALL.map(|kind| row(S::Notifications, "Tell me about", kind.label(), help(kind), C::Note(kind))),
    );
    let keys = SHORTCUTS.iter().filter(|s| has_feature(s.id));
    rows.extend(keys.map(|s| row(S::Shortcuts, "", s.label, "", C::Keys(s.keys.unwrap_or_default()))));
    rows
}

/// The rows of a section. With a search text: the rows of all sections with that text in the label, the help or the
/// heading.
pub fn shown(section: SettingsSection, search: &str) -> Vec<Row> {
    let search = search.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&search);
    let found =
        |r: &Row| if search.is_empty() { r.section == section } else { has(r.label) || has(r.help) || has(r.group) };
    rows().into_iter().filter(found).collect()
}

pub fn key_text(keys: &str) -> String {
    if keys.is_empty() { "No key".to_string() } else { display_keys(keys) }
}
