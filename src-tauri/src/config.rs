use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
    pub key: String,
}

impl Shortcut {
    pub fn normalize(&mut self) {
        self.key = self.key.trim().to_uppercase();
    }

    pub fn normalized(mut self) -> Self {
        self.normalize();
        self
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("CTRL".to_string());
        }
        if self.shift {
            parts.push("SHIFT".to_string());
        }
        if self.alt {
            parts.push("ALT".to_string());
        }
        if self.win {
            parts.push("WIN".to_string());
        }
        parts.push(self.key.to_uppercase());
        parts.join(" + ")
    }

    pub fn has_modifier(&self) -> bool {
        self.ctrl || self.shift || self.alt || self.win
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnimationType {
    None,
    Random,
    OrbitCircle,
    VortexSpiral,
    MegaSlam,
    WaveCascade,
    TypewriterRage,
    OrbitDouble,
    ScatterBoom,
    NeonZoom,
    GlitchStorm,
    TickerMarquee,
}

impl Default for AnimationType {
    fn default() -> Self {
        AnimationType::Random
    }
}

fn default_animation_type() -> AnimationType {
    AnimationType::Random
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub sound_text: Option<String>,
    #[serde(default = "default_animation_type")]
    pub animation_type: AnimationType,
    pub file_path: String,
    pub volume: f32,
    pub shortcut: Option<Shortcut>,
    pub is_managed: bool,
    pub created_at: u64,
}

impl SoundItem {
    pub fn display_text(&self) -> String {
        self.sound_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.name)
            .to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResourceMetric {
    RamPercent,
    RamUsedGb,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceTrigger {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub metric: ResourceMetric,
    pub threshold: f64,
    pub sound_id: String,
    pub interval_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Dark
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub sounds_dir: String,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub global_shortcuts_enabled: bool,
    #[serde(default = "default_true")]
    pub triggers_enabled: bool,
    #[serde(default = "default_true")]
    pub desktop_overlay_enabled: bool,
    pub default_volume: f32,
    pub stop_all_shortcut: Option<Shortcut>,
    pub theme: ThemeMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            sounds_dir: default_sounds_dir().to_string_lossy().to_string(),
            start_with_windows: false,
            start_minimized: false,
            global_shortcuts_enabled: true,
            triggers_enabled: true,
            desktop_overlay_enabled: true,
            default_volume: 0.85,
            stop_all_shortcut: None,
            theme: ThemeMode::Dark,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub version: u32,
    pub settings: AppSettings,
    pub sounds: Vec<SoundItem>,
    #[serde(default)]
    pub triggers: Vec<ResourceTrigger>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            settings: AppSettings::default(),
            sounds: Vec::new(),
            triggers: Vec::new(),
        }
    }
}

pub fn default_app_data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("RageStation")
}

pub fn default_sounds_dir() -> PathBuf {
    default_app_data_dir().join("Sounds")
}

pub fn config_file_path() -> PathBuf {
    default_app_data_dir().join("config.json")
}

pub fn ensure_dir_exists(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create directory '{}': {}", dir.display(), e))?;
    }
    Ok(())
}

pub fn load_config() -> AppConfig {
    let app_dir = default_app_data_dir();
    let _ = ensure_dir_exists(&app_dir);

    let cfg_path = config_file_path();
    if !cfg_path.exists() {
        let default_cfg = AppConfig::default();
        let _ = ensure_dir_exists(Path::new(&default_cfg.settings.sounds_dir));
        let _ = save_config(&default_cfg);
        return default_cfg;
    }

    match fs::read_to_string(&cfg_path) {
        Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
            Ok(mut cfg) => {
                if cfg.settings.sounds_dir.trim().is_empty() {
                    cfg.settings.sounds_dir = default_sounds_dir().to_string_lossy().to_string();
                }
                for sound in &mut cfg.sounds {
                    sound.volume = sound.volume.clamp(0.0, 1.0);
                    if let Some(ref mut sc) = sound.shortcut {
                        sc.normalize();
                    }
                }
                for trigger in &mut cfg.triggers {
                    if trigger.interval_seconds < 1 {
                        trigger.interval_seconds = 1;
                    }
                    if !trigger.threshold.is_finite() || trigger.threshold < 0.0 {
                        trigger.threshold = 0.0;
                    }
                }
                if let Some(ref mut sc) = cfg.settings.stop_all_shortcut {
                    sc.normalize();
                }
                cfg.settings.default_volume = cfg.settings.default_volume.clamp(0.0, 1.0);
                let _ = ensure_dir_exists(Path::new(&cfg.settings.sounds_dir));
                cfg
            }
            Err(e) => {
                eprintln!("Failed to parse config.json, backing up and using defaults: {e}");
                let backup = app_dir.join("config.corrupt.json");
                let _ = fs::copy(&cfg_path, &backup);
                let default_cfg = AppConfig::default();
                let _ = ensure_dir_exists(Path::new(&default_cfg.settings.sounds_dir));
                default_cfg
            }
        },
        Err(e) => {
            eprintln!("Failed to read config.json: {e}");
            let default_cfg = AppConfig::default();
            let _ = ensure_dir_exists(Path::new(&default_cfg.settings.sounds_dir));
            default_cfg
        }
    }
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let app_dir = default_app_data_dir();
    ensure_dir_exists(&app_dir)?;
    ensure_dir_exists(Path::new(&cfg.settings.sounds_dir))?;

    let cfg_path = config_file_path();
    let tmp_path = app_dir.join("config.json.tmp");
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;

    fs::write(&tmp_path, json).map_err(|e| format!("Failed to write temp config: {e}"))?;
    if cfg_path.exists() {
        let _ = fs::remove_file(&cfg_path);
    }
    fs::rename(&tmp_path, &cfg_path)
        .map_err(|e| format!("Failed to commit config file: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_display_text_falls_back_to_name_when_null_or_blank() {
        let mut item = SoundItem {
            id: "1".into(),
            name: "FAAAAA".into(),
            sound_text: None,
            animation_type: AnimationType::Random,
            file_path: "faaaaa.wav".into(),
            volume: 1.0,
            shortcut: None,
            is_managed: true,
            created_at: 0,
        };
        assert_eq!(item.display_text(), "FAAAAA");

        item.sound_text = Some("   ".into());
        assert_eq!(item.display_text(), "FAAAAA");

        item.sound_text = Some("  PURE RAGE!  ".into());
        assert_eq!(item.display_text(), "PURE RAGE!");
    }
}
