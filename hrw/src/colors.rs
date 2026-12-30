//! HRW's colours: one palette, so the window and the report cannot differ.

/// A colour: red, green, blue, and how opaque it is (255 is solid).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour([u8; 4]);

impl Colour {
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b, 255])
    }

    /// The same colour, letting what is behind it show through.
    const fn at_alpha(self, alpha: u8) -> Self {
        let [r, g, b, _] = self.0;
        Self([r, g, b, alpha])
    }

    /// Red, green, blue and opacity.
    pub const fn parts(self) -> [u8; 4] {
        self.0
    }

    /// As a page writes a solid colour: `#rrggbb`.
    pub fn hex(self) -> String {
        format!("#{:06x}", rgb24(self))
    }
}

/// Success green, one colour in both themes: a stage tab that succeeded, a stage's
/// end in the log, a tree row the stage changed, and the incidence matrix's matched
/// cells (window and report).
pub const OK_GREEN: Colour = Colour::from_rgb(0x3F, 0xB9, 0x50);

/// A colour as `0xRRGGBB`, which the report's CSS and the GPUI window take.
pub fn rgb24(c: Colour) -> u32 {
    let [r, g, b, _] = c.0;
    u32::from_be_bytes([0, r, g, b])
}

/// Stage-start blue — theme-aware (log view phase-start markers).
pub fn stage_start_color(dark_mode: bool) -> Colour {
    if dark_mode {
        Colour::from_rgb(0x58, 0xA6, 0xFF)
    } else {
        Colour::from_rgb(0x0A, 0x5C, 0xC4)
    }
}

/// Warning amber — fixed color for log warnings, and for a **flagged** stage tab.
///
/// The second use arrived 2026-11-05 and is the same claim in a different place: Rumoca
/// reported a problem and the pipeline carried on. `stage_tabs::tab_label` keeps
/// `error_fg_color` for `Outcome::Failed`, which is the only outcome asserting the
/// pipeline stopped.
pub const WARN_AMBER: Colour = Colour::from_rgb(0xD2, 0x9E, 0x22);

/// Incidence matrix cell fill — the non-zero entry color.
pub const INCIDENCE_CELL: Colour = Colour::from_rgb(0x42, 0x9E, 0xF5);

/// Incidence matrix hover highlight.
pub const INCIDENCE_HOVER: Colour = Colour::from_rgb(0xFF, 0xC1, 0x07);

/// Coupled (algebraic-loop) block stroke color.
pub const COUPLED_STROKE: Colour = Colour::from_rgb(0xF2, 0x8C, 0x28);

/// Coupled block semi-transparent fill (alpha 0x55).
pub fn coupled_fill() -> Colour {
    COUPLED_STROKE.at_alpha(0x55)
}

/// Matched-pair marker on the incidence matrix (the transversal diagonal).
pub const MATCHED_MARKER: Colour = Colour::from_rgb(0x3F, 0xB9, 0x50);

/// Unmatched row/column band — rank deficiency indicator.
pub const UNMATCHED_BAND: Colour = Colour::from_rgb(0xE5, 0x39, 0x35);

/// BLT block boundary stroke on the incidence matrix.
pub const BLT_BOUNDARY: Colour = Colour::from_rgb(0xF2, 0x8C, 0x28);

/// Currently-explored edge in the augmenting-path animation.
pub const ANIM_EXPLORE: Colour = Colour::from_rgb(0xFF, 0xD5, 0x4F);

/// Augmenting-path found — the successful path highlight.
pub const ANIM_PATH_FOUND: Colour = Colour::from_rgb(0x66, 0xBB, 0x6A);

/// Failed exploration — dead-end backtrack.
pub const ANIM_FAIL: Colour = Colour::from_rgb(0xEF, 0x53, 0x50);

/// Tracked-identifier highlight — opaque gold for text/strokes.
pub const TRACKED_GOLD: Colour = Colour::from_rgb(0xFF, 0xD5, 0x4F);

/// The question box's **Always** row — model, stage, open lab, stage IRs, DefIds.
///
/// One of three colours, one per category of context (Doug, 2026-08-30: *"make the
/// context bar contents easier to read by using different text colors for each of the
/// three categories"*). The other two are [`CONTEXT_POINT`] and [`TRACKED_GOLD`].
///
/// **Named for the word on screen, not for the word in the design docs.**
/// `context-assembly.md` calls this the *background*; the bar has always labelled the
/// row `Always`, and a reader matching a colour to a category reads the label. It was
/// `CONTEXT_BACKGROUND` for one commit, before the two halves of this category were
/// found to be rendering under different names.
///
/// **Quiet on purpose, and the quietest of the three.** This is what is true whatever
/// you have clicked; the other two are what *you* assembled, and should win the eye. It
/// replaced `ui.weak`, which was theme-adaptive — a deliberate trade for being
/// distinguishable from the two categories beside it, which is what was asked.
pub const CONTEXT_ALWAYS: Colour = Colour::from_rgb(0x8A, 0x9E, 0xA8);

/// The question box's **point** — the one node you are pointing at.
///
/// **The opaque twin of [`JUMP_FILL`]**, exactly as [`TRACKED_GOLD`] is the opaque twin
/// of [`TRACKED_FILL`]. That pairing is the whole reason this value and not another:
/// `JUMP_FILL`'s own note already fixes the vocabulary — *"Cyan, deliberately not gold.
/// Gold means followed — a thread through every stage — and a jump target is a
/// different thing: one row, one link, this moment."* A point is that second thing, so
/// the bar says it in the colour the panes already say it in.
pub const CONTEXT_POINT: Colour = Colour::from_rgb(0x42, 0xC5, 0xF5);

// **`SCRATCH_SPECIMEN` was here**: the model list's colour for a scratch model,
// removed with the list on 2026-12-04 (the library window marks no scratch rows).

/// Background wash on the row a `hrw://…/node/<path>` link pointed at.
///
/// **Cyan, deliberately not gold.** Gold means *followed* — a thread through every
/// stage — and a jump target is a different thing: one row, one link, this moment.
/// Reusing gold would make a lab stop look like it had set a follow.
///
/// Exists because scrolling a row to the centre of a screen full of near-identical
/// rows, without marking it, leaves the reader guessing which one was the target.
/// The node-pointing fixture lab asserted this highlight before it was built —
/// Doug run the lab and found the claim false (2026-07-30).
pub const JUMP_FILL: Colour = Colour::from_rgb(0x42, 0xC5, 0xF5).at_alpha(0x45);

/// Tracked-identifier background fill (subtle, alpha 0x30 ≈ 19%).
pub const TRACKED_FILL: Colour = Colour::from_rgb(0xFF, 0xD5, 0x4F).at_alpha(0x30);

/// SCC palette — distinct colors for coloring strongly connected components
/// in the Tarjan animation graph view.
pub const SCC_PALETTE: [Colour; 6] = [
    Colour::from_rgb(0x42, 0xA5, 0xF5), // blue
    Colour::from_rgb(0xAB, 0x47, 0xBC), // purple
    Colour::from_rgb(0x26, 0xA6, 0x9A), // teal
    Colour::from_rgb(0xFF, 0x70, 0x43), // deep orange
    Colour::from_rgb(0x78, 0x90, 0x9C), // blue-grey
    Colour::from_rgb(0xEC, 0x40, 0x7A), // pink
];

/// Equation category colors — used in the equation sheet to distinguish
/// equation origins (component, connection, flow-sum, binding, event).
pub const EQ_CAT_COMPONENT: Colour = Colour::from_rgb(100, 180, 255);
pub const EQ_CAT_CONNECTION: Colour = Colour::from_rgb(255, 180, 80);
pub const EQ_CAT_FLOW_SUM: Colour = Colour::from_rgb(255, 120, 80);
pub const EQ_CAT_BINDING: Colour = Colour::from_rgb(160, 200, 120);
pub const EQ_CAT_EVENT: Colour = Colour::from_rgb(200, 140, 220);
// Deliberately the dimmest of the category colours: a compiler-generated
// equation is real and must be visible, but it is not what the model says.
pub const EQ_CAT_GENERATED: Colour = Colour::from_rgb(150, 150, 150);

/// Solver diagnostics plot — step size (h) line.
pub const SOLVER_STEP_SIZE: Colour = Colour::from_rgb(70, 130, 230);

/// Solver diagnostics plot — BDF order (k) line.
pub const SOLVER_BDF_ORDER: Colour = Colour::from_rgb(230, 130, 70);

/// How far a realtime plant is behind the clock (`plant_clock`).
pub const PLANT_CLOCK: Colour = Colour::from_rgb(90, 170, 140);

/// A pass that got no command, on the same plot.
pub const MISSED_COMMAND: Colour = Colour::from_rgb(230, 80, 80);

/// The plots' marker for an event Rumoca entered Event Mode for: drawn dashed, in the
/// equation sheet's colour for an event equation, so "event" has one colour.
pub const EVENT_MARKER: Colour = EQ_CAT_EVENT;

/// The plots' marker for a walk's moment in the modelled system (`compile_report::Moment`):
/// drawn solid, in a coral no other plot line uses, so the system's record never reads as
/// Rumoca's.
pub const MOMENT_MARKER: Colour = Colour::from_rgb(0xFF, 0x8A, 0x65);

/// Syntax colour for a Modelica token, or `None` to use the default text colour.
///
/// Deliberately restrained. This is a *reading* surface inside an observatory,
/// not an editor: the eye needs to find declarations and skip commentary, while
/// clickable identifiers (`CLICKABLE_IDENT`) and the tracked identifier
/// (`TRACKED_GOLD`) must still stand out against everything else. So keywords
/// and types lead, comments recede, literals are marked — and identifiers and
/// operators stay default, leaving the two interactive colours unrivalled.
pub fn syntax_color(kind: crate::modelica_lex::TokenKind, dark_mode: bool) -> Option<Colour> {
    use crate::modelica_lex::TokenKind as K;
    Some(match (kind, dark_mode) {
        (K::Keyword, true) => Colour::from_rgb(0xC5, 0x92, 0xE8),
        (K::Keyword, false) => Colour::from_rgb(0x7B, 0x2C, 0xBF),
        (K::Type, true) => Colour::from_rgb(0x4E, 0xC9, 0xB0),
        (K::Type, false) => Colour::from_rgb(0x0E, 0x70, 0x60),
        (K::Number, true) => Colour::from_rgb(0xD1, 0x9A, 0x66),
        (K::Number, false) => Colour::from_rgb(0x8A, 0x51, 0x00),
        (K::String, true) => Colour::from_rgb(0xCE, 0x91, 0x78),
        (K::String, false) => Colour::from_rgb(0x9B, 0x2C, 0x2C),
        (K::Comment, true) => Colour::from_rgb(0x6A, 0x9B, 0x6A),
        (K::Comment, false) => Colour::from_rgb(0x4A, 0x7A, 0x4A),
        // Identifiers and operators keep the default text colour so the
        // clickable and tracked highlights remain the loudest thing on screen.
        (K::Identifier | K::Operator | K::Whitespace, _) => return None,
    })
}

/// The colour for a kind of Rumoca's semantic tokens (`crate::source_tokens`), or
/// `None` for the default text colour. **The one palette for source colouring**: the
/// window's source pane uses it (`hrw/gpui/src/theme.rs`), and the report's pages get CSS
/// generated from
/// it (`source_tokens::page_css`), so the views cannot colour Modelica differently.
///
/// The kinds the lexer also knows reuse [`syntax_color`] exactly, so text that does not
/// parse (and so falls back to the lexer) looks the same. Operators stay in the default
/// colour; every kind of name has its own, so plain text means "not a classified name".
/// (Variables were plain until 2026-12-03, which made an equation's unknowns look
/// uncoloured beside its parameters. The source pane's found and clickable names are
/// marked by background and underline, so a variable's colour does not compete.)
pub fn semantic_color(kind: crate::source_tokens::SemanticKind, dark_mode: bool) -> Option<Colour> {
    use crate::modelica_lex::TokenKind as T;
    use crate::source_tokens::SemanticKind as K;
    match (kind, dark_mode) {
        (K::Keyword, _) => syntax_color(T::Keyword, dark_mode),
        (K::Type | K::Class | K::Namespace, _) => syntax_color(T::Type, dark_mode),
        (K::Number, _) => syntax_color(T::Number, dark_mode),
        (K::String, _) => syntax_color(T::String, dark_mode),
        (K::Comment, _) => syntax_color(T::Comment, dark_mode),
        (K::Function, true) => Some(Colour::from_rgb(0xDC, 0xDC, 0xAA)),
        (K::Function, false) => Some(Colour::from_rgb(0x79, 0x5E, 0x26)),
        (K::Parameter, true) => Some(Colour::from_rgb(0x9C, 0xDC, 0xFE)),
        (K::Parameter, false) => Some(Colour::from_rgb(0x00, 0x10, 0x80)),
        (K::Constant, true) => Some(Colour::from_rgb(0x4F, 0xC1, 0xFF)),
        (K::Constant, false) => Some(Colour::from_rgb(0x00, 0x70, 0xC1)),
        // A colour of its own, not the default text colour: in an equation the
        // variables are the unknowns, and uncoloured read as "missed" beside the
        // coloured parameters (Doug, 2026-12-03). Crimson, the one hue left free.
        (K::Variable, true) => Some(Colour::from_rgb(0xF2, 0x8F, 0xBF)),
        (K::Variable, false) => Some(Colour::from_rgb(0xA0, 0x00, 0x5A)),
        (K::Operator, _) => None,
    }
}

/// Grid line alpha multiplier for canvas matrix views.
pub const GRID_ALPHA: f32 = 0.3;

const GOLDEN_RATIO: f32 = 0.618_034;

/// The colour for simulation series `i`. A curve drawn in several pieces, broken at an
/// event, keeps one colour because the colour depends only on the variable's number.
///
/// **The golden-ratio hue trick**: each step of 0.618 round the colour wheel lands far from
/// every hue already used, so there is no palette to run out of. (The egui window's plots,
/// deleted 2026-12-11, coloured curves this way, and the values are still theirs.)
pub fn series_color(i: usize) -> Colour {
    let (saturation, value) = (0.85, 0.5);
    let hue = (i as f32 * GOLDEN_RATIO).fract() * 6.0;
    let part = hue.fract();
    let low = value * (1.0 - saturation);
    let falling = value * (1.0 - saturation * part);
    let rising = value * (1.0 - saturation * (1.0 - part));
    let (r, g, b) = match hue as u32 {
        0 => (value, rising, low),
        1 => (falling, value, low),
        2 => (low, value, rising),
        3 => (low, falling, value),
        4 => (rising, low, value),
        _ => (value, low, falling),
    };
    // From linear light to the sRGB steps a screen takes.
    let step = |l: f32| {
        let s = if l <= 0.003_130_8 {
            3294.6 * l
        } else {
            269.025 * l.powf(1.0 / 2.4) - 14.025
        };
        (s + 0.5) as u8
    };
    Colour::from_rgb(step(r), step(g), step(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every kind of name has a colour of its own**, in both themes: none is the
    /// default text colour (which reads as "not coloured"), and no two kinds share one.
    #[test]
    fn every_kind_of_name_has_its_own_colour() {
        use crate::source_tokens::SemanticKind as K;
        for dark in [true, false] {
            let coloured: Vec<(K, Colour)> = K::ALL
                .iter()
                .filter(|k| **k != K::Operator)
                .map(|&k| {
                    let c = semantic_color(k, dark)
                        .unwrap_or_else(|| panic!("{k:?} has no colour (dark: {dark})"));
                    (k, c)
                })
                .collect();
            let names = [K::Parameter, K::Variable, K::Constant, K::Function];
            for (k, c) in coloured.iter().filter(|(k, _)| names.contains(k)) {
                for (other, oc) in &coloured {
                    if other != k {
                        assert_ne!(c, oc, "{k:?} and {other:?} share a colour (dark: {dark})");
                    }
                }
            }
        }
    }

    #[test]
    fn stage_start_color_differs_by_theme() {
        assert_ne!(
            stage_start_color(true),
            stage_start_color(false),
            "dark and light stage_start should differ",
        );
    }

    #[test]
    fn coupled_fill_is_semi_transparent() {
        let [.., alpha] = coupled_fill().parts();
        assert!(
            alpha > 0 && alpha < 255,
            "coupled_fill should be semi-transparent"
        );
    }

    /// Checked at **compile time** rather than as a `#[test]` — see the note on the
    /// equivalent block in `canvas.rs`. A constant's range cannot be wrong only
    /// when the tests happen to run.
    const _: () = {
        assert!(
            GRID_ALPHA > 0.0 && GRID_ALPHA <= 1.0,
            "GRID_ALPHA is an alpha fraction"
        );
    };

    /// **The three categories of context are three distinct colours.**
    ///
    /// Background, point and follow (Doug, 2026-08-30). This is the half of that request a
    /// test can hold: **colour is not in the accessibility tree**, so nothing here can
    /// check that the right label got the right colour, that any of them is legible, or
    /// anything else about how it looks — Doug's eye is the only instrument for that.
    ///
    /// What it *can* prevent is the failure this palette has already had once — the scratch
    /// marker borrowed `ANIM_EXPLORE`, and `TRACKED_GOLD` and `ANIM_EXPLORE` are still
    /// byte-identical under two names. If two of these three
    /// ever converge the categories stop being distinguishable, and every claim above about
    /// reading the bar at a glance quietly stops being true.
    #[test]
    fn the_three_context_categories_have_distinct_colours() {
        use crate::colors::{CONTEXT_ALWAYS, CONTEXT_POINT, TRACKED_GOLD};

        let named = [
            ("background", CONTEXT_ALWAYS),
            ("point", CONTEXT_POINT),
            ("follow", TRACKED_GOLD),
        ];
        for (i, (a_name, a)) in named.iter().enumerate() {
            for (b_name, b) in &named[i + 1..] {
                assert_ne!(
                    a, b,
                    "the {a_name} and {b_name} categories share a colour, so the bar can no \
                     longer be read by category",
                );
            }
        }
    }
}
