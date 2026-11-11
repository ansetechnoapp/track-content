use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const MAX_SOURCE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_PREVIEW_BYTES: u64 = 320 * 1024 * 1024;
const MAX_PREVIEW_DURATION_SECONDS: &str = "1800";
const MAX_PREVIEW_PROCESS_DURATION: Duration = Duration::from_secs(300);
const MAX_PREVIEW_DIAGNOSTIC_BYTES: usize = 64 * 1024;
// WinMM truncates the playhead to whole milliseconds; allow only that final 1 ms.
const PLAY_END_TOLERANCE_MS: u64 = 1;

struct PcmWave {
    bytes: Vec<u8>,
    data_offset: usize,
    data_bytes: usize,
    sample_rate: u32,
    bytes_per_second: u32,
    block_align: usize,
}

pub struct PreparedAudioPreview(PcmWave);

fn read_pcm_wave(path: &Path) -> Result<PcmWave, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Le fichier audio temporaire est absent : {error}"))?;
    if !metadata.is_file() || metadata.len() < 44 || metadata.len() > MAX_PREVIEW_BYTES {
        return Err("L’aperçu WAV dépasse 320 Mio ou ne contient pas de données audio.".to_owned());
    }
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Impossible de lire l’aperçu WAV : {error}"))?;
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(
            "FFmpeg a produit un fichier qui n’est pas un conteneur WAV RIFF valide.".to_owned(),
        );
    }
    let riff_end = 8usize
        .checked_add(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| "La taille RIFF de l’aperçu WAV est invalide.".to_owned())?;
    let mut cursor = 12usize;
    let mut pcm_format = None;
    let mut data = None;
    while cursor.checked_add(8).is_some_and(|end| end <= riff_end) {
        let chunk_size =
            u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap()) as usize;
        let chunk_start = cursor + 8;
        let chunk_end = chunk_start
            .checked_add(chunk_size)
            .filter(|end| *end <= riff_end)
            .ok_or_else(|| "Un bloc de l’aperçu WAV dépasse la taille RIFF déclarée.".to_owned())?;
        match &bytes[cursor..cursor + 4] {
            b"fmt " if chunk_size >= 16 => {
                let format =
                    u16::from_le_bytes(bytes[chunk_start..chunk_start + 2].try_into().unwrap());
                let channels =
                    u16::from_le_bytes(bytes[chunk_start + 2..chunk_start + 4].try_into().unwrap());
                let sample_rate =
                    u32::from_le_bytes(bytes[chunk_start + 4..chunk_start + 8].try_into().unwrap());
                let bytes_per_second = u32::from_le_bytes(
                    bytes[chunk_start + 8..chunk_start + 12].try_into().unwrap(),
                );
                let block_align = u16::from_le_bytes(
                    bytes[chunk_start + 12..chunk_start + 14]
                        .try_into()
                        .unwrap(),
                );
                let bits_per_sample = u16::from_le_bytes(
                    bytes[chunk_start + 14..chunk_start + 16]
                        .try_into()
                        .unwrap(),
                );
                if format != 1
                    || !(1..=2).contains(&channels)
                    || sample_rate == 0
                    || bits_per_sample != 16
                    || block_align != channels * 2
                    || bytes_per_second != sample_rate * u32::from(block_align)
                {
                    return Err(
                        "L’aperçu WAV doit être en PCM 16 bits mono/stéréo à cadence cohérente."
                            .to_owned(),
                    );
                }
                pcm_format = Some((sample_rate, bytes_per_second, usize::from(block_align)));
            }
            b"data" => data = Some((chunk_start, chunk_size)),
            _ => {}
        }
        cursor = chunk_end + (chunk_size & 1);
    }
    let (sample_rate, bytes_per_second, block_align) = pcm_format
        .ok_or_else(|| "L’aperçu WAV ne contient pas de format PCM pris en charge.".to_owned())?;
    let (data_offset, data_bytes) =
        data.ok_or_else(|| "L’aperçu WAV ne contient pas de bloc audio.".to_owned())?;
    if data_bytes == 0 || data_bytes % block_align != 0 {
        return Err(
            "Le bloc audio WAV est vide ou ne se termine pas sur une trame PCM complète."
                .to_owned(),
        );
    }
    Ok(PcmWave {
        bytes,
        data_offset,
        data_bytes,
        sample_rate,
        bytes_per_second,
        block_align,
    })
}

fn remove_preview_after_failure(path: &Path, error: String) -> String {
    match std::fs::remove_file(path) {
        Ok(()) => error,
        Err(cleanup_error) if cleanup_error.kind() == std::io::ErrorKind::NotFound => error,
        Err(cleanup_error) => format!(
            "{error} Le fichier WAV temporaire {} n’a pas pu être supprimé : {cleanup_error}",
            path.display()
        ),
    }
}

pub fn prepare_audio_preview_wave(path: &Path) -> Result<PreparedAudioPreview, String> {
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Le WAV temporaire est introuvable : {error}"))?;
    read_pcm_wave(&canonical).map(PreparedAudioPreview)
}

pub fn prepare_preview_cancellable(
    source: &Path,
    expected_sha256: &str,
    ffmpeg: &Path,
    cancelled: Option<&AtomicBool>,
) -> Result<PathBuf, String> {
    let metadata = std::fs::metadata(source)
        .map_err(|error| format!("Impossible de lire les métadonnées audio : {error}"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err("L’audio doit être un fichier non vide de 200 Mio maximum.".to_owned());
    }
    if expected_sha256.len() != 64 || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(
            "L’empreinte SHA-256 enregistrée pour cet audio est absente ou invalide.".to_owned(),
        );
    }
    let mut source_file = std::fs::File::open(source)
        .map_err(|error| format!("Impossible d’ouvrir l’audio Desktop : {error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if cancelled.is_some_and(|cancelled| cancelled.load(Ordering::Acquire)) {
            return Err("La préparation de l’écoute audio a été annulée.".to_owned());
        }
        let read = source_file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de vérifier l’audio Desktop : {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual_sha256 = format!("{:x}", hasher.finalize());
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err("L’empreinte de l’audio ne correspond plus au résultat enregistré.".to_owned());
    }

    let cache_directory = std::env::temp_dir()
        .join("TrackContentDesktop")
        .join("AudioPreview");
    std::fs::create_dir_all(&cache_directory)
        .map_err(|error| format!("Impossible de préparer le cache audio temporaire : {error}"))?;
    let destination = cache_directory.join(format!("{}.wav", uuid::Uuid::new_v4()));
    let mut command = Command::new(ffmpeg);
    crate::worker::hide_background_console(&mut command);
    command
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-n", "-i"])
        .arg(source)
        .args([
            "-vn",
            "-t",
            MAX_PREVIEW_DURATION_SECONDS,
            "-ac",
            "2",
            "-ar",
            "44100",
            "-c:a",
            "pcm_s16le",
            "-f",
            "wav",
        ])
        .arg(&destination)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let output = match crate::worker::run_media_command_cancellable(
        &mut command,
        MAX_PREVIEW_DIAGNOSTIC_BYTES,
        MAX_PREVIEW_DIAGNOSTIC_BYTES,
        MAX_PREVIEW_PROCESS_DURATION,
        cancelled,
    ) {
        Ok(output) => output,
        Err(error) => {
            return Err(remove_preview_after_failure(&destination, error));
        }
    };
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        let error = if detail.is_empty() {
            "FFmpeg n’a pas pu convertir cet audio en aperçu lisible.".to_owned()
        } else {
            format!(
                "FFmpeg n’a pas pu préparer l’écoute audio : {}",
                detail.chars().take(800).collect::<String>()
            )
        };
        return Err(remove_preview_after_failure(&destination, error));
    }
    if let Err(error) = validate_wave_preview(&destination) {
        return Err(remove_preview_after_failure(&destination, error));
    }
    Ok(destination)
}

fn validate_wave_preview(path: &Path) -> Result<u64, String> {
    Ok(read_pcm_wave(path)?.bytes.len() as u64)
}

pub struct AudioPlayer {
    opened: bool,
    playing: bool,
    paused: bool,
    duration_ms: u64,
    position_ms: u64,
    volume_percent: u8,
    session: Option<wave_out::Session>,
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self {
            opened: false,
            playing: false,
            paused: false,
            duration_ms: 0,
            position_ms: 0,
            volume_percent: 100,
            session: None,
        }
    }
}

fn wave_out_volume_for_percent(percent: u8) -> u32 {
    let channel = (u32::from(percent.min(100)) * u32::from(u16::MAX)) / 100;
    channel | (channel << 16)
}

impl AudioPlayer {
    pub fn is_open(&self) -> bool {
        self.opened
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn is_paused(&self) -> bool {
        self.paused
    }
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }
    pub fn position_ms(&self) -> u64 {
        self.position_ms
    }
    pub fn volume_percent(&self) -> u8 {
        self.volume_percent
    }

    pub fn set_volume_percent(&mut self, percent: u8) -> Result<(), String> {
        let percent = percent.min(100);
        if let Some(session) = self.session.as_mut() {
            wave_out::set_volume(session, wave_out_volume_for_percent(percent))?;
        }
        self.volume_percent = percent;
        Ok(())
    }

    #[cfg(test)]
    pub fn open(&mut self, path: &Path) -> Result<u64, String> {
        self.close()?;
        let wave = prepare_audio_preview_wave(path)?.0;
        self.open_wave(wave)
    }

    pub fn open_prepared(&mut self, preview: PreparedAudioPreview) -> Result<u64, String> {
        self.close()?;
        self.open_wave(preview.0)
    }

    fn open_wave(&mut self, wave: PcmWave) -> Result<u64, String> {
        let session = wave_out::open(wave, wave_out_volume_for_percent(self.volume_percent))?;
        let duration_ms = wave_out::duration_ms(&session).min(1_800_000);
        if duration_ms == 0 {
            if let Err(close_error) = wave_out::close(session) {
                return Err(format!(
                    "La durée de l’aperçu audio est nulle. Le nettoyage du lecteur a aussi échoué : {close_error}"
                ));
            }
            return Err("La durée de l’aperçu audio est nulle.".to_owned());
        }
        self.session = Some(session);
        self.opened = true;
        self.duration_ms = duration_ms;
        self.position_ms = 0;
        self.playing = false;
        self.paused = false;
        Ok(duration_ms)
    }

    pub fn play(&mut self) -> Result<(), String> {
        if !self.opened {
            return Err("Prépare d’abord un aperçu audio.".to_owned());
        }
        if self.position_ms >= self.duration_ms {
            wave_out::seek(self.session.as_mut().expect("open session"), 0)?;
            self.position_ms = 0;
        }
        let session = self.session.as_mut().expect("open session");
        if self.paused {
            wave_out::resume(session)?;
        } else {
            wave_out::play(session)?;
        }
        self.playing = true;
        self.paused = false;
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), String> {
        if self.opened && self.playing {
            wave_out::pause(self.session.as_mut().expect("open session"))?;
            self.playing = false;
            self.paused = true;
        }
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), String> {
        if self.opened {
            wave_out::stop(self.session.as_mut().expect("open session"))?;
        }
        self.playing = false;
        self.paused = false;
        self.position_ms = 0;
        Ok(())
    }

    pub fn seek(&mut self, position_ms: u64) -> Result<(), String> {
        if !self.opened {
            return Err("Prépare d’abord un aperçu audio.".to_owned());
        }
        if self.playing {
            return Err("Mets l’audio en pause avant de déplacer sa position.".to_owned());
        }
        let position_ms = position_ms.min(self.duration_ms);
        wave_out::seek(self.session.as_mut().expect("open session"), position_ms)?;
        self.position_ms = position_ms;
        self.paused = false;
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<u64, String> {
        if self.opened {
            let session = self.session.as_mut().expect("open session");
            self.position_ms = wave_out::position_ms(session)?.min(self.duration_ms);
            if self.playing
                && self.duration_ms > 0
                && self.position_ms + PLAY_END_TOLERANCE_MS >= self.duration_ms
            {
                self.position_ms = self.duration_ms;
                self.playing = false;
                self.paused = false;
            }
        }
        Ok(self.position_ms)
    }

    pub fn close(&mut self) -> Result<(), String> {
        let close_result = self.session.take().map(wave_out::close).unwrap_or(Ok(()));
        self.opened = false;
        self.playing = false;
        self.paused = false;
        self.duration_ms = 0;
        self.position_ms = 0;
        close_result
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            eprintln!("Échec de fermeture du lecteur audio : {error}");
        }
    }
}

#[cfg(windows)]
mod wave_out {
    use std::ffi::c_void;
    use std::mem::{align_of, offset_of, size_of};
    use std::ptr;

    use super::PcmWave;

    const WAVE_MAPPER: u32 = u32::MAX;
    const TIME_MS: u32 = 0x0001;
    const TIME_SAMPLES: u32 = 0x0002;
    const TIME_BYTES: u32 = 0x0004;

    #[repr(C)]
    struct WaveFormatEx {
        format_tag: u16,
        channels: u16,
        samples_per_second: u32,
        average_bytes_per_second: u32,
        block_align: u16,
        bits_per_sample: u16,
        extra_size: u16,
    }

    #[repr(C)]
    struct WaveHeader {
        data: *mut i8,
        buffer_length: u32,
        bytes_recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut WaveHeader,
        reserved: usize,
    }

    #[repr(C)]
    struct MmTime {
        kind: u32,
        value: u32,
        extra: u32,
    }

    // These are the WinMM layouts passed across the FFI boundary. `WAVEHDR`'s
    // size is passed to WinMM, so assert its pointer-width-dependent ABI here.
    const _: () = {
        assert!(offset_of!(WaveHeader, data) == 0);
        assert!(offset_of!(WaveHeader, buffer_length) == size_of::<usize>());
        assert!(offset_of!(WaveHeader, bytes_recorded) == size_of::<usize>() + 4);
        assert!(offset_of!(WaveHeader, user) == size_of::<usize>() + 8);
        assert!(offset_of!(WaveHeader, flags) == size_of::<usize>() * 2 + 8);
        assert!(offset_of!(WaveHeader, loops) == size_of::<usize>() * 2 + 12);
        assert!(offset_of!(WaveHeader, next) == size_of::<usize>() * 2 + 16);
        assert!(offset_of!(WaveHeader, reserved) == size_of::<usize>() * 3 + 16);
        assert!(size_of::<WaveHeader>() == size_of::<usize>() * 4 + 16);
        assert!(align_of::<WaveHeader>() == align_of::<usize>());
        assert!(offset_of!(MmTime, value) == 4);
        assert!(offset_of!(MmTime, extra) == 8);
        assert!(size_of::<MmTime>() == 12);
        assert!(offset_of!(WaveFormatEx, samples_per_second) == 4);
        assert!(offset_of!(WaveFormatEx, average_bytes_per_second) == 8);
        assert!(offset_of!(WaveFormatEx, block_align) == 12);
        assert!(offset_of!(WaveFormatEx, bits_per_sample) == 14);
        assert!(offset_of!(WaveFormatEx, extra_size) == 16);
    };

    // The declarations mirror the WinMM ABI: UINT/MMRESULT/DWORD are 32-bit,
    // DWORD_PTR is pointer-sized, and the structures below use `repr(C)`.
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn waveOutOpen(
            handle: *mut *mut c_void,
            device_id: u32,
            format: *const WaveFormatEx,
            callback: usize,
            instance: usize,
            flags: u32,
        ) -> u32;
        fn waveOutPrepareHeader(
            handle: *mut c_void,
            header: *mut WaveHeader,
            header_size: u32,
        ) -> u32;
        fn waveOutWrite(handle: *mut c_void, header: *mut WaveHeader, header_size: u32) -> u32;
        fn waveOutPause(handle: *mut c_void) -> u32;
        fn waveOutRestart(handle: *mut c_void) -> u32;
        fn waveOutReset(handle: *mut c_void) -> u32;
        fn waveOutUnprepareHeader(
            handle: *mut c_void,
            header: *mut WaveHeader,
            header_size: u32,
        ) -> u32;
        fn waveOutGetPosition(handle: *mut c_void, time: *mut MmTime, time_size: u32) -> u32;
        fn waveOutSetVolume(handle: *mut c_void, volume: u32) -> u32;
        fn waveOutClose(handle: *mut c_void) -> u32;
    }

    fn checked(result: u32, action: &str) -> Result<(), String> {
        if result == 0 {
            Ok(())
        } else {
            Err(format!(
                "Le lecteur waveform audio Windows a refusé {action} (code {result})."
            ))
        }
    }

    pub struct Session {
        handle: *mut c_void,
        bytes: Option<Vec<u8>>,
        data_offset: usize,
        data_bytes: usize,
        sample_rate: u32,
        bytes_per_second: u32,
        block_align: usize,
        duration_ms: u64,
        current_offset: usize,
        header: Option<Box<WaveHeader>>,
        prepared: bool,
    }

    impl Session {
        fn header_mut(&mut self) -> &mut WaveHeader {
            self.header.as_deref_mut().expect("open session header")
        }

        fn prepare_from(&mut self, offset: usize) -> Result<(), String> {
            if self.prepared {
                // SAFETY: `handle` is the live handle returned by `waveOutOpen`; the
                // session owns the prepared header and buffer until reset/unprepare succeeds.
                checked(
                    unsafe { waveOutReset(self.handle) },
                    "arrêter avant de préparer le tampon",
                )?;
                // SAFETY: `header` is still allocated at a stable Box address, and reset returned
                // every queued buffer before this matching unprepare call.
                checked(
                    unsafe {
                        waveOutUnprepareHeader(
                            self.handle,
                            self.header_mut(),
                            size_of::<WaveHeader>() as u32,
                        )
                    },
                    "libérer le tampon audio",
                )?;
                self.prepared = false;
            }
            let aligned_offset = offset.min(self.data_bytes) / self.block_align * self.block_align;
            let remaining = self.data_bytes.saturating_sub(aligned_offset);
            if remaining == 0 {
                self.current_offset = aligned_offset;
                return Ok(());
            }
            let bytes = self.bytes.as_mut().expect("open session audio buffer");
            let data_start = self
                .data_offset
                .checked_add(aligned_offset)
                .filter(|start| *start < bytes.len())
                .ok_or_else(|| "Le début du tampon audio dépasse les données PCM.".to_owned())?;
            let buffer_length = u32::try_from(remaining)
                .map_err(|_| "Le tampon audio dépasse la limite WinMM de 4 Gio.".to_owned())?;
            let data = {
                // SAFETY: `data_start` is within the owned Vec, `remaining` is bounded by the
                // parsed data chunk, and the Vec is never resized while WinMM has this pointer.
                unsafe { bytes.as_mut_ptr().add(data_start) as *mut i8 }
            };
            let handle = self.handle;
            let header = self.header_mut();
            header.data = data;
            header.buffer_length = buffer_length;
            header.bytes_recorded = 0;
            header.user = 0;
            header.flags = 0;
            header.loops = 0;
            header.next = ptr::null_mut();
            header.reserved = 0;
            // SAFETY: `header` and its PCM data are both owned by this session and remain
            // allocated at stable addresses until `waveOutUnprepareHeader` succeeds.
            checked(
                unsafe { waveOutPrepareHeader(handle, header, size_of::<WaveHeader>() as u32) },
                "préparer le tampon audio",
            )?;
            self.prepared = true;
            self.current_offset = aligned_offset;
            Ok(())
        }

        fn shutdown(&mut self) -> Result<(), String> {
            if self.handle.is_null() {
                return Ok(());
            }
            // SAFETY: `handle` remains open and is exclusively owned by this session; WinMM
            // specifies that a successful reset returns all pending playback buffers.
            checked(
                unsafe { waveOutReset(self.handle) },
                "arrêter le lecteur avant fermeture",
            )?;
            if self.prepared {
                // SAFETY: reset succeeded, and the stable header address matches the buffer
                // passed to `waveOutPrepareHeader` and `waveOutWrite`.
                checked(
                    unsafe {
                        waveOutUnprepareHeader(
                            self.handle,
                            self.header_mut(),
                            size_of::<WaveHeader>() as u32,
                        )
                    },
                    "libérer le tampon audio avant fermeture",
                )?;
                self.prepared = false;
            }
            // SAFETY: the device is live and any prepared buffer has been unprepared; the
            // handle is invalidated only after WinMM confirms a successful close.
            checked(
                unsafe { waveOutClose(self.handle) },
                "fermer le périphérique audio",
            )?;
            self.handle = ptr::null_mut();
            Ok(())
        }

        fn abandon_after_failed_shutdown(&mut self) {
            if self.prepared {
                // WinMM may still retain these addresses if reset/unprepare failed. Leak the
                // allocations rather than freeing memory the driver could still access.
                if let Some(bytes) = self.bytes.take() {
                    std::mem::forget(bytes);
                }
                if let Some(header) = self.header.take() {
                    std::mem::forget(header);
                }
                self.prepared = false;
            }
            // A raw handle has no Rust destructor; dropping it after a failed close leaks the
            // OS handle but cannot free a driver-owned buffer.
            self.handle = ptr::null_mut();
        }

        fn shutdown_with_retry(&mut self) -> Result<(), String> {
            match self.shutdown() {
                Ok(()) => Ok(()),
                Err(first_error) => match self.shutdown() {
                    Ok(()) => Ok(()),
                    Err(second_error) => {
                        self.abandon_after_failed_shutdown();
                        Err(format!(
                            "{first_error} Nouvelle tentative de fermeture échouée : {second_error}. Les allocations préparées restent conservées pour éviter de libérer un tampon utilisé."
                        ))
                    }
                },
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            if let Err(error) = self.shutdown_with_retry() {
                eprintln!(
                    "Échec de fermeture WinMM; les allocations encore détenues sont conservées : {error}"
                );
            }
        }
    }

    pub fn open(wave: PcmWave, volume: u32) -> Result<Session, String> {
        let format = WaveFormatEx {
            format_tag: 1,
            channels: if wave.block_align == 2 { 1 } else { 2 },
            samples_per_second: wave.sample_rate,
            average_bytes_per_second: wave.bytes_per_second,
            block_align: wave.block_align as u16,
            bits_per_sample: 16,
            extra_size: 0,
        };
        let mut handle = ptr::null_mut();
        // SAFETY: `handle` is writable output storage, `format` matches the repr(C) WAVEFORMATEX
        // layout and WinMM copies it before return; callback flags are null/no-callback.
        checked(
            unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, 0) },
            "ouvrir le périphérique audio",
        )?;
        let mut session = Session {
            handle,
            bytes: Some(wave.bytes),
            data_offset: wave.data_offset,
            data_bytes: wave.data_bytes,
            sample_rate: wave.sample_rate,
            bytes_per_second: wave.bytes_per_second,
            block_align: wave.block_align,
            duration_ms: wave.data_bytes as u64 * 1000 / u64::from(wave.bytes_per_second),
            current_offset: 0,
            header: Some(Box::new(WaveHeader {
                data: ptr::null_mut(),
                buffer_length: 0,
                bytes_recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: ptr::null_mut(),
                reserved: 0,
            })),
            prepared: false,
        };
        if let Err(error) = set_volume(&mut session, volume).and_then(|()| session.prepare_from(0))
        {
            return match close(session) {
                Ok(()) => Err(error),
                Err(close_error) => Err(format!(
                    "{error} Le nettoyage du lecteur a aussi échoué : {close_error}"
                )),
            };
        }
        Ok(session)
    }

    pub fn close(mut session: Session) -> Result<(), String> {
        session.shutdown_with_retry()
    }

    pub fn duration_ms(session: &Session) -> u64 {
        session.duration_ms
    }
    pub fn play(session: &mut Session) -> Result<(), String> {
        if !session.prepared {
            session.prepare_from(session.current_offset)?;
        }
        // SAFETY: the handle is live; this exact stable header and its owned PCM buffer were
        // prepared successfully and remain pinned by the session until unprepared.
        checked(
            unsafe {
                waveOutWrite(
                    session.handle,
                    session.header_mut(),
                    size_of::<WaveHeader>() as u32,
                )
            },
            "démarrer la lecture",
        )
    }
    pub fn pause(session: &mut Session) -> Result<(), String> {
        // SAFETY: `handle` is the live device handle owned by this session.
        checked(
            unsafe { waveOutPause(session.handle) },
            "mettre la lecture en pause",
        )
    }
    pub fn resume(session: &mut Session) -> Result<(), String> {
        // SAFETY: `handle` is the live device handle owned by this session.
        checked(
            unsafe { waveOutRestart(session.handle) },
            "reprendre la lecture",
        )
    }
    pub fn stop(session: &mut Session) -> Result<(), String> {
        session.prepare_from(0)
    }
    pub fn seek(session: &mut Session, position_ms: u64) -> Result<(), String> {
        let offset = (position_ms.min(session.duration_ms) * u64::from(session.bytes_per_second)
            / 1000) as usize;
        session.prepare_from(offset)
    }
    pub fn position_ms(session: &mut Session) -> Result<u64, String> {
        let mut time = MmTime {
            kind: TIME_MS,
            value: 0,
            extra: 0,
        };
        // SAFETY: `handle` is live; `time` is an initialized, writable repr(C) MMTIME-sized
        // buffer and remains valid for the synchronous WinMM call.
        checked(
            unsafe { waveOutGetPosition(session.handle, &mut time, size_of::<MmTime>() as u32) },
            "lire la position audio",
        )?;
        let relative_ms = match time.kind {
            TIME_MS => u64::from(time.value),
            TIME_SAMPLES => u64::from(time.value) * 1000 / u64::from(session.sample_rate),
            TIME_BYTES => u64::from(time.value) * 1000 / u64::from(session.bytes_per_second),
            other => {
                return Err(format!(
                    "Windows a renvoyé un format de position audio non pris en charge ({other})."
                ));
            }
        };
        let base_ms = session.current_offset as u64 * 1000 / u64::from(session.bytes_per_second);
        Ok(base_ms.saturating_add(relative_ms).min(session.duration_ms))
    }
    pub fn set_volume(session: &mut Session, volume: u32) -> Result<(), String> {
        // SAFETY: `handle` is the live device handle owned by this session.
        checked(
            unsafe { waveOutSetVolume(session.handle, volume) },
            "régler le volume de cette lecture",
        )
    }
}

#[cfg(not(windows))]
mod wave_out {
    use super::PcmWave;

    pub struct Session;
    fn unavailable() -> String {
        "L’écoute audio intégrée est disponible dans la version Windows de Track Content Desktop."
            .to_owned()
    }
    pub fn open(_: PcmWave, _: u32) -> Result<Session, String> {
        Err(unavailable())
    }
    pub fn duration_ms(_: &Session) -> u64 {
        0
    }
    pub fn close(_: Session) -> Result<(), String> {
        Ok(())
    }
    pub fn position_ms(_: &mut Session) -> Result<u64, String> {
        Err(unavailable())
    }
    pub fn play(_: &mut Session) -> Result<(), String> {
        Err(unavailable())
    }
    pub fn pause(_: &mut Session) -> Result<(), String> {
        Err(unavailable())
    }
    pub fn resume(_: &mut Session) -> Result<(), String> {
        Err(unavailable())
    }
    pub fn stop(_: &mut Session) -> Result<(), String> {
        Err(unavailable())
    }
    pub fn seek(_: &mut Session, _: u64) -> Result<(), String> {
        Err(unavailable())
    }
    pub fn set_volume(_: &mut Session, _: u32) -> Result<(), String> {
        Err(unavailable())
    }
}

#[cfg(test)]
mod tests {
    use super::{validate_wave_preview, wave_out_volume_for_percent};
    use std::io::Write;

    #[test]
    fn validates_a_riff_wave_header_and_rejects_other_media() {
        let path = std::env::temp_dir().join(format!(
            "track-content-wave-fixture-{}.wav",
            uuid::Uuid::new_v4()
        ));
        let mut file = std::fs::File::create(&path).unwrap();
        let data = [0u8; 4];
        let mut header = [0u8; 44];
        header[..4].copy_from_slice(b"RIFF");
        header[4..8].copy_from_slice(&40u32.to_le_bytes());
        header[8..12].copy_from_slice(b"WAVE");
        header[12..16].copy_from_slice(b"fmt ");
        header[16..20].copy_from_slice(&16u32.to_le_bytes());
        header[20..22].copy_from_slice(&1u16.to_le_bytes());
        header[22..24].copy_from_slice(&2u16.to_le_bytes());
        header[24..28].copy_from_slice(&44_100u32.to_le_bytes());
        header[28..32].copy_from_slice(&176_400u32.to_le_bytes());
        header[32..34].copy_from_slice(&4u16.to_le_bytes());
        header[34..36].copy_from_slice(&16u16.to_le_bytes());
        header[36..40].copy_from_slice(b"data");
        header[40..44].copy_from_slice(&(data.len() as u32).to_le_bytes());
        file.write_all(&header).unwrap();
        file.write_all(&data).unwrap();
        drop(file);
        assert_eq!(validate_wave_preview(&path).unwrap(), 48);
        std::fs::write(
            &path,
            b"not-a-wave-file-with-enough-bytes-to-pass-the-minimum-size",
        )
        .unwrap();
        assert!(validate_wave_preview(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn volume_percent_maps_to_both_wave_out_channels_and_clamps() {
        assert_eq!(wave_out_volume_for_percent(0), 0);
        assert_eq!(wave_out_volume_for_percent(35), 0x5999_5999);
        assert_eq!(wave_out_volume_for_percent(100), 0xffff_ffff);
        assert_eq!(wave_out_volume_for_percent(u8::MAX), 0xffff_ffff);
    }

    #[test]
    fn preview_size_limit_covers_the_advertised_thirty_minutes() {
        let thirty_minute_stereo_pcm_bytes = 30_u64 * 60 * 44_100 * 2 * 2;
        assert!(thirty_minute_stereo_pcm_bytes <= super::MAX_PREVIEW_BYTES);
    }

    #[cfg(windows)]
    #[test]
    fn windows_wave_out_accepts_per_player_volume_during_silent_playback_and_transport() {
        use super::AudioPlayer;
        let path = std::env::temp_dir().join(format!(
            "track-content-waveout-volume-{}.wav",
            uuid::Uuid::new_v4()
        ));
        let data_bytes = 4_410u32 * 4;
        let mut wave = vec![0u8; 44 + data_bytes as usize];
        wave[..4].copy_from_slice(b"RIFF");
        wave[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
        wave[8..12].copy_from_slice(b"WAVE");
        wave[12..16].copy_from_slice(b"fmt ");
        wave[16..20].copy_from_slice(&16u32.to_le_bytes());
        wave[20..22].copy_from_slice(&1u16.to_le_bytes());
        wave[22..24].copy_from_slice(&2u16.to_le_bytes());
        wave[24..28].copy_from_slice(&44_100u32.to_le_bytes());
        wave[28..32].copy_from_slice(&176_400u32.to_le_bytes());
        wave[32..34].copy_from_slice(&4u16.to_le_bytes());
        wave[34..36].copy_from_slice(&16u16.to_le_bytes());
        wave[36..40].copy_from_slice(b"data");
        wave[40..44].copy_from_slice(&data_bytes.to_le_bytes());
        std::fs::write(&path, wave).unwrap();

        let mut player = AudioPlayer::default();
        let result = player.open(&path).and_then(|duration| {
            if !(80..=200).contains(&duration) {
                return Err(format!("Durée inattendue du WAV de test : {duration} ms"));
            }
            player.set_volume_percent(0)?;
            player.play()?;
            player.pause()?;
            if !player.is_paused() {
                return Err("La pause waveform audio n’a pas été conservée.".to_owned());
            }
            player.set_volume_percent(25)?;
            if player.volume_percent() != 25 {
                return Err("Le niveau waveform audio demandé n’a pas été conservé.".to_owned());
            }
            player.set_volume_percent(255)?;
            if player.volume_percent() != 100 {
                return Err("Le niveau waveform audio n’a pas été borné à 100 %.".to_owned());
            }
            player.seek(40)?;
            if player.position_ms() != 40 {
                return Err(
                    "La position waveform audio n’a pas été mise à jour après recherche."
                        .to_owned(),
                );
            }
            player.set_volume_percent(0)?;
            player.play()?;
            player.stop()?;
            if player.position_ms() != 0 {
                return Err("L’arrêt waveform audio n’a pas réinitialisé sa position.".to_owned());
            }
            Ok(())
        });
        let close_result = player.close();
        let _ = std::fs::remove_file(&path);
        result.and(close_result).expect(
            "Windows waveform audio doit accepter le volume par lecteur pendant une lecture muette",
        );
    }
}
