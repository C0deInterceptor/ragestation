import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api } from "./api/tauri";
import {
  AnimationType,
  AppSettings,
  AppStatePayload,
  isSupportedAudioFile,
  ResourceMetric,
  ResourceTrigger,
  Shortcut,
  SoundItem,
  SystemResources,
  ToastMessage,
} from "./types";
import { NavTab, Sidebar } from "./components/Sidebar";
import { SoundboardPage } from "./pages/SoundboardPage";
import { TriggersPage } from "./pages/TriggersPage";
import { SettingsPage } from "./pages/SettingsPage";
import { AboutPage } from "./pages/AboutPage";
import { SoundModal } from "./components/SoundModal";
import { TriggerModal } from "./components/TriggerModal";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { ToastContainer } from "./components/ToastContainer";

function App() {
  const [appState, setAppState] = useState<AppStatePayload | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<NavTab>("soundboard");
  const [playingIds, setPlayingIds] = useState<Set<string>>(new Set());
  const [triggeredIds, setTriggeredIds] = useState<Set<string>>(new Set());
  const [systemResources, setSystemResources] = useState<SystemResources | null>(null);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [isDraggingFile, setIsDraggingFile] = useState(false);

  // Add/Edit Sound Modal state
  const [modalOpen, setModalOpen] = useState(false);
  const [editingSound, setEditingSound] = useState<SoundItem | null>(null);
  const [droppedFilePath, setDroppedFilePath] = useState<string | null>(null);

  // Add/Edit Trigger Modal state
  const [triggerModalOpen, setTriggerModalOpen] = useState(false);
  const [editingTrigger, setEditingTrigger] = useState<ResourceTrigger | null>(null);

  // Delete confirmation state
  const [deletingSound, setDeletingSound] = useState<SoundItem | null>(null);
  const [deletingTrigger, setDeletingTrigger] = useState<ResourceTrigger | null>(null);

  const playTimersRef = useRef<Map<string, number>>(new Map());
  const triggerTimersRef = useRef<Map<string, number>>(new Map());

  const pushToast = useCallback(
    (type: ToastMessage["type"], message: string) => {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      setToasts((prev) => [...prev, { id, type, message }]);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 4200);
    },
    []
  );

  const triggerPlayHighlight = useCallback((id: string) => {
    const existing = playTimersRef.current.get(id);
    if (existing) window.clearTimeout(existing);

    setPlayingIds((prev) => {
      const next = new Set(prev);
      next.add(id);
      return next;
    });

    const timer = window.setTimeout(() => {
      setPlayingIds((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
      playTimersRef.current.delete(id);
    }, 600);

    playTimersRef.current.set(id, timer);
  }, []);

  const triggerFireHighlight = useCallback((id: string) => {
    const existing = triggerTimersRef.current.get(id);
    if (existing) window.clearTimeout(existing);

    setTriggeredIds((prev) => {
      const next = new Set(prev);
      next.add(id);
      return next;
    });

    const timer = window.setTimeout(() => {
      setTriggeredIds((prev) => {
        const next = new Set(prev);
        next.delete(id);
        return next;
      });
      triggerTimersRef.current.delete(id);
    }, 700);

    triggerTimersRef.current.set(id, timer);
  }, []);

  const refreshState = useCallback(async () => {
    try {
      const next = await api.getAppState();
      setLoadError(null);
      setAppState(next);
    } catch (e) {
      const msg = typeof e === "string" ? e : e instanceof Error ? e.message : "Failed to load RageStation state.";
      console.error("getAppState failed:", e);
      setLoadError(msg);
      pushToast("error", msg);
    }
  }, [pushToast]);

  // Initial load with automatic retry in case startup WebView2 races backend setup
  useEffect(() => {
    let cancelled = false;
    const loadWithRetry = async () => {
      for (let attempt = 0; attempt < 4; attempt++) {
        try {
          const next = await api.getAppState();
          if (!cancelled) {
            setLoadError(null);
            setAppState(next);
          }
          return;
        } catch (e) {
          const msg =
            typeof e === "string"
              ? e
              : e instanceof Error
              ? e.message
              : JSON.stringify(e) || "Failed to load RageStation state.";
          console.error(`getAppState attempt ${attempt + 1} failed:`, e);
          if (attempt < 3) {
            await new Promise((r) => window.setTimeout(r, 250));
          } else if (!cancelled) {
            setLoadError(msg);
          }
        }
      }
    };
    void loadWithRetry();
    return () => {
      cancelled = true;
    };
  }, []);

  // Theme application (Dark / Light / System)
  useEffect(() => {
    const theme = appState?.config.settings.theme ?? "dark";
    const applyTheme = (resolved: "dark" | "light") => {
      document.documentElement.setAttribute("data-theme", resolved);
    };

    if (theme === "system") {
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      applyTheme(mq.matches ? "dark" : "light");
      const listener = (e: MediaQueryListEvent) => applyTheme(e.matches ? "dark" : "light");
      mq.addEventListener("change", listener);
      return () => mq.removeEventListener("change", listener);
    } else {
      applyTheme(theme);
    }
  }, [appState?.config.settings.theme]);

  // Tauri backend event listeners
  useEffect(() => {
    const unlisteners: Array<() => void> = [];

    listen<{ id: string }>("sound-played", (event) => {
      triggerPlayHighlight(event.payload.id);
    }).then((u) => unlisteners.push(u));

    listen<{ id: string }>("trigger-fired", (event) => {
      triggerFireHighlight(event.payload.id);
    }).then((u) => unlisteners.push(u));

    listen("sounds-stopped", () => {
      setPlayingIds(new Set());
    }).then((u) => unlisteners.push(u));

    listen("config-updated", () => {
      void refreshState();
    }).then((u) => unlisteners.push(u));

    listen<{ name: string; error: string }>("playback-error", (event) => {
      pushToast("error", `${event.payload.name}: ${event.payload.error}`);
      void refreshState();
    }).then((u) => unlisteners.push(u));

    return () => {
      unlisteners.forEach((u) => u());
    };
  }, [pushToast, refreshState, triggerFireHighlight, triggerPlayHighlight]);

  // Poll live RAM stats only while the Triggers page or modal is visible
  useEffect(() => {
    if (activeTab !== "triggers" && !triggerModalOpen) return;

    const fetchResources = () => {
      api
        .getSystemResources()
        .then(setSystemResources)
        .catch(() => {});
    };

    fetchResources();
    const id = window.setInterval(fetchResources, 1200);
    return () => window.clearInterval(id);
  }, [activeTab, triggerModalOpen]);

  // Native file drag-and-drop via Tauri Webview
  useEffect(() => {
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setIsDraggingFile(true);
        } else if (event.payload.type === "leave") {
          setIsDraggingFile(false);
        } else if (event.payload.type === "drop") {
          setIsDraggingFile(false);
          const paths = event.payload.paths || [];
          if (paths.length === 0) return;

          const audioPath = paths.find((p) => isSupportedAudioFile(p));
          if (!audioPath) {
            pushToast(
              "error",
              "Unsupported file format. Drop a WAV, MP3, OGG, FLAC, M4A, AAC, or AIFF file."
            );
            return;
          }

          setActiveTab("soundboard");
          setEditingSound(null);
          setDroppedFilePath(audioPath);
          setModalOpen(true);
        }
      })
      .then((u) => {
        unlisten = u;
      })
      .catch(() => {});

    return () => {
      unlisten?.();
    };
  }, [pushToast]);

  const handlePlaySound = async (sound: SoundItem) => {
    try {
      await api.playSound(sound.id);
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : `Could not play '${sound.name}'.`);
      void refreshState();
    }
  };

  const handleStopAll = async () => {
    try {
      await api.stopAllSounds();
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : "Failed to stop audio.");
    }
  };

  const handleOpenAdd = () => {
    setEditingSound(null);
    setDroppedFilePath(null);
    setModalOpen(true);
  };

  const handleOpenEdit = (sound: SoundItem) => {
    setEditingSound(sound);
    setDroppedFilePath(null);
    setModalOpen(true);
  };

  const handleSaveSound = async (data: {
    id?: string;
    name: string;
    soundText: string | null;
    animationType: AnimationType;
    filePath: string;
    volume: number;
    shortcut: Shortcut | null;
  }) => {
    if (data.id) {
      const next = await api.updateSound({
        id: data.id,
        name: data.name,
        soundText: data.soundText,
        animationType: data.animationType,
        filePath: data.filePath,
        volume: data.volume,
        shortcut: data.shortcut,
      });
      setAppState(next);
      pushToast("success", `Updated '${data.name}'.`);
    } else {
      const next = await api.addSound({
        name: data.name,
        soundText: data.soundText,
        animationType: data.animationType,
        filePath: data.filePath,
        volume: data.volume,
        shortcut: data.shortcut,
      });
      setAppState(next);
      pushToast("success", `Added '${data.name}' to your soundboard.`);
    }
  };

  const handleConfirmDelete = async () => {
    if (!deletingSound) return;
    const target = deletingSound;
    setDeletingSound(null);
    try {
      const next = await api.deleteSound(target.id);
      setAppState(next);
      pushToast("info", `Removed '${target.name}'.`);
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : "Failed to delete sound.");
    }
  };

  const handleSaveSettings = async (
    nextSettings: AppSettings,
    migrateSounds: boolean | null
  ) => {
    const next = await api.updateSettings(nextSettings, migrateSounds);
    setAppState(next);
    if (next.migration) {
      pushToast(
        "success",
        `Folder updated. Migrated ${next.migration.migratedCount} sound(s).`
      );
      if (next.migration.warnings.length > 0) {
        pushToast("error", next.migration.warnings[0]);
      }
    } else if (migrateSounds === false) {
      pushToast("success", "Sounds directory updated without moving existing files.");
    }
  };

  const handleRestoreDefaults = async () => {
    const next = await api.restoreDefaultSettings();
    setAppState(next);
    pushToast("success", "Default settings restored.");
  };

  const handleToggleShortcuts = async () => {
    try {
      const next = await api.toggleGlobalShortcuts();
      setAppState(next);
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : "Failed to toggle shortcuts.");
    }
  };

  const handleToggleTriggersEnabled = async () => {
    try {
      const next = await api.toggleTriggersEnabled();
      setAppState(next);
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : "Failed to toggle triggers.");
    }
  };

  const handleSaveTrigger = async (data: {
    id?: string;
    name: string;
    enabled: boolean;
    metric: ResourceMetric;
    threshold: number;
    soundId: string;
    intervalSeconds: number;
  }) => {
    if (data.id) {
      const next = await api.updateTrigger({
        id: data.id,
        name: data.name,
        enabled: data.enabled,
        metric: data.metric,
        threshold: data.threshold,
        soundId: data.soundId,
        intervalSeconds: data.intervalSeconds,
      });
      setAppState(next);
      pushToast("success", `Updated trigger '${data.name}'.`);
    } else {
      const next = await api.addTrigger({
        name: data.name,
        enabled: data.enabled,
        metric: data.metric,
        threshold: data.threshold,
        soundId: data.soundId,
        intervalSeconds: data.intervalSeconds,
      });
      setAppState(next);
      pushToast("success", `Added trigger '${data.name}'.`);
    }
  };

  const handleToggleSingleTrigger = async (trigger: ResourceTrigger) => {
    try {
      const next = await api.toggleTrigger(trigger.id);
      setAppState(next);
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : "Failed to toggle trigger.");
    }
  };

  const handleConfirmDeleteTrigger = async () => {
    if (!deletingTrigger) return;
    const target = deletingTrigger;
    setDeletingTrigger(null);
    try {
      const next = await api.deleteTrigger(target.id);
      setAppState(next);
      pushToast("info", `Deleted trigger '${target.name}'.`);
    } catch (e) {
      pushToast("error", typeof e === "string" ? e : "Failed to delete trigger.");
    }
  };

  if (!appState) {
    return (
      <div
        className="app-shell"
        style={{
          alignItems: "center",
          justifyContent: "center",
          flexDirection: "column",
          gap: 12,
          padding: 24,
          color: "var(--text-secondary)",
        }}
      >
        <div>{loadError ? "Could not load RageStation" : "Loading RageStation..."}</div>
        {loadError && (
          <>
            <div style={{ color: "var(--danger)", fontSize: 13, maxWidth: 460, textAlign: "center" }}>
              {loadError}
            </div>
            <button type="button" className="btn btn-primary" onClick={() => void refreshState()}>
              Retry
            </button>
          </>
        )}
      </div>
    );
  }

  return (
    <div className="app-shell">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        shortcutsEnabled={appState.config.settings.globalShortcutsEnabled}
        onToggleShortcuts={handleToggleShortcuts}
      />

      <main className="main-content">
        {activeTab === "soundboard" && (
          <SoundboardPage
            sounds={appState.config.sounds}
            missingSoundIds={appState.missingSoundIds}
            hotkeyErrors={appState.hotkeyErrors}
            playingIds={playingIds}
            isDraggingFile={isDraggingFile}
            onAddClick={handleOpenAdd}
            onPlaySound={handlePlaySound}
            onEditSound={handleOpenEdit}
            onDeleteSound={setDeletingSound}
            onStopAll={handleStopAll}
          />
        )}

        {activeTab === "triggers" && (
          <TriggersPage
            triggers={appState.config.triggers}
            sounds={appState.config.sounds}
            triggersEnabled={appState.config.settings.triggersEnabled}
            resources={systemResources}
            triggeredIds={triggeredIds}
            onToggleTriggersEnabled={handleToggleTriggersEnabled}
            onAddTrigger={() => {
              setEditingTrigger(null);
              setTriggerModalOpen(true);
            }}
            onEditTrigger={(t) => {
              setEditingTrigger(t);
              setTriggerModalOpen(true);
            }}
            onDeleteTrigger={setDeletingTrigger}
            onToggleTrigger={handleToggleSingleTrigger}
            onStopAll={handleStopAll}
          />
        )}

        {activeTab === "settings" && (
          <SettingsPage
            settings={appState.config.settings}
            defaultSoundsDir={appState.defaultSoundsDir}
            onSaveSettings={handleSaveSettings}
            onRestoreDefaults={handleRestoreDefaults}
            onNotify={pushToast}
          />
        )}

        {activeTab === "about" && (
          <AboutPage
            soundsDir={appState.config.settings.soundsDir}
            soundCount={appState.config.sounds.length}
          />
        )}
      </main>

      <SoundModal
        open={modalOpen}
        initialSound={editingSound}
        initialFilePath={droppedFilePath}
        defaultVolume={appState.config.settings.defaultVolume}
        onClose={() => {
          setModalOpen(false);
          setEditingSound(null);
          setDroppedFilePath(null);
        }}
        onSave={handleSaveSound}
      />

      <TriggerModal
        open={triggerModalOpen}
        initialTrigger={editingTrigger}
        sounds={appState.config.sounds}
        resources={systemResources}
        onClose={() => {
          setTriggerModalOpen(false);
          setEditingTrigger(null);
        }}
        onSave={handleSaveTrigger}
      />

      <ConfirmDialog
        open={Boolean(deletingSound)}
        title="Delete Sound?"
        message={
          deletingSound
            ? deletingSound.isManaged
              ? `Remove "${deletingSound.name}" from RageStation? Its managed audio copy inside the app folder will be removed, while any original file outside RageStation stays untouched.`
              : `Remove "${deletingSound.name}" from RageStation? The original audio file on your disk will NOT be deleted.`
            : ""
        }
        confirmLabel="Delete Sound"
        danger={true}
        onCancel={() => setDeletingSound(null)}
        onConfirm={handleConfirmDelete}
      />

      <ConfirmDialog
        open={Boolean(deletingTrigger)}
        title="Delete Trigger?"
        message={
          deletingTrigger
            ? `Delete resource trigger "${deletingTrigger.name}"? Your sound effect will stay on your Soundboard.`
            : ""
        }
        confirmLabel="Delete Trigger"
        danger={true}
        onCancel={() => setDeletingTrigger(null)}
        onConfirm={handleConfirmDeleteTrigger}
      />

      <ToastContainer
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((t) => t.id !== id))}
      />
    </div>
  );
}

export default App;
