import React from "react";
import { AlertTriangle, Pencil, Play, Trash2, Volume2 } from "lucide-react";
import { formatShortcut, SoundItem } from "../types";

interface SoundCardProps {
  sound: SoundItem;
  isPlaying: boolean;
  isMissing: boolean;
  onPlay: (sound: SoundItem) => void;
  onEdit: (sound: SoundItem) => void;
  onDelete: (sound: SoundItem) => void;
}

export const SoundCard: React.FC<SoundCardProps> = ({
  sound,
  isPlaying,
  isMissing,
  onPlay,
  onEdit,
  onDelete,
}) => {
  const shortcutLabel = formatShortcut(sound.shortcut);

  return (
    <div
      className={`sound-card ${isPlaying ? "is-playing" : ""} ${
        isMissing ? "is-missing" : ""
      }`}
    >
      <div className="sound-card-top">
        <div className="sound-title-wrap">
          <h3 className="sound-name" title={sound.name}>
            {sound.name}
          </h3>
          <div className="sound-meta">
            <span className="volume-pill">
              <Volume2 size={12} />
              {Math.round(sound.volume * 100)}%
            </span>
            {isMissing && (
              <span className="missing-badge" title={`File missing: ${sound.filePath}`}>
                <AlertTriangle size={11} />
                Missing file
              </span>
            )}
          </div>
        </div>

        <div className="sound-card-actions-top">
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Edit sound"
            onClick={() => onEdit(sound)}
          >
            <Pencil size={15} />
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Delete sound"
            onClick={() => onDelete(sound)}
          >
            <Trash2 size={15} />
          </button>
        </div>
      </div>

      <div className="sound-card-bottom">
        <div
          className={`kbd-badge ${shortcutLabel ? "" : "unassigned"}`}
          title={shortcutLabel || "No shortcut assigned"}
        >
          {shortcutLabel || "No hotkey"}
        </div>

        <button
          type="button"
          className="play-btn"
          disabled={isMissing}
          onClick={() => onPlay(sound)}
          title={isMissing ? "Audio file not found" : `Play ${sound.name}`}
        >
          <Play size={15} fill="currentColor" />
          Play
        </button>
      </div>
    </div>
  );
};
