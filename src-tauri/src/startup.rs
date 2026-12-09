#[cfg(windows)]
use winreg::enums::*;
#[cfg(windows)]
use winreg::RegKey;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "RageStation";

#[cfg(windows)]
pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    set_startup_enabled_in_subkey(RUN_SUBKEY, enabled)
}

#[cfg(windows)]
pub fn is_startup_enabled() -> bool {
    is_startup_enabled_in_subkey(RUN_SUBKEY)
}

#[cfg(windows)]
fn set_startup_enabled_in_subkey(subkey: &str, enabled: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(subkey)
        .map_err(|e| format!("Failed to open Windows Run registry key: {e}"))?;

    if enabled {
        let exe_path = std::env::current_exe()
            .map_err(|e| format!("Failed to determine executable path: {e}"))?;
        let command = format!("\"{}\" --autostart", exe_path.display());
        key.set_value(VALUE_NAME, &command)
            .map_err(|e| format!("Failed to register Windows startup entry: {e}"))?;
    } else {
        match key.delete_value(VALUE_NAME) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Failed to remove Windows startup entry: {e}")),
        }
    }

    Ok(())
}

#[cfg(windows)]
fn is_startup_enabled_in_subkey(subkey: &str) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(subkey) {
        let val: Result<String, _> = key.get_value(VALUE_NAME);
        return val.is_ok();
    }
    false
}

#[cfg(not(windows))]
pub fn set_startup_enabled(_enabled: bool) -> Result<(), String> {
    Err("Windows startup registration is only supported on Windows.".to_string())
}

#[cfg(not(windows))]
pub fn is_startup_enabled() -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn registry_startup_roundtrip_no_duplicates() {
        let test_subkey = r"Software\RageExeUnitTestRun";
        // Enable twice to ensure no duplicate / error
        set_startup_enabled_in_subkey(test_subkey, true).expect("enable startup");
        set_startup_enabled_in_subkey(test_subkey, true).expect("re-enable startup");
        assert!(is_startup_enabled_in_subkey(test_subkey));

        // Disable and verify cleanup
        set_startup_enabled_in_subkey(test_subkey, false).expect("disable startup");
        assert!(!is_startup_enabled_in_subkey(test_subkey));

        // Disabling again when already absent should succeed cleanly
        set_startup_enabled_in_subkey(test_subkey, false).expect("idempotent disable");

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(test_subkey);
    }
}
