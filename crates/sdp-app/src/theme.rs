//! The one place colours and fonts live. Views read `Tokens`, so a new look changes only this file.

use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode, ThemeRegistry};
use gpui_kit::{App, Hsla, Pixels, Rgba, px, rgb};

use crate::shell::prefs::ThemeChoice;

/// Text face (OFL, bundled).
pub const SANS: &str = "Instrument Sans";
/// Number face (OFL, bundled): every score, count, time and cost.
pub const MONO: &str = "JetBrains Mono";

const FONTS: [&[u8]; 5] = [
    include_bytes!("../assets/fonts/InstrumentSans-Regular.ttf"),
    include_bytes!("../assets/fonts/InstrumentSans-Medium.ttf"),
    include_bytes!("../assets/fonts/InstrumentSans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
];

/// The "Quiet" look (spec §9.12).
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub bg: Hsla,
    pub side: Hsla,
    pub soft: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub mute: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub wash: Hsla,
    pub warn: Hsla,
    pub warn_bg: Hsla,
    /// Failed runs only.
    pub danger: Hsla,
    pub radius_btn: Pixels,
    pub radius_card: Pixels,
}

impl Tokens {
    pub fn light() -> Tokens {
        Tokens {
            bg: rgb(0xFCFCFB).into(),
            side: rgb(0xF3F3F1).into(),
            soft: rgb(0xF1F1EF).into(),
            card: rgb(0xFFFFFF).into(),
            line: rgb(0xE7E7E3).into(),
            ink: rgb(0x1D1E20).into(),
            mute: rgb(0x5D6167).into(),
            accent: rgb(0x0F6B5C).into(),
            on_accent: rgb(0xFFFFFF).into(),
            wash: rgb(0xE6F1EE).into(),
            warn: rgb(0x80500A).into(),
            warn_bg: rgb(0xFCF0D8).into(),
            danger: rgb(0xC92A2A).into(),
            radius_btn: px(8.),
            radius_card: px(12.),
        }
    }

    pub fn dark() -> Tokens {
        Tokens {
            bg: rgb(0x151617).into(),
            side: rgb(0x111213).into(),
            soft: rgb(0x222426).into(),
            card: rgb(0x1D1F21).into(),
            line: rgb(0x303336).into(),
            ink: rgb(0xECEDEE).into(),
            mute: rgb(0xA3A8AE).into(),
            accent: rgb(0x62C5AF).into(),
            on_accent: rgb(0x0A201B).into(),
            wash: rgb(0x1A312C).into(),
            warn: rgb(0xE9BC6E).into(),
            warn_bg: rgb(0x34290F).into(),
            danger: rgb(0xFF6B6B).into(),
            radius_btn: px(8.),
            radius_card: px(12.),
        }
    }

    pub fn get(cx: &App) -> Tokens {
        if Theme::global(cx).is_dark() { Tokens::dark() } else { Tokens::light() }
    }
}

/// Loads the bundled faces into GPUI's text system. Call once, before the first window.
pub fn register_fonts(cx: &mut App) {
    let fonts = FONTS.iter().map(|b| Cow::Borrowed(*b)).collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("bundled fonts not loaded: {e}");
    }
}

fn hex(c: Hsla) -> String {
    let c = Rgba::from(c);
    let b = |v: f32| (v * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b))
}

/// The component library's theme file with our tokens over it. It stays in place when the system
/// switches between light and dark, which a direct edit of the live colours does not.
fn theme_config(base: &ThemeConfig, t: Tokens) -> Rc<ThemeConfig> {
    let mut v = serde_json::to_value(base).unwrap_or_default();
    v["font.family"] = SANS.into();
    v["mono_font.family"] = MONO.into();
    v["font.size"] = 14.into();
    v["radius"] = 8.into();
    v["radius.lg"] = 12.into();
    let colors = [
        ("background", t.bg),
        ("foreground", t.ink),
        ("border", t.line),
        ("input.border", t.line),
        ("muted.background", t.soft),
        ("muted.foreground", t.mute),
        ("accent.background", t.soft),
        ("accent.foreground", t.ink),
        ("secondary.background", t.soft),
        ("secondary.hover.background", t.line),
        ("secondary.active.background", t.line),
        ("secondary.foreground", t.ink),
        ("primary.background", t.accent),
        ("primary.hover.background", t.accent),
        ("primary.active.background", t.accent),
        ("primary.foreground", t.on_accent),
        ("ring", t.accent),
        ("link", t.accent),
        ("link.hover", t.accent),
        ("link.active", t.accent),
        ("caret", t.ink),
        ("popover.background", t.card),
        ("popover.foreground", t.ink),
        ("list.hover.background", t.soft),
        ("list.active.background", t.wash),
        ("table.head.background", t.soft),
        ("table.head.foreground", t.mute),
        ("sidebar.background", t.side),
        ("sidebar.border", t.side),
        ("title_bar.background", t.side),
        ("title_bar.border", t.side),
        ("success.background", t.accent),
        ("warning.background", t.warn),
        ("danger.background", t.danger),
    ];
    for (key, color) in colors {
        v["colors"][key] = hex(color).into();
    }
    Rc::new(serde_json::from_value(v).unwrap_or_else(|_| base.clone()))
}

/// Installs the Quiet look as the component theme for both modes.
pub fn apply(cx: &mut App) {
    let registry = ThemeRegistry::global(cx);
    let light = theme_config(registry.default_light_theme(), Tokens::light());
    let dark = theme_config(registry.default_dark_theme(), Tokens::dark());
    let mode = Theme::global(cx).mode;
    Theme::update(cx, |theme| {
        theme.light_theme = light;
        theme.dark_theme = dark;
    });
    Theme::change(mode, None, cx);
}

/// Shows the look that the person chose. System: the look of the Mac.
pub fn choose(choice: ThemeChoice, cx: &mut App) {
    match choice {
        ThemeChoice::System => Theme::sync_system_appearance(None, cx),
        ThemeChoice::Light => Theme::change(ThemeMode::Light, None, cx),
        ThemeChoice::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_tokens_match_spec() {
        let t = Tokens::light();
        assert_eq!(t.bg, rgb(0xFCFCFB).into());
        assert_eq!(t.accent, rgb(0x0F6B5C).into());
        assert_eq!(t.warn, rgb(0x80500A).into());
        assert_eq!(t.warn_bg, rgb(0xFCF0D8).into());
    }

    #[test]
    fn dark_tokens_match_spec() {
        let t = Tokens::dark();
        assert_eq!(t.bg, rgb(0x151617).into());
        assert_eq!(t.accent, rgb(0x62C5AF).into());
        assert_eq!(t.on_accent, rgb(0x0A201B).into());
    }

    #[test]
    fn component_theme_carries_the_tokens() {
        let cfg = theme_config(&ThemeConfig::default(), Tokens::light());
        assert_eq!(cfg.colors.primary.as_deref(), Some("#0f6b5c"));
        assert_eq!(cfg.colors.background.as_deref(), Some("#fcfcfb"));
        assert_eq!(cfg.font_family.as_deref(), Some(SANS));
        let dark = theme_config(&ThemeConfig::default(), Tokens::dark());
        assert_eq!(dark.colors.primary_foreground.as_deref(), Some("#0a201b"));
    }

    /// The heading row of a table in a result file.
    #[test]
    fn table_headings_can_be_read() {
        let light = |c: Hsla| {
            let c = Rgba::from(c);
            let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        };
        for t in [Tokens::light(), Tokens::dark()] {
            let cfg = theme_config(&ThemeConfig::default(), t);
            assert_eq!(cfg.colors.table_head.as_deref(), Some(hex(t.soft).as_str()));
            assert_eq!(cfg.colors.table_head_foreground.as_deref(), Some(hex(t.mute).as_str()));
            let (a, b) = (light(t.soft), light(t.mute));
            assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
        }
    }

    /// The test platform has no real text system, so check the files instead: a family name that
    /// does not match would make GPUI fall back to the system font without a word.
    #[test]
    fn bundled_fonts_carry_the_family_names() {
        let utf16 = |s: &str| s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect::<Vec<u8>>();
        let has = |font: &[u8], name: &str| font.windows(name.len() * 2).any(|w| w == utf16(name).as_slice());
        assert!(FONTS[..3].iter().all(|f| has(f, SANS)));
        assert!(FONTS[3..].iter().all(|f| has(f, MONO)));
    }
}
