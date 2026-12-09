import React, { useEffect, useState } from "react";
import { Keyboard, X } from "lucide-react";
import { api } from "../api/tauri";
import { formatShortcut, Shortcut } from "../types";

interface ShortcutRecorderProps {
  value: Shortcut | null;
  onChange: (shortcut: Shortcut | null) => void;
  excludeSoundId?: string | null;
  isStopAll?: boolean;
  onConflictChange?: (conflict: string | null) => void;
}

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
]);

function mapKeyboardEventToKey(e: KeyboardEvent): string | null {
  const code = e.code;
  if (MODIFIER_CODES.has(code)) return null;

  if (code.startsWith("Key") && code.length === 4) {
    return code.slice(3).toUpperCase();
  }
  if (code.startsWith("Digit") && code.length === 6) {
    return code.slice(5);
  }
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) {
    return code;
  }
  if (/^Numpad[0-9]$/.test(code)) {
    return code.toUpperCase();
  }

  const codeMap: Record<string, string> = {
    Space: "SPACE",
    Enter: "ENTER",
    NumpadEnter: "ENTER",
    Tab: "TAB",
    Backspace: "BACKSPACE",
    Delete: "DELETE",
    Insert: "INSERT",
    Home: "HOME",
    End: "END",
    PageUp: "PAGEUP",
    PageDown: "PAGEDOWN",
    ArrowUp: "UP",
    ArrowDown: "DOWN",
    ArrowLeft: "LEFT",
    ArrowRight: "RIGHT",
    NumpadAdd: "NUMPAD+",
    NumpadSubtract: "NUMPAD-",
    NumpadMultiply: "NUMPAD*",
    NumpadDivide: "NUMPADDIVIDE",
    NumpadDecimal: "NUMPAD.",
    Minus: "-",
    Equal: "=",
    BracketLeft: "[",
    BracketRight: "]",
    Backslash: "\\",
    Semicolon: ";",
    Quote: "'",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Backquote: "`",
    CapsLock: "CAPSLOCK",
    Pause: "PAUSE",
    PrintScreen: "PRINTSCREEN",
    ScrollLock: "SCROLLLOCK",
  };

  if (codeMap[code]) return codeMap[code];

  const k = e.key.toUpperCase();
  if (/^[A-Z0-9]$/.test(k)) return k;
  return null;
}

export const ShortcutRecorder: React.FC<ShortcutRecorderProps> = ({
  value,
  onChange,
  excludeSoundId = null,
  isStopAll = false,
  onConflictChange,
}) => {
  const [recording, setRecording] = useState(false);
  const [conflict, setConflict] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);

  const validateShortcut = async (candidate: Shortcut | null) => {
    if (!candidate) {
      setConflict(null);
      onConflictChange?.(null);
      return;
    }
    setChecking(true);
    try {
      const err = await api.checkShortcutConflict(
        candidate,
        excludeSoundId,
        isStopAll
      );
      setConflict(err);
      onConflictChange?.(err);
    } catch (e) {
      const msg = typeof e === "string" ? e : "Could not validate shortcut.";
      setConflict(msg);
      onConflictChange?.(msg);
    } finally {
      setChecking(false);
    }
  };

  useEffect(() => {
    if (!recording) return;

    api.setRecordingMode(true).catch(() => {});

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.code === "Escape" && !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey) {
        setRecording(false);
        return;
      }

      const mappedKey = mapKeyboardEventToKey(e);
      if (!mappedKey) return;

      const next: Shortcut = {
        ctrl: e.ctrlKey,
        shift: e.shiftKey,
        alt: e.altKey,
        win: e.metaKey,
        key: mappedKey,
      };

      setRecording(false);
      onChange(next);
      void validateShortcut(next);
    };

    window.addEventListener("keydown", handleKeyDown, true);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      api.setRecordingMode(false).catch(() => {});
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [recording]);

  useEffect(() => {
    if (!value) {
      setConflict(null);
      onConflictChange?.(null);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  const toggleModifier = (mod: "ctrl" | "shift" | "alt" | "win") => {
    if (!value) return;
    const next: Shortcut = {
      ...value,
      [mod]: !value[mod],
    };
    onChange(next);
    void validateShortcut(next);
  };

  const handleClear = () => {
    setRecording(false);
    setConflict(null);
    onConflictChange?.(null);
    onChange(null);
  };

  return (
    <div className={`recorder-box ${recording ? "recording" : ""}`}>
      <div className="recorder-top">
        <div className={`recorder-display ${!value && !recording ? "placeholder" : ""}`}>
          {recording
            ? "Press key combination... (Esc to cancel)"
            : value
            ? formatShortcut(value)
            : "No shortcut assigned"}
        </div>

        <div className="recorder-actions">
          <button
            type="button"
            className={`btn ${recording ? "btn-primary" : ""}`}
            style={{ padding: "6px 12px", fontSize: "12.5px" }}
            onClick={() => setRecording((r) => !r)}
          >
            <Keyboard size={14} />
            {recording ? "Listening..." : value ? "Re-record" : "Record"}
          </button>

          {value && (
            <button
              type="button"
              className="btn btn-ghost btn-icon"
              title="Clear shortcut"
              onClick={handleClear}
              style={{ width: 30, height: 30 }}
            >
              <X size={14} />
            </button>
          )}
        </div>
      </div>

      {value && !recording && (
        <div className="modifier-chips">
          {(["ctrl", "shift", "alt", "win"] as const).map((mod) => (
            <button
              key={mod}
              type="button"
              className={`chip-toggle ${value[mod] ? "active" : ""}`}
              onClick={() => toggleModifier(mod)}
            >
              {mod.toUpperCase()}
            </button>
          ))}
        </div>
      )}

      {recording ? (
        <span className="hint-text">
          Tip: Combine CTRL, SHIFT, ALT, or WIN with any key (e.g. SHIFT + F).
        </span>
      ) : checking ? (
        <span className="hint-text">Checking shortcut availability...</span>
      ) : conflict ? (
        <span className="hint-text error">{conflict}</span>
      ) : value ? (
        <span className="hint-text ok">Shortcut available and ready.</span>
      ) : (
        <span className="hint-text">Optional. Click Record to bind a global hotkey.</span>
      )}
    </div>
  );
};
