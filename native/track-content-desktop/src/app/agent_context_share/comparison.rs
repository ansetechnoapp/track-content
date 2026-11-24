use std::{path::PathBuf, sync::mpsc::Receiver};

use serde_json::{Value, json};

use crate::editing_studio::{Composition, TimelineShareTarget, last_frame_timestamp_us};

use super::{
    ContextSharePayload, ExtraFrameAttachment, FrameAttachment, absolute_path, deduplicate_paths,
    format_timestamp_us, target_value,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonExampleTarget {
    pub slot_number: usize,
    pub label: String,
    pub path: PathBuf,
    pub sha256: String,
    pub timestamp_us: i64,
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub loop_range_us: Option<(i64, i64)>,
}

pub(in crate::app) fn comparison_instant_payload(
    project_title: &str,
    composition: &Composition,
    edit_revision: u64,
    dirty: bool,
    playhead_us: i64,
    montage_frame_capture: Receiver<Result<Vec<u8>, String>>,
    examples: &[ComparisonExampleTarget],
) -> Result<ContextSharePayload, String> {
    if composition.project_id.trim().is_empty() {
        return Err("Aucun projet actif ne permet de partager cette comparaison.".into());
    }
    if examples.is_empty() || examples.len() > 4 {
        return Err("Sélectionne entre une et quatre vidéos exemples.".into());
    }

    let timestamp_us = playhead_us.max(0);
    let frame_us = ((1_000_000_i128 * i128::from(composition.fps_den.max(1)))
        / i128::from(composition.fps_num.max(1)))
    .max(1) as i64;
    let end_us = timestamp_us.saturating_add(frame_us);
    let (active_content, montage_paths) = target_value(
        composition,
        &TimelineShareTarget::Range {
            start_us: timestamp_us,
            end_us,
            track_ids: None,
        },
        0,
    )
    .ok_or_else(|| "Impossible de figer le contenu du montage à cet instant.".to_owned())?;

    let mut extra_frames = Vec::with_capacity(examples.len());
    let mut example_values = Vec::with_capacity(examples.len());
    let mut summary_examples = Vec::with_capacity(examples.len());
    let mut prompts = Vec::with_capacity(examples.len());
    let mut useful_paths = montage_paths;
    for example in examples {
        if !(1..=4).contains(&example.slot_number) {
            return Err("Le numéro de lecteur exemple doit être compris entre 1 et 4.".into());
        }
        if example.sha256.trim().is_empty() {
            return Err(format!("L’empreinte de {} est manquante.", example.label));
        }
        let timestamp = example.timestamp_us.clamp(
            0,
            last_frame_timestamp_us(example.duration_us, example.fps_num, example.fps_den),
        );
        let filename = format!("example_{}_frame.png", example.slot_number);
        let timecode = format_timestamp_us(timestamp);
        let slot_label = format!("Ex {}", example.slot_number);
        let loop_range = example.loop_range_us.map(|(start, end)| {
            (
                start.clamp(0, example.duration_us.max(0)),
                end.clamp(0, example.duration_us.max(0)),
            )
        });
        let loop_range = loop_range.filter(|(start, end)| end > start);
        let loop_text = loop_range
            .map(|(start, end)| {
                format!(
                    " (passage repéré : `{}` → `{}`)",
                    format_timestamp_us(start),
                    format_timestamp_us(end)
                )
            })
            .unwrap_or_default();
        prompts.push(format!(
            "- {slot_label} : `{filename}`, timecode `{timecode}`{loop_text}"
        ));
        summary_examples.push(format!(
            "- {slot_label} — `{}` · {timecode} · {}×{} · {:.3} fps{}",
            example.label,
            example.width,
            example.height,
            example.fps_num as f64 / example.fps_den.max(1) as f64,
            loop_range
                .map(|(start, end)| format!(
                    " · passage {} → {}",
                    format_timestamp_us(start),
                    format_timestamp_us(end)
                ))
                .unwrap_or_default()
        ));
        useful_paths.push(absolute_path(&example.path.to_string_lossy()));
        example_values.push(json!({
            "slot_number":example.slot_number,
            "label":example.label,
            "source_path":absolute_path(&example.path.to_string_lossy()),
            "source_sha256":example.sha256,
            "image_filename":filename,
            "timestamp_us":timestamp,
            "timecode":timecode,
            "duration_us":example.duration_us,
            "video":{"width":example.width,"height":example.height},
            "fps":{"num":example.fps_num,"den":example.fps_den},
            "loop_range_us":loop_range.map(|(start, end)| json!({"in_us":start,"out_us":end}))
        }));
        extra_frames.push(ExtraFrameAttachment {
            filename,
            label: format!("{slot_label} · {}", example.label),
            source_path: example.path.clone(),
            expected_sha256: example.sha256.clone(),
            timestamp_us: timestamp,
            metadata: json!({
                "slot_number":example.slot_number,
                "duration_us":example.duration_us,
                "width":example.width,
                "height":example.height,
                "fps":{"num":example.fps_num,"den":example.fps_den},
                "loop_range_us":loop_range.map(|(start, end)| json!({"in_us":start,"out_us":end}))
            }),
        });
    }

    let montage_timecode = format_timestamp_us(timestamp_us);
    let target_description = if examples.len() == 1 {
        format!(
            "Compare mon montage à `{montage_timecode}` (`montage_frame.png`) avec l’exemple `Ex {}` (`example_{}_frame.png`, timecode `{}`){}. Observe comment c’est fait chez l’exemple (rythme, cadrage, typographie, découpage, transition) et propose ou applique les améliorations concrètes sur la composition.",
            examples[0].slot_number,
            examples[0].slot_number,
            format_timestamp_us(examples[0].timestamp_us.clamp(
                0,
                last_frame_timestamp_us(
                    examples[0].duration_us,
                    examples[0].fps_num,
                    examples[0].fps_den,
                ),
            )),
            examples[0]
                .loop_range_us
                .filter(|(start, end)| end > start)
                .map(|(start, end)| format!(
                    " (passage repéré : `{}` → `{}`)",
                    format_timestamp_us(start),
                    format_timestamp_us(end)
                ))
                .unwrap_or_default()
        )
    } else {
        format!(
            "Compare mon montage à `{montage_timecode}` (`montage_frame.png`) avec ces vidéos exemples :\n{}\nObserve le rythme, le cadrage, la typographie, le découpage et les transitions. Compare les choix de chaque référence et propose ou applique des améliorations concrètes sur la composition.",
            prompts.join("\n")
        )
    };
    let timecode = montage_timecode;
    let summary = format!(
        "# Comparaison du montage et des vidéos exemples\n\n- Projet : {project_title}\n- Composition : `{}`\n- Timecode du montage : {timecode}\n- Révision enregistrée : {}\n- Révision de travail : {edit_revision}\n- Modifications non enregistrées : {}\n- Clips actifs : {}\n\n## Vidéos exemples\n\n{}\n\n## Consigne pour l’agent\n\n{}\n\nLes images du montage et des exemples sont figées en PNG aux timecodes indiqués. Le manifeste contient les métadonnées de composition, les sources, les empreintes SHA-256 et les plages A–B.",
        composition.composition_id,
        composition.revision,
        if dirty { "oui" } else { "non" },
        active_content["clips"].as_array().map_or(0, Vec::len),
        summary_examples.join("\n"),
        target_description,
    );
    let mut active_content = active_content;
    active_content["label"] = json!("Instant comparatif");
    let project_id = composition.project_id.clone();
    let composition_id = composition.composition_id.clone();
    let composition_name = composition.name.clone();
    let manifest: Value = json!({
        "source_surface":"editing-studio.comparison",
        "project":{"project_id":project_id,"title":project_title},
        "target":{"kind":"comparison_instant","timecode":timecode,"timestamp_us":timestamp_us,"frame_duration_us":frame_us},
        "composition":{
            "composition_id":composition_id,
            "name":composition_name,
            "saved_revision":composition.revision,
            "edit_revision":edit_revision,
            "has_unsaved_changes":dirty,
            "playhead_us":timestamp_us,
            "fps":{"num":composition.fps_num,"den":composition.fps_den},
            "canvas":{"width":composition.width,"height":composition.height}
        },
        "active_content":active_content,
        "examples":example_values,
        "useful_paths":deduplicate_paths(useful_paths),
        "image":null
    });
    Ok(ContextSharePayload {
        manifest,
        summary_markdown: summary,
        target_label: format!("Comparaison {timecode}"),
        clipboard_task_prompt: Some(target_description),
        frame: Some(FrameAttachment::CapturedComposition {
            receiver: montage_frame_capture,
            pts: timestamp_us,
            timestamp_us,
            time_base_num: 1,
            time_base_den: 1_000_000,
        }),
        extra_frames,
    })
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, sync::mpsc};

    use super::{ComparisonExampleTarget, comparison_instant_payload};
    use crate::app::agent_context_share::{export_bundle_to, now_unix_ms};
    use crate::editing_studio::{Composition, hash_file};

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!("track-comparison-share-{}", uuid::Uuid::new_v4()))
    }

    fn png_bytes() -> Vec<u8> {
        let mut output = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(96, 54)
            .write_to(&mut output, image::ImageFormat::Png)
            .unwrap();
        output.into_inner()
    }

    #[test]
    fn comparison_bundle_writes_montage_and_example_pngs_and_prompt() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        let example_source = root.join("source-example.png");
        fs::write(&example_source, png_bytes()).unwrap();
        let expected_sha256 = hash_file(&example_source).unwrap();
        let composition = Composition::blank("project-test", "Montage de test");
        let (sender, receiver) = mpsc::channel();
        sender.send(Ok(png_bytes())).unwrap();
        let payload = comparison_instant_payload(
            "Projet test",
            &composition,
            7,
            true,
            14_250_000,
            receiver,
            &[ComparisonExampleTarget {
                slot_number: 1,
                label: "hook_viral.mp4".into(),
                path: example_source.clone(),
                sha256: expected_sha256,
                timestamp_us: 0,
                duration_us: 90_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                loop_range_us: Some((0, 3_000_000)),
            }],
        )
        .unwrap();
        let bundle = export_bundle_to(&root.join("shares"), payload, now_unix_ms()).unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&bundle.manifest_path).unwrap()).unwrap();
        let montage_frame = bundle.frame_path.as_ref().unwrap();
        let example_frame = &bundle.extra_frame_paths[0].1;
        assert_eq!(montage_frame.file_name().unwrap(), "montage_frame.png");
        assert_eq!(example_frame.file_name().unwrap(), "example_1_frame.png");
        assert!(image::load_from_memory(&fs::read(montage_frame).unwrap()).is_ok());
        assert!(image::load_from_memory(&fs::read(example_frame).unwrap()).is_ok());
        assert_eq!(manifest["source_surface"], "editing-studio.comparison");
        assert_eq!(
            manifest["comparison_frames"][0]["filename"],
            "example_1_frame.png"
        );
        assert!(bundle.clipboard_text.contains("passage repéré"));
        assert!(bundle.clipboard_text.contains("montage_frame.png"));
        assert!(bundle.clipboard_text.contains("example_1_frame.png"));
        assert!(bundle.clipboard_text.contains("Observe comment"));
        assert!(
            fs::read_to_string(&bundle.summary_path)
                .unwrap()
                .contains("hook_viral.mp4")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn comparison_payload_clamps_eof_to_the_last_decodable_example_frame() {
        let composition = Composition::blank("project-test", "Montage de test");
        let (_sender, receiver) = mpsc::channel();
        let payload = comparison_instant_payload(
            "Projet test",
            &composition,
            7,
            false,
            0,
            receiver,
            &[ComparisonExampleTarget {
                slot_number: 1,
                label: "reference.mp4".into(),
                path: PathBuf::from("reference.mp4"),
                sha256: "sha256".into(),
                timestamp_us: 90_000_000,
                duration_us: 90_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                loop_range_us: None,
            }],
        )
        .unwrap();

        assert_eq!(payload.manifest["examples"][0]["timestamp_us"], 89_966_666);
        assert!(payload.summary_markdown.contains("01:29.966"));
    }
}
