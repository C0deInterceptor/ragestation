import React, { useEffect, useState } from "react";
import { Play, Square, X } from "lucide-react";
import { api } from "../api/tauri";
import {
  ResourceMetric,
  ResourceTrigger,
  SoundItem,
  SystemResources,
} from "../types";

interface TriggerModalProps {
  open: boolean;
  initialTrigger: ResourceTrigger | null;
  sounds: SoundItem[];
  resources: SystemResources | null;
  onClose: () => void;
  onSave: (data: {
    id?: string;
    name: string;
    enabled: boolean;
    metric: ResourceMetric;
    threshold: number;
    soundId: string;
    intervalSeconds: number;
  }) => Promise<void>;
}

const INTERVAL_PRESETS = [2, 5, 10, 30, 60];

export const TriggerModal: React.FC<TriggerModalProps> = ({
  open,
  initialTrigger,
  sounds,
  resources,
  onClose,
  onSave,
}) => {
  const [name, setName] = useState("");
  const [metric, setMetric] = useState<ResourceMetric>("ram_percent");
  const [threshold, setThreshold] = useState("85");
  const [soundId, setSoundId] = useState("");
  const [intervalSeconds, setIntervalSeconds] = useState("5");
  const [enabled, setEnabled] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    setSaving(false);

    if (initialTrigger) {
      setName(initialTrigger.name);
      setMetric(initialTrigger.metric);
      setThreshold(String(initialTrigger.threshold));
      setSoundId(initialTrigger.soundId);
      setIntervalSeconds(String(initialTrigger.intervalSeconds));
      setEnabled(initialTrigger.enabled);
    } else {
      setName("High RAM Alert");
      setMetric("ram_percent");
      setThreshold("85");
      setSoundId(sounds[0]?.id ?? "");
      setIntervalSeconds("5");
      setEnabled(true);
    }
  }, [open, initialTrigger, sounds]);

  if (!open) return null;

  const isEdit = Boolean(initialTrigger);
  const totalGb = resources?.ramTotalGb ?? 16;

  const handleMetricChange = (nextMetric: ResourceMetric) => {
    setMetric(nextMetric);
    if (nextMetric === "ram_percent") {
      setThreshold("85");
    } else {
      const suggested = Math.max(1, Math.round(totalGb * 0.8 * 10) / 10);
      setThreshold(String(suggested));
    }
  };

  const handlePreviewSound = async () => {
    if (!soundId) return;
    try {
      setError(null);
      await api.playSound(soundId);
    } catch (e) {
      setError(typeof e === "string" ? e : "Could not play selected sound.");
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmedName = name.trim();
    const numThreshold = Number(threshold);
    const numInterval = Math.floor(Number(intervalSeconds));

    if (!trimmedName) {
      setError("Please enter a trigger name.");
      return;
    }
    if (!soundId) {
      setError("Please select a sound to play.");
      return;
    }
    if (!Number.isFinite(numThreshold) || numThreshold <= 0) {
      setError("Threshold must be a valid positive number.");
      return;
    }
    if (metric === "ram_percent" && numThreshold >= 100) {
      setError("RAM percentage threshold must be below 100%.");
      return;
    }
    if (metric === "ram_used_gb" && resources && numThreshold >= resources.ramTotalGb) {
      setError(`RAM threshold must be below total system RAM (${resources.ramTotalGb.toFixed(1)} GB).`);
      return;
    }
    if (!Number.isFinite(numInterval) || numInterval < 1) {
      setError("Time between plays must be at least 1 second.");
      return;
    }

    setSaving(true);
    setError(null);
    try {
      await onSave({
        id: initialTrigger?.id,
        name: trimmedName,
        enabled,
        metric,
        threshold: numThreshold,
        soundId,
        intervalSeconds: numInterval,
      });
      onClose();
    } catch (err) {
      setError(typeof err === "string" ? err : "Failed to save trigger.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <h3>{isEdit ? "Edit Resource Trigger" : "Add Resource Trigger"}</h3>
          <button type="button" className="btn btn-ghost btn-icon" onClick={onClose}>
            <X size={16} />
          </button>
        </div>

        <form
          onSubmit={handleSubmit}
          style={{ display: "flex", flexDirection: "column", overflow: "hidden" }}
        >
          <div className="modal-body">
            {error && (
              <div className="alert-banner alert-danger" style={{ marginBottom: 0 }}>
                {error}
              </div>
            )}

            <div className="field">
              <label className="field-label" htmlFor="trigger-name-input">
                Trigger Name
              </label>
              <input
                id="trigger-name-input"
                className="text-input"
                type="text"
                placeholder="e.g. Chrome Ate All My RAM"
                value={name}
                onChange={(e) => setName(e.target.value)}
                autoFocus
              />
            </div>

            <div className="field">
              <label className="field-label">System Resource Condition</label>
              <div className="input-row">
                <select
                  className="select-input"
                  value={metric}
                  onChange={(e) => handleMetricChange(e.target.value as ResourceMetric)}
                >
                  <option value="ram_percent">RAM Usage Above (%)</option>
                  <option value="ram_used_gb">RAM Used Above (GB)</option>
                </select>
                <input
                  className="text-input"
                  style={{ width: 120, flexShrink: 0 }}
                  type="number"
                  step={metric === "ram_percent" ? "1" : "0.5"}
                  min={metric === "ram_percent" ? 1 : 0.1}
                  max={metric === "ram_percent" ? 99 : Math.max(1, Math.floor(totalGb))}
                  value={threshold}
                  onChange={(e) => setThreshold(e.target.value)}
                />
              </div>
              <span className="hint-text">
                {resources
                  ? `Current RAM: ${resources.ramUsedGb.toFixed(1)} GB / ${resources.ramTotalGb.toFixed(
                      1
                    )} GB (${resources.ramPercent.toFixed(1)}%)`
                  : "Plays repeatedly whenever RAM usage exceeds this threshold."}
              </span>
            </div>

            <div className="field">
              <label className="field-label">Sound to Play</label>
              {sounds.length === 0 ? (
                <div className="alert-banner alert-warning" style={{ marginBottom: 0 }}>
                  Add at least one sound on the Soundboard page first.
                </div>
              ) : (
                <div className="input-row">
                  <select
                    className="select-input"
                    value={soundId}
                    onChange={(e) => setSoundId(e.target.value)}
                  >
                    {sounds.map((s) => (
                      <option key={s.id} value={s.id}>
                        {s.name}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="btn"
                    onClick={handlePreviewSound}
                    disabled={!soundId}
                    title="Test selected sound"
                  >
                    <Play size={14} />
                    Test
                  </button>
                  <button
                    type="button"
                    className="btn btn-icon"
                    onClick={() => api.stopAllSounds().catch(() => {})}
                    title="Stop audio"
                  >
                    <Square size={13} />
                  </button>
                </div>
              )}
            </div>

            <div className="field">
              <label className="field-label" htmlFor="trigger-interval-input">
                <span>Time Between Each Sound Play (seconds)</span>
              </label>
              <input
                id="trigger-interval-input"
                className="text-input"
                type="number"
                min={1}
                max={86400}
                step={1}
                value={intervalSeconds}
                onChange={(e) => setIntervalSeconds(e.target.value)}
              />
              <div className="modifier-chips">
                {INTERVAL_PRESETS.map((sec) => (
                  <button
                    key={sec}
                    type="button"
                    className={`chip-toggle ${Number(intervalSeconds) === sec ? "active" : ""}`}
                    onClick={() => setIntervalSeconds(String(sec))}
                  >
                    {sec}s
                  </button>
                ))}
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-info">
                <strong>Enable this trigger</strong>
                <span>Start monitoring immediately after saving.</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={enabled}
                className={`switch ${enabled ? "checked" : ""}`}
                onClick={() => setEnabled((v) => !v)}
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
              disabled={saving || sounds.length === 0}
            >
              {saving ? "Saving..." : isEdit ? "Save Trigger" : "Add Trigger"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
