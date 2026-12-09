mod audio;
mod commands;
mod config;
mod shortcuts;
mod sounds;
mod startup;
mod tray;
mod triggers;

use audio::AudioEngine;
use config::{load_config, AnimationType};
use shortcuts::{HotkeyAction, HotkeyManager};
use std::sync::Mutex;
use tauri::{Emitter, Manager, WindowEvent};
use tray::{
    setup_tray, show_main_window, sync_hotkeys_and_tray, sync_triggers_and_tray, AppState,
};
use triggers::TriggerManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let is_first_run = !config::config_file_path().exists();
    let initial_config = load_config();
    let start_hidden = !is_first_run && initial_config.settings.start_minimized;

    let audio = AudioEngine::new();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let hotkeys = HotkeyManager::new(move |action| {
                let state = app_handle.state::<AppState>();
                match action {
                    HotkeyAction::PlaySound(sound_id) => {
                        let lookup = {
                            let cfg = state.config.lock().ok();
                            cfg.and_then(|c| {
                                c.sounds.iter().find(|s| s.id == sound_id).map(|s| {
                                    (
                                        s.file_path.clone(),
                                        s.volume,
                                        s.name.clone(),
                                        s.display_text(),
                                        s.animation_type.clone(),
                                        c.settings.desktop_overlay_enabled,
                                    )
                                })
                            })
                        };
                        if let Some((
                            path,
                            volume,
                            name,
                            display_text,
                            animation_type,
                            overlay_enabled,
                        )) = lookup
                        {
                            match state.audio.play(path, volume) {
                                Ok(()) => {
                                    let _ = app_handle.emit(
                                        "sound-played",
                                        serde_json::json!({ "id": sound_id }),
                                    );
                                    if overlay_enabled && animation_type != AnimationType::None {
                                        let _ = app_handle.emit(
                                            "overlay-play",
                                            serde_json::json!({
                                                "id": sound_id,
                                                "text": display_text,
                                                "animationType": animation_type,
                                            }),
                                        );
                                    }
                                }
                                Err(err) => {
                                    let _ = app_handle.emit(
                                        "playback-error",
                                        serde_json::json!({
                                            "id": sound_id,
                                            "name": name,
                                            "error": err,
                                        }),
                                    );
                                }
                            }
                        }
                    }
                    HotkeyAction::StopAll => {
                        state.audio.stop_all();
                        let _ = app_handle.emit("sounds-stopped", ());
                        let _ = app_handle.emit("overlay-clear", ());
                    }
                }
            });

            let trigger_app = app.handle().clone();
            let triggers = TriggerManager::new(move |resolved, value| {
                let state = trigger_app.state::<AppState>();
                match state
                    .audio
                    .play(resolved.file_path.clone(), resolved.volume)
                {
                    Ok(()) => {
                        let _ = trigger_app.emit(
                            "sound-played",
                            serde_json::json!({ "id": resolved.sound_id }),
                        );
                        let overlay_enabled = state
                            .config
                            .lock()
                            .map(|c| c.settings.desktop_overlay_enabled)
                            .unwrap_or(true);
                        if overlay_enabled && resolved.animation_type != AnimationType::None {
                            let _ = trigger_app.emit(
                                "overlay-play",
                                serde_json::json!({
                                    "id": resolved.sound_id,
                                    "text": resolved.sound_text,
                                    "animationType": resolved.animation_type,
                                }),
                            );
                        }
                        let _ = trigger_app.emit(
                            "trigger-fired",
                            serde_json::json!({
                                "id": resolved.id,
                                "soundId": resolved.sound_id,
                                "value": value,
                            }),
                        );
                    }
                    Err(err) => {
                        let _ = trigger_app.emit(
                            "playback-error",
                            serde_json::json!({
                                "id": resolved.sound_id,
                                "name": resolved.sound_name,
                                "error": err,
                            }),
                        );
                    }
                }
            });

            let state = AppState {
                config: Mutex::new(initial_config),
                audio,
                hotkeys,
                triggers,
                toggle_shortcuts_item: Mutex::new(None),
                toggle_triggers_item: Mutex::new(None),
            };

            app.manage(state);

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_icon(tauri::include_image!("icons/128x128.png"));
            }

            setup_overlay_window(app.handle());

            if let Err(err) = setup_tray(app.handle()) {
                eprintln!("Tray setup warning: {err}");
            }

            {
                let state = app.state::<AppState>();
                let errs = sync_hotkeys_and_tray(&state);
                for err in errs {
                    eprintln!(
                        "Hotkey registration warning ({} - {}): {}",
                        err.label, err.shortcut, err.reason
                    );
                }
                sync_triggers_and_tray(&state);
            }

            if !start_hidden {
                show_main_window(app.handle());
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::play_sound,
            commands::preview_sound_file,
            commands::stop_all_sounds,
            commands::validate_audio_path,
            commands::check_shortcut_conflict,
            commands::set_recording_mode,
            commands::add_sound,
            commands::update_sound,
            commands::delete_sound,
            commands::update_settings,
            commands::restore_default_settings,
            commands::toggle_global_shortcuts,
            commands::open_sounds_folder,
            commands::get_system_resources,
            commands::add_trigger,
            commands::update_trigger,
            commands::delete_trigger,
            commands::toggle_trigger,
            commands::toggle_triggers_enabled,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RageStation")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                let state = app_handle.state::<AppState>();
                state.triggers.shutdown();
                state.hotkeys.shutdown();
                state.audio.shutdown();
            }
        });
}

fn setup_overlay_window(app: &tauri::AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return;
    };

    let _ = overlay.set_focusable(false);
    let _ = overlay.set_ignore_cursor_events(true);

    if let Ok(Some(monitor)) = overlay.primary_monitor() {
        let pos = monitor.position();
        let size = monitor.size();
        let _ = overlay.set_size(tauri::PhysicalSize::new(size.width, size.height));
        let _ = overlay.set_position(tauri::PhysicalPosition::new(pos.x, pos.y));
    }

    #[cfg(windows)]
    if let Ok(hwnd) = overlay.hwnd() {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd.0 as _,
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
            );
        }
        return;
    }

    let _ = overlay.show();
}
