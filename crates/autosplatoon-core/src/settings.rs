//! Persistent JSON settings for AutoSplatoon.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LanguagePreference {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub language: LanguagePreference,
    pub reduce_motion: bool,
    pub guide_seen: bool,
    pub interval_ms: u32,
    pub save_when_finished: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            language: LanguagePreference::System,
            reduce_motion: false,
            guide_seen: false,
            interval_ms: 70,
            save_when_finished: true,
        }
    }
}

impl AppSettings {
    pub fn load(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&content)
            .map(|mut s| {
                s.interval_ms = s.interval_ms.clamp(20, 500);
                s
            })
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut normalized = self.clone();
        normalized.interval_ms = normalized.interval_ms.clamp(20, 500);
        let data = serde_json::to_string_pretty(&normalized).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_clamp() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");

        assert_eq!(AppSettings::load(&file), AppSettings::default());

        let settings = AppSettings {
            theme: ThemePreference::Dark,
            language: LanguagePreference::En,
            reduce_motion: true,
            guide_seen: true,
            interval_ms: 999,
            save_when_finished: false,
        };
        settings.save(&file).unwrap();
        let loaded = AppSettings::load(&file);
        assert_eq!(loaded.theme, ThemePreference::Dark);
        assert_eq!(loaded.language, LanguagePreference::En);
        assert!(loaded.reduce_motion);
        assert!(loaded.guide_seen);
        assert_eq!(loaded.interval_ms, 500);
        assert!(!loaded.save_when_finished);
    }
}
