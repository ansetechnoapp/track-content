use image::{ImageBuffer, Luma, Rgba};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedBBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for NormalizedBBox {
    fn default() -> Self {
        Self {
            x: 0.25,
            y: 0.12,
            w: 0.50,
            h: 0.78,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectMaskRuntimeProbe {
    pub ready: bool,
    pub active_backend: String,
    pub python_path: Option<String>,
    pub worker_path: Option<String>,
    pub seg_model_path: Option<String>,
    pub yolo_model_path: Option<String>,
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectMaskResult {
    pub ok: bool,
    pub cache_hit: bool,
    pub backend: String,
    pub confidence: f32,
    pub source_path: String,
    pub time_us: i64,
    pub mask_path: String,
    pub cutout_path: String,
    pub bbox_norm: NormalizedBBox,
    pub subject_center_x: f32,
    pub subject_center_y: f32,
}

pub fn resolve_asset_disk_path(asset: &crate::editing_studio::composition::CompositionAsset) -> &str {
    asset
        .source_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && Path::new(s).is_file())
        .unwrap_or(asset.path.as_str())
}

struct TempDirGuard(PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        out.push(cwd.clone());
        if let Some(p) = cwd.parent() {
            out.push(p.to_path_buf());
            if let Some(gp) = p.parent() {
                out.push(gp.to_path_buf());
            }
        }
    }
    // Repository root (holds `tools/`): two levels above the desktop workspace.
    if let Some(repo_root) = crate::workspace_root().parent().and_then(|p| p.parent()) {
        out.push(repo_root.to_path_buf());
    }
    out
}

fn find_existing_rel(rel: &str) -> Option<PathBuf> {
    repo_root_candidates()
        .into_iter()
        .map(|root| root.join(rel))
        .find(|p| p.is_file())
}

fn detect_python_bin() -> Option<String> {
    if let Ok(env_py) = std::env::var("TRACK_CONTENT_PYTHON_BIN")
        && !env_py.trim().is_empty()
        && Path::new(env_py.trim()).is_file()
    {
        return Some(env_py.trim().to_string());
    }
    for rel in [
        "runtime/python/python.exe",
        "backend/desktop/runtime/python/python.exe",
        "native/track-content-desktop/runtime/python/python.exe",
    ] {
        if let Some(p) = find_existing_rel(rel) {
            return Some(p.to_string_lossy().to_string());
        }
    }
    let probe = crate::system_command::background_command("python")
        .args(["-c", "import onnxruntime, PIL, numpy"])
        .output();
    if let Ok(out) = probe
        && out.status.success()
    {
        return Some("python".to_string());
    }
    None
}

pub fn probe_subject_mask_runtime() -> SubjectMaskRuntimeProbe {
    let mut missing = Vec::new();
    let python_path = detect_python_bin();
    if python_path.is_none() {
        missing.push("python_onnxruntime".to_string());
    }
    let worker_path = find_existing_rel("tools/subject-mask-onnx.py")
        .map(|p| p.to_string_lossy().to_string());
    if worker_path.is_none() {
        missing.push("tools/subject-mask-onnx.py".to_string());
    }

    let seg_model_path = std::env::var("SUBJECT_MASK_ONNX_PATH")
        .ok()
        .filter(|s| !s.trim().is_empty() && Path::new(s.trim()).is_file())
        .or_else(|| {
            find_existing_rel("models/u2netp.onnx")
                .or_else(|| find_existing_rel("models/isnet-general-use.onnx"))
                .map(|p| p.to_string_lossy().to_string())
        });

    let yolo_model_path = find_existing_rel("tools/models/yolov8n.onnx")
        .map(|p| p.to_string_lossy().to_string());
    if seg_model_path.is_none() && yolo_model_path.is_none() {
        missing.push("tools/models/yolov8n.onnx".to_string());
    }

    let ready = python_path.is_some()
        && worker_path.is_some()
        && (seg_model_path.is_some() || yolo_model_path.is_some());
    let active_backend = if ready && seg_model_path.is_some() {
        "segmentation_onnx"
    } else if ready && yolo_model_path.is_some() {
        "yolo_bbox_embedded"
    } else {
        "fallback_geometric"
    }
    .to_string();

    SubjectMaskRuntimeProbe {
        ready,
        active_backend,
        python_path,
        worker_path,
        seg_model_path,
        yolo_model_path,
        missing,
    }
}

fn cache_dir_for_project(project_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = project_dir {
        dir.join("media").join("subject_masks")
    } else {
        std::env::temp_dir().join("tc_subject_masks")
    }
}

fn compute_cache_key(source_path: &Path, time_us: i64, backend: &str) -> String {
    let canon = fs::canonicalize(source_path).unwrap_or_else(|_| source_path.to_path_buf());
    let meta = fs::metadata(&canon).ok();
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime_ms = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut hasher = Sha256::new();
    hasher.update(canon.to_string_lossy().as_bytes());
    hasher.update(len.to_le_bytes());
    hasher.update(mtime_ms.to_le_bytes());
    hasher.update((time_us / 1000).to_le_bytes());
    hasher.update(backend.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn is_video_extension(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("mp4" | "mov" | "webm" | "mkv" | "avi")
    )
}

fn generate_geometric_fallback(
    image_path: &Path,
    mask_out: &Path,
    cutout_out: &Path,
) -> Result<(NormalizedBBox, f32), String> {
    let img = image::open(image_path)
        .map_err(|e| format!("Impossible d'ouvrir l'image source : {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let bbox = NormalizedBBox::default();
    let cx = (bbox.x + bbox.w * 0.5) * w as f32;
    let cy = (bbox.y + bbox.h * 0.5) * h as f32;
    let rx = (bbox.w * 0.5 * w as f32).max(1.0);
    let ry = (bbox.h * 0.5 * h as f32).max(1.0);

    let mut mask = ImageBuffer::<Luma<u8>, Vec<u8>>::new(w, h);
    let mut cutout = ImageBuffer::<Rgba<u8>, Vec<u8>>::new(w, h);

    for y in 0..h {
        for x in 0..w {
            let dx = (x as f32 - cx) / rx;
            let dy = (y as f32 - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = if d <= 0.85 {
                255
            } else if d >= 1.05 {
                0
            } else {
                (((1.05 - d) / 0.20) * 255.0).clamp(0.0, 255.0) as u8
            };
            mask.put_pixel(x, y, Luma([alpha]));
            let p = img.get_pixel(x, y);
            cutout.put_pixel(x, y, Rgba([p[0], p[1], p[2], alpha]));
        }
    }

    mask.save(mask_out)
        .map_err(|e| format!("Erreur écriture mask.png : {e}"))?;
    cutout
        .save(cutout_out)
        .map_err(|e| format!("Erreur écriture cutout.png : {e}"))?;
    Ok((bbox, 0.35))
}

pub fn extract_subject_mask(
    source_path: &Path,
    time_us: i64,
    project_dir: Option<&Path>,
) -> Result<SubjectMaskResult, String> {
    if !source_path.is_file() {
        return Err(format!(
            "Fichier source introuvable : {}",
            source_path.display()
        ));
    }

    let probe = probe_subject_mask_runtime();
    let cache_dir = cache_dir_for_project(project_dir);
    fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Impossible de créer le cache subject_masks : {e}"))?;

    let key = compute_cache_key(source_path, time_us, &probe.active_backend);
    let mask_path = cache_dir.join(format!("{key}.mask.png"));
    let cutout_path = cache_dir.join(format!("{key}.cutout.png"));
    let meta_path = cache_dir.join(format!("{key}.meta.json"));

    if mask_path.is_file() && cutout_path.is_file() && meta_path.is_file()
        && let Ok(raw) = fs::read_to_string(&meta_path)
        && let Ok(mut cached) = serde_json::from_str::<SubjectMaskResult>(&raw)
    {
        cached.cache_hit = true;
        return Ok(cached);
    }

    let mut _temp_guard: Option<TempDirGuard> = None;
    let frame_path: PathBuf = if is_video_extension(source_path) {
        let tmp_dir = std::env::temp_dir().join(format!("tc_sm_{key}"));
        fs::create_dir_all(&tmp_dir)
            .map_err(|e| format!("Impossible de créer le dossier temporaire frame : {e}"))?;
        let guard = TempDirGuard(tmp_dir.clone());
        _temp_guard = Some(guard);
        let extracted = tmp_dir.join("frame.png");
        let sec = (time_us.max(0) as f64) / 1_000_000.0;
        let out = crate::worker::run_scheduled_media_command(
            "ffmpeg",
            &[
                "-y".to_string(),
                "-ss".to_string(),
                format!("{sec:.3}"),
                "-i".to_string(),
                source_path.to_string_lossy().to_string(),
                "-frames:v".to_string(),
                "1".to_string(),
                extracted.to_string_lossy().to_string(),
            ],
            65_536,
        )?;
        if out.status != 0 || !extracted.is_file() {
            return Err("Échec extraction frame FFmpeg pour subject_mask".to_string());
        }
        extracted
    } else {
        source_path.to_path_buf()
    };

    let mut result = if probe.ready
        && let (Some(py), Some(worker)) = (&probe.python_path, &probe.worker_path)
    {
        let mut cmd = crate::system_command::background_command(py);
        cmd.arg(worker)
            .arg("--input")
            .arg(&frame_path)
            .arg("--mask-out")
            .arg(&mask_path)
            .arg("--cutout-out")
            .arg(&cutout_path);
        if let Some(seg) = &probe.seg_model_path {
            cmd.arg("--seg-model").arg(seg);
        }
        if let Some(det) = &probe.yolo_model_path {
            cmd.arg("--det-model").arg(det);
        }
        let output = cmd
            .output()
            .map_err(|e| format!("Erreur lancement worker subject-mask-onnx.py : {e}"))?;
        if output.status.success() && mask_path.is_file() && cutout_path.is_file() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let parsed: serde_json::Value = serde_json::from_str(stdout.trim())
                .map_err(|e| format!("Sortie JSON invalide du worker ONNX : {e}"))?;
            let bbox: NormalizedBBox = serde_json::from_value(
                parsed
                    .get("bboxNorm")
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!(NormalizedBBox::default())),
            )
            .unwrap_or_default();
            SubjectMaskResult {
                ok: true,
                cache_hit: false,
                backend: parsed
                    .get("backend")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&probe.active_backend)
                    .to_string(),
                confidence: parsed
                    .get("confidence")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.5) as f32,
                source_path: source_path.to_string_lossy().to_string(),
                time_us,
                mask_path: mask_path.to_string_lossy().to_string(),
                cutout_path: cutout_path.to_string_lossy().to_string(),
                bbox_norm: bbox,
                subject_center_x: bbox.x + bbox.w * 0.5,
                subject_center_y: bbox.y + bbox.h * 0.5,
            }
        } else {
            let (bbox, conf) = generate_geometric_fallback(&frame_path, &mask_path, &cutout_path)?;
            SubjectMaskResult {
                ok: true,
                cache_hit: false,
                backend: "fallback_geometric".to_string(),
                confidence: conf,
                source_path: source_path.to_string_lossy().to_string(),
                time_us,
                mask_path: mask_path.to_string_lossy().to_string(),
                cutout_path: cutout_path.to_string_lossy().to_string(),
                bbox_norm: bbox,
                subject_center_x: bbox.x + bbox.w * 0.5,
                subject_center_y: bbox.y + bbox.h * 0.5,
            }
        }
    } else {
        let (bbox, conf) = generate_geometric_fallback(&frame_path, &mask_path, &cutout_path)?;
        SubjectMaskResult {
            ok: true,
            cache_hit: false,
            backend: "fallback_geometric".to_string(),
            confidence: conf,
            source_path: source_path.to_string_lossy().to_string(),
            time_us,
            mask_path: mask_path.to_string_lossy().to_string(),
            cutout_path: cutout_path.to_string_lossy().to_string(),
            bbox_norm: bbox,
            subject_center_x: bbox.x + bbox.w * 0.5,
            subject_center_y: bbox.y + bbox.h * 0.5,
        }
    };

    result.cache_hit = false;
    if let Ok(json_str) = serde_json::to_string_pretty(&result) {
        let _ = fs::write(&meta_path, json_str);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_honest_without_download() {
        let probe = probe_subject_mask_runtime();
        assert!(!probe.active_backend.is_empty());
    }

    #[test]
    fn fallback_geometric_produces_valid_pngs() {
        let tmp = std::env::temp_dir().join(format!("tc_sm_test_png_{}", uuid::Uuid::new_v4()));
        let _ = fs::create_dir_all(&tmp);
        let src = tmp.join("input.png");
        let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_pixel(64, 64, Rgba([200, 100, 50, 255]));
        img.save(&src).expect("save test png");

        let res = extract_subject_mask(&src, 0, Some(&tmp)).expect("extract");
        assert!(res.ok);
        assert!(Path::new(&res.mask_path).is_file());
        assert!(Path::new(&res.cutout_path).is_file());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn second_call_hits_content_addressed_cache() {
        let tmp = std::env::temp_dir().join(format!("tc_sm_test_cache_{}", uuid::Uuid::new_v4()));
        let _ = fs::create_dir_all(&tmp);
        let src = tmp.join("input_cache.png");
        let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_pixel(48, 48, Rgba([80, 160, 220, 255]));
        img.save(&src).expect("save test png");

        let first = extract_subject_mask(&src, 0, Some(&tmp)).expect("first");
        let second = extract_subject_mask(&src, 0, Some(&tmp)).expect("second");
        assert!(!first.cache_hit);
        assert!(second.cache_hit);
        assert_eq!(first.mask_path, second.mask_path);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn worker_script_exists_in_repo() {
        assert!(
            find_existing_rel("tools/subject-mask-onnx.py").is_some(),
            "tools/subject-mask-onnx.py must exist in repo"
        );
    }
}
