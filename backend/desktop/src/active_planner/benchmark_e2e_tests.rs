//! Benchmark bout-en-bout « petit agent » hors-ligne (Lot F4).
//!
//! Simulation complète Forge de niche → Gabarit 18 étapes → petit agent qui ne
//! reçoit que `next_mission_with_sync` et clôt avec `complete_step`, sur une
//! vraie base SQLite temporaire isolée. Plus un garde-fou statique CI sur les
//! fichiers UI v2 (zéro `<form`, zéro couleur hex, plafonds de taille).

use super::store::ActivePlannerStore;
use crate::editing_studio::{
    Composition, CompositionAsset, CompositionAssetKind, ImageClip, stage_worlds::StageWorldConfig,
};
use rusqlite::params;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use uuid::Uuid;

fn isolated() -> (ActivePlannerStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("active-planner-e2e-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp root");
    let store = ActivePlannerStore::from_path(&root).expect("store");
    (store, root)
}

fn database_path(root: &Path) -> PathBuf {
    root.join("TrackContent")
        .join("Desktop")
        .join("track-content.db")
}

fn register_project(store: &ActivePlannerStore, project_id: &str) {
    store
        .database
        .connection
        .execute(
            "INSERT OR IGNORE INTO project_registry
             (folder_id,project_id,title,draft_id,archived,link_status,
              observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
             VALUES(?1,?2,?3,NULL,0,'missing',NULL,NULL,?4,1)",
            params![
                format!("folder-{project_id}"),
                project_id,
                format!("Projet {project_id}"),
                "0".repeat(64)
            ],
        )
        .expect("project");
}

fn check(kind: &str, operator: &str, value: Value) -> Value {
    json!({ "kind": kind, "operator": operator, "value": value, "label": format!("{kind}") })
}

fn image_composition(
    store: &mut ActivePlannerStore,
    project_id: &str,
    spans: &[(i64, i64)],
    world: Option<&str>,
    base: Option<&Composition>,
) -> Composition {
    let mut composition = match base {
        Some(base) => base.clone(),
        None => Composition::blank(project_id, "Montage de test E2E"),
    };
    composition.assets.clear();
    composition.image_clips.clear();
    composition.assets.push(CompositionAsset {
        asset_id: "asset_img".to_owned(),
        kind: CompositionAssetKind::Image,
        name: "Image".to_owned(),
        path: "captures/scene.png".to_owned(),
        sha256: "a".repeat(64),
        duration_us: 60_000_000,
        width: 1920,
        height: 1080,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    for (index, (start, duration)) in spans.iter().enumerate() {
        let asset_id = format!("asset_img_{}", index + 1);
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Image,
            name: format!("Image {}", index + 1),
            path: "captures/scene.png".to_owned(),
            sha256: "a".repeat(64),
            duration_us: 60_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        composition.image_clips.push(ImageClip {
            clip_id: format!("clip_{}", index + 1),
            asset_id,
            track_id: "track-1".to_owned(),
            start_us: *start,
            duration_us: *duration,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
    }
    composition.stage_world = world.map(|world_id| StageWorldConfig {
        world_id: world_id.to_owned(),
        background_hex: "#101010".to_owned(),
        gradient_hex: None,
        texture_kind: Default::default(),
        texture_opacity: 0.0,
        blend_with_original: 0.0,
        warmth: 0.0,
        contrast: 0.0,
        saturation: 0.0,
        vignette: 0.0,
        grain: 0.0,
    });
    store
        .studio
        .save_composition(&composition)
        .expect("save composition")
}

fn qg1_ready_composition(store: &mut ActivePlannerStore, project_id: &str, root: &Path) -> String {
    let mut comp = crate::editing_studio::Composition::blank(project_id, "QG1 E2E");
    comp.stage_world = Some(StageWorldConfig {
        world_id: "noir_investigation".to_owned(),
        background_hex: "#101010".to_owned(),
        gradient_hex: None,
        texture_kind: Default::default(),
        texture_opacity: 0.0,
        blend_with_original: 0.0,
        warmth: 0.0,
        contrast: 0.0,
        saturation: 0.0,
        vignette: 0.0,
        grain: 0.0,
    });
    comp.tracks = serde_json::from_value(json!([
        { "track_id": "t_vis", "name": "Visuals", "kind": "video", "visible": true, "muted": false, "locked": false },
        { "track_id": "t_aud1", "name": "Voice", "kind": "audio", "visible": true, "muted": false, "locked": false },
        { "track_id": "t_aud2", "name": "Music", "kind": "audio", "visible": true, "muted": false, "locked": false }
    ])).expect("tracks");
    let mut assets = Vec::new();
    let mut image_clips = Vec::new();
    let mut keyframes = Vec::new();
    for i in 0..6 {
        let img_path = root.join(format!("qg1_scene_{i}.png"));
        std::fs::write(&img_path, b"png").expect("write dummy png");
        let asset_id = format!("a_{i}");
        let clip_id = format!("c_{i}");
        assets.push(json!({
            "asset_id": asset_id, "kind": "image", "name": format!("S{i}"),
            "path": img_path.to_string_lossy(), "sha256": format!("{i:064}"),
            "duration_us": 2_500_000, "width": 1920, "height": 1080,
            "fps_num": 0, "fps_den": 1, "has_audio": false, "volume": 1.0
        }));
        image_clips.push(json!({
            "clip_id": clip_id, "track_id": "t_vis", "asset_id": asset_id,
            "start_us": (i as i64) * 2_500_000, "duration_us": 2_500_000
        }));
        keyframes.push(json!({ "keyframe_id": format!("kf_{i}_0"), "clip_id": clip_id, "property": "scale_x", "frame": 0, "value": 1.0 }));
        keyframes.push(json!({ "keyframe_id": format!("kf_{i}_1"), "clip_id": clip_id, "property": "scale_x", "frame": 60, "value": 1.1 }));
    }
    assets.push(json!({
        "asset_id": "a_aud", "kind": "audio", "name": "Aud",
        "path": root.join("qg1_scene_0.png").to_string_lossy(), "sha256": format!("{:064}", 99),
        "duration_us": 15_000_000, "width": 0, "height": 0,
        "fps_num": 0, "fps_den": 1, "has_audio": true, "volume": 1.0
    }));
    comp.assets = serde_json::from_value(Value::Array(assets)).expect("assets");
    comp.image_clips = serde_json::from_value(Value::Array(image_clips)).expect("image_clips");
    comp.keyframes = serde_json::from_value(Value::Array(keyframes)).expect("keyframes");
    comp.audio_clips = serde_json::from_value(json!([
        { "clip_id": "ac1", "track_id": "t_aud1", "asset_id": "a_aud", "kind": "voiceover", "start_us": 0, "duration_us": 15_000_000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0 },
        { "clip_id": "ac2", "track_id": "t_aud2", "asset_id": "a_aud", "kind": "music", "start_us": 0, "duration_us": 15_000_000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0 }
    ])).expect("audio_clips");
    let saved = store.studio.save_composition(&comp).expect("save composition");
    saved.composition_id
}

fn seed_storyboard_for_e2e(
    store: &mut ActivePlannerStore,
    project_id: &str,
    composition_id: &str,
    root: &Path,
    working_cards: bool,
    render_and_audit: bool,
) {
    use crate::editing_studio::storyboard::sheet::render_storyboard_sheets;
    use crate::editing_studio::storyboard::store::StoryboardStore;
    use crate::editing_studio::storyboard::{StoryboardPlanMetaInput, derive_plans_from_document};
    use crate::editing_studio::{
        ScriptVisualDocument, ScriptVisualPassage, VisualBeatRole, VisualDecision,
        VisualTargetMedium, VisualTimingBasis,
    };
    use std::collections::HashSet;

    let formats = [
        ("kinetic_stat_hero", "motion_graphic", VisualTargetMedium::MotionGraphic),
        ("broll_proof_clip", "video_clip", VisualTargetMedium::VideoClip),
        ("ui_zoom_spotlight", "local_image", VisualTargetMedium::LocalImage),
    ];
    let mut doc = if render_and_audit {
        store
            .studio
            .load_script_visual_document_for_composition(project_id, Some(composition_id))
            .expect("load doc")
            .expect("existing doc from Gate A")
    } else {
        ScriptVisualDocument::new_for_composition(project_id, Some(composition_id))
    };
    let mut meta_inputs = Vec::new();
    let script_beats: Vec<String> = (0..6usize).map(|i| format!("Beat {} ", i + 1)).collect();
    let full_script = script_beats.concat();
    let sha = crate::editing_studio::script_sha256(&full_script);
    if !render_and_audit {
        doc.draft_text = Some(full_script);
    }
    let mut cursor = 0usize;
    for (i, beat_text) in script_beats.iter().enumerate() {
        let (fmt, medium_str, medium) = formats[i % formats.len()];
        let pid = format!("00000000-0000-0000-0000-{:012}", i + 1);
        let beat_len = beat_text.chars().count();
        let start_us = (i as i64) * 2_500_000;
        let end_us = start_us + 2_500_000;
        if !render_and_audit {
            doc.passages.push(ScriptVisualPassage {
                passage_id: pid.clone(),
                start_char: cursor,
                end_char: cursor + beat_len,
                text: beat_text.clone(),
                meaning: format!("Foyer {}", i + 1),
                intent: format!("Intention visuelle {}", i + 1),
                act_id: "act-1".to_owned(),
                act_label: "Hook".to_owned(),
                visual_role: VisualBeatRole::SchemaMotion,
                target_medium: medium,
                recommended_skill: fmt.to_owned(),
                visual_brief: "Zoom progressif".to_owned(),
                script_sha256: sha.clone(),
                word_cues: Vec::new(),
                start_us: Some(start_us),
                end_us: Some(end_us),
                timing_basis: Some(VisualTimingBasis::Imported),
                decision: VisualDecision::Unresolved,
                needs_review: false,
                timing_needs_review: false,
                linked_text_passage_id: None,
                contract: Default::default(),
            });
        }
        cursor += beat_len;
        meta_inputs.push(StoryboardPlanMetaInput {
            plan_id: format!("plan-{:03}", i + 1),
            sequence: (i as u32) + 1,
            act_id: "act-1".to_owned(),
            act_label: "Hook".to_owned(),
            passage_ids: vec![pid],
            title: format!("Plan {}", i + 1),
            format_id: fmt.to_owned(),
            target_medium: medium_str.to_owned(),
            intent: format!("Intention visuelle {}", i + 1),
            focus: format!("Foyer {}", i + 1),
            is_working_card: working_cards,
            ..Default::default()
        });
    }
    if !render_and_audit {
        crate::editing_studio::voice_image::test_support::fill_contracts(&mut doc);
        let _ = store.studio.save_script_visual_document(&doc).expect("save doc");
    }
    let mut sb = StoryboardStore::open_at(root).expect("sb store");
    sb.upsert_plans(project_id, composition_id, &meta_inputs)
        .expect("upsert plans");
    if render_and_audit {
        let meta = sb.list_plan_meta(project_id, composition_id).expect("meta");
        let plans = derive_plans_from_document(&doc, None, &meta, &[], &[], &HashSet::new());
        let sheet = render_storyboard_sheets(
            &root.join("sheets"),
            project_id,
            composition_id,
            "16:9",
            &plans,
            12,
            960,
        )
        .expect("render sheets");
        sb.record_sheet_render(
            project_id,
            composition_id,
            "all",
            &sheet.plan_fingerprints_hash,
            &sheet,
        )
        .expect("record sheet");
        for plan in &plans {
            sb.record_verdict(
                project_id,
                composition_id,
                &plan.plan_id,
                "agent",
                "agent_audited",
                &plan.fingerprint,
                "Muet:OK Rythme:OK Lookbook:OK",
            )
            .expect("audit mark");
        }
    }
}

fn receipt(step_key: &str, metrics: Value) -> Value {
    json!({
        "agentId": "small-agent-v1",
        "summary": format!("Étape {step_key} produite et vérifiée pour la niche."),
        "artifacts": [],
        "metrics": metrics,
        "flags": {}
    })
}

fn insert_video(
    database: &Path,
    account_id: &str,
    channel_id: &str,
    creator_id: &str,
    video_id: &str,
    duration_sec: u32,
    views: i64,
    outlier_ratio: f64,
) {
    let connection = rusqlite::Connection::open(database).expect("radar connection");
    connection
        .execute(
            "INSERT INTO radar_videos (video_id,account_id,channel_id,creator_id,youtube_video_id,
              creator_title,title,description,thumbnail_url,video_url,published_at_ms,duration_sec,
              is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,
              source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,created_at_ms,
              updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,'Créateur',?6,'','','',1000,?7,0,?8,0,0,?9,0,'rss','inbox',0,'','[]',1,1,1)",
            params![
                video_id,
                account_id,
                channel_id,
                creator_id,
                video_id,
                format!("Vidéo étalon {video_id}"),
                duration_sec,
                views,
                outlier_ratio
            ],
        )
        .expect("video");
}

fn insert_pattern(database: &Path, account_id: &str, channel_id: &str, video_id: &str) {
    let connection = rusqlite::Connection::open(database).expect("radar connection");
    connection
        .execute(
            "INSERT INTO radar_video_patterns (pattern_id,account_id,channel_id,video_id,
              start_sec,end_sec,category,title,technique_notes,target_capability,
              created_at_ms,updated_at_ms)
             VALUES(?1,?2,?3,?4,0,5,'hook','Accroche courte','Coupe dès la première seconde','',1,1)",
            params![
                format!("pat_{video_id}"),
                account_id,
                channel_id,
                video_id
            ],
        )
        .expect("pattern");
}

#[test]
fn small_agent_e2e_niche_forge_to_verified_18_step_completion() {
    let (mut store, root) = isolated();
    let project_id = "proj_small_agent_e2e";
    register_project(&store, project_id);

    // ---------- Phase Forge : groupe de 3 chaînes, study-pack, style, skills ----------
    let raw_text = (0..3u8)
        .map(|index| {
            let letter = char::from(b'a' + index).to_string();
            format!(
                "https://www.youtube.com/channel/UC{}",
                letter.repeat(22)
            )
        })
        .collect::<Vec<String>>()
        .join("\n");
    let import = store
        .forge
        .import_channels_batch(None, &json!({ "rawText": raw_text }))
        .expect("batch import");
    assert_eq!(import.added_count, 3);
    assert_eq!(import.failed_count, 0);
    let context = store.forge.active_context(None).expect("forge context");
    let database = database_path(&root);
    for (index, item) in import.items.iter().enumerate() {
        let creator_id = item.creator_id.clone().expect("creator id");
        let video_id = format!("vid_e2e_{index}");
        insert_video(
            &database,
            &context.account_id,
            &context.channel_id,
            &creator_id,
            &video_id,
            720,
            120_000,
            3.5,
        );
        insert_pattern(&database, &context.account_id, &context.channel_id, &video_id);
    }
    let pack = store.forge.study_pack(None, 6, None, false).expect("study pack");
    assert!(pack.ready_for_multi_creator_synthesis);
    assert_eq!(pack.creator_count, 3);
    assert_eq!(pack.studied_pattern_count, 3);
    let source_creators = import
        .items
        .iter()
        .map(|item| {
            json!({
                "creatorId": item.creator_id.as_deref().expect("creator id"),
                "creatorTitle": item.title.as_deref().expect("creator title"),
                "adoptedStrengths": ["Accroche"]
            })
        })
        .collect::<Vec<_>>();

    store
        .forge
        .save_style(
            None,
            &json!({
                "title": "Style niche noir documenté",
                "status": "ready",
                "editorialIdentity": "Archives et mystères documentés",
                "sourceCreators": source_creators,
                "pacingRules": { "maxStaticSpanSec": 3.0, "targetCutIntervalSec": 2.5 },
                "audioSignature": { "targetLufs": -15.0 },
                "visualGrammar": { "defaultWorldId": "noir_investigation" },
                "avoidRules": ["Pas de clone"]
            }),
        )
        .expect("style");
    for (slug, phase) in [
        ("script-rules", "script"),
        ("audio-rules", "audio"),
        ("visuals-rules", "visuals"),
        ("assembly-rules", "assembly"),
    ] {
        store
            .forge
            .upsert_skill(
                None,
                &json!({
                    "slug": slug,
                    "phase": phase,
                    "title": format!("Skill {slug}"),
                    "objective": "Objectif de niche",
                    "rules": ["Règle impérative de niche"],
                    "priority": 50,
                    "autoChecks": [check("non_empty_artifact", "exists", json!(true))]
                }),
            )
            .expect("skill");
    }
    store.forge.sync_dna(None).expect("sync dna");
    let template = store.forge.compile_template(None, None).expect("template");
    assert_eq!(template.steps.len(), 19);

    // ---------- Phase Petit Agent : uniquement next_mission_with_sync ----------
    store.init_plan(project_id, None).expect("init plan");
    let mut rounds = 0;
    let mut human_resolutions = 0;
    let mut e2e_comp_id: Option<String> = None;
    loop {
        rounds += 1;
        assert!(rounds < 80, "boucle du petit agent non terminée");
        let (packet, _synced) = store
            .next_mission_with_sync(Some(project_id))
            .expect("mission");
        assert!(
            packet.budget_bytes <= 6_000,
            "budget {} octets",
            packet.budget_bytes
        );
        let serialized = serde_json::to_vec(&packet).expect("packet serialisable");
        assert!(serialized.len() <= 6_000, "colis {} octets", serialized.len());

        if packet.plan_status == "waiting_human" {
            let decision_id = packet
                .pending_human_decisions
                .first()
                .expect("décision humaine en attente")
                .decision_id
                .clone();
            store
                .autopilot
                .resolve_decision(&decision_id, &json!({ "responseText": "Validé" }))
                .expect("décision résolue");
            human_resolutions += 1;
            continue;
        }
        if packet.plan_status == "completed" {
            break;
        }
        let step_view = packet.step.expect("étape active");
        // HG-1 : aucune porte humaine ne doit plus atteindre la boucle active sans carte liée.
        assert!(
            !(step_view.requires_human_gate && step_view.linked_decision_id.is_none()),
            "HG-1 : l'étape {} doit déjà avoir une carte de décision liée",
            step_view.step_key
        );

        let mut metrics = json!({});
        match step_view.step_key.as_str() {
            "visual_shot_list" => {
                let cid = qg1_ready_composition(&mut store, project_id, &root);
                seed_storyboard_for_e2e(&mut store, project_id, &cid, &root, true, false);
                e2e_comp_id = Some(cid);
            }
            "visual_coverage_check" => {
                let cid = e2e_comp_id
                    .clone()
                    .unwrap_or_else(|| qg1_ready_composition(&mut store, project_id, &root));
                seed_storyboard_for_e2e(&mut store, project_id, &cid, &root, false, true);
                e2e_comp_id = Some(cid);
            }
            "timeline_rough_cut" | "stage_25d_and_motion_pass" => {
                if e2e_comp_id.is_none() {
                    e2e_comp_id = Some(qg1_ready_composition(&mut store, project_id, &root));
                }
                if step_view.step_key == "timeline_rough_cut" {
                    crate::editing_studio::voice_image::test_support::link_and_look(
                        &mut store.studio,
                        &root,
                        project_id,
                        e2e_comp_id.as_deref().expect("composition"),
                    );
                }
            }
            "audio_lufs_mix" => {
                metrics = json!({ "measuredLufs": -15.0 });
            }
            _ => {}
        }
        let report = store
            .complete_step(
                project_id,
                &step_view.step_key,
                Some(&receipt(&step_view.step_key, metrics)),
            )
            .expect("complete");
        assert!(
            report.passed,
            "étape {} en échec : {}",
            step_view.step_key, report.diagnostic
        );
    }

    let detail = store.show_plan(project_id).expect("show");
    assert_eq!(detail.plan.status, "completed");
    assert_eq!(detail.plan.completed_steps, 19);
    assert_eq!(detail.steps.len(), 19);
    assert!(detail.steps.iter().all(|step| step.status == "done"));
    // 5 décisions humaines, toutes ouvertes automatiquement par HG-1 sans appel manuel à block_step.
    assert_eq!(human_resolutions, 5);
    let receipts = store.list_receipts(project_id, None, 64).expect("receipts");
    assert_eq!(
        receipts
            .iter()
            .filter(|receipt| receipt.outcome == "passed")
            .count(),
        19
    );
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn small_agent_e2e_recovers_from_composition_failure_and_human_escalation() {
    let (mut store, root) = isolated();
    let project_id = "proj_small_agent_recovery";
    register_project(&store, project_id);
    store
        .forge
        .compile_template(
            None,
            Some(&json!({
                "mode": "custom",
                "title": "Gabarit reprise",
                "steps": [
                    {
                        "stepKey": "cut_pass",
                        "phase": "assembly",
                        "title": "Montage vérifié",
                        "autoChecks": [
                            check("max_static_span_sec", "lte", json!(3.0)),
                            check("zero_clip_overlap", "exists", json!(true))
                        ]
                    },
                    { "stepKey": "wrap_one", "phase": "delivery", "title": "Livraison" },
                    { "stepKey": "wrap_two", "phase": "delivery", "title": "Archive" }
                ]
            })),
        )
        .expect("template");
    store.init_plan(project_id, None).expect("plan");

    // Composition défectueuse : un plan statique de 6 s et un chevauchement réel.
    let broken = image_composition(
        &mut store,
        project_id,
        &[(0, 6_000_000), (5_000_000, 1_000_000)],
        None,
        None,
    );
    let mut last = None;
    for _ in 0..3 {
        last = Some(
            store
                .complete_step(
                    project_id,
                    "cut_pass",
                    Some(&receipt("cut_pass", json!({}))),
                )
                .expect("complete"),
        );
    }
    let escalated = last.expect("troisième rapport");
    assert!(!escalated.passed);
    assert!(escalated.escalated);
    let decision_id = escalated.decision_id.clone().expect("décision");
    assert_eq!(escalated.step.status, "waiting_human");
    assert_eq!(escalated.plan.status, "waiting_human");
    assert_eq!(escalated.step.attempt_count, 3);

    store
        .autopilot
        .resolve_decision(
            &decision_id,
            &json!({ "responseText": "Le montage doit être recoupé." }),
        )
        .expect("résolution humaine");
    let (packet, synced) = store
        .next_mission_with_sync(Some(project_id))
        .expect("mission");
    assert!(synced);
    let step_view = packet.step.expect("étape");
    assert_eq!(step_view.step_key, "cut_pass");
    assert_eq!(step_view.status, "active");
    assert_eq!(step_view.attempt_count, 0);

    // Le petit agent corrige : 3 clips non chevauchants de 2,0 s.
    image_composition(
        &mut store,
        project_id,
        &[(0, 2_000_000), (2_000_000, 2_000_000), (4_000_000, 2_000_000)],
        None,
        Some(&broken),
    );
    let fixed = store
        .complete_step(
            project_id,
            "cut_pass",
            Some(&receipt("cut_pass", json!({}))),
        )
        .expect("complete");
    assert!(fixed.passed, "diagnostic : {}", fixed.diagnostic);
    assert_eq!(fixed.step.status, "done");
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

/// Renvoie `true` si le texte contient une couleur hexadécimale codée en dur.
fn contains_hardcoded_hex(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'#' {
            continue;
        }
        // Ne pas confondre les directives Svelte `{#each`, `{#if`, `{/if`...
        // avec une couleur hexadécimale (en particulier `#eac` dans `{#each`).
        if index > 0 && (bytes[index - 1] == b'{' || bytes[index - 1] == b'/') {
            continue;
        }
        let digits = bytes[index + 1..]
            .iter()
            .take(9)
            .take_while(|byte| byte.is_ascii_hexdigit())
            .count();
        if (3..=8).contains(&digits) {
            return true;
        }
    }
    false
}

#[test]
fn planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets() {
    let root = tc_core::ui_root::ui_root(&tc_core::workspace_root()).join("src");
    let components = [
        "components/SidebarActivePlanTracker.svelte",
        "components/planner/plannerCanvasLayout.ts",
        "components/planner/PlannerStepCard.svelte",
        "components/planner/PlannerNodeInspector.svelte",
        "components/planner/PlannerCanvasStage.svelte",
        "components/planner/PlannerCanvasScreen.svelte",
        "components/planner/PlannerChannelPlanView.svelte",
        "components/planner/PlannerReferenceTriTierBoard.svelte",
        "components/planner/PlannerNicheForgeView.svelte",
        "styles/planner-canvas.css",
        "styles/planner-channel-plan.css",
        "styles/planner-niche-forge.css",
        "lib/activePlanner.svelte.ts",
        "lib/channelPlan.svelte.ts",
    ];
    for relative in components {
        let path = root.join(relative);
        let bytes = std::fs::read(&path).unwrap_or_else(|error| {
            panic!("Fichier UI v2 introuvable ({relative}) : {error}");
        });
        assert!(
            bytes.len() < 46_080,
            "{relative} pèse {} octets (plafond 46 080)",
            bytes.len()
        );
        let text = String::from_utf8(bytes).expect("UTF-8 valide");
        assert!(
            !text.to_lowercase().contains("<form"),
            "{relative} contient une balise form interdite"
        );
        if relative.ends_with(".css") || relative.starts_with("components/planner/") {
            assert!(
                !contains_hardcoded_hex(&text),
                "{relative} contient une couleur hexadécimale codée en dur"
            );
        }
    }
    assert!(contains_hardcoded_hex("color: #fff;"));
    assert!(contains_hardcoded_hex("color: #101010;"));
    assert!(!contains_hardcoded_hex("{#each steps as step (step.id)}"));
}
