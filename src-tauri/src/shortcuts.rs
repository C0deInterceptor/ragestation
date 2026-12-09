use crate::config::Shortcut;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::thread;

#[derive(Debug, Clone)]
pub enum HotkeyAction {
    PlaySound(String),
    StopAll,
}

#[derive(Debug, Clone)]
pub struct HotkeyBinding {
    pub action: HotkeyAction,
    pub label: String,
    pub shortcut: Shortcut,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyError {
    pub label: String,
    pub shortcut: String,
    pub reason: String,
}

enum HotkeyControl {
    Sync {
        enabled: bool,
        bindings: Vec<HotkeyBinding>,
        reply: Sender<Vec<HotkeyError>>,
    },
    SetSuspended {
        suspended: bool,
        reply: Sender<()>,
    },
    Probe {
        shortcut: Shortcut,
        reply: Sender<Result<(), String>>,
    },
    Shutdown {
        reply: Sender<()>,
    },
}

#[derive(Clone)]
pub struct HotkeyManager {
    tx: Sender<HotkeyControl>,
    #[cfg(windows)]
    thread_id: u32,
}

impl HotkeyManager {
    pub fn new<F>(on_trigger: F) -> Self
    where
        F: Fn(HotkeyAction) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel::<HotkeyControl>();
        let (tid_tx, tid_rx) = mpsc::channel::<u32>();

        // Dispatch triggers on a separate thread so the Win32 message loop never stalls.
        let (trigger_tx, trigger_rx) = mpsc::channel::<HotkeyAction>();
        thread::Builder::new()
            .name("rage-hotkey-dispatch".to_string())
            .spawn(move || {
                while let Ok(action) = trigger_rx.recv() {
                    on_trigger(action);
                }
            })
            .expect("Failed to spawn hotkey dispatch thread");

        #[cfg(windows)]
        {
            thread::Builder::new()
                .name("rage-hotkeys".to_string())
                .spawn(move || {
                    win32_loop(rx, tid_tx, trigger_tx);
                })
                .expect("Failed to spawn hotkey thread");

            let thread_id = tid_rx.recv().unwrap_or(0);
            Self { tx, thread_id }
        }

        #[cfg(not(windows))]
        {
            let _ = (rx, tid_tx, trigger_tx, tid_rx);
            Self { tx }
        }
    }

    fn wake(&self) {
        #[cfg(windows)]
        if self.thread_id != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    self.thread_id,
                    WM_WAKEUP,
                    0,
                    0,
                );
            }
        }
    }

    pub fn sync_bindings(
        &self,
        enabled: bool,
        bindings: Vec<HotkeyBinding>,
    ) -> Vec<HotkeyError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .tx
            .send(HotkeyControl::Sync {
                enabled,
                bindings,
                reply: reply_tx,
            })
            .is_ok()
        {
            self.wake();
            return reply_rx.recv().unwrap_or_default();
        }
        Vec::new()
    }

    pub fn set_suspended(&self, suspended: bool) {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .tx
            .send(HotkeyControl::SetSuspended {
                suspended,
                reply: reply_tx,
            })
            .is_ok()
        {
            self.wake();
            let _ = reply_rx.recv();
        }
    }

    pub fn probe_os_shortcut(&self, shortcut: Shortcut) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .tx
            .send(HotkeyControl::Probe {
                shortcut,
                reply: reply_tx,
            })
            .is_ok()
        {
            self.wake();
            return reply_rx
                .recv()
                .unwrap_or_else(|_| Err("Hotkey manager unavailable.".to_string()));
        }
        Err("Hotkey manager unavailable.".to_string())
    }

    pub fn shutdown(&self) {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .tx
            .send(HotkeyControl::Shutdown { reply: reply_tx })
            .is_ok()
        {
            self.wake();
            let _ = reply_rx.recv();
        }
    }
}

#[cfg(windows)]
const WM_WAKEUP: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;

#[cfg(windows)]
fn win32_loop(
    rx: mpsc::Receiver<HotkeyControl>,
    tid_tx: Sender<u32>,
    trigger_tx: Sender<HotkeyAction>,
) {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY, WM_QUIT,
    };

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        // Force creation of the thread's Windows message queue before publishing thread_id.
        PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
        let tid = GetCurrentThreadId();
        let _ = tid_tx.send(tid);

        let mut enabled = true;
        let mut suspended = false;
        let mut desired_bindings: Vec<HotkeyBinding> = Vec::new();
        let mut registered: HashMap<i32, HotkeyAction> = HashMap::new();

        let apply_registrations =
            |enabled: bool,
             suspended: bool,
             bindings: &[HotkeyBinding],
             registered: &mut HashMap<i32, HotkeyAction>|
             -> Vec<HotkeyError> {
                for id in registered.keys().copied().collect::<Vec<_>>() {
                    UnregisterHotKey(null_mut(), id);
                }
                registered.clear();

                let mut errors = Vec::new();
                if !enabled || suspended {
                    return errors;
                }

                for (idx, binding) in bindings.iter().enumerate() {
                    let id = (idx as i32) + 1;
                    match shortcut_to_win32(&binding.shortcut) {
                        Ok((mods, vk)) => {
                            let ok = RegisterHotKey(null_mut(), id, mods, vk);
                            if ok != 0 {
                                registered.insert(id, binding.action.clone());
                            } else {
                                errors.push(HotkeyError {
                                    label: binding.label.clone(),
                                    shortcut: binding.shortcut.display(),
                                    reason: "Already registered by Windows or another application."
                                        .to_string(),
                                });
                            }
                        }
                        Err(reason) => {
                            errors.push(HotkeyError {
                                label: binding.label.clone(),
                                shortcut: binding.shortcut.display(),
                                reason,
                            });
                        }
                    }
                }
                errors
            };

        loop {
            let ret = GetMessageW(&mut msg, null_mut(), 0, 0);
            if ret <= 0 || msg.message == WM_QUIT {
                break;
            }

            if msg.message == WM_HOTKEY {
                let id = msg.wParam as i32;
                if let Some(action) = registered.get(&id) {
                    let _ = trigger_tx.send(action.clone());
                }
            }

            let mut should_exit = false;
            while let Ok(ctrl) = rx.try_recv() {
                match ctrl {
                    HotkeyControl::Sync {
                        enabled: new_enabled,
                        bindings,
                        reply,
                    } => {
                        enabled = new_enabled;
                        desired_bindings = bindings;
                        let errs =
                            apply_registrations(enabled, suspended, &desired_bindings, &mut registered);
                        let _ = reply.send(errs);
                    }
                    HotkeyControl::SetSuspended {
                        suspended: new_suspended,
                        reply,
                    } => {
                        suspended = new_suspended;
                        let _ =
                            apply_registrations(enabled, suspended, &desired_bindings, &mut registered);
                        let _ = reply.send(());
                    }
                    HotkeyControl::Probe { shortcut, reply } => {
                        let res = match shortcut_to_win32(&shortcut) {
                            Ok((mods, vk)) => {
                                let probe_id = 99999;
                                let ok = RegisterHotKey(null_mut(), probe_id, mods, vk);
                                if ok != 0 {
                                    UnregisterHotKey(null_mut(), probe_id);
                                    Ok(())
                                } else {
                                    Err(format!(
                                        "Shortcut '{}' is already in use by Windows or another application.",
                                        shortcut.display()
                                    ))
                                }
                            }
                            Err(e) => Err(e),
                        };
                        let _ = reply.send(res);
                    }
                    HotkeyControl::Shutdown { reply } => {
                        for id in registered.keys().copied().collect::<Vec<_>>() {
                            UnregisterHotKey(null_mut(), id);
                        }
                        registered.clear();
                        let _ = reply.send(());
                        should_exit = true;
                        break;
                    }
                }
            }

            if should_exit {
                break;
            }
        }

        for id in registered.keys().copied().collect::<Vec<_>>() {
            UnregisterHotKey(null_mut(), id);
        }
    }
}

#[cfg(windows)]
pub fn shortcut_to_win32(shortcut: &Shortcut) -> Result<(u32, u32), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    };

    let mut mods: u32 = MOD_NOREPEAT;
    if shortcut.ctrl {
        mods |= MOD_CONTROL;
    }
    if shortcut.shift {
        mods |= MOD_SHIFT;
    }
    if shortcut.alt {
        mods |= MOD_ALT;
    }
    if shortcut.win {
        mods |= MOD_WIN;
    }

    let key_upper = shortcut.key.trim().to_uppercase();
    let vk = key_name_to_vk(&key_upper)
        .ok_or_else(|| format!("Unsupported shortcut key: '{}'", shortcut.key))?;

    Ok((mods, vk))
}

pub fn key_name_to_vk(key: &str) -> Option<u32> {
    if key.len() == 1 {
        let ch = key.chars().next()?;
        if ch.is_ascii_alphabetic() {
            return Some(ch.to_ascii_uppercase() as u32);
        }
        if ch.is_ascii_digit() {
            return Some(ch as u32);
        }
    }

    match key {
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "F13" => Some(0x7C),
        "F14" => Some(0x7D),
        "F15" => Some(0x7E),
        "F16" => Some(0x7F),
        "F17" => Some(0x80),
        "F18" => Some(0x81),
        "F19" => Some(0x82),
        "F20" => Some(0x83),
        "F21" => Some(0x84),
        "F22" => Some(0x85),
        "F23" => Some(0x86),
        "F24" => Some(0x87),
        "SPACE" => Some(0x20),
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "BACKSPACE" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "INSERT" | "INS" => Some(0x2D),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "UP" | "ARROWUP" => Some(0x26),
        "DOWN" | "ARROWDOWN" => Some(0x28),
        "LEFT" | "ARROWLEFT" => Some(0x25),
        "RIGHT" | "ARROWRIGHT" => Some(0x27),
        "CAPSLOCK" => Some(0x14),
        "PAUSE" => Some(0x13),
        "PRINTSCREEN" => Some(0x2C),
        "SCROLLLOCK" => Some(0x91),
        "NUMPAD0" => Some(0x60),
        "NUMPAD1" => Some(0x61),
        "NUMPAD2" => Some(0x62),
        "NUMPAD3" => Some(0x63),
        "NUMPAD4" => Some(0x64),
        "NUMPAD5" => Some(0x65),
        "NUMPAD6" => Some(0x66),
        "NUMPAD7" => Some(0x67),
        "NUMPAD8" => Some(0x68),
        "NUMPAD9" => Some(0x69),
        "NUMPAD*" | "NUMPADMULTIPLY" => Some(0x6A),
        "NUMPAD+" | "NUMPADADD" => Some(0x6B),
        "NUMPAD-" | "NUMPADSUBTRACT" => Some(0x6D),
        "NUMPAD." | "NUMPADDECIMAL" => Some(0x6E),
        "NUMPAD/" | "NUMPADDIVIDE" => Some(0x6F),
        "-" | "MINUS" => Some(0xBD),
        "=" | "EQUAL" => Some(0xBB),
        "[" | "BRACKETLEFT" => Some(0xDB),
        "]" | "BRACKETRIGHT" => Some(0xDD),
        "\\" | "BACKSLASH" => Some(0xDC),
        ";" | "SEMICOLON" => Some(0xBA),
        "'" | "QUOTE" => Some(0xDE),
        "," | "COMMA" => Some(0xBC),
        "." | "PERIOD" => Some(0xBE),
        "/" | "SLASH" => Some(0xBF),
        "`" | "BACKQUOTE" => Some(0xC0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_shortcuts_correctly() {
        let sc = Shortcut {
            ctrl: true,
            shift: false,
            alt: true,
            win: false,
            key: "r".to_string(),
        };
        assert_eq!(sc.display(), "CTRL + ALT + r".replace("r", "R"));
        #[cfg(windows)]
        {
            let (mods, vk) = shortcut_to_win32(&sc).expect("valid shortcut");
            assert_ne!(mods & 0x0002, 0); // MOD_CONTROL
            assert_ne!(mods & 0x0001, 0); // MOD_ALT
            assert_ne!(mods & 0x4000, 0); // MOD_NOREPEAT
            assert_eq!(vk, b'R' as u32);
        }
    }

    #[test]
    fn win32_hotkey_manager_registers_and_probes() {
        let mgr = HotkeyManager::new(|_| {});
        let sc = Shortcut {
            ctrl: true,
            shift: true,
            alt: true,
            win: false,
            key: "F11".to_string(),
        };

        let errs = mgr.sync_bindings(
            true,
            vec![HotkeyBinding {
                action: HotkeyAction::StopAll,
                label: "Test".to_string(),
                shortcut: sc.clone(),
            }],
        );
        assert!(errs.is_empty(), "Expected clean registration, got: {:?}", errs);

        // Probing the same shortcut while registered should report in-use
        assert!(mgr.probe_os_shortcut(sc.clone()).is_err());

        // Suspending should unregister so probe succeeds
        mgr.set_suspended(true);
        assert!(mgr.probe_os_shortcut(sc.clone()).is_ok());

        // Resuming and shutting down should unregister cleanly
        mgr.set_suspended(false);
        mgr.shutdown();
    }
}
