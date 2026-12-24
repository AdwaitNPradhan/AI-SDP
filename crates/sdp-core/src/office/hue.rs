//! Maps the colour of an agent file to 1 of 10 calm hues. The colour values of a hue are in the app.

/// The 10 hues of the office. `Slate` is the neutral hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hue {
    Blue,
    Green,
    Purple,
    Orange,
    Teal,
    Indigo,
    Amber,
    Rose,
    Cyan,
    Slate,
}

impl Hue {
    pub const ALL: [Hue; 10] = [
        Hue::Blue,
        Hue::Green,
        Hue::Purple,
        Hue::Orange,
        Hue::Teal,
        Hue::Indigo,
        Hue::Amber,
        Hue::Rose,
        Hue::Cyan,
        Hue::Slate,
    ];
}

/// The hue of an agent. `color` is the value of the agent file: a name or a hex value.
/// A value that is not known gives a hue from the agent id, so 1 agent always has the same hue.
pub fn hue(color: &str, agent_id: &str) -> Hue {
    let color = color.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
    match color.as_str() {
        "blue" => Hue::Blue,
        "green" | "lime" => Hue::Green,
        "purple" | "violet" | "fuchsia" => Hue::Purple,
        "orange" => Hue::Orange,
        "teal" => Hue::Teal,
        "indigo" | "navy" => Hue::Indigo,
        "amber" | "yellow" | "gold" => Hue::Amber,
        // Red and pink give the calm rose. The failure red stays for failed runs only.
        "red" | "pink" | "rose" => Hue::Rose,
        "cyan" => Hue::Cyan,
        "slate" | "gray" | "grey" => Hue::Slate,
        other => from_hex(other).unwrap_or_else(|| from_id(agent_id)),
    }
}

/// `#rrggbb` or `#rgb`. A grey, a very dark or a very light value gives the neutral hue.
fn from_hex(color: &str) -> Option<Hue> {
    // `from_str_radix` also reads a leading `+`, so check each byte first.
    let hex = color.strip_prefix('#').filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let hex: String = match hex.len() {
        6 => hex.to_string(),
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        _ => return None,
    };
    let channel = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok().map(|v| f32::from(v) / 255.0);
    let (r, g, b) = (channel(0)?, channel(2)?, channel(4)?);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, delta) = ((max + min) / 2.0, max - min);
    let strength = if delta == 0.0 { 0.0 } else { delta / (1.0 - (2.0 * light - 1.0).abs()) };
    if strength < 0.2 || !(0.12..=0.92).contains(&light) {
        return Some(Hue::Slate);
    }
    let turn = if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    Some(match (turn * 60.0) as u32 {
        0..15 | 330.. => Hue::Rose,
        15..33 => Hue::Orange,
        33..65 => Hue::Amber,
        65..165 => Hue::Green,
        165..185 => Hue::Teal,
        185..200 => Hue::Cyan,
        200..235 => Hue::Blue,
        235..255 => Hue::Indigo,
        _ => Hue::Purple,
    })
}

/// FNV-1a over the id, so the hue of an id is the same each time the app starts.
fn from_id(agent_id: &str) -> Hue {
    let hash = agent_id.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    Hue::ALL[hash as usize % Hue::ALL.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_names_of_the_agent_files_map_to_hues() {
        let names = [
            ("blue", Hue::Blue),
            ("green", Hue::Green),
            ("purple", Hue::Purple),
            ("orange", Hue::Orange),
            ("teal", Hue::Teal),
            ("indigo", Hue::Indigo),
            ("amber", Hue::Amber),
            ("red", Hue::Rose),
            ("cyan", Hue::Cyan),
            ("violet", Hue::Purple),
            ("yellow", Hue::Amber),
            ("slate", Hue::Slate),
            ("pink", Hue::Rose),
            ("navy", Hue::Indigo),
            ("gold", Hue::Amber),
            ("rose", Hue::Rose),
            ("lime", Hue::Green),
            ("gray", Hue::Slate),
            ("fuchsia", Hue::Purple),
        ];
        for (name, want) in names {
            assert_eq!(hue(name, "any-agent"), want, "{name}");
        }
        assert_eq!(hue(" \"Blue\" ", "any-agent"), Hue::Blue);
    }

    #[test]
    fn hex_values_map_to_the_nearest_hue() {
        let values = [
            ("#9333EA", Hue::Purple),
            ("#2EAD33", Hue::Green),
            ("#E67E22", Hue::Orange),
            ("#dc2626", Hue::Rose),
            ("#059669", Hue::Green),
            ("#3b82f6", Hue::Blue),
            ("#6366f1", Hue::Indigo),
            ("#14b8a6", Hue::Teal),
            ("#06b6d4", Hue::Cyan),
            ("#f59e0b", Hue::Amber),
            ("#ec4899", Hue::Rose),
            ("\"#9333EA\"", Hue::Purple),
            ("#93e", Hue::Purple),
        ];
        for (value, want) in values {
            assert_eq!(hue(value, "any-agent"), want, "{value}");
        }
    }

    #[test]
    fn grey_dark_and_light_hex_values_are_neutral() {
        for value in ["#000000", "#6b7280", "#475569", "#ffffff", "#fff"] {
            assert_eq!(hue(value, "any-agent"), Hue::Slate, "{value}");
        }
    }

    #[test]
    fn a_hex_value_with_a_sign_is_unknown() {
        assert_eq!(hue("#+1+2+3", "abc"), hue("no-such-colour", "abc"));
    }

    #[test]
    fn an_unknown_colour_gives_a_stable_hue_from_the_agent_id() {
        for bad in ["", "chartreuse", "#12", "#zzzzzz", "#日本"] {
            assert_eq!(hue(bad, "product-manager"), hue("", "product-manager"), "{bad}");
        }
        assert_eq!(hue("", "product-manager"), Hue::Amber);
        let ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];
        let seen: std::collections::HashSet<Hue> = ids.iter().map(|id| hue("", id)).collect();
        assert!(seen.len() >= 5, "{seen:?}");
    }
}
