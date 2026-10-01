use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const MAX_SOURCE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_PREVIEW_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PREVIEW_DURATION_SECONDS: &str = "300";

pub fn prepare_preview(source: &Path, expected_sha256: &str, ffmpeg: &Path) -> Result<PathBuf, String> {
    let metadata = std::fs::metadata(source).map_err(|error| format!("Impossible de lire les métadonnées audio : {error}"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err("L’audio doit être un fichier non vide de 200 Mio maximum.".to_owned());
    }
    if expected_sha256.len() != 64 || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("L’empreinte SHA-256 enregistrée pour cet audio est absente ou invalide.".to_owned());
    }
    let mut source_file = std::fs::File::open(source).map_err(|error| format!("Impossible d’ouvrir l’audio Desktop : {error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = source_file.read(&mut buffer).map_err(|error| format!("Impossible de vérifier l’audio Desktop : {error}"))?;
        if read == 0 { break; }
        hasher.update(&buffer[..read]);
    }
    let actual_sha256 = format!("{:x}", hasher.finalize());
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err("L’empreinte de l’audio ne correspond plus au résultat enregistré.".to_owned());
    }

    let cache_directory = std::env::temp_dir().join("TrackContentDesktop").join("AudioPreview");
    std::fs::create_dir_all(&cache_directory).map_err(|error| format!("Impossible de préparer le cache audio temporaire : {error}"))?;
    let destination = cache_directory.join(format!("{}.wav", uuid::Uuid::new_v4()));
    let output = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-n", "-i"])
        .arg(source)
        .args(["-vn", "-t", MAX_PREVIEW_DURATION_SECONDS, "-ac", "2", "-ar", "44100", "-c:a", "pcm_s16le", "-f", "wav"])
        .arg(&destination)
        .output()
        .map_err(|error| format!("Impossible de lancer FFmpeg pour préparer l’écoute audio : {error}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&destination);
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            "FFmpeg n’a pas pu convertir cet audio en aperçu lisible.".to_owned()
        } else {
            format!("FFmpeg n’a pas pu préparer l’écoute audio : {}", detail.chars().take(800).collect::<String>())
        });
    }
    if let Err(error) = validate_wave_preview(&destination) {
        let _ = std::fs::remove_file(&destination);
        return Err(error);
    }
    Ok(destination)
}

fn validate_wave_preview(path: &Path) -> Result<u64, String> {
    let metadata = std::fs::metadata(path).map_err(|error| format!("Le fichier audio temporaire est absent : {error}"))?;
    if !metadata.is_file() || metadata.len() < 44 || metadata.len() > MAX_PREVIEW_BYTES {
        return Err("L’aperçu WAV dépasse 64 Mio ou ne contient pas de données audio.".to_owned());
    }
    let mut header = [0u8; 12];
    std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut header))
        .map_err(|error| format!("Impossible de vérifier l’en-tête WAV : {error}"))?;
    if &header[..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return Err("FFmpeg a produit un fichier qui n’est pas un conteneur WAV RIFF valide.".to_owned());
    }
    Ok(metadata.len())
}

#[derive(Default)]
pub struct AudioPlayer {
    opened: bool,
    playing: bool,
    paused: bool,
    duration_ms: u64,
    position_ms: u64,
}

impl AudioPlayer {
    pub fn is_open(&self) -> bool { self.opened }
    pub fn is_playing(&self) -> bool { self.playing }
    pub fn is_paused(&self) -> bool { self.paused }
    pub fn duration_ms(&self) -> u64 { self.duration_ms }
    pub fn position_ms(&self) -> u64 { self.position_ms }

    pub fn open(&mut self, path: &Path) -> Result<u64, String> {
        self.close();
        let canonical = path.canonicalize().map_err(|error| format!("Le WAV temporaire est introuvable : {error}"))?;
        let _ = validate_wave_preview(&canonical)?;
        mci::open(&canonical)?;
        self.opened = true;
        let duration_ms = match mci::duration_ms() {
            Ok(duration) if duration > 0 => duration.min(300_000),
            Ok(_) => { self.close(); return Err("La durée de l’aperçu audio est nulle.".to_owned()); }
            Err(error) => { self.close(); return Err(error); }
        };
        self.duration_ms = duration_ms;
        self.position_ms = 0;
        self.playing = false;
        self.paused = false;
        Ok(duration_ms)
    }

    pub fn play(&mut self) -> Result<(), String> {
        if !self.opened { return Err("Prépare d’abord un aperçu audio.".to_owned()); }
        if self.position_ms >= self.duration_ms {
            mci::seek(0)?;
            self.position_ms = 0;
        }
        if self.paused { mci::resume()?; } else { mci::play()?; }
        self.playing = true;
        self.paused = false;
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), String> {
        if self.opened && self.playing {
            mci::pause()?;
            self.playing = false;
            self.paused = true;
        }
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), String> {
        if self.opened {
            mci::stop()?;
            mci::seek(0)?;
        }
        self.playing = false;
        self.paused = false;
        self.position_ms = 0;
        Ok(())
    }

    pub fn seek(&mut self, position_ms: u64) -> Result<(), String> {
        if !self.opened { return Err("Prépare d’abord un aperçu audio.".to_owned()); }
        if self.playing { return Err("Mets l’audio en pause avant de déplacer sa position.".to_owned()); }
        let position_ms = position_ms.min(self.duration_ms);
        mci::seek(position_ms)?;
        self.position_ms = position_ms;
        self.paused = false;
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<u64, String> {
        if self.opened {
            self.position_ms = mci::position_ms()?.min(self.duration_ms);
            if self.playing && self.position_ms >= self.duration_ms {
                self.playing = false;
                self.paused = false;
            }
        }
        Ok(self.position_ms)
    }

    pub fn close(&mut self) {
        if self.opened { mci::close(); }
        self.opened = false;
        self.playing = false;
        self.paused = false;
        self.duration_ms = 0;
        self.position_ms = 0;
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) { self.close(); }
}

#[cfg(windows)]
mod mci {
    use std::ffi::c_void;
    use std::path::Path;

    const ALIAS: &str = "trackcontentdesktopartifactaudio";

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn mciSendStringW(command: *const u16, return_string: *mut u16, return_size: u32, callback: *mut c_void) -> u32;
        fn mciGetErrorStringW(error: u32, error_text: *mut u16, text_size: u32) -> i32;
    }

    fn send(command: &str) -> Result<String, String> {
        let mut command: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
        let mut response = [0u16; 128];
        let error = unsafe { mciSendStringW(command.as_mut_ptr(), response.as_mut_ptr(), response.len() as u32, std::ptr::null_mut()) };
        if error != 0 {
            let mut error_text = [0u16; 256];
            let has_text = unsafe { mciGetErrorStringW(error, error_text.as_mut_ptr(), error_text.len() as u32) } != 0;
            let detail = if has_text { String::from_utf16_lossy(&error_text).trim_end_matches('\0').to_owned() } else { format!("code MCI {error}") };
            return Err(format!("Le lecteur audio Windows a refusé la commande : {detail}"));
        }
        Ok(String::from_utf16_lossy(&response).trim_end_matches('\0').trim().to_owned())
    }

    pub fn open(path: &Path) -> Result<(), String> {
        let path = path.to_str().ok_or_else(|| "Le chemin WAV ne peut pas être représenté par Windows MCI.".to_owned())?;
        if path.contains('"') || path.contains('\0') { return Err("Le chemin WAV contient un caractère non pris en charge par Windows MCI.".to_owned()); }
        send(&format!("open \"{path}\" type waveaudio alias {ALIAS}"))?;
        if let Err(error) = send(&format!("set {ALIAS} time format milliseconds")) {
            let _ = send(&format!("close {ALIAS}"));
            return Err(error);
        }
        Ok(())
    }

    fn numeric_status(command: &str, label: &str) -> Result<u64, String> {
        let result = send(command)?;
        result.parse::<u64>().map_err(|_| format!("Windows MCI a renvoyé une valeur invalide pour {label} : {result}"))
    }

    pub fn duration_ms() -> Result<u64, String> { numeric_status(&format!("status {ALIAS} length"), "la durée") }
    pub fn position_ms() -> Result<u64, String> { numeric_status(&format!("status {ALIAS} position"), "la position") }
    pub fn play() -> Result<(), String> { send(&format!("play {ALIAS}"))?; Ok(()) }
    pub fn pause() -> Result<(), String> { send(&format!("pause {ALIAS}"))?; Ok(()) }
    pub fn resume() -> Result<(), String> { send(&format!("resume {ALIAS}"))?; Ok(()) }
    pub fn stop() -> Result<(), String> { send(&format!("stop {ALIAS}"))?; Ok(()) }
    pub fn seek(position_ms: u64) -> Result<(), String> { send(&format!("seek {ALIAS} to {position_ms}"))?; Ok(()) }
    pub fn close() { let _ = send(&format!("stop {ALIAS}")); let _ = send(&format!("close {ALIAS}")); }
}

#[cfg(not(windows))]
mod mci {
    use std::path::Path;

    pub fn open(_: &Path) -> Result<(), String> { Err("L’écoute audio intégrée est disponible dans la version Windows de Track Content Desktop.".to_owned()) }
    pub fn duration_ms() -> Result<u64, String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn position_ms() -> Result<u64, String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn play() -> Result<(), String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn pause() -> Result<(), String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn resume() -> Result<(), String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn stop() -> Result<(), String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn seek(_: u64) -> Result<(), String> { Err("Lecteur audio Windows indisponible.".to_owned()) }
    pub fn close() {}
}

#[cfg(test)]
mod tests {
    use super::validate_wave_preview;
    use std::io::Write;

    #[test]
    fn validates_a_riff_wave_header_and_rejects_other_media() {
        let path = std::env::temp_dir().join(format!("track-content-wave-fixture-{}.wav", uuid::Uuid::new_v4()));
        let mut file = std::fs::File::create(&path).unwrap();
        let mut header = [0u8; 44];
        header[..4].copy_from_slice(b"RIFF");
        header[4..8].copy_from_slice(&36u32.to_le_bytes());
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
        header[40..44].copy_from_slice(&0u32.to_le_bytes());
        file.write_all(&header).unwrap();
        drop(file);
        assert_eq!(validate_wave_preview(&path).unwrap(), 44);
        std::fs::write(&path, b"not-a-wave-file-with-enough-bytes-to-pass-the-minimum-size").unwrap();
        assert!(validate_wave_preview(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
