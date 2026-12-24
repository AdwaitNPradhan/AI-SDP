//! Model levels and the usage limit.

use std::fmt::Display;

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How strong a model a run gets. Each backend maps a level to one of its models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Fast,
    Balanced,
    Deep,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Fast, Level::Balanced, Level::Deep];

    /// One step down; Fast stays Fast.
    pub fn lower(self) -> Level {
        match self {
            Level::Deep => Level::Balanced,
            Level::Balanced | Level::Fast => Level::Fast,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Level::Fast => "fast",
            Level::Balanced => "balanced",
            Level::Deep => "deep",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Level::Fast => "Fast",
            Level::Balanced => "Balanced",
            Level::Deep => "Deep",
        }
    }
}

/// What the person (or a config file) asks for: let the app decide, a level, or one exact model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ModelChoice {
    #[default]
    Auto,
    Level(Level),
    Exact(String),
}

impl ModelChoice {
    /// Reads "auto", a level name, or a model name. Text that is not a plain model name reads as
    /// Auto: the name goes to the CLI as an argument, so it must not look like a flag.
    pub fn parse(text: &str) -> ModelChoice {
        let text = text.trim();
        let lower = text.to_ascii_lowercase();
        if let Some(level) = Level::ALL.into_iter().find(|l| l.as_str() == lower) {
            return ModelChoice::Level(level);
        }
        let plain = text.chars().all(|c| c.is_ascii_alphanumeric() || "-._:[]".contains(c));
        let starts_plain = text.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
        if lower == "auto" || !plain || !starts_plain || text.len() > 64 {
            return ModelChoice::Auto;
        }
        ModelChoice::Exact(text.to_string())
    }

    pub fn as_str(&self) -> &str {
        match self {
            ModelChoice::Auto => "auto",
            ModelChoice::Level(level) => level.as_str(),
            ModelChoice::Exact(name) => name,
        }
    }
}

impl Serialize for ModelChoice {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ModelChoice {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ModelChoice, D::Error> {
        Ok(ModelChoice::parse(&String::deserialize(d)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitState {
    Ok,
    Warning,
    Rejected,
}

/// The latest word of the CLI on the usage limit of the subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitStatus {
    pub status: LimitState,
    pub resets_at: Option<DateTime<Utc>>,
    pub used_pct: Option<u8>,
}

/// "at 14:05", or "on 25 Dec at 14:05" when the reset is not today.
pub fn reset_text<Tz: TimeZone>(at: DateTime<Utc>, now: &DateTime<Tz>) -> String
where
    Tz::Offset: Display,
{
    let at = at.with_timezone(&now.timezone());
    let same_day = at.date_naive() == now.date_naive();
    at.format(if same_day { "at %H:%M" } else { "on %-d %b at %H:%M" }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_on_another_day_names_the_day() {
        let zone = chrono::FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        let now = zone.with_ymd_and_hms(2026, 12, 24, 23, 0, 0).unwrap();
        let at = |h, m| Utc.with_ymd_and_hms(2026, 12, 24, h, m, 0).unwrap();
        assert_eq!(reset_text(at(18, 29), &now), "at 23:59");
        assert_eq!(reset_text(at(18, 35), &now), "on 25 Dec at 00:05", "the day of the person, not of UTC");
    }

    #[test]
    fn lower_stops_at_fast() {
        assert_eq!(Level::Deep.lower(), Level::Balanced);
        assert_eq!(Level::Balanced.lower(), Level::Fast);
        assert_eq!(Level::Fast.lower(), Level::Fast);
    }

    #[test]
    fn choice_is_a_plain_string() {
        for (text, choice) in [
            ("auto", ModelChoice::Auto),
            ("fast", ModelChoice::Level(Level::Fast)),
            ("balanced", ModelChoice::Level(Level::Balanced)),
            ("deep", ModelChoice::Level(Level::Deep)),
            ("claude-sonnet-5-6", ModelChoice::Exact("claude-sonnet-5-6".into())),
        ] {
            assert_eq!(ModelChoice::parse(text), choice);
            assert_eq!(serde_json::to_string(&choice).unwrap(), format!("\"{text}\""));
            assert_eq!(serde_json::from_str::<ModelChoice>(&format!("\"{text}\"")).unwrap(), choice);
        }
        assert_eq!(ModelChoice::parse(" Deep "), ModelChoice::Level(Level::Deep));
        assert_eq!(ModelChoice::parse(""), ModelChoice::Auto);
        // An exact model name must not be able to pass for a command-line flag.
        assert_eq!(ModelChoice::parse("--dangerously-skip-permissions"), ModelChoice::Auto);
        assert_eq!(ModelChoice::parse("opus --bare"), ModelChoice::Auto);
    }
}
