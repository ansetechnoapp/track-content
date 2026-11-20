//! Profils de crêtes vectoriels des médias audio du Studio.
//!
//! La forme d’onde en PNG produite à l’import (`showwavespic=1400x96`) ne porte
//! ni `source_in_us`, ni le recadrage, ni le gain du clip : étirée sur toute la
//! largeur, elle montre un signal faux dès que le média est tronqué, et le
//! flou des 96 lignes écrase les crêtes. Ce module réduit le média à une suite
//! d’amplitudes maximales par tranche de temps, que l’interface peut ensuite
//! échantillonner à la résolution réelle du pixel et multiplier par le gain
//! affiché.
//!
//! La crête est relevée sur un downmix mono : pour une voix ou un mix centré
//! elle est identique au max des deux canaux, et pour un stéréo décorrélé elle
//! peut lire au pire 0,5 en amplitude (−6 dB). La mesure exacte de la crête
//! reste le vrai peak du metering, pas ce profil.

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

/// Tranche la plus fine : 10 ms, soit 100 crêtes par seconde. Le timeline en
/// dessine une tous les 2,5 px : même zoomé, le média reste plus dense que
/// l’écran.
pub(crate) const MIN_PEAK_BUCKET_US: i64 = 10_000;

/// Nombre maximal de crêtes conservées en mémoire et sur disque : 800 ko.
const MAX_PEAK_BUCKETS: usize = 200_000;

/// Budget du PCM mono intermédiaire que FFmpeg écrit avant la réduction.
const MAX_PEAK_PCM_BYTES: u64 = 32 * 1024 * 1024;

/// Taux de lecture du PCM : assez haut pour suivre l’enveloppe, assez bas pour
/// tenir dans le budget sur les longs médias.
const MAX_PEAK_RATE_HZ: u32 = 8_000;
const MIN_PEAK_RATE_HZ: u32 = 2_000;

/// Au-delà d’une heure le profil n’est pas calculé : la réduction dépasserait
/// le budget PCM, et l’interface retombe sur le corps de clip plein.
pub(crate) const MAX_PEAK_PROFILE_DURATION_US: i64 = 3_600_000_000;

const CACHE_SUFFIX: &str = "-peaks.bin";
const PEAK_MAGIC: [u8; 4] = *b"PKv1";
const CHUNK_FRAMES: usize = 8_192;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PeakProfile {
    pub(crate) bucket_us: i64,
    pub(crate) peaks: Vec<f32>,
}

impl PeakProfile {
    /// Durée couverte par le profil, arrondie à la tranche entière.
    pub(crate) fn duration_us(&self) -> i64 {
        self.bucket_us.saturating_mul(self.peaks.len() as i64)
    }

    /// Tranches `[début, fin)` qui recouvrent la plage demandée, vides si la
    /// plage ne touche aucun échantillon stocké.
    pub(crate) fn bucket_range(&self, start_us: i64, end_us: i64) -> Option<(usize, usize)> {
        if self.peaks.is_empty() || end_us <= start_us || self.bucket_us <= 0 {
            return None;
        }
        let buckets = self.peaks.len() as i64;
        let start = (start_us.max(0) / self.bucket_us).clamp(0, buckets) as usize;
        // Arrondi au supérieur : une plage qui ne touche qu’un bout de tranche
        // doit quand même la dessiner.
        let end = (end_us.max(0) + self.bucket_us - 1) / self.bucket_us;
        let end = end.clamp(0, buckets) as usize;
        (end > start).then_some((start, end))
    }

    /// Crête maximale sur la plage, pour les pastilles dB et l’alerte
    /// d’écrêtage d’un clip.
    pub(crate) fn max_in_range(&self, start_us: i64, end_us: i64) -> Option<f32> {
        let (start, end) = self.bucket_range(start_us, end_us)?;
        self.peaks[start..end]
            .iter()
            .fold(0.0f32, |peak, value| peak.max(*value))
            .into()
    }

    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path)
            .map_err(|error| format!("Impossible de lire le profil de crêtes : {error}"))?;
        Self::decode(&bytes)
    }

    pub(crate) fn write(&self, path: &Path) -> Result<(), String> {
        let mut bytes = Vec::with_capacity(12 + self.peaks.len() * 4);
        bytes.extend_from_slice(&PEAK_MAGIC);
        bytes.extend_from_slice(&(self.bucket_us as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.peaks.len() as u32).to_le_bytes());
        for peak in &self.peaks {
            bytes.extend_from_slice(&peak.to_le_bytes());
        }
        let staging = path.with_extension(format!("{}.staging", uuid::Uuid::new_v4()));
        fs::write(&staging, &bytes)
            .map_err(|error| format!("Impossible d’écrire le profil de crêtes : {error}"))?;
        if let Err(error) = fs::rename(&staging, path) {
            let _ = fs::remove_file(&staging);
            return Err(format!(
                "Impossible de publier le profil de crêtes : {error}"
            ));
        }
        Ok(())
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || bytes[..4] != PEAK_MAGIC {
            return Err("Le profil de crêtes n’est pas dans un format connu.".into());
        }
        let bucket_us = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as i64;
        let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        if bucket_us <= 0 || bytes.len() != 12 + count.saturating_mul(4) {
            return Err("Le profil de crêtes est tronqué.".into());
        }
        let peaks = bytes[12..]
            .chunks_exact(4)
            .map(|frame| f32::from_le_bytes(frame.try_into().unwrap()))
            .collect();
        Ok(Self { bucket_us, peaks })
    }
}

/// Tranche choisie pour un média : fines tant que le budget de crêtes tient,
/// plus large ensuite pour que la mémoire reste bornée.
pub(crate) fn bucket_us_for(duration_us: i64) -> i64 {
    let stretched = (duration_us.max(0) + MAX_PEAK_BUCKETS as i64 - 1) / MAX_PEAK_BUCKETS as i64;
    MIN_PEAK_BUCKET_US.max(stretched)
}

/// Taux de PCM qui tient dans le budget pour la durée du média.
pub(crate) fn pcm_rate_hz_for(duration_us: i64) -> u32 {
    let budget_limited = MAX_PEAK_PCM_BYTES
        .saturating_mul(1_000_000)
        .checked_div(4_u64.saturating_mul(duration_us.max(1) as u64))
        .unwrap_or(u64::from(MAX_PEAK_RATE_HZ))
        .clamp(u64::from(MIN_PEAK_RATE_HZ), u64::from(MAX_PEAK_RATE_HZ));
    budget_limited as u32
}

pub(crate) fn samples_per_bucket(rate_hz: u32, bucket_us: i64) -> usize {
    let samples = rate_hz as u64 * bucket_us.max(1) as u64;
    (samples / 1_000_000).max(1) as usize
}

/// Chemin du cache, dérivé du média : `{asset_id}-peaks.bin` à côté du
/// `{asset_id}.{ext}` importé, comme le PNG de forme d’onde.
pub(crate) fn cache_path(media_path: &Path) -> PathBuf {
    let stem = media_path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    media_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(format!("{stem}{CACHE_SUFFIX}"))
}

/// Profil du média, lu du cache s’il y est, sinon calculé puis écrit.
pub(crate) fn load_or_build(media_path: &Path, duration_us: i64) -> Result<PeakProfile, String> {
    let studio_root = crate::desktop_data::root()?
        .join("editing-studio")
        .canonicalize()
        .map_err(|error| format!("Le dossier des médias du Studio est inaccessible : {error}"))?;
    let media_path = media_path
        .canonicalize()
        .map_err(|error| format!("Le média est inaccessible : {error}"))?;
    if !media_path.is_file() || !media_path.starts_with(&studio_root) {
        return Err("Le média est hors du dossier Desktop du Studio.".into());
    }
    if !(1..=MAX_PEAK_PROFILE_DURATION_US).contains(&duration_us) {
        return Err("La durée du média ne permet pas de calculer ses crêtes.".into());
    }

    let bucket_us = bucket_us_for(duration_us);
    let cache = cache_path(&media_path);
    if let Ok(profile) = PeakProfile::read(&cache) {
        if profile.bucket_us == bucket_us {
            return Ok(profile);
        }
    }

    let rate_hz = pcm_rate_hz_for(duration_us);
    let temp = cache.with_extension(format!("{}.pcm", uuid::Uuid::new_v4()));
    let args = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        media_path.to_string_lossy().into_owned(),
        "-map".to_owned(),
        "0:a:0".to_owned(),
        "-vn".to_owned(),
        "-sn".to_owned(),
        "-dn".to_owned(),
        "-ac".to_owned(),
        "1".to_owned(),
        "-ar".to_owned(),
        rate_hz.to_string(),
        "-c:a".to_owned(),
        "pcm_f32le".to_owned(),
        "-f".to_owned(),
        "f32le".to_owned(),
        temp.to_string_lossy().into_owned(),
    ];
    let output = match crate::worker::run_scheduled_media_command("ffmpeg", &args, 256 * 1024) {
        Ok(output) => output,
        Err(error) => {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
    };
    if output.status != 0 || !temp.is_file() {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "Impossible de calculer les crêtes : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let folder = fold_pcm_file(
        &temp,
        samples_per_bucket(rate_hz, bucket_us),
        duration_us,
        rate_hz,
    );
    let _ = fs::remove_file(&temp);
    let peaks = folder?;
    let profile = PeakProfile { bucket_us, peaks };
    profile.write(&cache)?;
    Ok(profile)
}

/// Réduit le PCM mono du fichier en crêtes, tranche par tranche, sans jamais
/// charger le média entier en mémoire.
fn fold_pcm_file(
    path: &Path,
    samples_per_bucket: usize,
    duration_us: i64,
    rate_hz: u32,
) -> Result<Vec<f32>, String> {
    let budget = estimated_pcm_bytes(duration_us, rate_hz);
    let metadata =
        fs::metadata(path).map_err(|error| format!("Impossible de vérifier le PCM : {error}"))?;
    if metadata.len() > budget.saturating_mul(2) {
        return Err("Le PCM dépasse la taille attendue du média.".into());
    }
    let file =
        fs::File::open(path).map_err(|error| format!("Impossible de lire le PCM : {error}"))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut folder = PeakFolder::new(samples_per_bucket);
    let mut samples = Vec::with_capacity(CHUNK_FRAMES);
    let mut carry = [0u8; 4];
    let mut carry_len = 0usize;

    loop {
        let buffer = reader
            .fill_buf()
            .map_err(|error| format!("Impossible de lire le PCM : {error}"))?;
        if buffer.is_empty() {
            break;
        }
        let mut offset = 0usize;
        if carry_len > 0 {
            let wanted = (4 - carry_len).min(buffer.len());
            carry[carry_len..carry_len + wanted].copy_from_slice(&buffer[..wanted]);
            carry_len += wanted;
            offset = wanted;
            if carry_len < 4 {
                // La lecture s’est arrêtée en pleine trame : le carry reste
                // tel quel, la prochaine lecture le complétera.
                reader.consume(offset);
                continue;
            }
            folder.push(f32::from_le_bytes(carry));
            // La trame est consommée : seule la queue du tampon, écrite plus
            // bas, peut en entamer une nouvelle.
        }
        let rest = &buffer[offset..];
        let usable = rest.len() / 4 * 4;
        samples.clear();
        samples.extend(
            rest[..usable]
                .chunks_exact(4)
                .map(|frame| f32::from_le_bytes(frame.try_into().unwrap())),
        );
        folder.push_chunk(&samples);
        let tail = &rest[usable..];
        carry[..tail.len()].copy_from_slice(tail);
        carry_len = tail.len();
        reader.consume(offset + usable);
    }
    Ok(folder.finish())
}

/// Estimation du PCM mono que FFmpeg écrit pour la durée et le taux donnés.
fn estimated_pcm_bytes(duration_us: i64, rate_hz: u32) -> u64 {
    (duration_us.max(0) as u64)
        .saturating_mul(u64::from(rate_hz))
        .saturating_mul(4)
        / 1_000_000
}

/// Accumulateur de crêtes : une amplitude maximale par tranche de
/// `samples_per_bucket` échantillons.
pub(crate) struct PeakFolder {
    samples_per_bucket: usize,
    peaks: Vec<f32>,
    peak: f32,
    filled: usize,
}

impl PeakFolder {
    pub(crate) fn new(samples_per_bucket: usize) -> Self {
        Self {
            samples_per_bucket: samples_per_bucket.max(1),
            peaks: Vec::new(),
            peak: 0.0,
            filled: 0,
        }
    }

    pub(crate) fn push(&mut self, sample: f32) {
        let magnitude = sample.abs();
        if magnitude > self.peak {
            self.peak = magnitude;
        }
        self.filled += 1;
        if self.filled == self.samples_per_bucket {
            self.peaks.push(self.peak);
            self.peak = 0.0;
            self.filled = 0;
        }
    }

    pub(crate) fn push_chunk(&mut self, samples: &[f32]) {
        for sample in samples {
            self.push(*sample);
        }
    }

    /// Rend la tranche inachevée s’il en reste une : un média dont la longueur
    /// n’est pas un multiple de la tranche doit quand même montrer sa fin.
    pub(crate) fn finish(mut self) -> Vec<f32> {
        if self.filled > 0 {
            self.peaks.push(self.peak);
        }
        self.peaks
    }
}

pub(crate) fn fold_peaks(samples: &[f32], samples_per_bucket: usize) -> Vec<f32> {
    let mut folder = PeakFolder::new(samples_per_bucket);
    folder.push_chunk(samples);
    folder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bucket_keeps_the_loudest_sample_of_its_window() {
        let samples = [0.1, -0.2, 0.9, 0.3, 0.0, -0.7, 0.4, 0.2];
        assert_eq!(fold_peaks(&samples, 4), vec![0.9, 0.7]);
    }

    #[test]
    fn a_tail_shorter_than_one_bucket_is_still_reported() {
        // Deux tranches pleines puis un échantillon seul : la fin du média reste visible.
        assert_eq!(fold_peaks(&[0.2, 0.4, 0.9], 2), vec![0.4, 0.9]);
        // Sept échantillons à quatre par tranche : la queue de trois nourrit la
        // seconde tranche, dont `finish` rend la crête sans inventer une valeur.
        assert_eq!(
            fold_peaks(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.15], 4),
            vec![0.4, 0.6]
        );
    }

    #[test]
    fn streaming_a_file_in_chunks_gives_the_same_profile_as_one_pass() {
        let samples: Vec<f32> = (0..10_000).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
        let expected = fold_peaks(&samples, 64);
        let mut folder = PeakFolder::new(64);
        for chunk in samples.chunks(777) {
            folder.push_chunk(chunk);
        }
        assert_eq!(folder.finish(), expected);
    }

    #[test]
    fn buckets_stay_fine_for_short_media_and_bounded_for_long_media() {
        assert_eq!(bucket_us_for(180_000_000), MIN_PEAK_BUCKET_US);
        assert_eq!(bucket_us_for(1_000_000), MIN_PEAK_BUCKET_US);
        let hour = bucket_us_for(MAX_PEAK_PROFILE_DURATION_US);
        assert!(hour > MIN_PEAK_BUCKET_US);
        assert!((MAX_PEAK_PROFILE_DURATION_US + hour - 1) / hour <= MAX_PEAK_BUCKETS as i64);
    }

    #[test]
    fn the_pcm_budget_decides_the_read_rate() {
        assert_eq!(pcm_rate_hz_for(180_000_000), MAX_PEAK_RATE_HZ);
        assert_eq!(
            estimated_pcm_bytes(180_000_000, MAX_PEAK_RATE_HZ),
            5_760_000
        );
        let long = pcm_rate_hz_for(MAX_PEAK_PROFILE_DURATION_US);
        assert!(long >= MIN_PEAK_RATE_HZ);
        assert!(estimated_pcm_bytes(MAX_PEAK_PROFILE_DURATION_US, long) <= MAX_PEAK_PCM_BYTES);
    }

    #[test]
    fn a_bucket_always_holds_several_samples() {
        for duration in [1_000_000, 60_000_000, MAX_PEAK_PROFILE_DURATION_US] {
            let bucket_us = bucket_us_for(duration);
            assert!(
                samples_per_bucket(pcm_rate_hz_for(duration), bucket_us) >= 2,
                "{duration} µs ne laisse que quelques échantillons par crête"
            );
        }
    }

    #[test]
    fn a_profile_survives_its_cache_file() {
        let profile = PeakProfile {
            bucket_us: 10_000,
            peaks: vec![0.0, 0.25, 1.0, 0.75, 0.0],
        };
        let path = std::env::temp_dir().join(format!("studio-peaks-{}.bin", uuid::Uuid::new_v4()));
        profile.write(&path).unwrap();
        assert_eq!(PeakProfile::read(&path).unwrap(), profile);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_cache_file_written_by_another_version_is_refused() {
        let path = std::env::temp_dir().join(format!("studio-peaks-{}.bin", uuid::Uuid::new_v4()));
        fs::write(&path, b"PKv2\x10\x27\x00\x00\x02\x00\x00\x00\x00\x00\x80?").unwrap();
        assert!(PeakProfile::read(&path).unwrap_err().contains("format"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_truncated_cache_file_is_refused() {
        let profile = PeakProfile {
            bucket_us: 10_000,
            peaks: vec![0.5; 4],
        };
        let path = std::env::temp_dir().join(format!("studio-peaks-{}.bin", uuid::Uuid::new_v4()));
        profile.write(&path).unwrap();
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() - 3]).unwrap();
        assert!(PeakProfile::read(&path).unwrap_err().contains("tronqué"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn range_queries_cover_the_clip_and_clamp_to_the_profile() {
        let profile = PeakProfile {
            bucket_us: 10_000,
            peaks: vec![0.1, 0.9, 0.2, 0.0],
        };
        assert_eq!(profile.bucket_range(0, 10_000), Some((0, 1)));
        assert_eq!(profile.bucket_range(12_000, 14_000), Some((1, 2)));
        assert_eq!(profile.bucket_range(35_000, 90_000), Some((3, 4)));
        assert_eq!(profile.bucket_range(40_000, 90_000), None);
        assert_eq!(profile.bucket_range(5_000, 5_000), None);
        assert_eq!(profile.max_in_range(20_000, 40_000), Some(0.2));
        assert_eq!(profile.max_in_range(-5_000, 100_000), Some(0.9));
        assert_eq!(profile.duration_us(), 40_000);
    }

    #[test]
    fn the_pcm_file_is_folded_while_it_is_read() {
        let samples: Vec<f32> = (0..20_000)
            .map(|index| if index % 97 == 0 { 0.9 } else { 0.05 })
            .collect();
        let path = std::env::temp_dir().join(format!("studio-peaks-{}.pcm", uuid::Uuid::new_v4()));
        let bytes: Vec<u8> = samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        fs::write(&path, &bytes).unwrap();
        // 20 000 échantillons lus à 5 kHz : la garde de taille doit rester
        // au-dessus du fichier, sinon le repli serait refusé à tort.
        let folded = fold_pcm_file(&path, 40, 5_000_000, 5_000).unwrap();
        assert_eq!(folded, fold_peaks(&samples, 40));
        assert_eq!(folded.len(), 500);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_pcm_file_larger_than_the_media_can_hold_is_refused() {
        let path = std::env::temp_dir().join(format!("studio-peaks-{}.pcm", uuid::Uuid::new_v4()));
        fs::write(&path, vec![0u8; 48_004]).unwrap();
        // Une seconde à 5 kHz attend 20 000 octets : 48 004 dépassent le double.
        let error = fold_pcm_file(&path, 40, 1_000_000, 5_000).unwrap_err();
        assert!(error.contains("taille"), "{error}");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn the_cache_sits_next_to_the_imported_asset() {
        let media = Path::new("C:/studio/editing-studio/p/compositions/c/assets/abcdef.wav");
        let cache = cache_path(media);
        assert_eq!(cache.file_name().unwrap(), "abcdef-peaks.bin");
        assert_eq!(cache.parent(), media.parent());
    }
}
