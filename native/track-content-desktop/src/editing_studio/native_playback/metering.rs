//! Mesures audio broadcast : loudness ITU-R BS.1770-4 (pondération K), crête
//! vraie, corrélation de phase et niveaux par bus.
//!
//! Le calcul est piloté depuis le callback de sortie audio. Il ne prend aucun
//! verrou, n'alloue rien après sa construction et ne publie que des atomiques,
//! d'où la séparation entre [`LoudnessMeter`] (le DSP, testable seul) et
//! [`AudioMeterShared`] (le pont vers l'interface).
//!
//! Trois choix valent la peine d'être lus avant de se fier aux chiffres :
//! * les énergies sont accumulées par sous-blocs de 100 ms puis moyennées sur
//!   400 ms (instantanée) et 3 s (court terme). La norme décrit des blocs de
//!   400 ms rafraîchis toutes les 200 ms ; les sous-blocs donnent la même valeur
//!   à terme avec un rafraîchissement plus fin ;
//! * l'intégrée et la plage sortent d'un histogramme à pas de 1 dB (EBU R 128
//!   s.2 et s.5) et portent donc sur ce qui a été *écouté* depuis la dernière
//!   remise à zéro (seek, changement de média), dans une fenêtre bornée à quinze
//!   minutes — ce n'est pas la mesure du fichier entier ;
//! * les niveaux mesurent le mix, avant le volume de monitoring.

use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
};

/// Sous-bloc d'énergie : 100 ms à 48 kHz.
const SUB_BLOCK_FRAMES: usize = 4_800;
/// Rafraîchissement des niveaux par bus : 10 ms.
const LEVEL_FRAMES: usize = 480;
/// Cadence à laquelle l'interface doit relire le pont : à chaque rafraîchissement
/// des niveaux, donc jamais plus d'un cadre d'audio de retard.
pub(crate) const METER_PUBLISH_FRAMES: usize = LEVEL_FRAMES;
const MOMENTARY_SUB_BLOCKS: usize = 4;
const SHORT_SUB_BLOCKS: usize = 30;
/// Fenêtre de l'intégrée et de la plage : quinze minutes de sous-blocs.
const MAX_HISTORY_SUB_BLOCKS: usize = 9_000;
/// Seuil absolu de gating EBU R 128.
const ABSOLUTE_GATE_LUFS: f32 = -70.0;
/// Seuil relatif de gating pour l'intégrée.
const RELATIVE_GATE_LU: f32 = -10.0;
/// Seuil relatif de gating pour la plage LRA.
const RANGE_RELATIVE_GATE_LU: f32 = -20.0;

/// Crête vraie : sur-échantillonnage ×4 par filtre passe-bas windowed-sinc.
const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS: usize = 8;

/// Premier casier de l'histogramme de loudness — le gating absolu l'exclut déjà
/// — et nombre de casiers de 1 dB.
const HISTOGRAM_FLOOR: f32 = -70.0;
const HISTOGRAM_BINS: usize = 96;

/// Bus indexés dans [`AudioMeterSnapshot`] et dans les niveaux par bus.
pub(crate) const VOICE_BUS: usize = 0;
pub(crate) const MUSIC_BUS: usize = 1;
pub(crate) const EFFECTS_BUS: usize = 2;
pub(crate) const MASTER_BUS: usize = 3;
const MEASURED_BUSES: usize = 4;

/// Niveau rendu à l'interface quand rien n'est mesurable.
pub(crate) const DB_FLOOR: f32 = -120.0;

pub(crate) fn amplitude_to_db(amplitude: f32) -> f32 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return DB_FLOOR;
    }
    20.0 * amplitude.log10()
}

pub(crate) fn db_to_amplitude(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0f32.powf(db / 20.0)
}

/// Biquad direct form 1, coefficients normalisés sur a0 = 1.
#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn push(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }

    fn clear_state(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Coefficients BS.1770-4 stabilisés pour 48 kHz : shelf +4 dB à 1681 Hz, puis
/// passe-haut du champ sonore à 38,1 Hz, Q 0,5102. Les deux étages sont donnés
/// avec leur a0 : [`Biquad::new`] normalise dessus, c'est ce qui fait la
/// différence entre un passe-haut correct et un résonateur à +6 dB.
///
/// Le passe-haut a ses deux pôles quasi sur le cercle unité (a2/a0 = 0,99998) :
/// c'est ce qui lui donne un gain de 1,00 à 1 kHz. Des pôles plus serrés, même
/// de peu, rétractent la bande passante — à 0,70 de rayon le filtre perd 35 dB
/// à 1 kHz et toute la chaîne de mesure devient silencieuse.
fn k_weighting_channel_filters() -> [Biquad; 2] {
    [
        Biquad::new(
            [1.535_124_9, -2.691_696_9, 1.198_392_8],
            [1.0, -1.690_358_3, 0.732_243_2],
        ),
        Biquad::new([1.0, -2.0, 1.0], [1.0, -1.999_945_7, 0.999_979_1]),
    ]
}

/// Taps d'interpolation par phase fractionnaire, gain DC normalisé à 1.
fn true_peak_coefficients() -> [[f32; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES] {
    let center = (TRUE_PEAK_TAPS - 1) as f32 / 2.0;
    let half_length = center + 0.5;
    let mut phases = [[0.0f32; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES];
    for (phase, coefficients) in phases.iter_mut().enumerate() {
        let delay = phase as f32 / TRUE_PEAK_PHASES as f32;
        let mut sum = 0.0f32;
        for (tap, coefficient) in coefficients.iter_mut().enumerate() {
            let from_center = tap as f32 - center;
            let offset = from_center + delay;
            let sinc = if offset.abs() < 1e-6 {
                1.0
            } else {
                let x = std::f32::consts::PI * offset;
                x.sin() / x
            };
            let windowed = from_center / half_length;
            let window = 0.5 + 0.5 * (std::f32::consts::PI * windowed).cos();
            *coefficient = sinc * window;
            sum += *coefficient;
        }
        if sum.abs() > f32::EPSILON {
            for coefficient in coefficients.iter_mut() {
                *coefficient /= sum;
            }
        }
    }
    phases
}

/// Énergies d'un sous-bloc, déjà rapportées à la frame.
#[derive(Clone, Copy, Default, PartialEq)]
struct SubBlockEnergy {
    /// Somme des carrés du canal gauche après pondération K.
    weighted_left: f32,
    weighted_right: f32,
    raw_left: f32,
    raw_right: f32,
    raw_cross: f32,
}

impl SubBlockEnergy {
    /// LUFS BS.1770-4 d'une énergie moyenne par frame.
    fn lufs(&self) -> f32 {
        let energy = self.weighted_left + self.weighted_right;
        if !(energy > 0.0) {
            return f32::NEG_INFINITY;
        }
        -0.691 + 10.0 * energy.log10()
    }

    fn divided_by(&self, count: usize) -> Self {
        if count <= 1 {
            return *self;
        }
        let scale = 1.0 / count as f32;
        Self {
            weighted_left: self.weighted_left * scale,
            weighted_right: self.weighted_right * scale,
            raw_left: self.raw_left * scale,
            raw_right: self.raw_right * scale,
            raw_cross: self.raw_cross * scale,
        }
    }
}

/// Pousse un sous-bloc dans une fenêtre glissante bornée et renvoie la moyenne
/// des énergies qu'elle contient.
fn roll_window(
    window: &mut VecDeque<SubBlockEnergy>,
    block: SubBlockEnergy,
    limit: usize,
) -> SubBlockEnergy {
    window.push_back(block);
    if window.len() > limit {
        window.pop_front();
    }
    average(window)
}

/// Histogramme de loudness à pas de 1 dB, base de l'intégrée et de la plage.
/// Les valeurs sous le gating absolu n'y entrent pas.
struct LoudnessHistogram {
    counts: [u32; HISTOGRAM_BINS],
    total: u64,
}

impl Default for LoudnessHistogram {
    fn default() -> Self {
        Self {
            counts: [0u32; HISTOGRAM_BINS],
            total: 0,
        }
    }
}

impl LoudnessHistogram {
    /// Casier le plus proche de la valeur. Arrondir au casier plutôt que
    /// tronquer évite le biais systématique de -0,5 LU que la troncature
    /// imprimerait à l'intégrée comme à la plage.
    fn bin(&self, value: f32) -> Option<usize> {
        if !value.is_finite() {
            return None;
        }
        let index = (value - HISTOGRAM_FLOOR + 0.5).floor();
        if index < 0.0 || index >= HISTOGRAM_BINS as f32 {
            return None;
        }
        Some(index as usize)
    }

    fn add(&mut self, value: f32) {
        if let Some(index) = self.bin(value) {
            self.counts[index] += 1;
            self.total += 1;
        }
    }

    fn remove(&mut self, value: f32) {
        if let Some(index) = self.bin(value) {
            self.counts[index] = self.counts[index].saturating_sub(1);
            self.total = self.total.saturating_sub(1);
        }
    }

    fn is_empty(&self) -> bool {
        self.total == 0
    }

    fn mass_from(&self, start: usize) -> u64 {
        self.counts[start..]
            .iter()
            .fold(0u64, |sum, count| sum + u64::from(*count))
    }

    /// Le casier `index` représente `HISTOGRAM_FLOOR + index`, à un demi-luxe
    /// près.
    fn center(index: usize) -> f32 {
        HISTOGRAM_FLOOR + index as f32
    }

    /// Premier casier dont le centre atteint le seuil.
    fn bin_at(threshold: f32) -> usize {
        let index = (threshold - HISTOGRAM_FLOOR).ceil();
        if index <= 0.0 {
            return 0;
        }
        (index as usize).min(HISTOGRAM_BINS)
    }

    /// Centre du casier où la masse cumulée depuis `start` atteint `fraction`
    /// de la masse à partir de `start`.
    fn percentile_from(&self, start: usize, fraction: f32) -> Option<f32> {
        let mass = self.mass_from(start);
        if mass == 0 {
            return None;
        }
        let target = (mass as f64 * f64::from(fraction.clamp(0.0, 1.0)))
            .ceil()
            .max(1.0) as u64;
        let mut seen = 0u64;
        for index in start..HISTOGRAM_BINS {
            seen += u64::from(self.counts[index]);
            if seen >= target {
                return Some(Self::center(index));
            }
        }
        Some(Self::center(HISTOGRAM_BINS - 1))
    }

    /// Moyenne énergétique des casiers à partir de `start`. Les valeurs
    /// stockées sont déjà des LUFS, offset -0,691 compris : le repasser ici
    /// double compterait la correction stéréo.
    fn gated_mean_from(&self, start: usize) -> f32 {
        let mut energy = 0.0f64;
        let mut count = 0u64;
        for index in start..HISTOGRAM_BINS {
            let values_count = u64::from(self.counts[index]);
            if values_count == 0 {
                continue;
            }
            energy += f64::from(10.0f32.powf(Self::center(index) / 10.0)) * values_count as f64;
            count += values_count;
        }
        if count == 0 || energy <= 0.0 {
            return f32::NEG_INFINITY;
        }
        10.0 * ((energy / count as f64) as f32).log10()
    }

    /// Gating EBU R 128 s.2 : absolu à -70 LUFS (déjà exclu du conteneur), puis
    /// relatif à `relative_gate_lu` sous la moyenne non gated.
    fn gated_loudness(&self, relative_gate_lu: f32) -> Option<f32> {
        if self.is_empty() {
            return None;
        }
        let ungated = self.gated_mean_from(0);
        if !ungated.is_finite() {
            return None;
        }
        let threshold = (ungated + relative_gate_lu).max(ABSOLUTE_GATE_LUFS);
        let mean = self.gated_mean_from(Self::bin_at(threshold));
        mean.is_finite().then_some(mean)
    }

    /// Plage LRA EBU R 128 s.5 : gating relatif à -20 LU sous le 95e
    /// percentile, puis écart entre les 10e et 95e percentiles restants.
    fn loudness_range(&self) -> f32 {
        if self.total < 4 {
            return 0.0;
        }
        let Some(p95) = self.percentile_from(0, 0.95) else {
            return 0.0;
        };
        let start = Self::bin_at((p95 + RANGE_RELATIVE_GATE_LU).max(ABSOLUTE_GATE_LUFS));
        if self.mass_from(start) < 4 {
            return 0.0;
        }
        let Some(low) = self.percentile_from(start, 0.10) else {
            return 0.0;
        };
        let Some(high) = self.percentile_from(start, 0.95) else {
            return 0.0;
        };
        (high - low).max(0.0)
    }
}

/// Niveaux instantanés d'un bus, en amplitudes linéaires dans [0.0, 1.0].
/// `peak` reste la crête des deux canaux : c'est ce que lisent les pastilles et
/// les vumètres simples de la timeline. Les crêtes par canal alimentent le
/// vumètre stéréo de la console, qui ne doit rien inventer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BusLevel {
    pub(crate) peak: f32,
    pub(crate) rms: f32,
    pub(crate) peak_left: f32,
    pub(crate) peak_right: f32,
}

/// Instantané complet lu par l'interface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AudioMeterSnapshot {
    /// Loudness instantanée sur 400 ms.
    pub(crate) momentary_lufs: f32,
    /// Loudness court terme sur 3 s.
    pub(crate) short_term_lufs: f32,
    /// Loudness intégrée avec gating, depuis la dernière remise à zéro.
    pub(crate) integrated_lufs: f32,
    /// Plage de loudness en LU.
    pub(crate) loudness_range_lu: f32,
    /// Crête vraie en dBTP, maximale depuis la dernière remise à zéro.
    pub(crate) true_peak_dbtp: f32,
    /// Corrélation de phase sur 400 ms, dans [-1.0, +1.0].
    pub(crate) phase_correlation: f32,
    pub(crate) voice: BusLevel,
    pub(crate) music: BusLevel,
    pub(crate) effects: BusLevel,
    pub(crate) master: BusLevel,
}

const LEVEL_ATOMICS_PER_BUS: usize = 4;

/// Un nombre non fini traverse le pont sous forme de NaN : l'interface n'a pas
/// à mettre en forme un infini.
fn store_value(slot: &AtomicU32, value: f32) {
    let safe = if value.is_finite() { value } else { f32::NAN };
    slot.store(safe.to_bits(), Ordering::Relaxed);
}

fn load_db(slot: &AtomicU32) -> f32 {
    let raw = f32::from_bits(slot.load(Ordering::Relaxed));
    if raw.is_finite() { raw } else { DB_FLOOR }
}

/// Une amplitude linéaire ou un coefficient de phase non mesuré se lisent comme
/// un silence, jamais comme un sentinel de niveau.
fn load_linear(slot: &AtomicU32) -> f32 {
    let raw = f32::from_bits(slot.load(Ordering::Relaxed));
    if raw.is_finite() { raw } else { 0.0 }
}

/// Pont sans verrou entre le callback audio et l'interface. L'unique écrivain
/// est le callback ; l'interface ne fait que lire.
pub(crate) struct AudioMeterShared {
    publications: AtomicU64,
    levels: [AtomicU32; MEASURED_BUSES * LEVEL_ATOMICS_PER_BUS],
    momentary: AtomicU32,
    short: AtomicU32,
    integrated: AtomicU32,
    range: AtomicU32,
    true_peak: AtomicU32,
    phase: AtomicU32,
}

impl Default for AudioMeterShared {
    fn default() -> Self {
        Self {
            publications: AtomicU64::new(0),
            levels: std::array::from_fn(|_| AtomicU32::new(f32::NAN.to_bits())),
            momentary: AtomicU32::new(f32::NAN.to_bits()),
            short: AtomicU32::new(f32::NAN.to_bits()),
            integrated: AtomicU32::new(f32::NAN.to_bits()),
            range: AtomicU32::new(f32::NAN.to_bits()),
            true_peak: AtomicU32::new(f32::NAN.to_bits()),
            phase: AtomicU32::new(f32::NAN.to_bits()),
        }
    }
}

impl AudioMeterShared {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Publication depuis le callback : des stores atomiques uniquement.
    pub(crate) fn publish(&self, snapshot: &AudioMeterSnapshot) {
        let buses = [
            snapshot.voice,
            snapshot.music,
            snapshot.effects,
            snapshot.master,
        ];
        for (index, level) in buses.iter().enumerate() {
            let base = index * LEVEL_ATOMICS_PER_BUS;
            store_value(&self.levels[base], level.peak);
            store_value(&self.levels[base + 1], level.rms);
            store_value(&self.levels[base + 2], level.peak_left);
            store_value(&self.levels[base + 3], level.peak_right);
        }
        store_value(&self.momentary, snapshot.momentary_lufs);
        store_value(&self.short, snapshot.short_term_lufs);
        store_value(&self.integrated, snapshot.integrated_lufs);
        store_value(&self.range, snapshot.loudness_range_lu);
        store_value(&self.true_peak, snapshot.true_peak_dbtp);
        store_value(&self.phase, snapshot.phase_correlation);
        self.publications.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn snapshot(&self) -> AudioMeterSnapshot {
        let level = |bus: usize| {
            let base = bus * LEVEL_ATOMICS_PER_BUS;
            BusLevel {
                peak: load_linear(&self.levels[base]),
                rms: load_linear(&self.levels[base + 1]),
                peak_left: load_linear(&self.levels[base + 2]),
                peak_right: load_linear(&self.levels[base + 3]),
            }
        };
        AudioMeterSnapshot {
            momentary_lufs: load_db(&self.momentary),
            short_term_lufs: load_db(&self.short),
            integrated_lufs: load_db(&self.integrated),
            // Une plage non mesurée se lit 0 LU, jamais -120 : « pas encore de
            // mesure » se voit par le compteur de publications, pas par ce champ.
            loudness_range_lu: load_linear(&self.range),
            true_peak_dbtp: load_db(&self.true_peak),
            phase_correlation: load_linear(&self.phase),
            voice: level(VOICE_BUS),
            music: level(MUSIC_BUS),
            effects: level(EFFECTS_BUS),
            master: level(MASTER_BUS),
        }
    }

    /// Nombre de publications : zéro tant que rien n'a été mesuré. C'est le
    /// seul moyen de distinguer « pas encore mesuré » de « silence ».
    pub(crate) fn publications(&self) -> u64 {
        self.publications.load(Ordering::Relaxed)
    }
}

pub(crate) type SharedMeter = Arc<AudioMeterShared>;

pub(crate) fn shared_meter() -> SharedMeter {
    Arc::new(AudioMeterShared::new())
}

/// Enregistreur de loudness BS.1770-4 / EBU R 128 pour 48 kHz.
pub(crate) struct LoudnessMeter {
    filters: [[Biquad; 2]; 2],
    pending: SubBlockEnergy,
    pending_frames: usize,
    momentary_window: VecDeque<SubBlockEnergy>,
    momentary: SubBlockEnergy,
    short_window: VecDeque<SubBlockEnergy>,
    short_term_lufs: f32,
    /// Sous-blocs mesurés, de la plus ancienne valeur à la plus récente,
    /// bornés à [`MAX_HISTORY_SUB_BLOCKS`] ; chacun alimente son histogramme.
    ///
    /// Deux conteneurs parce que deux gates existent : l'intégrée EBU R 128
    /// s.2 pondère l'énergie de chaque sous-bloc, la plage LRA s.5 ne porte que
    /// sur les fenêtres court terme de 3 s.
    block_history: VecDeque<f32>,
    block_histogram: LoudnessHistogram,
    short_history: VecDeque<f32>,
    short_histogram: LoudnessHistogram,
    true_peak_history: [[f32; TRUE_PEAK_TAPS]; 2],
    true_peak_write: usize,
    true_peak_coefficients: [[f32; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES],
    true_peak_amplitude: f32,
    level_channel_peak: [[f32; 2]; MEASURED_BUSES],
    level_energy: [f32; MEASURED_BUSES],
    level_levels: [BusLevel; MEASURED_BUSES],
    frames_since_levels: usize,
    integrated_lufs: f32,
    loudness_range_lu: f32,
}

impl Default for LoudnessMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl LoudnessMeter {
    /// La pondération K employée n'est qualifiée qu'à 48 kHz, cadence fixe du
    /// moteur de lecture. Une autre cadence renvoie `None` : la mesure reste
    /// muette plutôt que d'afficher un chiffre faux.
    pub(crate) fn try_new(sample_rate: u32) -> Option<Self> {
        if sample_rate != 48_000 {
            return None;
        }
        Some(Self::new())
    }

    fn new() -> Self {
        let mut block_history = VecDeque::new();
        block_history.reserve(MAX_HISTORY_SUB_BLOCKS);
        let mut short_history = VecDeque::new();
        short_history.reserve(MAX_HISTORY_SUB_BLOCKS);
        Self {
            filters: [k_weighting_channel_filters(), k_weighting_channel_filters()],
            pending: SubBlockEnergy::default(),
            pending_frames: 0,
            momentary_window: VecDeque::with_capacity(MOMENTARY_SUB_BLOCKS),
            momentary: SubBlockEnergy::default(),
            short_window: VecDeque::with_capacity(SHORT_SUB_BLOCKS),
            short_term_lufs: f32::NEG_INFINITY,
            block_history,
            block_histogram: LoudnessHistogram::default(),
            short_history,
            short_histogram: LoudnessHistogram::default(),
            true_peak_history: [[0.0; TRUE_PEAK_TAPS]; 2],
            true_peak_write: 0,
            true_peak_coefficients: true_peak_coefficients(),
            true_peak_amplitude: 0.0,
            level_channel_peak: [[0.0; 2]; MEASURED_BUSES],
            level_energy: [0.0; MEASURED_BUSES],
            level_levels: [BusLevel::default(); MEASURED_BUSES],
            frames_since_levels: 0,
            integrated_lufs: f32::NEG_INFINITY,
            loudness_range_lu: 0.0,
        }
    }

    /// Remise à zéro demandée par un seek ou un changement de média.
    pub(crate) fn reset(&mut self) {
        for channel in self.filters.iter_mut() {
            for stage in channel {
                stage.clear_state();
            }
        }
        self.pending = SubBlockEnergy::default();
        self.pending_frames = 0;
        self.momentary_window.clear();
        self.momentary = SubBlockEnergy::default();
        self.short_window.clear();
        self.short_term_lufs = f32::NEG_INFINITY;
        self.block_history.clear();
        self.block_histogram = LoudnessHistogram::default();
        self.short_history.clear();
        self.short_histogram = LoudnessHistogram::default();
        self.true_peak_history = [[0.0; TRUE_PEAK_TAPS]; 2];
        self.true_peak_write = 0;
        self.true_peak_amplitude = 0.0;
        self.level_channel_peak = [[0.0; 2]; MEASURED_BUSES];
        self.level_energy = [0.0; MEASURED_BUSES];
        self.level_levels = [BusLevel::default(); MEASURED_BUSES];
        self.frames_since_levels = 0;
        self.integrated_lufs = f32::NEG_INFINITY;
        self.loudness_range_lu = 0.0;
    }

    /// Traite une frame du mix final et, pour chaque bus sémantique, la
    /// contribution qui lui correspond. `buses` est indexé de [`VOICE_BUS`] à
    /// [`EFFECTS_BUS`] ; `None` quand le bus ne contribue pas à cette frame. Le
    /// niveau du bus Master est déduit de `master`.
    pub(crate) fn push_frame(
        &mut self,
        master: (f32, f32),
        buses: [Option<(f32, f32)>; MEASURED_BUSES - 1],
    ) {
        let (left, right) = master;
        self.push_true_peak(left, right);

        let weighted = [
            self.apply_k_weighting(0, left),
            self.apply_k_weighting(1, right),
        ];
        self.pending.weighted_left += weighted[0] * weighted[0];
        self.pending.weighted_right += weighted[1] * weighted[1];
        self.pending.raw_left += left * left;
        self.pending.raw_right += right * right;
        self.pending.raw_cross += left * right;
        self.pending_frames += 1;

        self.push_level(MASTER_BUS, left, right);
        for (index, contribution) in buses.iter().enumerate() {
            if let Some((bus_left, bus_right)) = contribution {
                self.push_level(index, *bus_left, *bus_right);
            }
        }

        // Une frame compte une fois, même quand quatre bus la traversent :
        // compter par contribution diviserait le RMS par le nombre de bus.
        self.frames_since_levels += 1;
        if self.frames_since_levels >= LEVEL_FRAMES {
            self.refresh_level_windows();
            self.frames_since_levels = 0;
        }
        if self.pending_frames >= SUB_BLOCK_FRAMES {
            self.roll_sub_block();
        }
    }

    fn push_level(&mut self, bus: usize, left: f32, right: f32) {
        let channels = &mut self.level_channel_peak[bus];
        channels[0] = channels[0].max(left.abs());
        channels[1] = channels[1].max(right.abs());
        self.level_energy[bus] += left * left + right * right;
    }

    fn apply_k_weighting(&mut self, channel: usize, input: f32) -> f32 {
        let [shelf, high_pass] = &mut self.filters[channel];
        high_pass.push(shelf.push(input))
    }

    /// La crête échantillon par échantillon ne suffit pas : un signal peut
    /// dépasser 0 dBTP entre deux échantillons. Chaque canal est interpolé sur
    /// une grille au quart de frame et la crête retenue est la plus haute des
    /// deux canaux, comme la définition de dBTP l'exige.
    ///
    /// Les huit taps couvrent les frames `N-7 ..= N`, la plus récente étant `N`,
    /// et sont centrés sur 3,5 : la phase 0 interroge donc une position
    /// demi-entière, la phase 2 une position entière. Parcourir toutes les
    /// phases, et non 1..n, est ce qui rend visibles les crêtes de mi-chemin.
    /// Le tap `t` doit lire la frame `N-7+t`, soit le recul `7-t` : se tromper
    /// ici rotate le créneau et remet la dernière frame au début du noyau.
    /// L'anneau avance d'un seul cran pour les deux canaux : avancer dans
    /// chaque canal laisserait un trou entre deux échantillons du même canal
    /// et l'interpolation écrêterait bien en dessous de la vraie crête.
    fn push_true_peak(&mut self, left: f32, right: f32) {
        let write = (self.true_peak_write + TRUE_PEAK_TAPS - 1) % TRUE_PEAK_TAPS;
        self.true_peak_write = write;
        self.true_peak_history[0][write] = left;
        self.true_peak_history[1][write] = right;
        let mut peak = left.abs().max(right.abs());
        for channel in 0..2 {
            let history = &self.true_peak_history[channel];
            for phase in 0..TRUE_PEAK_PHASES {
                let coefficients = &self.true_peak_coefficients[phase];
                let mut value = 0.0f32;
                for (tap, coefficient) in coefficients.iter().enumerate() {
                    let index = (write + TRUE_PEAK_TAPS - 1 - tap) % TRUE_PEAK_TAPS;
                    value += *coefficient * history[index];
                }
                if value.abs() > peak {
                    peak = value.abs();
                }
            }
        }
        if peak > self.true_peak_amplitude {
            self.true_peak_amplitude = peak;
        }
    }

    fn roll_sub_block(&mut self) {
        let frames = self.pending_frames.max(1);
        let block = self.pending.divided_by(frames);
        self.pending = SubBlockEnergy::default();
        self.pending_frames = 0;

        self.momentary = roll_window(&mut self.momentary_window, block, MOMENTARY_SUB_BLOCKS);
        let short_average = roll_window(&mut self.short_window, block, SHORT_SUB_BLOCKS);
        self.short_term_lufs = short_average.lufs();

        Self::push_measured(
            &mut self.block_history,
            &mut self.block_histogram,
            block.lufs(),
        );
        Self::push_measured(
            &mut self.short_history,
            &mut self.short_histogram,
            self.short_term_lufs,
        );
        self.recompute_gated_metrics();
    }

    /// Conserve une valeur mesurée dans un historique borné et son histogramme :
    /// sortir la plus ancienne valeur sans retirer sa compte fausserait le
    /// gating après `MAX_HISTORY_SUB_BLOCKS` sous-blocs.
    fn push_measured(history: &mut VecDeque<f32>, histogram: &mut LoudnessHistogram, value: f32) {
        histogram.add(value);
        history.push_back(value);
        while history.len() > MAX_HISTORY_SUB_BLOCKS {
            let Some(oldest) = history.pop_front() else {
                break;
            };
            histogram.remove(oldest);
        }
    }

    /// Intégrée et plage recalculées depuis leurs histogrammes : une passe de 96
    /// casiers par sous-bloc, sans tri ni allocation.
    fn recompute_gated_metrics(&mut self) {
        self.integrated_lufs = self
            .block_histogram
            .gated_loudness(RELATIVE_GATE_LU)
            .unwrap_or(f32::NEG_INFINITY);
        self.loudness_range_lu = self.short_histogram.loudness_range();
    }

    fn refresh_level_windows(&mut self) {
        let scale = 0.5 / self.frames_since_levels.max(1) as f32;
        for bus in 0..MEASURED_BUSES {
            let [left, right] = self.level_channel_peak[bus];
            self.level_levels[bus] = BusLevel {
                peak: left.max(right),
                rms: (self.level_energy[bus] * scale).sqrt().max(0.0),
                peak_left: left,
                peak_right: right,
            };
            self.level_channel_peak[bus] = [0.0; 2];
            self.level_energy[bus] = 0.0;
        }
    }

    pub(crate) fn momentary_lufs(&self) -> f32 {
        self.momentary.lufs()
    }

    pub(crate) fn short_term_lufs(&self) -> f32 {
        self.short_term_lufs
    }

    pub(crate) fn integrated_lufs(&self) -> f32 {
        self.integrated_lufs
    }

    pub(crate) fn loudness_range_lu(&self) -> f32 {
        self.loudness_range_lu
    }

    pub(crate) fn true_peak_dbtp(&self) -> f32 {
        amplitude_to_db(self.true_peak_amplitude)
    }

    /// Corrélation de Pearson entre les deux canaux sur la fenêtre instantanée.
    /// +1 : stéréo identique, donc monocompatible. -1 : canaux inversés, donc
    /// annulés en mono.
    pub(crate) fn phase_correlation(&self) -> f32 {
        let denominator = (self.momentary.raw_left * self.momentary.raw_right).sqrt();
        if !(denominator > 1e-12) {
            return 1.0;
        }
        (self.momentary.raw_cross / denominator).clamp(-1.0, 1.0)
    }

    /// Instantané courant, prêt à publier.
    pub(crate) fn snapshot(&self) -> AudioMeterSnapshot {
        AudioMeterSnapshot {
            momentary_lufs: self.momentary_lufs(),
            short_term_lufs: self.short_term_lufs,
            integrated_lufs: self.integrated_lufs,
            loudness_range_lu: self.loudness_range_lu,
            true_peak_dbtp: self.true_peak_dbtp(),
            phase_correlation: self.phase_correlation(),
            voice: self.level_levels[VOICE_BUS],
            music: self.level_levels[MUSIC_BUS],
            effects: self.level_levels[EFFECTS_BUS],
            master: self.level_levels[MASTER_BUS],
        }
    }
}

fn accumulate(mut total: SubBlockEnergy, record: &SubBlockEnergy) -> SubBlockEnergy {
    total.weighted_left += record.weighted_left;
    total.weighted_right += record.weighted_right;
    total.raw_left += record.raw_left;
    total.raw_right += record.raw_right;
    total.raw_cross += record.raw_cross;
    total
}

fn average(records: &VecDeque<SubBlockEnergy>) -> SubBlockEnergy {
    let total = records.iter().fold(SubBlockEnergy::default(), accumulate);
    total.divided_by(records.len())
}

/// Analyse hors temps réel d'un tampon stéréo entrelacé : sert aux tests et à
/// toute mesure ponctuelle d'un extrait déjà décodé.
pub(crate) fn analyze_stereo(samples: &[f32]) -> AudioMeterSnapshot {
    let mut meter = LoudnessMeter::new();
    let frames = samples.len() / 2;
    for frame in 0..frames {
        let left = samples[frame * 2];
        let right = samples[frame * 2 + 1];
        meter.push_frame((left, right), [Some((left, right)), None, None]);
    }
    meter.refresh_level_windows();
    meter.snapshot()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const FRAME_HZ: f32 = SAMPLE_RATE as f32;

    /// Envoie `seconds` de signal sur le bus Voix, pour que les fenêtres de
    /// mesure soient complètes à la sortie.
    fn feed(
        meter: &mut LoudnessMeter,
        seconds: f32,
        mut frame_at: impl FnMut(usize) -> (f32, f32),
    ) {
        let frames = (seconds * FRAME_HZ) as usize;
        for index in 0..frames {
            let frame = frame_at(index);
            meter.push_frame(frame, [Some(frame), None, None]);
        }
        meter.refresh_level_windows();
    }

    fn sine(amplitude: f32, frequency: f32) -> impl Fn(usize) -> (f32, f32) {
        move |index| {
            let phase = 2.0 * std::f32::consts::PI * frequency * index as f32 / FRAME_HZ;
            let value = amplitude * phase.sin();
            (value, value)
        }
    }

    fn silence() -> impl Fn(usize) -> (f32, f32) {
        |_index| (0.0, 0.0)
    }

    #[test]
    fn meter_refuses_an_unqualified_sample_rate() {
        assert!(LoudnessMeter::try_new(44_100).is_none());
        assert!(LoudnessMeter::try_new(SAMPLE_RATE).is_some());
    }

    #[test]
    fn halving_the_amplitude_drops_loudness_by_six_decibels() {
        let mut loud = LoudnessMeter::new();
        feed(&mut loud, 2.0, sine(1.0, 1_000.0));
        let mut quieter = LoudnessMeter::new();
        feed(&mut quieter, 2.0, sine(0.5, 1_000.0));
        let delta = loud.momentary_lufs() - quieter.momentary_lufs();
        assert!(
            (delta - 6.02).abs() < 0.1,
            "amplitude divisée par deux doit donner environ 6 dB, mesuré {delta}"
        );
    }

    #[test]
    fn k_weighting_cuts_sub_bass_and_boosts_brilliance() {
        // Table BS.1770-4 à 48 kHz : 1 kHz sert de référence à 0 LUFS pleine
        // échelle, l'extrême grave est écrasé et l'aigu gagne environ 3 LU.
        // À 30 Hz déjà, la pondération ne coupe qu'un peu : le zéro double est
        // à peine atteint, ce n'est pas le bon point de contrôle.
        let mut mid = LoudnessMeter::new();
        feed(&mut mid, 3.0, sine(1.0, 1_000.0));
        let mut deep = LoudnessMeter::new();
        feed(&mut deep, 3.0, sine(1.0, 20.0));
        let mut bright = LoudnessMeter::new();
        feed(&mut bright, 3.0, sine(1.0, 10_000.0));
        let cut = mid.momentary_lufs() - deep.momentary_lufs();
        assert!(
            cut > 6.0,
            "la pondération K doit écraser l'extrême grave, dégression mesurée {cut} LU"
        );
        let boost = bright.momentary_lufs() - mid.momentary_lufs();
        assert!(
            boost > 2.5,
            "elle doit avantager l'aigu de quelques luxes, avance mesurée {boost} LU"
        );
    }

    #[test]
    fn a_full_scale_stereo_tone_reads_its_energy_plus_the_k_offset() {
        // Référence figée : -0,691 (somme des deux canaux) + 0,71 dB de
        // pondération K à 1 kHz, soit environ 0,0 LUFS. Une chaîne qui dérive
        // — d'un coefficient mal normalisé à un compteur de blocs — sort de
        // cette fenêtre, et un seuil de 0,3 LU ne peut plus être franchi par
        // hasard.
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 2.0, sine(1.0, 1_000.0));
        let lufs = meter.momentary_lufs();
        assert!(
            (lufs - 0.0).abs() < 0.3,
            "0 dBFS stéréo à 1 kHz doit lire environ 0 LUFS, mesuré {lufs}"
        );
    }

    #[test]
    fn gating_pulls_the_integrated_toward_the_tone_not_the_silence() {
        let mut reference = LoudnessMeter::new();
        feed(&mut reference, 6.0, sine(0.5, 1_000.0));
        let expected = reference.short_term_lufs();

        let mut with_leading_silence = LoudnessMeter::new();
        feed(&mut with_leading_silence, 2.0, silence());
        feed(&mut with_leading_silence, 5.0, sine(0.5, 1_000.0));
        let measured = with_leading_silence.integrated_lufs();
        assert!(
            (measured - expected).abs() < 1.0,
            "le gating doit écarter le silence, intégrée {measured} contre {expected}"
        );
    }

    #[test]
    fn the_short_term_window_slides_instead_of_averaging_forever() {
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 30.0, sine(0.5, 1_000.0));
        let first = meter.short_term_lufs();
        feed(&mut meter, 3.0, silence());
        let after_silence = meter.short_term_lufs();
        // La fenêtre glissante ne retient que 3 s : le silence la remplace
        // entièrement. Elle ne descend pourtant pas à l'infini — les pôles du
        // passe-haut RLB, à 0,99999 du cercle unité, sonnent encore plusieurs
        // secondes après la coupure, et la traîne se lit sur les deux fenêtres.
        assert!(
            first - after_silence > 25.0,
            "3 s de silence doivent vider la fenêtre court terme, mesuré {after_silence}"
        );
        let momentary_after_silence = meter.momentary_lufs();
        assert!(
            momentary_after_silence < after_silence,
            "la fenêtre de 400 ms, collée au silence, doit descendre sous le court terme de 3 s : instantanée {momentary_after_silence} contre {after_silence}"
        );
        // Preuve que la fenêtre ne moyenne pas à vie : un passage 20 LU plus
        // bas doit se lire seul, à son propre niveau, une fois renouvelée.
        feed(&mut meter, 3.0, sine(0.05, 1_000.0));
        let quiet = meter.short_term_lufs();
        assert!(
            (quiet + 26.0).abs() < 1.5,
            "le court terme ne doit plus rien devoir au passage fort, mesuré {quiet}"
        );
    }

    #[test]
    fn phase_correlation_separates_in_phase_and_inverted_stereo() {
        let mut in_phase = LoudnessMeter::new();
        feed(&mut in_phase, 2.0, sine(0.4, 440.0));
        assert!(
            (in_phase.phase_correlation() - 1.0).abs() < 0.01,
            "stéréo identique doit corréler à +1, mesuré {}",
            in_phase.phase_correlation()
        );

        let tone = sine(0.4, 440.0);
        let mut mirrored = LoudnessMeter::new();
        feed(&mut mirrored, 2.0, |index| {
            let (value, _) = tone(index);
            (value, -value)
        });
        assert!(
            (mirrored.phase_correlation() + 1.0).abs() < 0.01,
            "stéréo inversée doit corréler à -1, mesuré {}",
            mirrored.phase_correlation()
        );
    }

    #[test]
    fn true_peak_finds_the_inter_sample_peak_of_a_quarter_rate_sine() {
        // À fs/4 déphasé de 45°, aucun échantillon ne dépasse 0,708 alors que
        // le signal continu atteint 1,0 : la crête simple échouerait ici.
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 1.0, move |index| {
            let phase =
                2.0 * std::f32::consts::PI * 0.25 * index as f32 + std::f32::consts::FRAC_PI_4;
            let value = phase.sin();
            (value, value)
        });
        assert!(
            meter.true_peak_amplitude > 0.97,
            "la crête vraie doit remonter vers 1.0, mesuré {}",
            meter.true_peak_amplitude
        );
        assert!(
            meter.true_peak_dbtp() > -0.3,
            "et donc lire environ 0 dBTP, mesuré {}",
            meter.true_peak_dbtp()
        );
    }

    #[test]
    fn true_peak_measures_the_louder_channel_not_the_stereo_sum() {
        // Un canal à pleine échelle, l'autre muet : la crête vraie doit lire
        // 0 dBTP. Une moyenne des deux canaux en donnerait -6.
        let tone = sine(1.0, 1_000.0);
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 1.0, |index| {
            let (value, _) = tone(index);
            (value, 0.0)
        });
        assert!(
            meter.true_peak_dbtp() > -0.3,
            "crête vraie sur un seul canal, mesuré {}",
            meter.true_peak_dbtp()
        );
    }

    #[test]
    fn bus_levels_see_only_their_own_contribution() {
        // Signal continu : la dernière fenêtre de 10 ms est représentative. Un
        // créneau 1 Hz y laisserait un bus Voix muet au moment de la lecture.
        let mut meter = LoudnessMeter::new();
        for _ in 0..FRAME_HZ as usize {
            meter.push_frame((0.25, 0.25), [Some((0.25, 0.25)), None, Some((0.0, 0.0))]);
        }
        let snapshot = meter.snapshot();
        assert!(
            (snapshot.voice.peak - 0.25).abs() < 0.001,
            "le bus Voix doit voir sa propre crête, mesuré {}",
            snapshot.voice.peak
        );
        assert!(
            (snapshot.voice.rms - 0.25).abs() < 0.001,
            "un signal constant donne une moyenne efficace égale à son amplitude, mesuré {}",
            snapshot.voice.rms
        );
        assert!(
            snapshot.music.peak < 0.001,
            "un bus jamais alimenté doit rester muet, mesuré {}",
            snapshot.music.peak
        );
        assert!(
            snapshot.effects.rms < 0.001,
            "des frames à zéro ne doivent lever ni crête ni RMS, mesuré {}",
            snapshot.effects.rms
        );
        assert!((snapshot.master.peak - 0.25).abs() < 0.001);
    }

    #[test]
    fn silence_reads_the_floor_instead_of_a_plausible_number() {
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 1.0, silence());
        let snapshot = meter.snapshot();
        assert!(
            snapshot.momentary_lufs == f32::NEG_INFINITY,
            "le silence ne doit pas afficher un niveau crédible"
        );
        assert!(snapshot.integrated_lufs == f32::NEG_INFINITY);
        assert_eq!(snapshot.master.peak, 0.0);
    }

    #[test]
    fn reset_clears_every_accumulator() {
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 3.0, sine(0.5, 1_000.0));
        assert!(meter.snapshot().momentary_lufs > -60.0);
        meter.reset();
        assert!(meter.block_history.is_empty());
        assert!(meter.short_history.is_empty());
        let snapshot = meter.snapshot();
        assert!(snapshot.momentary_lufs.is_infinite());
        assert!(snapshot.short_term_lufs.is_infinite());
        assert!(snapshot.true_peak_dbtp <= DB_FLOOR + 0.001);
        assert_eq!(snapshot.loudness_range_lu, 0.0);
        assert_eq!(snapshot.master.peak, 0.0);
    }

    #[test]
    fn long_playback_bounds_the_history_and_declares_a_loudness_range() {
        let mut meter = LoudnessMeter::new();
        feed(&mut meter, 20.0, sine(0.5, 1_000.0));
        feed(&mut meter, 20.0, sine(0.05, 1_000.0));
        assert!(
            meter.block_history.len() <= MAX_HISTORY_SUB_BLOCKS
                && meter.short_history.len() <= MAX_HISTORY_SUB_BLOCKS,
            "les historiques doivent rester bornés, {} sous-blocs et {} fenêtres",
            meter.block_history.len(),
            meter.short_history.len()
        );
        let range = meter.loudness_range_lu();
        assert!(
            range > 6.0,
            "une séquence forte puis faible doit déclarer une plage, mesurée {range}"
        );
        let integrated = meter.integrated_lufs();
        assert!(
            integrated < 0.0,
            "l'intégrée doit rester sous la crête du passage fort, mesurée {integrated}"
        );
    }

    #[test]
    fn the_shared_bridge_round_trips_a_snapshot() {
        let shared = shared_meter();
        assert_eq!(shared.publications(), 0);
        let snapshot = AudioMeterSnapshot {
            momentary_lufs: -14.2,
            short_term_lufs: -14.0,
            integrated_lufs: -15.5,
            loudness_range_lu: 6.8,
            true_peak_dbtp: -0.9,
            phase_correlation: 0.98,
            voice: BusLevel {
                peak: 0.8,
                rms: 0.3,
                peak_left: 0.8,
                peak_right: 0.6,
            },
            ..AudioMeterSnapshot::default()
        };
        shared.publish(&snapshot);
        let read = shared.snapshot();
        assert_eq!(read, snapshot);
        assert_eq!(shared.publications(), 1);
    }

    #[test]
    fn the_shared_bridge_maps_infinite_loudness_onto_the_floor() {
        let shared = shared_meter();
        shared.publish(&AudioMeterSnapshot {
            momentary_lufs: f32::NEG_INFINITY,
            ..AudioMeterSnapshot::default()
        });
        let read = shared.snapshot();
        assert_eq!(read.momentary_lufs, DB_FLOOR);
        assert_eq!(read.voice.peak, 0.0);
        assert_eq!(read.phase_correlation, 0.0);
    }

    #[test]
    fn the_analysis_helper_measures_a_rendered_buffer_like_a_stream() {
        let mut buffer = vec![0.0f32; (FRAME_HZ as usize) * 2 * 3];
        let tone = sine(0.5, 1_000.0);
        for (index, slot) in buffer.chunks_mut(2).enumerate() {
            let (left, right) = tone(index);
            slot[0] = left;
            slot[1] = right;
        }
        let snapshot = analyze_stereo(&buffer);
        let mut streaming = LoudnessMeter::new();
        feed(&mut streaming, 3.0, tone);
        assert!(
            (snapshot.momentary_lufs - streaming.momentary_lufs()).abs() < 0.6,
            "le tampon et le flux doivent lire la même chose, mesuré {}",
            snapshot.momentary_lufs
        );
        assert!((snapshot.phase_correlation - 1.0).abs() < 0.01);
    }
}
