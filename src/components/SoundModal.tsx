import React, { useEffect, useState } from "react";
import { FolderOpen, Play, Square, Volume2, X } from "lucide-react";
import { api } from "../api/tauri";
import {
  AnimationType,
  CONCRETE_ANIMATIONS,
  extractFileNameStem,
  Shortcut,
  SoundItem,
} from "../types";
import { ShortcutRecorder } from "./ShortcutRecorder";

interface SoundModalProps {
  open: boolean;
  initialSound: SoundItem | null;
  initialFilePath?: string | null;
  defaultVolume: number;
  onClose: () => void;
  onSave: (data: {
    id?: string;
    name: string;
    soundText: string | null;
    animationType: AnimationType;
    filePath: string;
    volume: number;
    shortcut: Shortcut | null;
  }) => Promise<void>;
}

export const SoundModal: React.FC<SoundModalProps> = ({
  open,
  initialSound,
  initialFilePath,
  defaultVolume,
  onClose,
  onSave,
}) => {
  const [name, setName] = useState("");
  const [soundText, setSoundText] = useState("");
  const [animationType, setAnimationType] = useState<AnimationType>("random");
  const [filePath, setFilePath] = useState("");
  const [volume, setVolume] = useState(defaultVolume);
  const [shortcut, setShortcut] = useState<Shortcut | null>(null);
  const [shortcutConflict, setShortcutConflict] = useState<string | null>(null);
  const [fileError, setFileError] = useState<string | null>(null);
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setSubmitError(null);
    setFileError(null);
    setShortcutConflict(null);
    setSaving(false);

    if (initialSound) {
      setName(initialSound.name);
      setSoundText(initialSound.soundText ?? "");
      setAnimationType(initialSound.animationType ?? "random");
      setFilePath(initialSound.filePath);
      setVolume(initialSound.volume);
      setShortcut(initialSound.shortcut);
    } else {
      const droppedPath = initialFilePath || "";
      setFilePath(droppedPath);
      setName(droppedPath ? extractFileNameStem(droppedPath) : "");
      setSoundText("");
      setAnimationType("random");
      setVolume(defaultVolume);
      setShortcut(null);
      if (droppedPath) {
        api.validateAudioPath(droppedPath).catch((e) => {
          setFileError(typeof e === "string" ? e : "Invalid audio file.");
        });
      }
    }
  }, [open, initialSound, initialFilePath, defaultVolume]);

  if (!open) return null;

  const isEdit = Boolean(initialSound);

  const handleBrowse = async () => {
    try {
      const picked = await api.pickAudioFile();
      if (!picked) return;
      setFilePath(picked);
      setFileError(null);
      setSubmitError(null);
      if (!name.trim()) {
        setName(extractFileNameStem(picked));
      }
      try {
        await api.validateAudioPath(picked);
      } catch (e) {
        setFileError(typeof e === "string" ? e : "Unsupported or invalid audio file.");
      }
    } catch (e) {
      setFileError(typeof e === "string" ? e : "Failed to open file dialog.");
    }
  };

  const handlePreview = async () => {
    if (!filePath) return;
    try {
      setSubmitError(null);
      const previewLabel = soundText.trim() || name.trim() || null;
      await api.previewSoundFile(filePath, volume, previewLabel, animationType);
    } catch (e) {
      setSubmitError(typeof e === "string" ? e : "Failed to play sound preview.");
    }
  };

  const handleStopPreview = async () => {
    await api.stopAllSounds().catch(() => { });
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setSubmitError("Please enter a sound name.");
      return;
    }
    if (!filePath.trim()) {
      setSubmitError("Please select an audio file.");
      return;
    }
    if (fileError) {
      setSubmitError(fileError);
      return;
    }
    if (shortcutConflict) {
      setSubmitError(shortcutConflict);
      return;
    }

    setSaving(true);
    setSubmitError(null);
    try {
      await onSave({
        id: initialSound?.id,
        name: name.trim(),
        soundText: soundText.trim() || null,
        animationType,
        filePath: filePath.trim(),
        volume,
        shortcut,
      });
      onClose();
    } catch (err) {
      setSubmitError(typeof err === "string" ? err : "Failed to save sound.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <h3>{isEdit ? "Edit Sound" : "Add New Sound"}</h3>
          <button type="button" className="btn btn-ghost btn-icon" onClick={onClose}>
            <X size={16} />
          </button>
        </div>

        <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", overflow: "hidden" }}>
          <div className="modal-body">
            {submitError && <div className="alert-banner alert-danger" style={{ marginBottom: 0 }}>{submitError}</div>}

            <div className="field">
              <label className="field-label" htmlFor="sound-name-input">
                Sound Name
              </label>
              <input
                id="sound-name-input"
                className="text-input"
                type="text"
                placeholder="e.g. FAAAAA, Vine Boom, Desk Slam"
                value={name}
                onChange={(e) => setName(e.target.value)}
                autoFocus
              />
            </div>

            <div className="field">
              <label className="field-label" htmlFor="sound-text-input">
                <span>Desktop Overlay Text (Optional)</span>
                <span style={{ fontWeight: 400, color: "var(--text-muted)" }}>
                  Defaults to sound name
                </span>
              </label>
              <input
                id="sound-text-input"
                className="text-input"
                type="text"
                placeholder={
                  name.trim()
                    ? `Leave blank to show "${name.trim()}"`
                    : "Leave blank to show sound name"
                }
                value={soundText}
                onChange={(e) => setSoundText(e.target.value)}
              />
            </div>

            <div className="field">
              <label className="field-label" htmlFor="sound-animation-select">
                Desktop Animation Style
              </label>
              <select
                id="sound-animation-select"
                className="select-input"
                value={animationType}
                onChange={(e) => setAnimationType(e.target.value as AnimationType)}
              >
                <option value="random">Random (Pick one each play)</option>
                <option value="none">Disabled (No Animation)</option>
                {CONCRETE_ANIMATIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="field">
              <label className="field-label">
                <span>Audio File</span>
                <span style={{ fontWeight: 400, color: "var(--text-muted)" }}>
                  WAV, MP3, OGG, FLAC, M4A
                </span>
              </label>
              <div className="input-row">
                <input
                  className="text-input"
                  type="text"
                  readOnly
                  placeholder="Select an audio file..."
                  value={filePath}
                  title={filePath}
                />
                <button type="button" className="btn" onClick={handleBrowse}>
                  <FolderOpen size={15} />
                  Browse
                </button>
              </div>
              {fileError && <span className="hint-text error">{fileError}</span>}
              {!isEdit && (
                <span className="hint-text">
                  Imported audio files are safely copied into your RageStation sounds folder.
                </span>
              )}
            </div>

            <div className="field">
              <label className="field-label">
                <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  <Volume2 size={14} /> Volume
                </span>
                <span>{Math.round(volume * 100)}%</span>
              </label>
              <div className="input-row" style={{ gap: 12 }}>
                <input
                  className="range-slider"
                  type="range"
                  min={0}
                  max={100}
                  value={Math.round(volume * 100)}
                  onChange={(e) => setVolume(Number(e.target.value) / 100)}
                />
                <button
                  type="button"
                  className="btn"
                  disabled={!filePath || Boolean(fileError)}
                  onClick={handlePreview}
                  title="Preview sound"
                >
                  <Play size={14} />
                  Test
                </button>
                <button
                  type="button"
                  className="btn btn-icon"
                  onClick={handleStopPreview}
                  title="Stop preview"
                >
                  <Square size={13} />
                </button>
              </div>
            </div>

            <div className="field">
              <label className="field-label">Keyboard Shortcut</label>
              <ShortcutRecorder
                value={shortcut}
                onChange={setShortcut}
                excludeSoundId={initialSound?.id ?? null}
                onConflictChange={setShortcutConflict}
              />
            </div>
          </div>

          <div className="modal-footer">
            <button type="button" className="btn" onClick={onClose}>
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={saving || Boolean(shortcutConflict) || Boolean(fileError)}
            >
              {saving ? "Saving..." : isEdit ? "Save Changes" : "Add Sound"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
