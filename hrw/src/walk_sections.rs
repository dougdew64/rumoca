//! **Where a stop's words happen: the sections of a walk's text** (Doug, 2026-12-31).
//!
//! Until then a stop's text always stood under *In Rumoca*, because walks explained a compile
//! or a run. A lesson about a late controller put Linux's scheduler under that heading, and a
//! heading is a claim. So a walk's text may now say where each part of it happens, by a line
//! of its own:
//!
//! ```text
//! ## In Linux
//!
//! The scheduler switches to the controller.
//! ```
//!
//! A text with no such line is Rumoca's account, as before. A heading that is not one of
//! [`Place::ALL`] refuses the walk, so a walk cannot invent a place nobody has defined.
//!
//! **The plant, the model and the system are three things.** The plant is what is controlled,
//! here simulated; the model is the equations that describe it; the system is the real thing.
//! Validation asks whether the model matches the system, so a simulated result never stands
//! under *In the system*: that heading is a stop's `story`, which must cite its source.

/// A place a part of a walk's text is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// What the simulated plant does.
    Plant,
    /// The controller's program: its schedule, its control law, its settings.
    Controller,
    /// What the plant and the controller do together, and neither does alone.
    Loop,
    /// The operating system: sleeping, interrupts, the scheduler, the network.
    Linux,
    /// Compiling, solving, and the co-simulation's passes.
    Rumoca,
    /// Nowhere real: a picture that explains, whose pieces the walk maps (`docs/metaphors.md`).
    Metaphor,
}

impl Place {
    pub const ALL: [Self; 6] = [
        Self::Plant,
        Self::Controller,
        Self::Loop,
        Self::Linux,
        Self::Rumoca,
        Self::Metaphor,
    ];

    /// The heading, as a walk writes it and every surface shows it.
    pub fn heading(self) -> &'static str {
        match self {
            Self::Plant => "In the plant",
            Self::Controller => "In the controller",
            Self::Loop => "In the loop",
            Self::Linux => "In Linux",
            Self::Rumoca => "In Rumoca",
            Self::Metaphor => "In the metaphor",
        }
    }

    /// A short name for it, for the names of things drawn.
    pub fn key(self) -> &'static str {
        match self {
            Self::Plant => "plant",
            Self::Controller => "controller",
            Self::Loop => "loop",
            Self::Linux => "linux",
            Self::Rumoca => "rumoca",
            Self::Metaphor => "metaphor",
        }
    }
}

/// A stop's text, divided.
#[derive(Debug, Clone, PartialEq)]
pub struct Divided {
    /// Each part and the place it is about, in the walk's order. Never empty.
    pub parts: Vec<(Place, String)>,
    /// Whether the walk wrote the headings itself. When it did not, the one part is Rumoca's.
    pub named: bool,
}

/// Divide a stop's text at its heading lines, or say why it cannot be.
pub fn divide(text: &str) -> Result<Divided, String> {
    let mut before = String::new();
    let mut parts: Vec<(Place, String)> = Vec::new();
    for line in text.lines() {
        if let Some(words) = line.strip_prefix("## ") {
            let place = place_called(words.trim())?;
            if parts.iter().any(|(p, _)| *p == place) {
                return Err(format!("two sections are called `{}`", place.heading()));
            }
            parts.push((place, String::new()));
            continue;
        }
        let part = parts.last_mut().map_or(&mut before, |(_, part)| part);
        part.push_str(line);
        part.push('\n');
    }
    if parts.is_empty() {
        return Ok(Divided {
            parts: vec![(Place::Rumoca, text.to_owned())],
            named: false,
        });
    }
    if !before.trim().is_empty() {
        return Err("there is text above its first heading".to_owned());
    }
    for (place, part) in &mut parts {
        *part = part.trim().to_owned();
        if part.is_empty() {
            return Err(format!("nothing is under `{}`", place.heading()));
        }
    }
    Ok(Divided { parts, named: true })
}

fn place_called(words: &str) -> Result<Place, String> {
    if words == "In the system" {
        return Err("`In the system` is a stop's `story`, which cites its source".to_owned());
    }
    Place::ALL
        .into_iter()
        .find(|place| place.heading() == words)
        .ok_or_else(|| {
            let all: Vec<&str> = Place::ALL.iter().map(|p| p.heading()).collect();
            format!(
                "no section is called `{words}`; there are: {}",
                all.join(", ")
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_divided_at_its_headings() {
        let text =
            "## In the controller\n\nIt waits.\n\nThen sends.\n\n## In the loop\n\nIt swings.";
        let divided = divide(text).unwrap();
        assert!(divided.named);
        assert_eq!(
            divided.parts,
            [
                (Place::Controller, "It waits.\n\nThen sends.".to_owned()),
                (Place::Loop, "It swings.".to_owned()),
            ]
        );
    }

    #[test]
    fn a_text_with_no_heading_is_rumocas() {
        let divided = divide("Rumoca keeps `h`.\n\nAnd v.").unwrap();
        assert!(!divided.named);
        let whole = (Place::Rumoca, "Rumoca keeps `h`.\n\nAnd v.".to_owned());
        assert_eq!(divided.parts, [whole]);
    }

    /// Must-fire: each way a heading can be wrong is refused, by name.
    #[test]
    fn a_wrong_heading_is_refused() {
        for (text, says) in [
            ("## In Windows\n\nx", "no section is called `In Windows`"),
            ("## In the system\n\nx", "`story`"),
            ("x\n\n## In Linux\n\ny", "above its first heading"),
            (
                "## In Linux\n\n## In the loop\n\ny",
                "nothing is under `In Linux`",
            ),
            ("## In Linux\n\nx\n\n## In Linux\n\ny", "two sections"),
        ] {
            let problem = divide(text).unwrap_err();
            assert!(problem.contains(says), "{text:?}: {problem}");
        }
    }
}
