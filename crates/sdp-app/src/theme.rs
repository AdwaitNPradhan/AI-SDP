//! The one place colours and fonts live. Views read `Tokens`, so a new look changes only this file.

use std::borrow::Cow;

use gpui_kit::component::Theme;
use gpui_kit::{App, Hsla, Pixels, px, rgb};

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

/// Pushes the tokens into the component theme, so buttons and inputs match the views.
pub fn apply(cx: &mut App) {
    let t = Tokens::get(cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = SANS.into();
    theme.font_size = px(14.);
    theme.mono_font_family = MONO.into();
    let c = &mut theme.colors;
    c.background = t.bg;
    c.foreground = t.ink;
    c.muted_foreground = t.mute;
    c.border = t.line;
    c.primary = t.accent;
    c.primary_foreground = t.on_accent;
    c.ring = t.accent;
    c.success = t.accent;
    c.warning = t.warn;
    c.danger = t.danger;
    c.sidebar = t.side;
    c.sidebar_border = t.line;
    c.sidebar_foreground = t.ink;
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
