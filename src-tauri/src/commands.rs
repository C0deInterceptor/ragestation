use crate::config::{
    default_sounds_dir, ensure_dir_exists, save_config, AnimationType, AppConfig, AppSettings,
    ResourceMetric, ResourceTrigger, Shortcut, SoundItem,
};
use crate::shortcuts::{key_name_to_vk, HotkeyError};
use crate::sounds::{
    cleanup_managed_file_if_unused, import_sound_file, migrate_sounds_directory, MigrationResult,
};
use crate::startup;
use crate::tray::{sync_hotkeys_and_tray, sync_triggers_and_tray, AppState};
use crate::triggers::{read_system_resources, validate_trigger_fields, SystemResources};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatePayload {
    pub config: AppConfig,
    pub missing_sound_ids: Vec<String>,
    pub hotkey_errors: Vec<HotkeyError>,
    pub default_sounds_dir: String,
    pub migration: Option<MigrationResult>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSoundPayload {
    pub name: String,
    #[serde(default)]
    pub sound_text: Option<String>,
    #[serde(default)]
    pub animation_type: AnimationType,
    pub file_path: String,
    pub volume: f32,
    pub shortcut: Option<Shortcut>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSoundPayload {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub sound_text: Option<String>,
    #[serde(default)]
    pub animation_type: AnimationType,
    pub file_path: String,
    pub volume: f32,
    pub shortcut: Option<Shortcut>,
}

fn normalize_sound_text(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTriggerPayload {
    pub name: String,
    pub enabled: bool,
    pub metric: ResourceMetric,
    pub threshold: f64,
    pub sound_id: String,
    pub interval_seconds: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTriggerPayload {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub metric: ResourceMetric,
    pub threshold: f64,
    pub sound_id: String,
    pub interval_seconds: u64,
}

fn compute_missing_sound_ids(cfg: &AppConfig) -> Vec<String> {
    cfg.sounds
        .iter()
        .filter(|s| !Path::new(&s.file_path).exists())
        .map(|s| s.id.clone())
        .collect()
}

fn build_state_payload(
    cfg: AppConfig,
    hotkey_errors: Vec<HotkeyError>,
    migration: Option<MigrationResult>,
) -> AppStatePayload {
    let missing_sound_ids = compute_missing_sound_ids(&cfg);
    AppStatePayload {
        config: cfg,
        missing_sound_ids,
        hotkey_errors,
        default_sounds_dir: default_sounds_dir().to_string_lossy().to_string(),
        migration,
    }
}

fn is_standalone_allowed_key(key: &str) -> bool {
    matches!(
        key,
        "F1" | "F2"
            | "F3"
            | "F4"
            | "F5"
            | "F6"
            | "F7"
            | "F8"
            | "F9"
            | "F10"
            | "F11"
            | "F12"
            | "F13"
            | "F14"
            | "F15"
            | "F16"
            | "F17"
            | "F18"
            | "F19"
            | "F20"
            | "F21"
            | "F22"
            | "F23"
            | "F24"
            | "PAUSE"
            | "PRINTSCREEN"
            | "SCROLLLOCK"
            | "INSERT"
            | "DELETE"
            | "HOME"
            | "END"
            | "PAGEUP"
            | "PAGEDOWN"
            | "NUMPAD0"
            | "NUMPAD1"
            | "NUMPAD2"
            | "NUMPAD3"
            | "NUMPAD4"
            | "NUMPAD5"
            | "NUMPAD6"
            | "NUMPAD7"
            | "NUMPAD8"
            | "NUMPAD9"
            | "NUMPAD*"
            | "NUMPADMULTIPLY"
            | "NUMPAD+"
            | "NUMPADADD"
            | "NUMPAD-"
            | "NUMPADSUBTRACT"
            | "NUMPAD."
            | "NUMPADDECIMAL"
            | "NUMPAD/"
            | "NUMPADDIVIDE"
    )
}

fn validate_shortcut_conflict(
    state: &AppState,
    cfg: &AppConfig,
    shortcut: &Shortcut,
    exclude_sound_id: Option<&str>,
    is_stop_all_target: bool,
    check_os: bool,
) -> Option<String> {
    let norm = shortcut.clone().normalized();
    if norm.key.is_empty() {
        return Some("Shortcut key cannot be empty.".to_string());
    }
    if key_name_to_vk(&norm.key).is_none() {
        return Some(format!("Key '{}' is not supported for global shortcuts.", norm.key));
    }
    if !norm.has_modifier() && !is_standalone_allowed_key(&norm.key) {
        return Some(
            "Include at least one modifier key (CTRL, SHIFT, ALT, or WIN) for regular keys."
                .to_string(),
        );
    }

    for existing in &cfg.sounds {
        if let Some(ex_id) = exclude_sound_id {
            if existing.id == ex_id {
                continue;
            }
        }
        if let Some(ref existing_sc) = existing.shortcut {
            if existing_sc.clone().normalized() == norm {
                return Some(format!(
                    "Shortcut '{}' is already assigned to '{}'.",
                    norm.display(),
                    existing.name
                ));
            }
        }
    }

    if !is_stop_all_target {
        if let Some(ref stop_sc) = cfg.settings.stop_all_shortcut {
            if stop_sc.clone().normalized() == norm {
                return Some(format!(
                    "Shortcut '{}' is already assigned to 'Stop all sounds'.",
                    norm.display()
                ));
            }
        }
    }

    if check_os && cfg.settings.global_shortcuts_enabled {
        let already_owned_by_target = if is_stop_all_target {
            cfg.settings
                .stop_all_shortcut
                .as_ref()
                .map(|s| s.clone().normalized() == norm)
                .unwrap_or(false)
        } else if let Some(ex_id) = exclude_sound_id {
            cfg.sounds
                .iter()
                .find(|s| s.id == ex_id)
                .and_then(|s| s.shortcut.as_ref())
                .map(|s| s.clone().normalized() == norm)
                .unwrap_or(false)
        } else {
            false
        };

        if !already_owned_by_target {
            if let Err(reason) = state.hotkeys.probe_os_shortcut(norm) {
                return Some(reason);
            }
        }
    }

    None
}

#[tauri::command]
pub fn get_app_state(state: State<'_, AppState>) -> Result<AppStatePayload, String> {
    let cfg = {
        let guard = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        // Ensure sounds dir exists even if deleted externally while closed/running
        let _ = ensure_dir_exists(Path::new(&guard.settings.sounds_dir));
        // Sync start_with_windows flag if user toggled it externally in Windows Task Manager
        if guard.settings.start_with_windows && !startup::is_startup_enabled() {
            let _ = startup::set_startup_enabled(true);
        }
        guard.clone()
    };
    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    Ok(build_state_payload(cfg, hotkey_errors, None))
}

#[tauri::command]
pub fn play_sound(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let (file_path, volume, display_text, animation_type, overlay_enabled) = {
        let cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        let sound = cfg
            .sounds
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| "Sound not found.".to_string())?;
        (
            sound.file_path.clone(),
            sound.volume,
            sound.display_text(),
            sound.animation_type.clone(),
            cfg.settings.desktop_overlay_enabled,
        )
    };

    state.audio.play(file_path, volume)?;
    let _ = app.emit("sound-played", serde_json::json!({ "id": id }));
    if overlay_enabled && animation_type != AnimationType::None {
        let _ = app.emit(
            "overlay-play",
            serde_json::json!({
                "id": id,
                "text": display_text,
                "animationType": animation_type,
            }),
        );
    }
    Ok(())
}

#[tauri::command]
pub fn preview_sound_file(
    app: AppHandle,
    state: State<'_, AppState>,
    file_path: String,
    volume: f32,
    preview_text: Option<String>,
    animation_type: Option<AnimationType>,
) -> Result<(), String> {
    state.audio.play(file_path, volume)?;
    let overlay_enabled = state
        .config
        .lock()
        .map(|c| c.settings.desktop_overlay_enabled)
        .unwrap_or(true);
    let anim = animation_type.unwrap_or(AnimationType::None);
    if overlay_enabled && anim != AnimationType::None {
        if let Some(text) = preview_text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            let _ = app.emit(
                "overlay-play",
                serde_json::json!({
                    "id": "preview",
                    "text": text,
                    "animationType": anim,
                }),
            );
        }
    }
    Ok(())
}

#[tauri::command]
pub fn stop_all_sounds(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.audio.stop_all();
    let _ = app.emit("sounds-stopped", ());
    let _ = app.emit("overlay-clear", ());
    Ok(())
}

#[tauri::command]
pub fn validate_audio_path(state: State<'_, AppState>, file_path: String) -> Result<(), String> {
    state.audio.validate_file(file_path)
}

#[tauri::command]
pub fn check_shortcut_conflict(
    state: State<'_, AppState>,
    shortcut: Shortcut,
    exclude_sound_id: Option<String>,
    is_stop_all: bool,
) -> Result<Option<String>, String> {
    let cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
    Ok(validate_shortcut_conflict(
        &state,
        &cfg,
        &shortcut,
        exclude_sound_id.as_deref(),
        is_stop_all,
        true,
    ))
}

#[tauri::command]
pub fn set_recording_mode(state: State<'_, AppState>, recording: bool) -> Result<(), String> {
    state.hotkeys.set_suspended(recording);
    Ok(())
}

#[tauri::command]
pub fn add_sound(
    state: State<'_, AppState>,
    payload: AddSoundPayload,
) -> Result<AppStatePayload, String> {
    let trimmed_name = payload.name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err("Sound name is required.".to_string());
    }

    let normalized_shortcut = payload.shortcut.map(|s| s.normalized());

    // Ensure hotkeys aren't suspended when saving
    state.hotkeys.set_suspended(false);

    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;

        if let Some(ref sc) = normalized_shortcut {
            if let Some(conflict) =
                validate_shortcut_conflict(&state, &cfg, sc, None, false, true)
            {
                return Err(conflict);
            }
        }

        let sounds_dir = Path::new(&cfg.settings.sounds_dir);
        let (dest_path, is_managed) =
            import_sound_file(Path::new(&payload.file_path), sounds_dir, &state.audio)?;

        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let new_sound = SoundItem {
            id: Uuid::new_v4().to_string(),
            name: trimmed_name,
            sound_text: normalize_sound_text(payload.sound_text),
            animation_type: payload.animation_type,
            file_path: dest_path.to_string_lossy().to_string(),
            volume: payload.volume.clamp(0.0, 1.0),
            shortcut: normalized_shortcut,
            is_managed,
            created_at,
        };

        cfg.sounds.push(new_sound);
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn update_sound(
    state: State<'_, AppState>,
    payload: UpdateSoundPayload,
) -> Result<AppStatePayload, String> {
    let trimmed_name = payload.name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err("Sound name is required.".to_string());
    }

    let normalized_shortcut = payload.shortcut.map(|s| s.normalized());
    state.hotkeys.set_suspended(false);

    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;

        if let Some(ref sc) = normalized_shortcut {
            if let Some(conflict) = validate_shortcut_conflict(
                &state,
                &cfg,
                sc,
                Some(&payload.id),
                false,
                true,
            ) {
                return Err(conflict);
            }
        }

        let idx = cfg
            .sounds
            .iter()
            .position(|s| s.id == payload.id)
            .ok_or_else(|| "Sound not found.".to_string())?;

        let old_sound = cfg.sounds[idx].clone();
        let sounds_dir = Path::new(&cfg.settings.sounds_dir).to_path_buf();

        let (final_path, is_managed) = if payload.file_path != old_sound.file_path {
            let (imported, managed) =
                import_sound_file(Path::new(&payload.file_path), &sounds_dir, &state.audio)?;
            state.audio.invalidate_cache(old_sound.file_path.clone());
            (imported.to_string_lossy().to_string(), managed)
        } else {
            (old_sound.file_path.clone(), old_sound.is_managed)
        };

        cfg.sounds[idx].name = trimmed_name;
        cfg.sounds[idx].sound_text = normalize_sound_text(payload.sound_text);
        cfg.sounds[idx].animation_type = payload.animation_type;
        cfg.sounds[idx].file_path = final_path.clone();
        cfg.sounds[idx].volume = payload.volume.clamp(0.0, 1.0);
        cfg.sounds[idx].shortcut = normalized_shortcut;
        cfg.sounds[idx].is_managed = is_managed;

        if final_path != old_sound.file_path {
            let remaining = cfg.sounds.clone();
            cleanup_managed_file_if_unused(&old_sound, &remaining, &sounds_dir);
        }

        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn delete_sound(
    state: State<'_, AppState>,
    id: String,
) -> Result<AppStatePayload, String> {
    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        let idx = cfg
            .sounds
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| "Sound not found.".to_string())?;

        let removed = cfg.sounds.remove(idx);
        state.audio.invalidate_cache(removed.file_path.clone());
        let sounds_dir = Path::new(&cfg.settings.sounds_dir).to_path_buf();
        cleanup_managed_file_if_unused(&removed, &cfg.sounds, &sounds_dir);
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    new_settings: AppSettings,
    migrate_sounds: Option<bool>,
) -> Result<AppStatePayload, String> {
    state.hotkeys.set_suspended(false);

    let mut clean_settings = new_settings;
    clean_settings.default_volume = clean_settings.default_volume.clamp(0.0, 1.0);
    if clean_settings.sounds_dir.trim().is_empty() {
        clean_settings.sounds_dir = default_sounds_dir().to_string_lossy().to_string();
    }
    if let Some(ref mut sc) = clean_settings.stop_all_shortcut {
        sc.normalize();
    }

    let (cfg_snapshot, migration_res) = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;

        if let Some(ref stop_sc) = clean_settings.stop_all_shortcut {
            if let Some(conflict) =
                validate_shortcut_conflict(&state, &cfg, stop_sc, None, true, true)
            {
                return Err(conflict);
            }
        }

        if clean_settings.start_with_windows != cfg.settings.start_with_windows {
            startup::set_startup_enabled(clean_settings.start_with_windows)?;
        }

        let new_dir = Path::new(&clean_settings.sounds_dir).to_path_buf();
        ensure_dir_exists(&new_dir)?;

        let old_dir = Path::new(&cfg.settings.sounds_dir).to_path_buf();
        let mut migration_res = None;
        if old_dir != new_dir && migrate_sounds == Some(true) {
            migration_res = Some(migrate_sounds_directory(
                &mut cfg.sounds,
                &old_dir,
                &new_dir,
                true,
                &state.audio,
            )?);
        }

        cfg.settings = clean_settings;
        save_config(&cfg)?;
        (cfg.clone(), migration_res)
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, migration_res))
}

#[tauri::command]
pub fn restore_default_settings(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppStatePayload, String> {
    state.hotkeys.set_suspended(false);

    let (cfg_snapshot, migration_res) = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;

        if cfg.settings.start_with_windows {
            startup::set_startup_enabled(false)?;
        }

        let old_dir = Path::new(&cfg.settings.sounds_dir).to_path_buf();
        let defaults = AppSettings::default();
        let default_dir = Path::new(&defaults.sounds_dir).to_path_buf();
        ensure_dir_exists(&default_dir)?;

        let mut migration_res = None;
        if old_dir != default_dir {
            migration_res = Some(migrate_sounds_directory(
                &mut cfg.sounds,
                &old_dir,
                &default_dir,
                true,
                &state.audio,
            )?);
        }

        cfg.settings = defaults;
        save_config(&cfg)?;
        (cfg.clone(), migration_res)
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, migration_res))
}

#[tauri::command]
pub fn toggle_global_shortcuts(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppStatePayload, String> {
    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        cfg.settings.global_shortcuts_enabled = !cfg.settings.global_shortcuts_enabled;
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn open_sounds_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = {
        let cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        cfg.settings.sounds_dir.clone()
    };
    let path = Path::new(&dir);
    ensure_dir_exists(path)?;

    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_system_resources() -> Result<SystemResources, String> {
    read_system_resources()
}

#[tauri::command]
pub fn add_trigger(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: AddTriggerPayload,
) -> Result<AppStatePayload, String> {
    let sys_res = read_system_resources().ok();
    let trigger = ResourceTrigger {
        id: Uuid::new_v4().to_string(),
        name: payload.name.trim().to_string(),
        enabled: payload.enabled,
        metric: payload.metric,
        threshold: payload.threshold,
        sound_id: payload.sound_id,
        interval_seconds: payload.interval_seconds,
    };
    validate_trigger_fields(&trigger, sys_res.as_ref())?;

    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        if !cfg.sounds.iter().any(|s| s.id == trigger.sound_id) {
            return Err("Selected sound does not exist.".to_string());
        }
        cfg.triggers.push(trigger);
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn update_trigger(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: UpdateTriggerPayload,
) -> Result<AppStatePayload, String> {
    let sys_res = read_system_resources().ok();
    let updated = ResourceTrigger {
        id: payload.id.clone(),
        name: payload.name.trim().to_string(),
        enabled: payload.enabled,
        metric: payload.metric,
        threshold: payload.threshold,
        sound_id: payload.sound_id,
        interval_seconds: payload.interval_seconds,
    };
    validate_trigger_fields(&updated, sys_res.as_ref())?;

    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        if !cfg.sounds.iter().any(|s| s.id == updated.sound_id) {
            return Err("Selected sound does not exist.".to_string());
        }
        let idx = cfg
            .triggers
            .iter()
            .position(|t| t.id == payload.id)
            .ok_or_else(|| "Trigger not found.".to_string())?;
        cfg.triggers[idx] = updated;
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn delete_trigger(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<AppStatePayload, String> {
    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        let idx = cfg
            .triggers
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| "Trigger not found.".to_string())?;
        cfg.triggers.remove(idx);
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn toggle_trigger(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<AppStatePayload, String> {
    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        let trigger = cfg
            .triggers
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| "Trigger not found.".to_string())?;
        trigger.enabled = !trigger.enabled;
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}

#[tauri::command]
pub fn toggle_triggers_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppStatePayload, String> {
    let cfg_snapshot = {
        let mut cfg = state.config.lock().map_err(|_| "State lock failed".to_string())?;
        cfg.settings.triggers_enabled = !cfg.settings.triggers_enabled;
        save_config(&cfg)?;
        cfg.clone()
    };

    let hotkey_errors = sync_hotkeys_and_tray(&state);
    sync_triggers_and_tray(&state);
    if !cfg_snapshot.settings.desktop_overlay_enabled {
        let _ = app.emit("overlay-clear", ());
    }
    let _ = app.emit("config-updated", ());
    Ok(build_state_payload(cfg_snapshot, hotkey_errors, None))
}
