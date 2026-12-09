import React from "react";
import { Info, Settings, Volume2, Zap } from "lucide-react";

export type NavTab = "soundboard" | "triggers" | "settings" | "about";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  shortcutsEnabled: boolean;
  onToggleShortcuts: () => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelectTab,
  shortcutsEnabled,
  onToggleShortcuts,
}) => {
  return (
    <aside className="sidebar">
      <div className="brand">
        <div className="brand-mark brand-mark-img">
          <img src="/app-icon.png" alt="RageStation" />
        </div>
        <div className="brand-text">
          <h1>RageStation</h1>
          <span>Catharsis Engine</span>
        </div>
      </div>

      <nav className="nav-list" aria-label="Primary Navigation">
        <button
          type="button"
          className={`nav-item ${activeTab === "soundboard" ? "active" : ""}`}
          onClick={() => onSelectTab("soundboard")}
        >
          <Volume2 size={18} />
          <span>Soundboard</span>
        </button>

        <button
          type="button"
          className={`nav-item ${activeTab === "triggers" ? "active" : ""}`}
          onClick={() => onSelectTab("triggers")}
        >
          <Zap size={18} />
          <span>Triggers</span>
        </button>

        <button
          type="button"
          className={`nav-item ${activeTab === "settings" ? "active" : ""}`}
          onClick={() => onSelectTab("settings")}
        >
          <Settings size={18} />
          <span>Settings</span>
        </button>

        <button
          type="button"
          className={`nav-item ${activeTab === "about" ? "active" : ""}`}
          onClick={() => onSelectTab("about")}
        >
          <Info size={18} />
          <span>About</span>
        </button>
      </nav>

      <button
        type="button"
        className="shortcut-status-pill"
        onClick={onToggleShortcuts}
        title="Click to enable or disable global keyboard shortcuts"
      >
        <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
          <span className={`status-dot ${shortcutsEnabled ? "on" : "off"}`} />
          <div className="status-label">
            <strong>{shortcutsEnabled ? "Hotkeys Active" : "Hotkeys Paused"}</strong>
            <span>{shortcutsEnabled ? "Listening globally" : "Click to resume"}</span>
          </div>
        </div>
      </button>
    </aside>
  );
};
