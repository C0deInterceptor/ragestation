import React, { useState } from "react";
import { ExternalLink, FolderOpen, RotateCcw } from "lucide-react";
import { api } from "../api/tauri";
import { AppSettings, Shortcut, ThemeMode } from "../types";
import { ShortcutRecorder } from "../components/ShortcutRecorder";
import { MigrateDialog } from "../components/MigrateDialog";
import { ConfirmDialog } from "../components/ConfirmDialog";

interface SettingsPageProps {
  settings: AppSettings;
  defaultSoundsDir: string;
  onSaveSettings: (
    next: AppSettings,
    migrateSounds: boolean | null
  ) => Promise<void>;
  onRestoreDefaults: () => Promise<void>;
  onNotify: (type: "success" | "error" | "info", message: string) => void;
}

export const SettingsPage: React.FC<SettingsPageProps> = ({
  settings,
  defaultSoundsDir,
  onSaveSettings,
  onRestoreDefaults,
  onNotify,
}) => {
  const [pendingDir, setPendingDir] = useState<string | null>(null);
  const [confirmRestore, setConfirmRestore] = useState(false);

  const applyImmediate = async (patch: Partial<AppSettings>) => {
    const next: AppSettings = { ...settings, ...patch };
    try {
      await onSaveSettings(next, null);
    } catch (e) {
      onNotify("error", typeof e === "string" ? e : "Failed to update settings.");
    }
  };

  const handleToggleStartWithWindows = async () => {
    const enabling = !settings.startWithWindows;
    const patch: Partial<AppSettings> = {
      startWithWindows: enabling,
      ...(enabling ? { startMinimized: true } : {}),
    };
    await applyImmediate(patch);
  };

  const handleBrowseFolder = async () => {
    try {
      const picked = await api.pickFolder(settings.soundsDir);
      if (!picked || picked === settings.soundsDir) return;
      setPendingDir(picked);
    } catch (e) {
      onNotify("error", typeof e === "string" ? e : "Failed to open folder picker.");
    }
  };

  const handleResetToDefaultDir = () => {
    if (settings.soundsDir === defaultSoundsDir) return;
    setPendingDir(defaultSoundsDir);
  };

  const handleMigrationChoice = async (migrate: boolean) => {
    if (!pendingDir) return;
    const target = pendingDir;
    setPendingDir(null);
    try {
      await onSaveSettings({ ...settings, soundsDir: target }, migrate);
    } catch (e) {
      onNotify("error", typeof e === "string" ? e : "Failed to change sounds folder.");
    }
  };

  const handleStopShortcutChange = async (shortcut: Shortcut | null) => {
    if (!shortcut) {
      await applyImmediate({ stopAllShortcut: null });
      return;
    }
    try {
      const conflict = await api.checkShortcutConflict(shortcut, null, true);
      if (conflict) {
        onNotify("error", conflict);
        return;
      }
      await applyImmediate({ stopAllShortcut: shortcut });
    } catch (e) {
      onNotify("error", typeof e === "string" ? e : "Failed to update stop-all shortcut.");
    }
  };

  const handleOpenFolder = async () => {
    try {
      await api.openSoundsFolder();
    } catch (e) {
      onNotify("error", typeof e === "string" ? e : "Could not open folder.");
    }
  };

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div className="page-title-group">
          <h2>Settings</h2>
          <p>Configure audio storage, global shortcuts, and Windows behavior.</p>
        </div>
      </div>

      <div className="settings-sections">
        {/* Audio Storage */}
        <section className="settings-card">
          <h3 className="settings-card-title">Sound Storage</h3>

          <div className="field">
            <label className="field-label">
              <span>Sounds Directory</span>
              <span style={{ fontWeight: 400, color: "var(--text-muted)" }}>
                {settings.soundsDir === defaultSoundsDir ? "Default location" : "Custom location"}
              </span>
            </label>
            <div className="input-row">
              <input
                className="text-input"
                type="text"
                readOnly
                value={settings.soundsDir}
                title={settings.soundsDir}
              />
              <button type="button" className="btn" onClick={handleBrowseFolder}>
                <FolderOpen size={15} />
                Browse
              </button>
              <button
                type="button"
                className="btn btn-icon"
                onClick={handleOpenFolder}
                title="Open folder in Explorer"
              >
                <ExternalLink size={15} />
              </button>
            </div>
            {settings.soundsDir !== defaultSoundsDir && (
              <div>
                <button
                  type="button"
                  className="btn btn-ghost"
                  style={{ padding: "5px 10px", fontSize: 12 }}
                  onClick={handleResetToDefaultDir}
                >
                  Use default folder ({defaultSoundsDir})
                </button>
              </div>
            )}
          </div>
        </section>

        {/* Windows & Tray */}
        <section className="settings-card">
          <h3 className="settings-card-title">Windows Integration</h3>

          <div className="setting-row">
            <div className="setting-info">
              <strong>Start RageStation with Windows</strong>
              <span>Launch automatically when you sign in to Windows (starts in tray by default).</span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.startWithWindows}
              className={`switch ${settings.startWithWindows ? "checked" : ""}`}
              onClick={handleToggleStartWithWindows}
            />
          </div>

          <div className="setting-row">
            <div className="setting-info">
              <strong>Start minimized</strong>
              <span>Keep the main window hidden in the system tray on startup.</span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.startMinimized}
              className={`switch ${settings.startMinimized ? "checked" : ""}`}
              onClick={() => applyImmediate({ startMinimized: !settings.startMinimized })}
            />
          </div>
        </section>

        {/* Shortcuts & Audio */}
        <section className="settings-card">
          <h3 className="settings-card-title">Shortcuts & Playback</h3>

          <div className="setting-row">
            <div className="setting-info">
              <strong>Enable global keyboard shortcuts</strong>
              <span>Trigger sounds even while RageStation is minimized or another app is focused.</span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.globalShortcutsEnabled}
              className={`switch ${settings.globalShortcutsEnabled ? "checked" : ""}`}
              onClick={() =>
                applyImmediate({ globalShortcutsEnabled: !settings.globalShortcutsEnabled })
              }
            />
          </div>

          <div className="setting-row">
            <div className="setting-info">
              <strong>Desktop text animation</strong>
              <span>Show an animated floating text overlay on your desktop whenever a sound plays.</span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={settings.desktopOverlayEnabled}
              className={`switch ${settings.desktopOverlayEnabled ? "checked" : ""}`}
              onClick={() =>
                applyImmediate({ desktopOverlayEnabled: !settings.desktopOverlayEnabled })
              }
            />
          </div>

          <div className="field" style={{ paddingTop: 4 }}>
            <label className="field-label">
              <span>Default Playback Volume (for newly added sounds)</span>
              <span>{Math.round(settings.defaultVolume * 100)}%</span>
            </label>
            <input
              className="range-slider"
              type="range"
              min={0}
              max={100}
              value={Math.round(settings.defaultVolume * 100)}
              onChange={(e) => applyImmediate({ defaultVolume: Number(e.target.value) / 100 })}
            />
          </div>

          <div className="field" style={{ paddingTop: 4 }}>
            <label className="field-label">Stop All Sounds Shortcut (Optional)</label>
            <ShortcutRecorder
              value={settings.stopAllShortcut}
              onChange={handleStopShortcutChange}
              isStopAll={true}
            />
          </div>
        </section>

        {/* Theme */}
        <section className="settings-card">
          <h3 className="settings-card-title">Appearance</h3>

          <div className="setting-row">
            <div className="setting-info">
              <strong>Theme</strong>
              <span>Choose between Dark, Light, or match your Windows system theme.</span>
            </div>
            <div className="segmented">
              {(["dark", "light", "system"] as ThemeMode[]).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className={settings.theme === mode ? "active" : ""}
                  onClick={() => applyImmediate({ theme: mode })}
                >
                  {mode[0].toUpperCase() + mode.slice(1)}
                </button>
              ))}
            </div>
          </div>
        </section>

        {/* Restore Defaults */}
        <section className="settings-card">
          <div className="setting-row">
            <div className="setting-info">
              <strong>Restore Default Settings</strong>
              <span>
                Resets preferences (theme, volume, startup, shortcuts) while keeping your sound
                library.
              </span>
            </div>
            <button
              type="button"
              className="btn btn-stop"
              onClick={() => setConfirmRestore(true)}
            >
              <RotateCcw size={15} />
              Restore Defaults
            </button>
          </div>
        </section>
      </div>

      <MigrateDialog
        open={Boolean(pendingDir)}
        oldDir={settings.soundsDir}
        newDir={pendingDir || ""}
        onChoice={handleMigrationChoice}
        onCancel={() => setPendingDir(null)}
      />

      <ConfirmDialog
        open={confirmRestore}
        title="Restore Default Settings?"
        message="This will reset your theme, default volume, stop-all shortcut, Windows startup setting, and revert the sounds folder back to the default location (migrating your managed sounds). Your sound library will be kept."
        confirmLabel="Restore Defaults"
        danger={false}
        onCancel={() => setConfirmRestore(false)}
        onConfirm={async () => {
          setConfirmRestore(false);
          try {
            await onRestoreDefaults();
          } catch (e) {
            onNotify("error", typeof e === "string" ? e : "Failed to restore defaults.");
          }
        }}
      />
    </div>
  );
};
