//! Choix de l'encodeur H.264 par un vrai essai, et arguments communs à tous les segments.
//!
//! `concat -c:v copy` exige des segments strictement homogènes : chaque encodage du moteur passe
//! donc par [`H264EncoderProfile::output_args`], et nulle part ailleurs.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct H264EncoderProfile {
    pub codec: &'static str,
    pub hardware: bool,
    pub extra_args: Vec<&'static str>,
    pub profile_label: &'static str,
}

/// Métadonnées colorimétriques écrites dans chaque segment.
pub const COLOR_ARGS: [&str; 8] = [
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];

/// Candidats dans l'ordre de préférence : matériel Intel, matériel Windows, puis logiciels.
fn candidates() -> [H264EncoderProfile; 4] {
    [
        H264EncoderProfile {
            codec: "h264_qsv",
            hardware: true,
            extra_args: vec![
                "-pix_fmt",
                "nv12",
                "-profile:v",
                "high",
                "-global_quality",
                "16",
                "-look_ahead",
                "0",
                "-bf",
                "0",
            ],
            profile_label: "Intel Quick Sync",
        },
        H264EncoderProfile {
            codec: "h264_mf",
            hardware: true,
            extra_args: vec![
                "-pix_fmt",
                "nv12",
                "-profile:v",
                "high",
                "-rate_control",
                "quality",
                "-quality",
                "80",
                "-bf",
                "0",
            ],
            profile_label: "Media Foundation",
        },
        H264EncoderProfile {
            codec: "libx264",
            hardware: false,
            extra_args: vec![
                "-pix_fmt", "yuv420p", "-preset", "medium", "-crf", "18", "-profile:v", "high",
                "-bf", "0",
            ],
            profile_label: "x264",
        },
        H264EncoderProfile {
            codec: "libopenh264",
            hardware: false,
            extra_args: vec!["-pix_fmt", "yuv420p", "-profile:v", "high", "-b:v", "10M"],
            profile_label: "OpenH264",
        },
    ]
}

impl H264EncoderProfile {
    /// Arguments de sortie vidéo, de `-c:v` à la base de temps. Une image clé toutes les deux
    /// secondes, sans image B : chaque segment commence sur une IDR et se recopie sans couture.
    pub fn output_args(&self, fps_num: u32, fps_den: u32) -> Vec<String> {
        let rate = format!("{fps_num}/{fps_den}");
        let keyframes = (fps_num * 2).div_ceil(fps_den.max(1)).max(1).to_string();
        ["-c:v", self.codec]
            .into_iter()
            .chain(self.extra_args.iter().copied())
            .chain(COLOR_ARGS)
            .chain(["-g", &keyframes, "-r", &rate, "-threads", "0"])
            .map(str::to_owned)
            .chain([
                "-video_track_timescale".to_owned(),
                track_timescale(fps_num).to_string(),
            ])
            .collect()
    }
}

/// Base de temps MP4 où une image dure toujours un nombre entier de tics.
pub fn track_timescale(fps_num: u32) -> u32 {
    let fps_num = fps_num.max(1);
    fps_num * 10_000u32.div_ceil(fps_num)
}

fn encodes(ffmpeg_exe: &Path, profile: &H264EncoderProfile) -> bool {
    crate::system_command::background_command(ffmpeg_exe)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(["-f", "lavfi", "-i", "color=c=black:s=64x64:d=0.04"])
        .args(["-c:v", profile.codec])
        .args(&profile.extra_args)
        .args(COLOR_ARGS)
        .args(["-threads", "0", "-f", "null", "-"])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// Premier encodeur qui encode réellement une image, mémorisé pour chaque `ffmpeg.exe`.
pub fn probe_best_h264_encoder(ffmpeg_exe: &Path) -> H264EncoderProfile {
    static PROBED: OnceLock<Mutex<HashMap<PathBuf, H264EncoderProfile>>> = OnceLock::new();
    let mut probed = PROBED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(profile) = probed.get(ffmpeg_exe) {
        return profile.clone();
    }
    let working = candidates()
        .into_iter()
        .find(|profile| encodes(ffmpeg_exe, profile));
    // OpenH264 reste le dernier recours : son erreur, explicite, remontera au premier segment.
    let [.., last] = candidates();
    if let Some(profile) = &working {
        probed.insert(ffmpeg_exe.to_path_buf(), profile.clone());
    }
    working.unwrap_or(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_encoders_are_tried_first_and_all_share_the_same_stream_contract() {
        let order = candidates().map(|profile| profile.codec);
        assert_eq!(order, ["h264_qsv", "h264_mf", "libx264", "libopenh264"]);
        for profile in candidates() {
            let args = profile.output_args(30_000, 1001);
            let value = |name: &str| {
                let at = args.iter().position(|arg| arg == name).expect(name);
                args[at + 1].as_str()
            };
            for (name, expected) in [
                ("-colorspace", "bt709"),
                ("-color_primaries", "bt709"),
                ("-color_trc", "bt709"),
                ("-color_range", "tv"),
                ("-profile:v", "high"),
                ("-g", "60"),
                ("-r", "30000/1001"),
                ("-threads", "0"),
                ("-video_track_timescale", "30000"),
            ] {
                assert_eq!(value(name), expected, "{} {name}", profile.codec);
            }
            assert!(["nv12", "yuv420p"].contains(&value("-pix_fmt")));
        }
    }

    #[test]
    fn one_frame_is_a_whole_number_of_ticks() {
        for (num, den) in [(30, 1), (25, 1), (60, 1), (24_000, 1001), (30_000, 1001), (15, 2)] {
            let timescale = track_timescale(num);
            assert!(timescale >= 10_000);
            assert_eq!(timescale * den % num, 0, "{num}/{den}");
        }
    }
}
