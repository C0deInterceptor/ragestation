import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AddSoundPayload,
  AddTriggerPayload,
  AnimationType,
  AppSettings,
  AppStatePayload,
  Shortcut,
  SUPPORTED_AUDIO_EXTENSIONS,
  SystemResources,
  UpdateSoundPayload,
  UpdateTriggerPayload,
} from "../types";

export const api = {
  getAppState(): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("get_app_state");
  },

  playSound(id: string): Promise<void> {
    return invoke("play_sound", { id });
  },

  previewSoundFile(
    filePath: string,
    volume: number,
    previewText?: string | null,
    animationType?: AnimationType
  ): Promise<void> {
    return invoke("preview_sound_file", {
      filePath,
      volume,
      previewText: previewText ?? null,
      animationType: animationType ?? null,
    });
  },

  stopAllSounds(): Promise<void> {
    return invoke("stop_all_sounds");
  },

  validateAudioPath(filePath: string): Promise<void> {
    return invoke("validate_audio_path", { filePath });
  },

  checkShortcutConflict(
    shortcut: Shortcut,
    excludeSoundId: string | null,
    isStopAll: boolean
  ): Promise<string | null> {
    return invoke<string | null>("check_shortcut_conflict", {
      shortcut,
      excludeSoundId,
      isStopAll,
    });
  },

  setRecordingMode(recording: boolean): Promise<void> {
    return invoke("set_recording_mode", { recording });
  },

  addSound(payload: AddSoundPayload): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("add_sound", { payload });
  },

  updateSound(payload: UpdateSoundPayload): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("update_sound", { payload });
  },

  deleteSound(id: string): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("delete_sound", { id });
  },

  updateSettings(
    newSettings: AppSettings,
    migrateSounds: boolean | null
  ): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("update_settings", {
      newSettings,
      migrateSounds,
    });
  },

  restoreDefaultSettings(): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("restore_default_settings");
  },

  toggleGlobalShortcuts(): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("toggle_global_shortcuts");
  },

  openSoundsFolder(): Promise<void> {
    return invoke("open_sounds_folder");
  },

  getSystemResources(): Promise<SystemResources> {
    return invoke<SystemResources>("get_system_resources");
  },

  addTrigger(payload: AddTriggerPayload): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("add_trigger", { payload });
  },

  updateTrigger(payload: UpdateTriggerPayload): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("update_trigger", { payload });
  },

  deleteTrigger(id: string): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("delete_trigger", { id });
  },

  toggleTrigger(id: string): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("toggle_trigger", { id });
  },

  toggleTriggersEnabled(): Promise<AppStatePayload> {
    return invoke<AppStatePayload>("toggle_triggers_enabled");
  },

  async pickAudioFile(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: false,
      title: "Select Sound Effect",
      filters: [
        {
          name: "Audio Files",
          extensions: SUPPORTED_AUDIO_EXTENSIONS,
        },
      ],
    });
    if (typeof selected === "string") {
      return selected;
    }
    return null;
  },

  async pickFolder(defaultPath?: string): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: true,
      defaultPath,
      title: "Select Sounds Storage Folder",
    });
    if (typeof selected === "string") {
      return selected;
    }
    return null;
  },
};
