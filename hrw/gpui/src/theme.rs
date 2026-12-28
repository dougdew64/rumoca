//! Colours and fonts.
//!
//! **A colour that means something is HRW's** (`hrw::colors`): the report and this window
//! must not use two greens for "ok". Only the window's own furniture is coloured here.

use gpui::{Rems, Rgba, Window, rems, rgb};
use hrw::colors::{self, rgb24};
use hrw::source_tokens::SemanticKind;
use hrw::worker::{LogLevel, Outcome};

pub const BACKGROUND: u32 = 0x1b1b1b;
pub const PANEL: u32 = 0x222222;
pub const RAISED: u32 = 0x2d2d2d;
pub const LINE: u32 = 0x3a3a3a;
pub const HOVER: u32 = 0x4a4a4a;
pub const TEXT: u32 = 0xd8d8d8;
pub const WEAK: u32 = 0x929292;
/// Reading text set below bright headings, as in a walk's sections (Doug, 2026-12-23):
/// between `TEXT` and `WEAK`, quieter than a heading and still easy to read at length.
pub const MUTED: u32 = 0xb4b4b4;
pub const SELECTED: u32 = 0x0b5a82;
pub const ERROR: u32 = 0xff6b6b;
/// Behind a question the reader asked, in the chat.
pub const ASKED: u32 = 0x173f57;
/// Text values in a tree, so a quoted string is told from a number at a glance.
pub const QUOTED: u32 = 0x7cb7f0;
/// Code inside a sentence.
pub const CODE: u32 = 0xd7ba7d;
/// Behind a painted picture (a matrix, a plot), a shade darker than the page.
pub const CANVAS: u32 = 0x161616;
/// The grid lines over a painted picture.
pub const GRID: u32 = 0x2c2c2c;

/// Real family names: GPUI does not resolve the generic `monospace`, and falls back to a
/// proportional font without saying so. Where the named font is missing GPUI substitutes
/// one, so the text stays readable.
#[cfg(target_os = "windows")]
pub const MONO: &str = "Consolas";
#[cfg(target_os = "windows")]
pub const SANS: &str = "Segoe UI";
#[cfg(not(target_os = "windows"))]
pub const MONO: &str = "Noto Sans Mono";
#[cfg(not(target_os = "windows"))]
pub const SANS: &str = "Noto Sans";

/// A length that grows with the text: `pixels` at the normal text size. GPUI measures it in
/// *rems*, multiples of one size the window sets (`Window::set_rem_size`), as CSS does, so
/// the Settings window's text size changes everything at once. Lines and the window's own
/// frame stay in pixels.
pub fn size(pixels: f32) -> Rems {
    rems(pixels / BASE)
}

/// How much larger than normal the text is. What is painted by hand multiplies by this.
pub fn scale(window: &Window) -> f32 {
    f32::from(window.rem_size()) / BASE
}

/// The base text size at scale 1, in pixels.
pub const BASE: f32 = 16.0;

/// The window's font, and where to look for a sign it does not have (🎬, ⚠).
///
/// The fonts are named because GPUI finds one by itself but may not be able to draw it:
/// Fedora's colour emoji are in a format (COLRv1) its text engine skips, and each comes out
/// blank. It also refuses a font without ordinary letters, which rules out Noto Emoji.
/// Where none of these is installed a sign is blank, and the words beside it say the same.
pub fn window_font() -> gpui::Font {
    let signs = if cfg!(target_os = "windows") {
        vec!["Segoe UI Emoji".to_owned(), "Segoe UI Symbol".to_owned()]
    } else {
        vec!["Symbola".to_owned(), "Adwaita Mono".to_owned()]
    };
    gpui::Font {
        fallbacks: Some(gpui::FontFallbacks::from_fonts(signs)),
        ..gpui::font(SANS)
    }
}

/// A stage tab's colour: red only where the pipeline stopped, amber for a problem the
/// compiler recovered from, green for a result, and weak where there is none yet. The
/// rule is the one the egui window's tab row used (that window was deleted 2026-12-11).
pub fn outcome(outcome: Outcome, has_value: bool) -> Rgba {
    rgb(match outcome {
        Outcome::Failed => ERROR,
        Outcome::Flagged => rgb24(colors::WARN_AMBER),
        Outcome::Ok if has_value => rgb24(colors::OK_GREEN),
        Outcome::Ok => WEAK,
    })
}

/// A colour of HRW's that has transparency.
pub fn tint(colour: hrw::colors::Colour) -> Rgba {
    let [r, g, b, a] = colour.parts();
    let part = |v: u8| f32::from(v) / 255.0;
    Rgba {
        r: part(r),
        g: part(g),
        b: part(b),
        a: part(a),
    }
}

/// The followed variable, wherever it is named.
pub fn followed() -> Rgba {
    rgb(rgb24(colors::TRACKED_GOLD))
}

/// Behind a row that mentions the followed variable.
pub fn tracked_fill() -> Rgba {
    tint(colors::TRACKED_FILL)
}

/// Behind a row or a line something led to.
pub fn jump_fill() -> Rgba {
    tint(colors::JUMP_FILL)
}

/// A kind of source token, by the class name the page data carries. `None` for the
/// default text colour, or a class HRW does not have.
pub fn token(class: &str) -> Option<Rgba> {
    SemanticKind::ALL
        .iter()
        .find(|kind| kind.css_class() == class)
        .and_then(|kind| colors::semantic_color(*kind, true))
        .map(|colour| rgb(rgb24(colour)))
}

/// A log line's colour, from `hrw::colors` (the colours the egui window's log view used).
pub fn log(level: LogLevel) -> Rgba {
    rgb(match level {
        LogLevel::Info => TEXT,
        LogLevel::StageStart => rgb24(colors::stage_start_color(true)),
        LogLevel::StageEnd => rgb24(colors::OK_GREEN),
        LogLevel::Warn | LogLevel::Stderr => rgb24(colors::WARN_AMBER),
        LogLevel::Error => ERROR,
        LogLevel::Stdout | LogLevel::Trace => WEAK,
    })
}

/// A CSS colour from the page data: `rgba(66, 158, 245, 0.5)`, or `#rrggbb`.
pub fn css(text: &str) -> Rgba {
    let parts = text
        .strip_prefix("rgba(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(|parts| parts.split(',').filter_map(|p| p.trim().parse().ok()));
    match parts.map(|p| p.collect::<Vec<f32>>()).as_deref() {
        Some([r, g, b, a]) => Rgba {
            r: r / 255.0,
            g: g / 255.0,
            b: b / 255.0,
            a: *a,
        },
        _ => from_hex(text),
    }
}

/// A `#rrggbb` colour from the page data; the default text colour if it is not one.
pub fn from_hex(text: &str) -> Rgba {
    text.strip_prefix('#')
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .map_or(rgb(TEXT), rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every token class the page data can carry is found here, and each that HRW colours
    /// gets HRW's colour.
    #[test]
    fn every_token_class_has_hrws_colour() {
        for kind in SemanticKind::ALL {
            let hrw = colors::semantic_color(*kind, true).map(|c| rgb(rgb24(c)));
            assert_eq!(token(kind.css_class()), hrw, "{}", kind.css_class());
        }
        assert!(token(SemanticKind::Keyword.css_class()).is_some());
        assert!(token("tk-nonsense").is_none());
    }

    #[test]
    fn a_stage_is_red_only_where_the_pipeline_stopped() {
        assert_eq!(outcome(Outcome::Failed, false), rgb(ERROR));
        assert_ne!(outcome(Outcome::Flagged, true), rgb(ERROR));
        assert_ne!(
            outcome(Outcome::Ok, true),
            outcome(Outcome::Ok, false),
            "a stage with no result yet is not green",
        );
    }

    #[test]
    fn page_colours_are_read() {
        assert_eq!(from_hex("#0b5a82"), rgb(SELECTED));
        assert_eq!(from_hex("blue"), rgb(TEXT));
        assert_eq!(css("rgba(255, 0, 51, 1.000)"), rgb(0xff0033));
        assert_eq!(css("rgba(255,0,51,0.250)").a, 0.25);
        assert_eq!(css("#ff0033"), rgb(0xff0033));
    }
}
