use crate::audio::AudioEngine;
use crate::config::{ensure_dir_exists, SoundItem};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationResult {
    pub migrated_count: usize,
    pub skipped_count: usize,
    pub warnings: Vec<String>,
}

/// Checks whether `child` is located inside `parent` using canonical paths when available.
pub fn is_path_inside_dir(child: &Path, parent: &Path) -> bool {
    let norm_child = fs::canonicalize(child).unwrap_or_else(|_| child.to_path_buf());
    let norm_parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    norm_child.starts_with(&norm_parent)
}

/// Generates a non-colliding file path inside `target_dir` so existing files are never silently overwritten.
pub fn unique_destination_path(target_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = target_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("sound");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");

    let mut counter: u32 = 1;
    loop {
        let next_name = if ext.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, ext)
        };
        let next_path = target_dir.join(next_name);
        if !next_path.exists() {
            return next_path;
        }
        counter += 1;
    }
}

/// Validates and imports an audio file into `sounds_dir` without overwriting existing files.
pub fn import_sound_file(
    source_path: &Path,
    sounds_dir: &Path,
    audio: &AudioEngine,
) -> Result<(PathBuf, bool), String> {
    if !source_path.exists() {
        return Err(format!("Selected file does not exist: {}", source_path.display()));
    }
    if !source_path.is_file() {
        return Err(format!("Selected path is not a file: {}", source_path.display()));
    }

    audio.validate_file(source_path.to_string_lossy().to_string())?;
    ensure_dir_exists(sounds_dir)?;

    if is_path_inside_dir(source_path, sounds_dir) {
        return Ok((source_path.to_path_buf(), true));
    }

    let file_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sound.wav");

    let dest_path = unique_destination_path(sounds_dir, file_name);
    fs::copy(source_path, &dest_path).map_err(|e| {
        format!(
            "Failed to copy '{}' to '{}': {}",
            source_path.display(),
            dest_path.display(),
            e
        )
    })?;

    Ok((dest_path, true))
}

/// Safely removes a managed audio file if no remaining sound entry references it.
pub fn cleanup_managed_file_if_unused(
    removed_sound: &SoundItem,
    remaining_sounds: &[SoundItem],
    sounds_dir: &Path,
) {
    let path = Path::new(&removed_sound.file_path);
    if !removed_sound.is_managed && !is_path_inside_dir(path, sounds_dir) {
        return;
    }
    if !is_path_inside_dir(path, sounds_dir) {
        return;
    }

    let still_referenced = remaining_sounds
        .iter()
        .any(|s| s.file_path.eq_ignore_ascii_case(&removed_sound.file_path));

    if !still_referenced && path.exists() {
        let _ = fs::remove_file(path);
    }
}

/// Migrates managed sound files from `old_dir` to `new_dir` without overwriting existing files.
pub fn migrate_sounds_directory(
    sounds: &mut [SoundItem],
    old_dir: &Path,
    new_dir: &Path,
    move_files: bool,
    audio: &AudioEngine,
) -> Result<MigrationResult, String> {
    ensure_dir_exists(new_dir)?;

    let mut migrated_count = 0usize;
    let mut skipped_count = 0usize;
    let mut warnings = Vec::new();
    let mut old_paths_to_remove: Vec<PathBuf> = Vec::new();

    for sound in sounds.iter_mut() {
        let current_path = PathBuf::from(&sound.file_path);
        let belongs_to_old = sound.is_managed || is_path_inside_dir(&current_path, old_dir);

        if !belongs_to_old {
            skipped_count += 1;
            continue;
        }

        if is_path_inside_dir(&current_path, new_dir) {
            skipped_count += 1;
            continue;
        }

        if !current_path.exists() {
            warnings.push(format!(
                "Missing file for '{}': {}",
                sound.name,
                current_path.display()
            ));
            skipped_count += 1;
            continue;
        }

        let file_name = current_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("sound.wav");
        let dest_path = unique_destination_path(new_dir, file_name);

        match fs::copy(&current_path, &dest_path) {
            Ok(_) => {
                audio.invalidate_cache(sound.file_path.clone());
                old_paths_to_remove.push(current_path);
                sound.file_path = dest_path.to_string_lossy().to_string();
                sound.is_managed = true;
                migrated_count += 1;
            }
            Err(e) => {
                warnings.push(format!(
                    "Failed to migrate '{}': {}",
                    sound.name, e
                ));
                skipped_count += 1;
            }
        }
    }

    if move_files {
        for old_path in old_paths_to_remove {
            let still_used = sounds
                .iter()
                .any(|s| Path::new(&s.file_path) == old_path.as_path());
            if !still_used && old_path.exists() {
                let _ = fs::remove_file(old_path);
            }
        }
    }

    Ok(MigrationResult {
        migrated_count,
        skipped_count,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_test_wav(path: &Path) {
        // Minimal valid 1-channel 8-bit PCM WAV header + 16 samples
        let mut data = Vec::new();
        data.extend_from_slice(b"RIFF");
        data.extend_from_slice(&(36u32 + 16u32).to_le_bytes());
        data.extend_from_slice(b"WAVE");
        data.extend_from_slice(b"fmt ");
        data.extend_from_slice(&16u32.to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes()); // PCM
        data.extend_from_slice(&1u16.to_le_bytes()); // Mono
        data.extend_from_slice(&8000u32.to_le_bytes()); // Sample rate
        data.extend_from_slice(&8000u32.to_le_bytes()); // Byte rate
        data.extend_from_slice(&1u16.to_le_bytes()); // Block align
        data.extend_from_slice(&8u16.to_le_bytes()); // Bits per sample
        data.extend_from_slice(b"data");
        data.extend_from_slice(&16u32.to_le_bytes());
        data.extend_from_slice(&[128u8; 16]);
        fs::write(path, data).expect("write test wav");
    }

    #[test]
    fn unique_destination_never_overwrites() {
        let base = std::env::temp_dir().join(format!("rage_test_unique_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();

        let p1 = unique_destination_path(&base, "boom.wav");
        assert_eq!(p1.file_name().unwrap().to_str().unwrap(), "boom.wav");
        fs::write(&p1, b"first").unwrap();

        let p2 = unique_destination_path(&base, "boom.wav");
        assert_eq!(p2.file_name().unwrap().to_str().unwrap(), "boom_1.wav");
        fs::write(&p2, b"second").unwrap();

        let p3 = unique_destination_path(&base, "boom.wav");
        assert_eq!(p3.file_name().unwrap().to_str().unwrap(), "boom_2.wav");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn import_validate_and_cleanup_external_safe() {
        let root = std::env::temp_dir().join(format!("rage_test_import_{}", uuid::Uuid::new_v4()));
        let ext_dir = root.join("external");
        let managed_dir = root.join("managed");
        let new_dir = root.join("new_managed");
        fs::create_dir_all(&ext_dir).unwrap();

        let ext_wav = ext_dir.join("scream.wav");
        write_test_wav(&ext_wav);

        let bad_file = ext_dir.join("corrupt.wav");
        fs::write(&bad_file, b"not audio").unwrap();

        let audio = AudioEngine::new();
        assert!(import_sound_file(&bad_file, &managed_dir, &audio).is_err());

        let (imported_path, is_managed) =
            import_sound_file(&ext_wav, &managed_dir, &audio).expect("valid import");
        assert!(is_managed);
        assert!(imported_path.exists());
        assert!(is_path_inside_dir(&imported_path, &managed_dir));

        let mut sounds = vec![SoundItem {
            id: "1".into(),
            name: "Scream".into(),
            sound_text: None,
            animation_type: crate::config::AnimationType::Random,
            file_path: imported_path.to_string_lossy().to_string(),
            volume: 1.0,
            shortcut: None,
            is_managed: true,
            created_at: 0,
        }];

        // Migrate to new_dir
        let mig = migrate_sounds_directory(&mut sounds, &managed_dir, &new_dir, true, &audio)
            .expect("migration");
        assert_eq!(mig.migrated_count, 1);
        assert!(!imported_path.exists());
        assert!(Path::new(&sounds[0].file_path).exists());
        assert!(is_path_inside_dir(Path::new(&sounds[0].file_path), &new_dir));

        // External original file must remain untouched
        assert!(ext_wav.exists());

        // Cleanup external sound entry should NEVER delete external file
        let ext_item = SoundItem {
            id: "2".into(),
            name: "External".into(),
            sound_text: None,
            animation_type: crate::config::AnimationType::Random,
            file_path: ext_wav.to_string_lossy().to_string(),
            volume: 1.0,
            shortcut: None,
            is_managed: false,
            created_at: 0,
        };
        cleanup_managed_file_if_unused(&ext_item, &[], &new_dir);
        assert!(ext_wav.exists());

        audio.shutdown();
        let _ = fs::remove_dir_all(&root);
    }
}
