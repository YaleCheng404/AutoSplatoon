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

pub const MIN_INTERVAL_MS: u32 = 20;
pub const MAX_INTERVAL_MS: u32 = 500;
pub const DEFAULT_INTERVAL_MS: u32 = 40;
const LEGACY_DEFAULT_INTERVAL_MS: u32 = 70;
const CURRENT_SETTINGS_VERSION: u32 = 2;

fn legacy_settings_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    #[serde(default = "legacy_settings_version")]
    pub settings_version: u32,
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
            settings_version: CURRENT_SETTINGS_VERSION,
            theme: ThemePreference::System,
            language: LanguagePreference::System,
            reduce_motion: false,
            guide_seen: false,
            interval_ms: DEFAULT_INTERVAL_MS,
            save_when_finished: true,
        }
    }
}

impl AppSettings {
    pub fn load(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(mut s) = serde_json::from_str::<Self>(&content) else {
            return Self::default();
        };
        let needs_migration = s.settings_version < CURRENT_SETTINGS_VERSION;
        if needs_migration {
            if s.interval_ms == LEGACY_DEFAULT_INTERVAL_MS {
                s.interval_ms = DEFAULT_INTERVAL_MS;
            }
            s.settings_version = CURRENT_SETTINGS_VERSION;
        }
        s.interval_ms = s.interval_ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS);
        if needs_migration {
            let _ = s.save(path);
        }
        s
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut normalized = self.clone();
        normalized.settings_version = CURRENT_SETTINGS_VERSION;
        normalized.interval_ms = normalized.interval_ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS);
        let data = serde_json::to_string_pretty(&normalized).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_interval_is_40ms() {
        assert_eq!(AppSettings::default().interval_ms, 40);
        assert_eq!(AppSettings::default().settings_version, 2);
    }

    #[test]
    fn settings_round_trip_and_clamp() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");

        assert_eq!(AppSettings::load(&file), AppSettings::default());

        let settings = AppSettings {
            settings_version: 2,
            theme: ThemePreference::Dark,
            language: LanguagePreference::En,
            reduce_motion: true,
            guide_seen: true,
            interval_ms: 999,
            save_when_finished: false,
        };
        settings.save(&file).unwrap();
        let loaded = AppSettings::load(&file);
        assert_eq!(loaded.settings_version, 2);
        assert_eq!(loaded.theme, ThemePreference::Dark);
        assert_eq!(loaded.language, LanguagePreference::En);
        assert!(loaded.reduce_motion);
        assert!(loaded.guide_seen);
        assert_eq!(loaded.interval_ms, 500);
        assert!(!loaded.save_when_finished);
    }

    #[test]
    fn legacy_v1_default_interval_migrates_to_40ms() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(
            &file,
            r#"{ "theme": "dark", "language": "zh-CN", "intervalMs": 70, "saveWhenFinished": true }"#,
        )
        .unwrap();

        let loaded = AppSettings::load(&file);
        assert_eq!(loaded.interval_ms, 40);
        assert_eq!(loaded.settings_version, 2);
        assert_eq!(loaded.theme, ThemePreference::Dark);

        let persisted = fs::read_to_string(&file).unwrap();
        assert!(persisted.contains("\"settingsVersion\": 2"));
        assert!(persisted.contains("\"intervalMs\": 40"));
    }

    #[test]
    fn legacy_v1_custom_interval_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(&file, r#"{ "intervalMs": 55 }"#).unwrap();

        let loaded = AppSettings::load(&file);
        assert_eq!(loaded.interval_ms, 55);
        assert_eq!(loaded.settings_version, 2);
    }

    #[test]
    fn v2_explicit_70ms_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let settings = AppSettings {
            interval_ms: 70,
            ..AppSettings::default()
        };
        settings.save(&file).unwrap();

        let loaded = AppSettings::load(&file);
        assert_eq!(loaded.interval_ms, 70);
        assert_eq!(loaded.settings_version, 2);
    }
}
