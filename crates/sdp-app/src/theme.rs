//! The one place colours live. Views read `Tokens`, so a new look changes only this file.

use gpui_kit::component::Theme;
use gpui_kit::{App, Hsla, rgb};

#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub bg: Hsla,
    pub panel: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub ok: Hsla,
    pub warn: Hsla,
    pub danger: Hsla,
    pub border: Hsla,
}

impl Tokens {
    pub fn light() -> Tokens {
        Tokens {
            bg: rgb(0xfbfaf8).into(),
            panel: rgb(0xf1efeb).into(),
            text: rgb(0x1d1c1a).into(),
            muted: rgb(0x6b6862).into(),
            accent: rgb(0x3b5bdb).into(),
            ok: rgb(0x2f9e44).into(),
            warn: rgb(0xd9480f).into(),
            danger: rgb(0xe03131).into(),
            border: rgb(0xe2dfd9).into(),
        }
    }

    pub fn dark() -> Tokens {
        Tokens {
            bg: rgb(0x141414).into(),
            panel: rgb(0x1c1c1c).into(),
            text: rgb(0xececec).into(),
            muted: rgb(0x9a9a9a).into(),
            accent: rgb(0x7c95ff).into(),
            ok: rgb(0x51cf66).into(),
            warn: rgb(0xffa94d).into(),
            danger: rgb(0xff6b6b).into(),
            border: rgb(0x2c2c2c).into(),
        }
    }

    pub fn get(cx: &App) -> Tokens {
        if Theme::global(cx).is_dark() { Tokens::dark() } else { Tokens::light() }
    }
}

/// Pushes the tokens into the component theme, so buttons and inputs match the views.
pub fn apply(cx: &mut App) {
    let t = Tokens::get(cx);
    let c = &mut Theme::global_mut(cx).colors;
    c.background = t.bg;
    c.foreground = t.text;
    c.muted_foreground = t.muted;
    c.border = t.border;
    c.primary = t.accent;
    c.ring = t.accent;
    c.success = t.ok;
    c.warning = t.warn;
    c.danger = t.danger;
    c.sidebar = t.panel;
    c.sidebar_border = t.border;
    c.sidebar_foreground = t.text;
}
