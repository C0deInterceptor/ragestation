import React from "react";
import { Keyboard, ShieldCheck, Volume2 } from "lucide-react";

interface AboutPageProps {
  soundsDir: string;
  soundCount: number;
}

export const AboutPage: React.FC<AboutPageProps> = ({ soundsDir, soundCount }) => {
  return (
    <div className="page-scroll">
      <div className="page-header">
        <div className="page-title-group">
          <h2>About RageStation</h2>
          <p>Lightweight native Windows soundboard for instant catharsis.</p>
        </div>
      </div>

      <div className="about-grid">
        <div className="settings-card">
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <div className="brand-mark brand-mark-img">
              <img src="/app-icon.png" alt="RageStation" />
            </div>
            <div>
              <h3 style={{ margin: 0, fontSize: 16 }}>RageStation v1.0.0</h3>
              <span style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
                Built with Rust, Tauri 2 & React
              </span>
            </div>
          </div>
          <p style={{ margin: 0, color: "var(--text-secondary)", fontSize: 13 }}>
            Designed to stay tiny in the background while delivering zero-latency audio playback
            and reliable global Windows hotkeys whenever frustration strikes.
          </p>
        </div>

        <div className="settings-card">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Keyboard size={18} color="var(--accent)" />
            <h3 className="settings-card-title">Global Shortcuts</h3>
          </div>
          <ul className="info-list" style={{ fontSize: 13 }}>
            <li>Works even when RageStation is minimized to the system tray.</li>
            <li>Detects duplicate assignments and OS hotkey conflicts automatically.</li>
            <li>Pause or resume hotkeys anytime from the sidebar or tray menu.</li>
          </ul>
        </div>

        <div className="settings-card">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Volume2 size={18} color="var(--accent)" />
            <h3 className="settings-card-title">Audio Engine</h3>
          </div>
          <ul className="info-list" style={{ fontSize: 13 }}>
            <li>Supports polyphonic playback (layer multiple sounds simultaneously).</li>
            <li>Supported formats: WAV, MP3, OGG, FLAC, M4A/AAC, AIFF.</li>
            <li>Per-sound volume control with instant memory-cached playback.</li>
          </ul>
        </div>

        <div className="settings-card">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <ShieldCheck size={18} color="var(--accent)" />
            <h3 className="settings-card-title">Storage & Background</h3>
          </div>
          <ul className="info-list" style={{ fontSize: 13 }}>
            <li>Currently managing <strong>{soundCount}</strong> sound(s).</li>
            <li style={{ wordBreak: "break-all" }}>
              Sounds folder: <code>{soundsDir}</code>
            </li>
            <li>Closing the window hides to the system tray; use Exit in tray to quit.</li>
          </ul>
        </div>
      </div>
    </div>
  );
};
