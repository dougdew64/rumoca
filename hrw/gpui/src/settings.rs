//! **What the reader has set**, kept between sessions in `.hrw-bridge/gpui-settings.json`:
//! the text size, where the specimens are, and the Modelica libraries. No drawing.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// How small and how large the text can be made, as a multiple of normal.
pub const SCALE: (f64, f64) = (0.75, 3.0);

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub scale: f64,
    pub specimens: String,
    pub libraries: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            specimens: hrw::models::SPECIMEN_DIR.to_owned(),
            libraries: hrw::msl_roots(),
        }
    }
}

impl Settings {
    /// Where they are kept.
    pub fn file() -> PathBuf {
        Path::new(hrw::bridge::BRIDGE_DIR).join("gpui-settings.json")
    }

    /// What `file` says; what it does not say is as it is by default.
    pub fn read(file: &Path) -> Self {
        let mut settings = Self::default();
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let saved: Value = serde_json::from_str(&text).unwrap_or_default();
        if let Some(scale) = saved["scale"].as_f64() {
            settings.set_scale(scale);
        }
        if let Some(folder) = saved["specimens"].as_str() {
            folder.clone_into(&mut settings.specimens);
        }
        if let Some(roots) = saved["libraries"].as_array() {
            let roots = roots.iter().filter_map(Value::as_str);
            settings.libraries = roots.map(PathBuf::from).collect();
        }
        settings
    }

    /// Only what differs from the default is written, so that a default can still change.
    pub fn write(&self, file: &Path) -> std::io::Result<()> {
        let default = Self::default();
        let mut saved = serde_json::Map::new();
        if self.scale != default.scale {
            saved.insert("scale".into(), json!(self.scale));
        }
        if self.specimens != default.specimens {
            saved.insert("specimens".into(), json!(self.specimens));
        }
        if self.libraries != default.libraries {
            saved.insert("libraries".into(), json!(self.libraries));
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
        settings.write(&file).expect("written");
        let read = Settings::read(&file);
        assert_eq!(read, settings);
        assert_eq!(read.scale, 1.25);
        assert_eq!(read.specimens, Settings::default().specimens);
        std::fs::write(&file, r#"{"scale": 99, "libraries": 7"#).expect("written");
        assert_eq!(Settings::read(&file), Settings::default(), "unreadable");
        std::fs::write(&file, r#"{"scale": 99}"#).expect("written");
        assert_eq!(Settings::read(&file).scale, SCALE.1, "out of range");
        let _ = std::fs::remove_file(&file);
        assert_eq!(Settings::read(&file), Settings::default(), "absent");
    }
}
