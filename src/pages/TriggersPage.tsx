import React, { useMemo } from "react";
import {
  Activity,
  AlertTriangle,
  Clock,
  Cpu,
  Pencil,
  Plus,
  Square,
  Trash2,
  Volume2,
  Zap,
} from "lucide-react";
import { ResourceTrigger, SoundItem, SystemResources } from "../types";

interface TriggersPageProps {
  triggers: ResourceTrigger[];
  sounds: SoundItem[];
  triggersEnabled: boolean;
  resources: SystemResources | null;
  triggeredIds: Set<string>;
  onToggleTriggersEnabled: () => void;
  onAddTrigger: () => void;
  onEditTrigger: (trigger: ResourceTrigger) => void;
  onDeleteTrigger: (trigger: ResourceTrigger) => void;
  onToggleTrigger: (trigger: ResourceTrigger) => void;
  onStopAll: () => void;
}

export const TriggersPage: React.FC<TriggersPageProps> = ({
  triggers,
  sounds,
  triggersEnabled,
  resources,
  triggeredIds,
  onToggleTriggersEnabled,
  onAddTrigger,
  onEditTrigger,
  onDeleteTrigger,
  onToggleTrigger,
  onStopAll,
}) => {
  const soundMap = useMemo(() => {
    const map = new Map<string, SoundItem>();
    sounds.forEach((s) => map.set(s.id, s));
    return map;
  }, [sounds]);

  const ramPercent = resources ? Math.min(100, Math.max(0, resources.ramPercent)) : 0;

  return (
    <div className="page-scroll">
      <div className="page-header">
        <div className="page-title-group">
          <h2>Triggers</h2>
          <p>Automatically play sounds repeatedly when system resources cross your limits.</p>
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

          <button
            type="button"
            className="btn btn-primary"
            onClick={onAddTrigger}
            disabled={sounds.length === 0}
            title={sounds.length === 0 ? "Add a sound on the Soundboard first" : "Add a new trigger"}
          >
            <Plus size={16} />
            Add Trigger
          </button>
        </div>
      </div>

      {/* Live System Resource Monitor */}
      <div className="resource-monitor-card">
        <div className="resource-monitor-top">
          <div className="resource-monitor-title">
            <Cpu size={18} color="var(--accent)" />
            <strong>Live System Memory (RAM)</strong>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
            <span className="resource-stats-text">
              {resources
                ? `${resources.ramUsedGb.toFixed(1)} GB / ${resources.ramTotalGb.toFixed(
                    1
                  )} GB (${resources.ramPercent.toFixed(1)}%)`
                : "Reading memory..."}
            </span>

            <button
              type="button"
              role="switch"
              aria-checked={triggersEnabled}
              title={triggersEnabled ? "Pause all triggers" : "Enable all triggers"}
              className={`switch ${triggersEnabled ? "checked" : ""}`}
              onClick={onToggleTriggersEnabled}
            />
          </div>
        </div>

        <div className="meter-track">
          <div className="meter-fill" style={{ width: `${ramPercent}%` }} />
        </div>

        <span className="hint-text">
          {triggersEnabled
            ? "Resource triggers are active and monitor RAM once per second when at least one trigger is enabled."
            : "All resource triggers are currently paused."}
        </span>
      </div>

      {sounds.length === 0 && (
        <div className="alert-banner alert-warning">
          <AlertTriangle size={18} style={{ flexShrink: 0 }} />
          <span>
            You have no sounds on your Soundboard yet. Add at least one sound before creating a
            trigger.
          </span>
        </div>
      )}

      {triggers.length === 0 ? (
        <div className="empty-state">
          <div className="empty-icon">
            <Zap size={28} />
          </div>
          <h3>No resource triggers configured</h3>
          <p>
            Want RageStation to scream whenever RAM crosses 85% or 14 GB? Create a trigger and set
            how often it repeats.
          </p>
          <button
            type="button"
            className="btn btn-primary"
            onClick={onAddTrigger}
            disabled={sounds.length === 0}
          >
            <Plus size={16} />
            Create Your First Trigger
          </button>
        </div>
      ) : (
        <div className="triggers-list">
          {triggers.map((trigger) => {
            const sound = soundMap.get(trigger.soundId);
            const isTriggered = triggeredIds.has(trigger.id);
            const conditionText =
              trigger.metric === "ram_percent"
                ? `RAM > ${trigger.threshold}%`
                : `RAM > ${trigger.threshold} GB`;

            return (
              <div
                key={trigger.id}
                className={`trigger-card ${!trigger.enabled || !triggersEnabled ? "is-disabled" : ""} ${
                  isTriggered ? "is-triggered" : ""
                }`}
              >
                <div className="trigger-info">
                  <div className="trigger-title-row">
                    <h3>{trigger.name}</h3>
                    {!sound && (
                      <span className="missing-badge">
                        <AlertTriangle size={11} />
                        Sound removed
                      </span>
                    )}
                  </div>

                  <div className="trigger-badges">
                    <span className="trigger-badge condition">
                      <Activity size={13} />
                      {conditionText}
                    </span>
                    <span className="trigger-badge">
                      <Volume2 size={13} />
                      {sound ? sound.name : "Missing sound"}
                    </span>
                    <span className="trigger-badge">
                      <Clock size={13} />
                      Every {trigger.intervalSeconds}s
                    </span>
                  </div>
                </div>

                <div className="trigger-controls">
                  <button
                    type="button"
                    role="switch"
                    aria-checked={trigger.enabled}
                    title={trigger.enabled ? "Disable trigger" : "Enable trigger"}
                    className={`switch ${trigger.enabled ? "checked" : ""}`}
                    onClick={() => onToggleTrigger(trigger)}
                  />
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon"
                    title="Edit trigger"
                    onClick={() => onEditTrigger(trigger)}
                  >
                    <Pencil size={15} />
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon"
                    title="Delete trigger"
                    onClick={() => onDeleteTrigger(trigger)}
                  >
                    <Trash2 size={15} />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
