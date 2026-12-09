use crate::config::{AnimationType, AppConfig, ResourceMetric, ResourceTrigger};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const BYTES_PER_GB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResources {
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub ram_percent: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTrigger {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub metric: ResourceMetric,
    pub threshold: f64,
    pub interval_seconds: u64,
    pub sound_id: String,
    pub sound_name: String,
    pub sound_text: String,
    pub animation_type: AnimationType,
    pub file_path: String,
    pub volume: f32,
}

struct TriggerEngineState {
    enabled: bool,
    triggers: Vec<ResolvedTrigger>,
    last_fired: HashMap<String, Instant>,
    shutdown: bool,
}

#[derive(Clone)]
pub struct TriggerManager {
    shared: Arc<(Mutex<TriggerEngineState>, Condvar)>,
}

impl TriggerManager {
    pub fn new<F>(on_fire: F) -> Self
    where
        F: Fn(&ResolvedTrigger, f64) + Send + 'static,
    {
        let shared = Arc::new((
            Mutex::new(TriggerEngineState {
                enabled: true,
                triggers: Vec::new(),
                last_fired: HashMap::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));

        let thread_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("rage-triggers".to_string())
            .spawn(move || {
                let (lock, cvar) = &*thread_shared;
                let mut state = lock.lock().expect("trigger mutex poisoned");

                loop {
                    if state.shutdown {
                        break;
                    }

                    let any_active =
                        state.enabled && state.triggers.iter().any(|t| t.enabled);

                    if !any_active {
                        state = cvar.wait(state).expect("trigger mutex poisoned");
                        continue;
                    }

                    let mut due_triggers: Vec<(ResolvedTrigger, f64)> = Vec::new();
                    if let Ok(res) = read_system_resources() {
                        let now = Instant::now();
                        for t in &state.triggers {
                            if !t.enabled {
                                continue;
                            }
                            let current_value = metric_value(&res, &t.metric);
                            if should_fire_trigger(
                                current_value,
                                t.threshold,
                                state.last_fired.get(&t.id).copied(),
                                now,
                                t.interval_seconds,
                            ) {
                                due_triggers.push((t.clone(), current_value));
                            }
                        }
                        for (t, _) in &due_triggers {
                            state.last_fired.insert(t.id.clone(), now);
                        }
                    }

                    drop(state);
                    for (t, value) in due_triggers {
                        on_fire(&t, value);
                    }

                    state = lock.lock().expect("trigger mutex poisoned");
                    if state.shutdown {
                        break;
                    }
                    let (next_state, _) = cvar
                        .wait_timeout(state, Duration::from_secs(1))
                        .expect("trigger mutex poisoned");
                    state = next_state;
                }
            })
            .expect("Failed to spawn trigger thread");

        Self { shared }
    }

    pub fn sync_from_config(&self, cfg: &AppConfig) {
        let mut resolved = Vec::new();
        for t in &cfg.triggers {
            if let Some(sound) = cfg.sounds.iter().find(|s| s.id == t.sound_id) {
                resolved.push(ResolvedTrigger {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    enabled: t.enabled,
                    metric: t.metric.clone(),
                    threshold: t.threshold,
                    interval_seconds: t.interval_seconds.max(1),
                    sound_id: sound.id.clone(),
                    sound_name: sound.name.clone(),
                    sound_text: sound.display_text(),
                    animation_type: sound.animation_type.clone(),
                    file_path: sound.file_path.clone(),
                    volume: sound.volume,
                });
            }
        }

        let (lock, cvar) = &*self.shared;
        let mut state = lock.lock().expect("trigger mutex poisoned");

        // Clear cooldown for triggers that were removed or modified so edits apply promptly.
        let prev_map: HashMap<String, ResolvedTrigger> = state
            .triggers
            .iter()
            .map(|t| (t.id.clone(), t.clone()))
            .collect();

        state.last_fired.retain(|id, _| {
            let Some(new_t) = resolved.iter().find(|t| &t.id == id) else {
                return false;
            };
            let Some(old_t) = prev_map.get(id) else {
                return false;
            };
            old_t == new_t
        });

        state.enabled = cfg.settings.triggers_enabled;
        state.triggers = resolved;
        cvar.notify_one();
    }

    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut state) = lock.lock() {
            state.shutdown = true;
            cvar.notify_all();
        }
    }
}

pub fn metric_value(res: &SystemResources, metric: &ResourceMetric) -> f64 {
    match metric {
        ResourceMetric::RamPercent => res.ram_percent,
        ResourceMetric::RamUsedGb => res.ram_used_gb,
    }
}

pub fn should_fire_trigger(
    current_value: f64,
    threshold: f64,
    last_fired: Option<Instant>,
    now: Instant,
    interval_seconds: u64,
) -> bool {
    if current_value <= threshold {
        return false;
    }
    let cooldown = Duration::from_secs(interval_seconds.max(1));
    match last_fired {
        None => true,
        Some(prev) => now.saturating_duration_since(prev) >= cooldown,
    }
}

pub fn validate_trigger_fields(
    trigger: &ResourceTrigger,
    res: Option<&SystemResources>,
) -> Result<(), String> {
    if trigger.name.trim().is_empty() {
        return Err("Trigger name is required.".to_string());
    }
    if trigger.sound_id.trim().is_empty() {
        return Err("Please select a sound to play.".to_string());
    }
    if trigger.interval_seconds < 1 || trigger.interval_seconds > 86_400 {
        return Err("Interval between plays must be between 1 and 86400 seconds.".to_string());
    }
    if !trigger.threshold.is_finite() {
        return Err("Threshold must be a valid number.".to_string());
    }
    match trigger.metric {
        ResourceMetric::RamPercent => {
            if trigger.threshold <= 0.0 || trigger.threshold >= 100.0 {
                return Err("RAM percentage threshold must be between 1% and 99%.".to_string());
            }
        }
        ResourceMetric::RamUsedGb => {
            let max_gb = res.map(|r| r.ram_total_gb).unwrap_or(1024.0);
            if trigger.threshold <= 0.0 || trigger.threshold >= max_gb {
                return Err(format!(
                    "RAM GB threshold must be greater than 0 and below total RAM ({:.1} GB).",
                    max_gb
                ));
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn read_system_resources() -> Result<SystemResources, String> {
    use std::mem::size_of;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };

    unsafe {
        GlobalMemoryStatusEx(&mut status)
            .map_err(|e| format!("Failed to read Windows memory status: {e}"))?;
    }

    let total = status.ullTotalPhys;
    let avail = status.ullAvailPhys.min(total);
    let used = total.saturating_sub(avail);

    let ram_total_gb = total as f64 / BYTES_PER_GB;
    let ram_used_gb = used as f64 / BYTES_PER_GB;
    let ram_percent = if total > 0 {
        (used as f64 / total as f64) * 100.0
    } else {
        0.0
    };

    Ok(SystemResources {
        ram_used_bytes: used,
        ram_total_bytes: total,
        ram_used_gb,
        ram_total_gb,
        ram_percent,
    })
}

#[cfg(not(windows))]
pub fn read_system_resources() -> Result<SystemResources, String> {
    Err("System resource monitoring is only supported on Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_windows_memory_stats() {
        let res = read_system_resources().expect("read system memory");
        assert!(res.ram_total_bytes > 0);
        assert!(res.ram_used_bytes <= res.ram_total_bytes);
        assert!(res.ram_percent >= 0.0 && res.ram_percent <= 100.0);
        assert!(res.ram_used_gb <= res.ram_total_gb + 0.001);
    }

    #[test]
    fn trigger_threshold_and_interval_cooldown() {
        let t0 = Instant::now();
        // Below or equal threshold should not fire
        assert!(!should_fire_trigger(80.0, 80.0, None, t0, 5));
        // Above threshold fires immediately when never fired
        assert!(should_fire_trigger(80.5, 80.0, None, t0, 5));
        // Before interval elapses, should not repeat
        assert!(!should_fire_trigger(
            85.0,
            80.0,
            Some(t0),
            t0 + Duration::from_secs(4),
            5
        ));
        // Once interval elapses, repeats
        assert!(should_fire_trigger(
            85.0,
            80.0,
            Some(t0),
            t0 + Duration::from_secs(5),
            5
        ));
    }
}
