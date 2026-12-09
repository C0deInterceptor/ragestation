export interface Shortcut {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  win: boolean;
  key: string;
}

export type ConcreteAnimationType =
  | "orbit_circle"
  | "vortex_spiral"
  | "mega_slam"
  | "wave_cascade"
  | "typewriter_rage"
  | "orbit_double"
  | "scatter_boom"
  | "neon_zoom"
  | "glitch_storm"
  | "ticker_marquee"
  | "wasted_wobble";

export type AnimationType = "none" | "random" | ConcreteAnimationType;

export const CONCRETE_ANIMATIONS: Array<{ value: ConcreteAnimationType; label: string }> = [
  { value: "orbit_circle", label: "Orbit Circle (Letters in Ring)" },
  { value: "vortex_spiral", label: "Vortex Spiral" },
  { value: "mega_slam", label: "Screen Slam" },
  { value: "wave_cascade", label: "Kinetic Wave" },
  { value: "typewriter_rage", label: "Rage Typewriter" },
  { value: "orbit_double", label: "3D Halo Ring" },
  { value: "scatter_boom", label: "Screen Explosion" },
  { value: "neon_zoom", label: "Warp Zoom" },
  { value: "glitch_storm", label: "Glitch Storm" },
  { value: "ticker_marquee", label: "Giant Flyby" },
  { value: "wasted_wobble", label: "Wasted Wobble (Drunk Vision)" },
];

export interface SoundItem {
  id: string;
  name: string;
  soundText: string | null;
  animationType: AnimationType;
  filePath: string;
  volume: number;
  shortcut: Shortcut | null;
  isManaged: boolean;
  createdAt: number;
}

export type ResourceMetric = "ram_percent" | "ram_used_gb";

export interface ResourceTrigger {
  id: string;
  name: string;
  enabled: boolean;
  metric: ResourceMetric;
  threshold: number;
  soundId: string;
  intervalSeconds: number;
}

export interface SystemResources {
  ramUsedBytes: number;
  ramTotalBytes: number;
  ramUsedGb: number;
  ramTotalGb: number;
  ramPercent: number;
}

export interface AddTriggerPayload {
  name: string;
  enabled: boolean;
  metric: ResourceMetric;
  threshold: number;
  soundId: string;
  intervalSeconds: number;
}

export interface UpdateTriggerPayload extends AddTriggerPayload {
  id: string;
}

export type ThemeMode = "dark" | "light" | "system";

export interface AppSettings {
  soundsDir: string;
  startWithWindows: boolean;
  startMinimized: boolean;
  globalShortcutsEnabled: boolean;
  triggersEnabled: boolean;
  desktopOverlayEnabled: boolean;
  defaultVolume: number;
  stopAllShortcut: Shortcut | null;
  theme: ThemeMode;
}

export interface AppConfig {
  version: number;
  settings: AppSettings;
  sounds: SoundItem[];
  triggers: ResourceTrigger[];
}

export interface HotkeyError {
  label: string;
  shortcut: string;
  reason: string;
}

export interface MigrationResult {
  migratedCount: number;
  skippedCount: number;
  warnings: string[];
}

export interface AppStatePayload {
  config: AppConfig;
  missingSoundIds: string[];
  hotkeyErrors: HotkeyError[];
  defaultSoundsDir: string;
  migration: MigrationResult | null;
}

export interface AddSoundPayload {
  name: string;
  soundText: string | null;
  animationType: AnimationType;
  filePath: string;
  volume: number;
  shortcut: Shortcut | null;
}

export interface UpdateSoundPayload {
  id: string;
  name: string;
  soundText: string | null;
  animationType: AnimationType;
  filePath: string;
  volume: number;
  shortcut: Shortcut | null;
}

export interface ToastMessage {
  id: string;
  type: "success" | "error" | "info";
  message: string;
}

export function formatShortcut(sc: Shortcut | null): string {
  if (!sc) return "";
  const parts: string[] = [];
  if (sc.ctrl) parts.push("CTRL");
  if (sc.shift) parts.push("SHIFT");
  if (sc.alt) parts.push("ALT");
  if (sc.win) parts.push("WIN");
  parts.push(sc.key.toUpperCase());
  return parts.join(" + ");
}

export function extractFileNameStem(filePath: string): string {
  const parts = filePath.split(/[\\/]/);
  const file = parts[parts.length - 1] || "";
  const dot = file.lastIndexOf(".");
  return dot > 0 ? file.slice(0, dot) : file;
}

export const SUPPORTED_AUDIO_EXTENSIONS = [
  "wav",
  "mp3",
  "ogg",
  "flac",
  "m4a",
  "aac",
  "aiff",
];

export function isSupportedAudioFile(filePath: string): boolean {
  const dot = filePath.lastIndexOf(".");
  if (dot < 0) return false;
  const ext = filePath.slice(dot + 1).toLowerCase();
  return SUPPORTED_AUDIO_EXTENSIONS.includes(ext);
}
