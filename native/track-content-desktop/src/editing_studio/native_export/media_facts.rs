//! Ce que FFmpeg voit réellement dans chaque média, lu une seule fois par fichier et par version.
use super::process::ExportProcesses;
use super::super::composition::{CompositionAsset, CompositionAssetKind};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaFacts {
    /// Dimensions affichées, rotation comprise.
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub profile: String,
    pub pix_fmt: String,
    pub fps: String,
    pub color_space: String,
    pub color_range: String,
    pub frames: u32,
    pub b_frames: bool,
    pub extradata_hash: String,
    pub has_audio: bool,
    pub has_alpha: bool,
}

impl MediaFacts {
    /// Matrice à annoncer à `scale`. Sans étiquette, la règle de Chromium : BT.709 dès 720 lignes.
    pub fn color_matrix(&self) -> &'static str {
        match self.color_space.as_str() {
            "bt709" => "bt709",
            "smpte170m" | "bt470bg" | "smpte240m" | "fcc" => "bt601",
            "bt2020nc" | "bt2020c" => "bt2020",
            _ if self.height >= 720 => "bt709",
            _ => "bt601",
        }
    }

    fn from_probe(probe: &Value) -> Self {
        let streams = probe["streams"].as_array().map_or(&[][..], Vec::as_slice);
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let has_audio = streams.iter().any(|stream| stream["codec_type"] == "audio");
        // Une pochette d'album est un flux « vidéo » d'une image : elle ne compte pas.
        let Some(video) = streams.iter().find(|stream| {
            stream["codec_type"] == "video" && stream["disposition"]["attached_pic"] != 1
        }) else {
            return Self {
                has_audio,
                ..Self::default()
            };
        };
        let size = |name: &str| video[name].as_u64().unwrap_or(0).min(65_535) as u32;
        let quarter_turn = video["side_data_list"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|data| data["rotation"].as_f64())
            .any(|degrees| (degrees.abs() % 180.0 - 90.0).abs() < 1.0);
        let (width, height) = if quarter_turn {
            (size("height"), size("width"))
        } else {
            (size("width"), size("height"))
        };
        let pix_fmt = text(&video["pix_fmt"]);
        Self {
            width,
            height,
            codec: text(&video["codec_name"]),
            profile: text(&video["profile"]),
            has_alpha: ["yuva", "rgba", "bgra", "argb", "abgr", "gbrap", "ya", "pal8"]
                .iter()
                .any(|prefix| pix_fmt.starts_with(prefix))
                || ["alpha_mode", "ALPHA_MODE"]
                    .iter()
                    .any(|tag| video["tags"][*tag] == "1"),
            pix_fmt,
            fps: text(&video["r_frame_rate"]),
            color_space: text(&video["color_space"]),
            color_range: text(&video["color_range"]),
            frames: video["nb_frames"]
                .as_str()
                .and_then(|count| count.parse().ok())
                .unwrap_or(0),
            b_frames: video["has_b_frames"].as_u64().unwrap_or(0) > 0,
            extradata_hash: text(&video["extradata_hash"]),
            has_audio,
        }
    }
}

/// Empreinte légère d'un fichier : taille et date de modification en nanosecondes.
pub fn file_stamp(path: &Path) -> Result<(u64, u128), String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Média introuvable : {} ({error}).", path.display()))?;
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let nanos = modified.duration_since(UNIX_EPOCH).map_or(0, |age| age.as_nanos());
    Ok((metadata.len(), nanos))
}

pub fn probe(ffprobe: &Path, path: &Path, processes: &ExportProcesses) -> Result<MediaFacts, String> {
    type Known = HashMap<(PathBuf, u64, u128), MediaFacts>;
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    let known = KNOWN.get_or_init(Mutex::default);
    let (size, modified) = file_stamp(path)?;
    let key = (path.to_path_buf(), size, modified);
    if let Some(facts) = known.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return Ok(facts.clone());
    }
    let mut command = crate::system_command::background_command(ffprobe);
    command
        .args(["-v", "error", "-show_streams", "-show_data_hash", "sha256"])
        .args(["-of", "json"])
        .arg(path);
    let output = processes.run(&mut command, "Lecture d’un média")?;
    let probe = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Analyse illisible de {} : {error}", path.display()))?;
    let facts = MediaFacts::from_probe(&probe);
    known
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, facts.clone());
    Ok(facts)
}

/// Une image de fond peut être confiée à FFmpeg seulement si elle est matricielle et opaque.
pub fn image_is_opaque(path: &Path) -> bool {
    use image::ImageDecoder as _;
    image::ImageReader::open(path)
        .ok()
        .and_then(|reader| reader.with_guessed_format().ok())
        .and_then(|reader| reader.into_decoder().ok())
        .is_some_and(|decoder| !decoder.color_type().has_alpha())
}

/// Vrai si le plan cache tout ce qu'il recouvre : ni transparence, ni image vectorielle.
pub fn asset_is_opaque(asset: &CompositionAsset, facts: Option<&MediaFacts>) -> bool {
    match asset.kind {
        CompositionAssetKind::Video => facts.is_some_and(|facts| !facts.has_alpha),
        CompositionAssetKind::Image => image_is_opaque(Path::new(&asset.path)),
        CompositionAssetKind::Audio => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rotation_cover_art_and_transparency_are_understood() {
        let facts = MediaFacts::from_probe(&json!({ "streams": [
            { "codec_type": "video", "disposition": { "attached_pic": 1 }, "width": 500, "height": 500 },
            { "codec_type": "video", "width": 1920, "height": 1080, "codec_name": "h264",
              "pix_fmt": "yuv420p", "nb_frames": "240", "has_b_frames": 2,
              "side_data_list": [{ "rotation": -90 }] },
            { "codec_type": "audio" }
        ]}));
        assert_eq!((facts.width, facts.height, facts.frames), (1080, 1920, 240));
        assert!(facts.has_audio && facts.b_frames && !facts.has_alpha);
        let webm = MediaFacts::from_probe(&json!({ "streams": [
            { "codec_type": "video", "pix_fmt": "yuv420p", "tags": { "alpha_mode": "1" } }
        ]}));
        assert!(webm.has_alpha && !webm.has_audio);
    }

    #[test]
    fn untagged_media_follow_the_browser_color_rule() {
        let facts = |height, color_space: &str| MediaFacts {
            height,
            color_space: color_space.into(),
            ..MediaFacts::default()
        };
        assert_eq!(facts(1080, "").color_matrix(), "bt709");
        assert_eq!(facts(480, "unknown").color_matrix(), "bt601");
        assert_eq!(facts(1080, "smpte170m").color_matrix(), "bt601");
        assert_eq!(facts(480, "bt709").color_matrix(), "bt709");
    }
}
