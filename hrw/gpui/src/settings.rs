//! **What the reader has set**, kept between sessions in `.hrw-bridge/gpui-settings.json`:
//! the text size, the Modelica libraries, what was opened most recently (File → Open
//! Recent), and the columns shown and how wide they are ([`Layout`]). No drawing.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::session::Asked;

/// How small and how large the text can be made, as a multiple of normal.
pub const SCALE: (f64, f64) = (0.75, 3.0);

/// How many recently opened models and scenarios File → Open Recent offers (Doug,
/// 2026-12-23: five).
pub const RECENT_KEPT: usize = 5;

/// **One thing File → Open Recent lists.** A scenario is its own kind, not the model file it
/// names: opened again, it must bring back the co-simulation, not only the plant.
#[derive(Debug, Clone, PartialEq)]
pub enum Recent {
    Model(Asked),
    /// A scenario's `.toml` file.
    Scenario(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub scale: f64,
    pub libraries: Vec<PathBuf>,
    /// The models and scenarios opened most recently, the latest first, at most
    /// [`RECENT_KEPT`].
    pub recent: Vec<Recent>,
    pub layout: Layout,
}

/// **The window's three columns** (Doug, 2026-12-24): the walk on the left, the chat in the
/// middle (the source until 2026-12-27, when it became the first tab on the right), the
/// source and the stages on the right. The first two can be hidden (View → Walk, View → Chat); each one's width is its share of the window, set by dragging the
/// divider after it. The right side takes what is left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub show_walk: bool,
    pub show_chat: bool,
    /// The walk column's share of the window's width, from 0 to 1.
    pub walk_split: f32,
    /// The chat column's share.
    pub chat_split: f32,
}

/// The walk column's share of the window when nothing has been dragged.
pub const OPENING_WALK_SPLIT: f32 = 0.28;
/// The chat column's share when nothing has been dragged.
pub const OPENING_CHAT_SPLIT: f32 = 0.30;

impl Default for Layout {
    fn default() -> Self {
        Self {
            show_walk: true,
            show_chat: true,
            walk_split: OPENING_WALK_SPLIT,
            chat_split: OPENING_CHAT_SPLIT,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            libraries: hrw::msl_roots(),
            recent: Vec::new(),
            layout: Layout::default(),
        }
    }
}

impl Settings {
    /// Where they are kept.
    pub fn file() -> PathBuf {
        Path::new(hrw::bridge::BRIDGE_DIR).join("gpui-settings.json")
    }

    /// What `file` says; what it does not say is as it is by default. The second value
    /// says why a file that is there could not be read: the defaults are used instead, and
    /// the next change of a setting writes over it, so the reader must be told.
    pub fn read(file: &Path) -> (Self, Option<String>) {
        let mut settings = Self::default();
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            // No file yet is the ordinary first start, not a problem.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (settings, None),
            Err(e) => return (settings, Some(unreadable(file, &e.to_string()))),
        };
        let saved: Value = match serde_json::from_str(&text) {
            Ok(saved @ Value::Object(_)) => saved,
            Ok(_) => return (settings, Some(unreadable(file, "it is not a JSON object"))),
            Err(e) => return (settings, Some(unreadable(file, &e.to_string()))),
        };
        if let Some(scale) = saved["scale"].as_f64() {
            settings.set_scale(scale);
        }
        if let Some(roots) = saved["libraries"].as_array() {
            let roots = roots.iter().filter_map(Value::as_str);
            settings.libraries = roots.map(PathBuf::from).collect();
        }
        // Each `{"file": path}`, `{"library": name}` or `{"scenario": path}`; anything else
        // is skipped.
        if let Some(recent) = saved["recent"].as_array() {
            settings.recent = recent
                .iter()
                .filter_map(|r| {
                    if let Some(file) = r["file"].as_str() {
                        Some(Recent::Model(Asked::File(PathBuf::from(file))))
                    } else if let Some(name) = r["library"].as_str() {
                        Some(Recent::Model(Asked::Library(name.to_owned())))
                    } else {
                        let scenario = r["scenario"].as_str()?;
                        Some(Recent::Scenario(PathBuf::from(scenario)))
                    }
                })
                .take(RECENT_KEPT)
                .collect();
        }
        let layout = &saved["layout"];
        // The middle column was the source's until 2026-12-27, and its keys were named so.
        let renamed = |key: &'static str, old: &'static str| {
            if layout[key].is_null() { old } else { key }
        };
        let flag = |key: &str, default: bool| layout[key].as_bool().unwrap_or(default);
        let share = |key: &str, default: f32| {
            layout[key]
                .as_f64()
                .map_or(default, |v| (v as f32).clamp(0.0, 1.0))
        };
        let opening = Layout::default();
        settings.layout = Layout {
            show_walk: flag("show_walk", opening.show_walk),
            show_chat: flag(renamed("show_chat", "show_source"), opening.show_chat),
            walk_split: share("walk_split", opening.walk_split),
            chat_split: share(renamed("chat_split", "source_split"), opening.chat_split),
        };
        (settings, None)
    }

    /// **Put what was opened at the top of the recent list**: moved there if it is already on it,
    /// and the oldest dropped past [`RECENT_KEPT`].
    pub fn remember(&mut self, opened: Recent) {
        self.recent.retain(|r| *r != opened);
        self.recent.insert(0, opened);
        self.recent.truncate(RECENT_KEPT);
    }

    /// Only what differs from the default is written, so that a default can still change.
    pub fn write(&self, file: &Path) -> std::io::Result<()> {
        let default = Self::default();
        let mut saved = serde_json::Map::new();
        if self.scale != default.scale {
            saved.insert("scale".into(), json!(self.scale));
        }
        if self.libraries != default.libraries {
            saved.insert("libraries".into(), json!(self.libraries));
        }
        if !self.recent.is_empty() {
            let recent: Vec<Value> = self
                .recent
                .iter()
                .map(|r| match r {
                    Recent::Model(Asked::File(path)) => json!({ "file": path }),
                    Recent::Model(Asked::Library(name)) => json!({ "library": name }),
                    Recent::Scenario(path) => json!({ "scenario": path }),
                })
                .collect();
            saved.insert("recent".into(), Value::Array(recent));
        }
        if self.layout != default.layout {
            let l = self.layout;
            saved.insert(
                "layout".into(),
                json!({
                    "show_walk": l.show_walk,
                    "show_chat": l.show_chat,
                    "walk_split": l.walk_split,
                    "chat_split": l.chat_split,
                }),
            );
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(file, format!("{:#}\n", Value::Object(saved)))
    }

    /// Kept within [`SCALE`], and in steps of five hundredths.
    pub fn set_scale(&mut self, scale: f64) {
        self.scale = ((scale * 20.0).round() / 20.0).clamp(SCALE.0, SCALE.1);
    }
}

fn unreadable(file: &Path, why: &str) -> String {
    format!(
        "The settings in {} could not be read ({why}), so the defaults are in use",
        file.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept_and_a_default_is_not_written() {
        let name = format!("hrw-settings-{}.json", std::process::id());
        let file = std::env::temp_dir().join(name);
        let mut settings = Settings::default();
        settings.write(&file).expect("written");
        assert_eq!(std::fs::read_to_string(&file).expect("text").trim(), "{}");
        settings.set_scale(1.26);
        settings.libraries.push("/a library".into());
        // The columns shown and their widths are kept too.
        settings.layout.show_walk = false;
        settings.layout.chat_split = 0.5;
        settings.write(&file).expect("written");
        let (read, problem) = Settings::read(&file);
        assert_eq!(read, settings);
        assert_eq!(read.scale, 1.25);
        assert_eq!(problem, None);
        // Settings kept before the middle column was the chat's still say how wide it is.
        let old = r#"{"layout": {"show_source": false, "source_split": 0.4}}"#;
        std::fs::write(&file, old).expect("written");
        let layout = Settings::read(&file).0.layout;
        assert_eq!((layout.show_chat, layout.chat_split), (false, 0.4));
        std::fs::write(&file, r#"{"scale": 99}"#).expect("written");
        assert_eq!(Settings::read(&file).0.scale, SCALE.1, "out of range");
        let _ = std::fs::remove_file(&file);
        assert_eq!(Settings::read(&file), (Settings::default(), None), "absent");
    }

    /// **The recent list keeps the latest five, newest first, each once**, files, library
    /// models and scenarios alike, and survives a write and a read.
    #[test]
    fn the_recent_list_keeps_the_last_five_opened() {
        let mut settings = Settings::default();
        let file = |n: usize| Recent::Model(Asked::File(PathBuf::from(format!("/m/M{n}.mo"))));
        for n in 0..7 {
            settings.remember(file(n));
        }
        assert_eq!(
            settings.recent,
            [file(6), file(5), file(4), file(3), file(2)],
            "the latest five, newest first"
        );
        settings.remember(file(3));
        assert_eq!(settings.recent[0], file(3), "opened again, it moves up");
        assert_eq!(
            settings.recent.len(),
            RECENT_KEPT,
            "and is not listed twice"
        );
        let library = Asked::Library("Modelica.Blocks.Examples.PID_Controller".to_owned());
        let library = Recent::Model(library);
        settings.remember(library.clone());
        let scenario = Recent::Scenario(PathBuf::from("/m/rumoca-scenario.toml"));
        settings.remember(scenario.clone());
        let name = format!("hrw-settings-recent-{}.json", std::process::id());
        let kept = std::env::temp_dir().join(name);
        settings.write(&kept).expect("written");
        assert_eq!(Settings::read(&kept).0.recent, settings.recent);
        assert_eq!(Settings::read(&kept).0.recent[..2], [scenario, library]);
        let _ = std::fs::remove_file(&kept);
    }

    /// A file that is there and cannot be read says so; silence would let the next saved
    /// setting write over the reader's libraries unnoticed.
    #[test]
    fn an_unreadable_settings_file_says_so() {
        let name = format!("hrw-settings-bad-{}.json", std::process::id());
        let file = std::env::temp_dir().join(name);
        for text in [r#"{"scale": 99, "libraries": 7"#, "[1, 2]"] {
            std::fs::write(&file, text).expect("written");
            let (read, problem) = Settings::read(&file);
            assert_eq!(read, Settings::default(), "{text}");
            let problem = problem.expect("a problem is said");
            assert!(problem.contains("could not be read"), "{problem}");
        }
        let _ = std::fs::remove_file(&file);
    }
}
