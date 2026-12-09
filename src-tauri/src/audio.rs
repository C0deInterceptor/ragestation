use rodio::cpal::traits::HostTrait;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Cursor};
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const MAX_CACHE_FILE_BYTES: u64 = 25 * 1024 * 1024; // 25 MB per file

enum AudioCommand {
    Play {
        path: String,
        volume: f32,
        reply: Sender<Result<(), String>>,
    },
    StopAll {
        reply: Sender<()>,
    },
    ValidateFile {
        path: String,
        reply: Sender<Result<(), String>>,
    },
    InvalidateCache {
        path: String,
    },
    DefaultDeviceChanged,
    Shutdown,
}

#[derive(Clone)]
pub struct AudioEngine {
    tx: Sender<AudioCommand>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let watcher_tx = tx.clone();

        thread::Builder::new()
            .name("rage-audio".to_string())
            .spawn(move || {
                #[cfg(windows)]
                let _com_guard = win_audio::init_com_and_watcher(watcher_tx);
                #[cfg(not(windows))]
                let _ = watcher_tx;

                let mut stream_state: Option<(OutputStream, OutputStreamHandle)> = None;
                let mut active_device_id: Option<String> = None;
                let mut sinks: Vec<Sink> = Vec::new();
                let mut cache: HashMap<String, Arc<Vec<u8>>> = HashMap::new();

                if let Ok((stream, handle, dev_id)) = open_default_output_stream() {
                    stream_state = Some((stream, handle));
                    active_device_id = dev_id;
                }

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        AudioCommand::Play {
                            path,
                            volume,
                            reply,
                        } => {
                            sinks.retain(|s| !s.empty());

                            let current_id = get_default_render_device_id();
                            let needs_reopen = match (&stream_state, &active_device_id, &current_id)
                            {
                                (None, _, _) => true,
                                (Some(_), Some(active), Some(curr)) => active != curr,
                                (Some(_), None, Some(_)) => true,
                                (Some(_), Some(_), None) => true,
                                (Some(_), None, None) => false,
                            };

                            if needs_reopen {
                                sinks.clear();
                                stream_state = None;
                                active_device_id = None;
                                if let Ok((stream, handle, dev_id)) = open_default_output_stream() {
                                    stream_state = Some((stream, handle));
                                    active_device_id = dev_id;
                                }
                            }

                            let mut result = match stream_state.as_ref() {
                                None => Err("No audio output device available.".to_string()),
                                Some((_, handle)) => {
                                    play_on_handle(handle, &path, volume, &mut sinks, &mut cache)
                                }
                            };

                            // Retry once if the active output device was invalidated mid-playback.
                            if let Err(ref err) = result {
                                if err.starts_with("Failed to initialize audio playback sink") {
                                    sinks.clear();
                                    stream_state = None;
                                    active_device_id = None;
                                    if let Ok((stream, handle, dev_id)) =
                                        open_default_output_stream()
                                    {
                                        stream_state = Some((stream, handle));
                                        active_device_id = dev_id;
                                        if let Some((_, ref handle_ref)) = stream_state {
                                            result = play_on_handle(
                                                handle_ref,
                                                &path,
                                                volume,
                                                &mut sinks,
                                                &mut cache,
                                            );
                                        }
                                    }
                                }
                            }

                            let _ = reply.send(result);
                        }
                        AudioCommand::StopAll { reply } => {
                            for sink in sinks.drain(..) {
                                sink.stop();
                            }
                            let _ = reply.send(());
                        }
                        AudioCommand::ValidateFile { path, reply } => {
                            let res = validate_audio_file(&path);
                            let _ = reply.send(res);
                        }
                        AudioCommand::InvalidateCache { path } => {
                            cache.remove(&path);
                        }
                        AudioCommand::DefaultDeviceChanged => {
                            sinks.clear();
                            stream_state = None;
                            active_device_id = None;
                        }
                        AudioCommand::Shutdown => {
                            for sink in sinks.drain(..) {
                                sink.stop();
                            }
                            break;
                        }
                    }
                }
            })
            .expect("Failed to spawn audio thread");

        Self { tx }
    }

    pub fn play(&self, path: String, volume: f32) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(AudioCommand::Play {
                path,
                volume: volume.clamp(0.0, 1.0),
                reply: reply_tx,
            })
            .map_err(|_| "Audio engine is not running.".to_string())?;

        reply_rx
            .recv()
            .map_err(|_| "Audio engine did not respond.".to_string())?
    }

    pub fn stop_all(&self) {
        let (reply_tx, reply_rx) = mpsc::channel();
        if self
            .tx
            .send(AudioCommand::StopAll { reply: reply_tx })
            .is_ok()
        {
            let _ = reply_rx.recv();
        }
    }

    pub fn validate_file(&self, path: String) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(AudioCommand::ValidateFile {
                path,
                reply: reply_tx,
            })
            .map_err(|_| "Audio engine is not running.".to_string())?;

        reply_rx
            .recv()
            .map_err(|_| "Audio engine did not respond.".to_string())?
    }

    pub fn invalidate_cache(&self, path: String) {
        let _ = self.tx.send(AudioCommand::InvalidateCache { path });
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(AudioCommand::Shutdown);
    }
}

fn open_default_output_stream() -> Result<(OutputStream, OutputStreamHandle, Option<String>), String>
{
    let host = rodio::cpal::default_host();

    for attempt in 0..3 {
        if let Some(device) = host.default_output_device() {
            let dev_id = get_default_render_device_id();
            match OutputStream::try_from_device(&device) {
                Ok((stream, handle)) => return Ok((stream, handle, dev_id)),
                Err(_) if attempt < 2 => {
                    thread::sleep(Duration::from_millis(35));
                    continue;
                }
                Err(_) => break,
            }
        } else if attempt < 2 {
            thread::sleep(Duration::from_millis(35));
        }
    }

    OutputStream::try_default()
        .map(|(stream, handle)| (stream, handle, None))
        .map_err(|e| format!("No audio output device available: {e}"))
}

#[cfg(windows)]
fn get_default_render_device_id() -> Option<String> {
    win_audio::get_default_render_device_id()
}

#[cfg(not(windows))]
fn get_default_render_device_id() -> Option<String> {
    None
}

#[cfg(windows)]
mod win_audio {
    use super::AudioCommand;
    use std::sync::mpsc::Sender;
    use windows::core::{implement, PCWSTR};
    use windows::Win32::Media::Audio::{
        eConsole, eMultimedia, eRender, IMMDeviceEnumerator, IMMNotificationClient,
        IMMNotificationClient_Impl, MMDeviceEnumerator, DEVICE_STATE, EDataFlow, ERole,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

    #[implement(IMMNotificationClient)]
    struct AudioDeviceChangeClient {
        tx: Sender<AudioCommand>,
    }

    impl IMMNotificationClient_Impl for AudioDeviceChangeClient {
        fn OnDeviceStateChanged(
            &self,
            _pwstrdeviceid: &PCWSTR,
            _dwnewstate: DEVICE_STATE,
        ) -> windows::core::Result<()> {
            Ok(())
        }

        fn OnDeviceAdded(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
            Ok(())
        }

        fn OnDeviceRemoved(&self, _pwstrdeviceid: &PCWSTR) -> windows::core::Result<()> {
            Ok(())
        }

        fn OnDefaultDeviceChanged(
            &self,
            flow: EDataFlow,
            role: ERole,
            _pwstrdefaultdeviceid: &PCWSTR,
        ) -> windows::core::Result<()> {
            if flow == eRender && (role == eConsole || role == eMultimedia) {
                let _ = self.tx.send(AudioCommand::DefaultDeviceChanged);
            }
            Ok(())
        }

        fn OnPropertyValueChanged(
            &self,
            _pwstrdeviceid: &PCWSTR,
            _key: &PROPERTYKEY,
        ) -> windows::core::Result<()> {
            Ok(())
        }
    }

    pub struct ComAudioGuard {
        com_initialized: bool,
        enumerator: Option<IMMDeviceEnumerator>,
        client: Option<IMMNotificationClient>,
    }

    impl Drop for ComAudioGuard {
        fn drop(&mut self) {
            unsafe {
                if let (Some(ref enumerator), Some(ref client)) = (&self.enumerator, &self.client) {
                    let _ = enumerator.UnregisterEndpointNotificationCallback(client);
                }
                self.client = None;
                self.enumerator = None;
                if self.com_initialized {
                    CoUninitialize();
                }
            }
        }
    }

    pub fn init_com_and_watcher(tx: Sender<AudioCommand>) -> ComAudioGuard {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let com_initialized = hr.is_ok();

            let enumerator: Option<IMMDeviceEnumerator> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            let mut client_out: Option<IMMNotificationClient> = None;

            if let Some(ref enum_ref) = enumerator {
                let client: IMMNotificationClient = AudioDeviceChangeClient { tx }.into();
                if enum_ref
                    .RegisterEndpointNotificationCallback(&client)
                    .is_ok()
                {
                    client_out = Some(client);
                }
            }

            ComAudioGuard {
                com_initialized,
                enumerator,
                client: client_out,
            }
        }
    }

    pub fn get_default_render_device_id() -> Option<String> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()?;
            let id_pwstr = device.GetId().ok()?;
            let id_str = id_pwstr.to_string().ok();
            CoTaskMemFree(Some(id_pwstr.0 as *const _));
            id_str
        }
    }
}

fn validate_audio_file(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("Audio file not found: {}", path));
    }
    let file =
        fs::File::open(p).map_err(|e| format!("Failed to open audio file '{}': {}", path, e))?;
    Decoder::new(BufReader::new(file))
        .map(|_| ())
        .map_err(|e| format!("Unsupported or corrupted audio file: {e}"))
}

fn play_on_handle(
    handle: &OutputStreamHandle,
    path: &str,
    volume: f32,
    sinks: &mut Vec<Sink>,
    cache: &mut HashMap<String, Arc<Vec<u8>>>,
) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        cache.remove(path);
        return Err(format!("Audio file is missing: {}", path));
    }

    let sink = Sink::try_new(handle)
        .map_err(|e| format!("Failed to initialize audio playback sink: {e}"))?;
    sink.set_volume(volume);

    if let Some(bytes) = cache.get(path) {
        let cursor = Cursor::new(ArcBytes(Arc::clone(bytes)));
        match Decoder::new(cursor) {
            Ok(source) => {
                sink.append(source);
                sinks.push(sink);
                return Ok(());
            }
            Err(_) => {
                cache.remove(path);
            }
        }
    }

    let metadata = fs::metadata(p)
        .map_err(|e| format!("Cannot read audio file metadata '{}': {}", path, e))?;

    if metadata.len() <= MAX_CACHE_FILE_BYTES {
        let data =
            fs::read(p).map_err(|e| format!("Failed to read audio file '{}': {}", path, e))?;
        let arc_data = Arc::new(data);
        let source = Decoder::new(Cursor::new(ArcBytes(Arc::clone(&arc_data))))
            .map_err(|e| format!("Failed to decode audio file '{}': {}", path, e))?;
        cache.insert(path.to_string(), arc_data);
        sink.append(source);
        sinks.push(sink);
    } else {
        let file =
            fs::File::open(p).map_err(|e| format!("Failed to open audio file '{}': {}", path, e))?;
        let source = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("Failed to decode audio file '{}': {}", path, e))?;
        sink.append(source);
        sinks.push(sink);
    }

    Ok(())
}

/// Cursor wrapper for Arc<Vec<u8>> so Decoder receives 'static + Send + Sync + Read + Seek
#[derive(Clone)]
struct ArcBytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for ArcBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_engine_lifecycle_and_default_device_probe() {
        let engine = AudioEngine::new();
        assert!(engine.validate_file("non_existent_audio_12345.wav".into()).is_err());
        engine.stop_all();
        engine.shutdown();
    }
}
