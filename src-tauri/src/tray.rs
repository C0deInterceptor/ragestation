use crate::audio::AudioEngine;
use crate::config::{save_config, AppConfig};
use crate::shortcuts::{HotkeyAction, HotkeyBinding, HotkeyError, HotkeyManager};
use crate::triggers::TriggerManager;
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub audio: AudioEngine,
    pub hotkeys: HotkeyManager,
    pub triggers: TriggerManager,
    pub toggle_shortcuts_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pub toggle_triggers_item: Mutex<Option<CheckMenuItem<Wry>>>,
}

pub fn build_bindings_from_config(cfg: &AppConfig) -> Vec<HotkeyBinding> {
    let mut bindings = Vec::new();
    for sound in &cfg.sounds {
        if let Some(ref sc) = sound.shortcut {
            bindings.push(HotkeyBinding {
                action: HotkeyAction::PlaySound(sound.id.clone()),
                label: sound.name.clone(),
                shortcut: sc.clone(),
            });
        }
    }
    if let Some(ref stop_sc) = cfg.settings.stop_all_shortcut {
        bindings.push(HotkeyBinding {
            action: HotkeyAction::StopAll,
            label: "Stop all sounds".to_string(),
            shortcut: stop_sc.clone(),
        });
    }
    bindings
}

pub fn sync_hotkeys_and_tray(state: &AppState) -> Vec<HotkeyError> {
    let (enabled, bindings) = {
        let cfg = state.config.lock().expect("config mutex poisoned");
        (
            cfg.settings.global_shortcuts_enabled,
            build_bindings_from_config(&cfg),
        )
    };

    if let Ok(guard) = state.toggle_shortcuts_item.lock() {
        if let Some(ref item) = *guard {
            let _ = item.set_checked(enabled);
        }
    }

    state.hotkeys.sync_bindings(enabled, bindings)
}

pub fn sync_triggers_and_tray(state: &AppState) {
    let cfg_snapshot = {
        let cfg = state.config.lock().expect("config mutex poisoned");
        cfg.clone()
    };

    if let Ok(guard) = state.toggle_triggers_item.lock() {
        if let Some(ref item) = *guard {
            let _ = item.set_checked(cfg_snapshot.settings.triggers_enabled);
        }
    }

    state.triggers.sync_from_config(&cfg_snapshot);
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    let (initial_shortcuts_enabled, initial_triggers_enabled) = {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().expect("config mutex poisoned");
        (
            cfg.settings.global_shortcuts_enabled,
            cfg.settings.triggers_enabled,
        )
    };

    let open_item = MenuItem::with_id(app, "open", "Open RageStation", true, None::<&str>)
        .map_err(|e| format!("Failed to create tray menu item: {e}"))?;
    let stop_item = MenuItem::with_id(app, "stop_all", "Stop all sounds", true, None::<&str>)
        .map_err(|e| format!("Failed to create tray menu item: {e}"))?;
    let toggle_item = CheckMenuItem::with_id(
        app,
        "toggle_shortcuts",
        "Enable global shortcuts",
        true,
        initial_shortcuts_enabled,
        None::<&str>,
    )
    .map_err(|e| format!("Failed to create tray check item: {e}"))?;
    let toggle_triggers_item = CheckMenuItem::with_id(
        app,
        "toggle_triggers",
        "Enable resource triggers",
        true,
        initial_triggers_enabled,
        None::<&str>,
    )
    .map_err(|e| format!("Failed to create tray check item: {e}"))?;
    let separator = PredefinedMenuItem::separator(app)
        .map_err(|e| format!("Failed to create tray separator: {e}"))?;
    let exit_item = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)
        .map_err(|e| format!("Failed to create tray menu item: {e}"))?;

    {
        let state = app.state::<AppState>();
        let mut guard = state
            .toggle_shortcuts_item
            .lock()
            .expect("tray item mutex poisoned");
        *guard = Some(toggle_item.clone());
        let mut tguard = state
            .toggle_triggers_item
            .lock()
            .expect("tray trigger item mutex poisoned");
        *tguard = Some(toggle_triggers_item.clone());
    }

    let menu = Menu::with_items(
        app,
        &[
            &open_item,
            &stop_item,
            &toggle_item,
            &toggle_triggers_item,
            &separator,
            &exit_item,
        ],
    )
    .map_err(|e| format!("Failed to build tray menu: {e}"))?;

    let builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("RageStation — Soundboard")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                show_main_window(app);
            }
            "stop_all" => {
                let state = app.state::<AppState>();
                state.audio.stop_all();
                let _ = app.emit("sounds-stopped", ());
                let _ = app.emit("overlay-clear", ());
            }
            "toggle_shortcuts" => {
                let state = app.state::<AppState>();
                {
                    let mut cfg = state.config.lock().expect("config mutex poisoned");
                    cfg.settings.global_shortcuts_enabled = !cfg.settings.global_shortcuts_enabled;
                    let _ = save_config(&cfg);
                }
                let _ = sync_hotkeys_and_tray(&state);
                let _ = app.emit("config-updated", ());
            }
            "toggle_triggers" => {
                let state = app.state::<AppState>();
                {
                    let mut cfg = state.config.lock().expect("config mutex poisoned");
                    cfg.settings.triggers_enabled = !cfg.settings.triggers_enabled;
                    let _ = save_config(&cfg);
                }
                sync_triggers_and_tray(&state);
                let _ = app.emit("config-updated", ());
            }
            "exit" => {
                let state = app.state::<AppState>();
                state.triggers.shutdown();
                state.hotkeys.shutdown();
                state.audio.shutdown();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            } else if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    let builder = builder.icon(tauri::include_image!("icons/32x32.png"));

    builder
        .build(app)
        .map_err(|e| format!("Failed to build system tray icon: {e}"))?;

    Ok(())
}
