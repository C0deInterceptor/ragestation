import React from "react";
import { FolderSync, X } from "lucide-react";

interface MigrateDialogProps {
  open: boolean;
  oldDir: string;
  newDir: string;
  onChoice: (migrate: boolean) => void;
  onCancel: () => void;
}

export const MigrateDialog: React.FC<MigrateDialogProps> = ({
  open,
  oldDir,
  newDir,
  onChoice,
  onCancel,
}) => {
  if (!open) return null;

  return (
    <div className="modal-backdrop" onClick={onCancel}>
      <div className="modal-card" style={{ maxWidth: 490 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <FolderSync size={18} color="var(--accent)" />
            <h3>Change Sounds Directory</h3>
          </div>
          <button className="btn btn-ghost btn-icon" onClick={onCancel} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          <p style={{ margin: 0, color: "var(--text-secondary)" }}>
            You selected a new storage folder for your sound effects. Would you like to migrate your
            existing managed sounds to the new location?
          </p>

          <div
            style={{
              background: "var(--bg-input)",
              border: "1px solid var(--border-subtle)",
              borderRadius: 10,
              padding: "10px 12px",
              fontSize: 12,
              display: "flex",
              flexDirection: "column",
              gap: 6,
            }}
          >
            <div>
              <strong style={{ color: "var(--text-muted)" }}>From: </strong>
              <span style={{ wordBreak: "break-all" }}>{oldDir}</span>
            </div>
            <div>
              <strong style={{ color: "var(--text-muted)" }}>To: </strong>
              <span style={{ wordBreak: "break-all", color: "var(--text-primary)" }}>{newDir}</span>
            </div>
          </div>

          <span className="hint-text">
            Existing files in the destination folder will never be overwritten, and all sound
            shortcuts and settings will be preserved.
          </span>
        </div>

        <div className="modal-footer">
          <button type="button" className="btn btn-ghost" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="btn" onClick={() => onChoice(false)}>
            Switch Only (Keep Paths)
          </button>
          <button type="button" className="btn btn-primary" onClick={() => onChoice(true)}>
            Migrate Sounds & Switch
          </button>
        </div>
      </div>
    </div>
  );
};
