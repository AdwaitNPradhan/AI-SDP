//! The only colour values of the office view. Every other colour is a field of `Tokens`.

use gpui_kit::{Hsla, rgb};
use sdp_core::office::Hue;

/// The body colour of a character: calm, clear on each floor colour, and not the failure red.
pub fn hue_color(hue: Hue, dark: bool) -> Hsla {
    let (light, night) = match hue {
        Hue::Blue => (0x4A72B8, 0x86A8E0),
        Hue::Green => (0x4F8A5B, 0x86C294),
        Hue::Purple => (0x8364B8, 0xB39AE0),
        Hue::Orange => (0xB9703A, 0xE0A070),
        Hue::Teal => (0x3E8A87, 0x74C2BE),
        Hue::Indigo => (0x5B63B5, 0x969DE6),
        Hue::Amber => (0x9A7A2E, 0xD4B463),
        Hue::Rose => (0xB8627F, 0xE094AD),
        Hue::Cyan => (0x3B85A8, 0x74B9DB),
        Hue::Slate => (0x6B7480, 0xA3ACB8),
    };
    rgb(if dark { night } else { light }).into()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gpui_kit::Rgba;

    use super::*;
    use crate::theme::Tokens;

    fn light_of(c: Hsla) -> f32 {
        let c = Rgba::from(c);
        let part = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    }

    /// The WCAG contrast of 2 colours.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (light_of(a), light_of(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The distance of 2 colours, with each part from 0 to 255.
    fn distance(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (Rgba::from(a), Rgba::from(b));
        ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt() * 255.0
    }

    #[test]
    fn every_hue_is_clear_on_each_floor_and_is_not_the_failure_red() {
        for (dark, t) in [(false, Tokens::light()), (true, Tokens::dark())] {
            for hue in Hue::ALL {
                let c = hue_color(hue, dark);
                for floor in [t.bg, t.soft, t.card] {
                    assert!(contrast(c, floor) >= 3.0, "{hue:?}, dark: {dark}");
                }
                assert!(distance(c, t.danger) >= 50.0, "{hue:?}, dark: {dark}");
            }
        }
    }

    #[test]
    fn the_10_hues_have_10_values() {
        for dark in [false, true] {
            let values: HashSet<String> =
                Hue::ALL.iter().map(|h| format!("{:?}", Rgba::from(hue_color(*h, dark)))).collect();
            assert_eq!(values.len(), 10);
        }
    }
}
