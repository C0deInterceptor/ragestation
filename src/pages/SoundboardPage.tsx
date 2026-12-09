import React, { useMemo, useState } from "react";
import {
  AlertTriangle,
  Flame,
  Plus,
  Search,
  Square,
  Upload,
  X,
} from "lucide-react";
import { formatShortcut, HotkeyError, SoundItem } from "../types";
import { SoundCard } from "../components/SoundCard";

interface SoundboardPageProps {
  sounds: SoundItem[];
  missingSoundIds: string[];
  hotkeyErrors: HotkeyError[];
  playingIds: Set<string>;
  isDraggingFile: boolean;
  onAddClick: () => void;
  onPlaySound: (sound: SoundItem) => void;
  onEditSound: (sound: SoundItem) => void;
  onDeleteSound: (sound: SoundItem) => void;
  onStopAll: () => void;
}

export const SoundboardPage: React.FC<SoundboardPageProps> = ({
  sounds,
  missingSoundIds,
  hotkeyErrors,
  playingIds,
  isDraggingFile,
  onAddClick,
  onPlaySound,
  onEditSound,
  onDeleteSound,
  onStopAll,
}) => {
  const [query, setQuery] = useState("");
  const missingSet = useMemo(() => new Set(missingSoundIds), [missingSoundIds]);

  const filteredSounds = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return sounds;
    return sounds.filter((s) => {
      const nameMatch = s.name.toLowerCase().includes(q);
      const shortcutMatch = formatShortcut(s.shortcut).toLowerCase().includes(q);
      return nameMatch || shortcutMatch;
    });
  }, [sounds, query]);

  return (
    <div className="page-scroll">
      {isDraggingFile && (
        <div className="drag-overlay">
          <Upload size={42} color="var(--accent)" />
          <h3>Drop audio file to add sound</h3>
          <p>Supports WAV, MP3, OGG, FLAC, M4A, AAC, and AIFF</p>
        </div>
      )}

      <div className="page-header">
        <div className="page-title-group">
          <h2>RageStation</h2>
          <p>Your personal frustration outlet.</p>
        </div>

        <div className="header-actions">
          <button
            type="button"
            className="btn btn-stop"
            onClick={onStopAll}
            title="Stop all currently playing sounds"
          >
            <Square size={14} fill="currentColor" />
            Stop All
          </button>

          <button type="button" className="btn btn-primary" onClick={onAddClick}>
            <Plus size={16} />
            Add Sound
          </button>
        </div>
      </div>

      <div className="toolbar">
        <div className="search-box">
          <Search size={16} className="search-icon" />
          <input
            className="search-input"
            type="text"
            placeholder="Search sounds by name or shortcut (e.g. SHIFT + F)..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {query && (
            <button
              type="button"
              className="search-clear"
              onClick={() => setQuery("")}
              aria-label="Clear search"
            >
              <X size={14} />
            </button>
          )}
        </div>
      </div>

      {hotkeyErrors.length > 0 && (
        <div className="alert-banner alert-warning">
          <AlertTriangle size={18} style={{ flexShrink: 0, marginTop: 1 }} />
          <div>
            <strong>Some global shortcuts could not be registered:</strong>
            <div style={{ marginTop: 4, fontSize: 12.5 }}>
              {hotkeyErrors.map((err, i) => (
                <div key={i}>
                  • <strong>{err.label}</strong> ({err.shortcut}): {err.reason}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {sounds.length === 0 ? (
        <div className="empty-state">
          <div className="empty-icon">
            <Flame size={28} />
          </div>
          <h3>No sounds loaded yet</h3>
          <p>
            Add your favorite chaotic sound effects, bind global keyboard shortcuts, and trigger
            them anytime—even while gaming or working in other apps.
          </p>
          <div style={{ display: "flex", gap: 10, marginTop: 6 }}>
            <button type="button" className="btn btn-primary" onClick={onAddClick}>
              <Plus size={16} />
              Add Your First Sound
            </button>
          </div>
          <span className="hint-text" style={{ marginTop: 4 }}>
            Pro tip: You can also drag and drop an audio file anywhere into this window.
          </span>
        </div>
      ) : filteredSounds.length === 0 ? (
        <div className="empty-state" style={{ padding: "36px 20px" }}>
          <h3>No matching sounds</h3>
          <p>Nothing matched "{query}".</p>
          <button type="button" className="btn" onClick={() => setQuery("")}>
            Clear Search
          </button>
        </div>
      ) : (
        <div className="sound-grid">
          {filteredSounds.map((sound) => (
            <SoundCard
              key={sound.id}
              sound={sound}
              isPlaying={playingIds.has(sound.id)}
              isMissing={missingSet.has(sound.id)}
              onPlay={onPlaySound}
              onEdit={onEditSound}
              onDelete={onDeleteSound}
            />
          ))}
        </div>
      )}
    </div>
  );
};
