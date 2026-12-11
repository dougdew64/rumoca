//! Colours and fonts.
//!
//! **A colour that means something is HRW's** (`hrw::colors`): the report and this window
//! must not use two greens for "ok". Only the window's own furniture is coloured here.

use gpui::{Rgba, rgb};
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
pub const SELECTED: u32 = 0x0b5a82;
pub const ERROR: u32 = 0xff6b6b;
/// Text values in a tree, so a quoted string is told from a number at a glance.
pub const QUOTED: u32 = 0x7cb7f0;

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

/// A stage tab's colour: red only where the pipeline stopped, amber for a problem the
/// compiler recovered from, green for a result, and weak where there is none yet. The
/// rule is the egui tab row's (`hrw`'s `stage_tabs::tab_color`).
pub fn outcome(outcome: Outcome, has_value: bool) -> Rgba {
    rgb(match outcome {
        Outcome::Failed => ERROR,
        Outcome::Flagged => rgb24(colors::WARN_AMBER),
        Outcome::Ok if has_value => rgb24(colors::OK_GREEN),
        Outcome::Ok => WEAK,
    })
}

/// A colour of HRW's that has transparency.
fn tint(colour: hrw::colors::Colour) -> Rgba {
    let [r, g, b, a] = colour.to_srgba_unmultiplied();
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

/// A log line's colour, as the egui log view colours it.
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
    }
}
