//! Suite E2E multi-épisodes hors-ligne (boucle complète 3 Niveaux × 2 Axes + parité SSOT R1→R4).

use super::store::ChannelPlanStore;
use crate::editing_studio::skill_catalog::find_global_skill_hint;
use crate::editing_studio::{
    Composition, CompositionAsset, CompositionAssetKind, ImageClip, stage_worlds::StageWorldConfig,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

struct Fixture {
    store: ChannelPlanStore,
    root: PathBuf,
}

impl Fixture {
    fn cleanup(self) {
        let root = self.root.clone();
        drop(self);
        let _ = std::fs::remove_dir_all(root);
    }
}

fn fixture() -> Fixture {
    let root = std::env::temp_dir().join(format!("channel-plan-e2e-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp root");
    let store = ChannelPlanStore::from_path(&root).expect("channel plan store");
    Fixture { store, root }
}

fn register_project(store: &ChannelPlanStore, project_id: &str) {
    store
        .database
        .connection
        .execute(
            "INSERT OR IGNORE INTO projects(project_id,title,created_at_ms,updated_at_ms)
             VALUES(?1,?2,1,1)",
            rusqlite::params![project_id, format!("Projet {project_id}")],
        )
        .expect("project fixture");
    store
        .database
        .connection
        .execute(
            "INSERT OR IGNORE INTO project_registry
             (folder_id,project_id,title,draft_id,archived,link_status,
              observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
             VALUES(?1,?2,?3,NULL,0,'missing',NULL,NULL,?4,1)",
            rusqlite::params![
                format!("folder-{project_id}"),
                project_id,
                format!("Projet {project_id}"),
                "0".repeat(64)
            ],
        )
        .expect("project_registry fixture");
}

fn save_clean_composition(store: &ChannelPlanStore, project_id: &str) {
    let frame_path = std::env::temp_dir().join("e2e-frame-1.png");
    if !frame_path.exists() {
        let png_1x1: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        let _ = std::fs::write(&frame_path, png_1x1);
    }
    let mut comp = Composition::blank(project_id, "Montage E2E");
    comp.assets.push(CompositionAsset {
        asset_id: "asset-1".to_owned(),
        kind: CompositionAssetKind::Image,
        path: frame_path.to_string_lossy().into_owned(),
        name: "Frame 1".to_owned(),
        duration_us: 2_500_000,
        width: 1920,
        height: 1080,
        sha256: "a".repeat(64),
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    comp.assets.push(
        serde_json::from_value(serde_json::json!({
            "asset_id": "asset-mus-cc0",
            "kind": "audio",
            "name": "Ambient Bed CC0",
            "path": "media/music_cc0.wav",
            "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            "duration_us": 3_000_000,
            "width": 0,
            "height": 0,
            "fps_num": 1,
            "fps_den": 1
        }))
        .unwrap(),
    );
    comp.assets.push(CompositionAsset {
        asset_id: "asset-aud-1".to_owned(),
        kind: CompositionAssetKind::Audio,
        path: "media/voice-1.wav".to_owned(),
        name: "Voice 1".to_owned(),
        duration_us: 2_500_000,
        width: 0,
        height: 0,
        sha256: "b".repeat(64),
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    let track_id = comp.tracks[0].track_id.clone();
    comp.tracks.push(serde_json::from_value(serde_json::json!({
        "track_id": "Audio2",
        "kind": "audio",
        "name": "Audio 2",
        "order": 2,
        "muted": false,
        "locked": false
    })).unwrap());
    comp.audio_clips.push(
        serde_json::from_value(serde_json::json!({
            "clip_id": "aud-2",
            "asset_id": "asset-mus-cc0",
            "track_id": "Audio2",
            "kind": "music",
            "start_us": 0,
            "duration_us": 2_500_000,
            "source_in_us": 0,
            "gain": 0.5,
            "fade_in_us": 0,
            "fade_out_us": 0,
            "muted": false,
            "speed": 1.0,
            "pan": 0.0
        }))
        .unwrap(),
    );
    for i in 1..=6 {
        let clip_id = format!("clip-{i}");
        comp.image_clips.push(ImageClip {
            clip_id: clip_id.clone(),
            asset_id: "asset-1".to_owned(),
            track_id: track_id.clone(),
            start_us: (i as i64 - 1) * 500_000,
            duration_us: 500_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        comp.keyframes.push(crate::editing_studio::CompositionKeyframe {
            keyframe_id: format!("kf-{i}-a"),
            clip_id: clip_id.clone(),
            property: crate::editing_studio::AnimationProperty::ScaleX,
            frame: 0,
            value: 1.0,
            interpolation: crate::editing_studio::KeyframeInterpolation::default(),
        });
        comp.keyframes.push(crate::editing_studio::CompositionKeyframe {
            keyframe_id: format!("kf-{i}-b"),
            clip_id,
            property: crate::editing_studio::AnimationProperty::ScaleX,
            frame: 10,
            value: 1.15,
            interpolation: crate::editing_studio::KeyframeInterpolation::default(),
        });
    }
    comp.tracks.push(serde_json::from_value(serde_json::json!({
        "track_id": "Audio",
        "kind": "audio",
        "name": "Audio 1",
        "order": 1,
        "muted": false,
        "locked": false
    })).unwrap());
    comp.audio_clips.push(
        serde_json::from_value(serde_json::json!({
            "clip_id": "aud-1",
            "asset_id": "asset-aud-1",
            "track_id": "Audio",
            "kind": "voiceover",
            "start_us": 0,
            "duration_us": 2_500_000,
            "source_in_us": 0,
            "gain": 1.0,
            "fade_in_us": 0,
            "fade_out_us": 0,
            "muted": false,
            "speed": 1.0,
            "pan": 0.0
        }))
        .unwrap(),
    );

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
    let payload = serde_json::to_string(&comp).expect("serialize comp");
    let _ = store.database.connection.execute("PRAGMA foreign_keys = OFF", []);
    store
        .database
        .connection
        .execute(
            "INSERT OR REPLACE INTO studio_compositions(composition_id, project_id, revision, payload_json, created_at_ms, updated_at_ms)
             VALUES(?1, ?2, 1, ?3, 1, 1)",
            rusqlite::params![comp.composition_id, project_id, payload],
        )
        .expect("save composition");
    let _ = store.database.connection.execute("PRAGMA foreign_keys = ON", []);
}

fn write_artifact(root: &std::path::Path, name: &str) -> String {
    let path = root.join(name);
    std::fs::write(&path, "Contenu vérifié pour l'étape E2E.").expect("write artifact");
    path.to_string_lossy().into_owned()
}

fn complete_current_step(
    store: &mut ChannelPlanStore,
    project_id: &str,
    step_key: &str,
    artifact: &str,
    extra_metrics: Value,
) -> Option<String> {
    let mut metrics = json!({
        "artifactPath": artifact,
        "wordCount": 120,
        "clipCount": 1,
        "measuredLufs": -15.0,
    });
    if let (Some(base), Some(extra)) = (metrics.as_object_mut(), extra_metrics.as_object()) {
        for (k, v) in extra {
            base.insert(k.clone(), v.clone());
        }
    }
    let report = store
        .planner
        .complete_step(
            project_id,
            step_key,
            Some(&json!({
                "agentId": "e2e-agent",
                "summary": format!("Étape {step_key} terminée"),
                "metrics": metrics,
            })),
        )
        .expect("complete step");
    report.decision_id
}

#[test]
fn multi_episode_unified_loop_forge_to_episode2_inherits_promotions() {
    let mut fx = fixture();

    // 1. Forge multi-créateurs + Auto-sync ADN + Héritage Global (Niveau 0 -> Niveau 1)
    let imported = fx
        .store
        .planner
        .forge
        .import_channels_batch(
            None,
            &json!({
                "urls": [
                    "https://youtube.com/@alpha",
                    "https://youtube.com/@beta",
                    "https://youtube.com/@gamma"
                ]
            }),
        )
        .expect("import 3 channels");
    assert_eq!(imported.items.len(), 3);

    let mut first_video_id = String::new();
    for (idx, _ch) in imported.items.iter().enumerate() {
        let video_id = format!("vid_e2e_{idx}");
        let creator_id = format!("creator_e2e_{idx}");
        fx.store
            .database
            .connection
            .execute(
                "INSERT INTO radar_videos(video_id, account_id, channel_id, creator_id, source_kind, youtube_video_id, video_url, title, status, outlier_ratio, synced_at_ms, created_at_ms, updated_at_ms)
                 VALUES(?1, ?2, ?3, ?4, 'followed', ?5, ?6, ?7, 'to_study', 3.5, 1, 1, 1)",
                rusqlite::params![
                    video_id,
                    imported.account_id,
                    imported.channel_id,
                    creator_id,
                    format!("e2eVideo00{idx}"),
                    format!("https://www.youtube.com/watch?v=e2eVideo00{idx}"),
                    format!("Vidéo étalon {idx}"),
                ],
            )
            .expect("insert radar_video");
        if idx == 0 {
            first_video_id = video_id.clone();
        }
        fx.store
            .creators
            .add_pattern(
                None,
                &video_id,
                &json!({
                    "title": format!("Pattern hook #{idx}"),
                    "category": "hook",
                    "start_sec": 0,
                    "end_sec": 3,
                }),
            )
            .expect("add pattern");
    }

    let global_ids = ["broll_insert", "audio_normalization_lufs"];
    for gid in global_ids {
        assert!(
            find_global_skill_hint(gid).is_some(),
            "global skill {gid} should exist"
        );
    }

    fx.store
        .planner
        .forge
        .save_style(
            None,
            &json!({
                "title": "Enquêtes E2E",
                "status": "ready",
                "allowSingleCreator": true,
                "editorialIdentity": "Enquêtes documentaires sombres et sourcées",
                "pacingRules": { "maxStaticSpanSec": 3.0 },
                "audioSignature": { "targetLufs": -15.0 },
                "visualGrammar": { "defaultWorldId": "noir_investigation" }
            }),
        )
        .expect("save style");

    // Auto-sync ADN R1 sans appel manuel à sync_dna
    let summary = fx.store.hub.bootstrap_summary().expect("bootstrap summary");
    let dna = &summary.active_channel.dna;
    assert!(
        (dna.target_lufs - (-15.0)).abs() < 0.01
            || dna.default_world_id.as_deref() == Some("noir_investigation"),
        "ADN auto-sync attendu dans bootstrap_summary"
    );

    fx.store
        .planner
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "assembly-rules",
                "title": "Règles de montage",
                "phase": "assembly",
                "objective": "Assurer un montage dynamique et sourcé",
                "extendsGlobalSkills": global_ids,
                "rules": ["Rythme de niche <= 3s"],
                "autoChecks": [{ "kind": "non_empty_artifact", "label": "Artefact non vide", "operator": "eq", "value": true }]
            }),
        )
        .expect("upsert niche skill");

    let template_v1 = fx
        .store
        .planner
        .forge
        .compile_template(None, None)
        .expect("compile template");
    assert_eq!(template_v1.steps.len(), 19);

    // 2. Plan Éditorial de Chaîne (2 sujets prêts)
    let pillar = fx
        .store
        .upsert_pillar(
            None,
            &json!({ "slug": "enquetes", "title": "Enquêtes", "targetSharePct": 60 }),
        )
        .expect("upsert pillar");

    let ep1_raw = fx
        .store
        .create_item_from_video(None, &first_video_id, Some(&pillar.pillar_id))
        .expect("create item from video");
    assert_eq!(ep1_raw.source_video_ids, vec![first_video_id.clone()]);
    assert!(!ep1_raw.project_skill_seed.rules_add.is_empty());

    let mut rules_ep1 = ep1_raw.project_skill_seed.rules_add.clone();
    rules_ep1.push("Règle brief épisode 1".to_owned());
    let ep1 = fx
        .store
        .upsert_item(
            None,
            &json!({
                "itemId": ep1_raw.item_id,
                "title": "Épisode 1 — Dossier source",
                "angle": "Analyse documentaire",
                "hookSeed": "Ouverture archive",
                "thumbnailConcept": "Document annoté",
                "projectSkillSeed": { "rulesAdd": rules_ep1 }
            }),
        )
        .expect("enrich ep1");
    fx.store
        .set_item_status(None, &ep1.item_id, "approved", None)
        .expect("approve ep1");

    let ep2 = fx
        .store
        .upsert_item(
            None,
            &json!({
                "title": "Épisode 2 — Héritage auto",
                "pillarId": pillar.pillar_id,
                "angle": "Suite documentaire",
                "status": "approved"
            }),
        )
        .expect("create ep2");

    // 3. Launch Atomique Épisode #1 (proj_ep1)
    register_project(&fx.store, "proj_ep1");
    let report1 = fx
        .store
        .launch_item_with_creator(None, &ep1.item_id, None, |_| {
            Ok(json!({ "projectId": "proj_ep1", "folderId": "folder-ep1" }))
        })
        .expect("launch ep1");
    assert_eq!(report1.item.status, "in_production");
    assert_eq!(report1.item.linked_project_id.as_deref(), Some("proj_ep1"));
    assert_eq!(report1.step_count, 19);
    assert!(report1.contextualized_steps.iter().any(|s| s == "project_brief_lock"));
    assert!(report1.contextualized_steps.iter().any(|s| s == "hook_draft"));
    assert_eq!(
        report1.topic_seed_skill.as_ref().map(|s| s.slug.as_str()),
        Some("topic-seed")
    );

    let mission1 = fx
        .store
        .planner
        .next_mission_with_sync(Some("proj_ep1"))
        .expect("mission1");
    let mission1_bytes = serde_json::to_vec(&mission1).expect("serialize mission1");
    assert!(mission1_bytes.len() <= 6_000, "mission1 > 6000 bytes");
    let mission1_str = String::from_utf8_lossy(&mission1_bytes);
    assert!(mission1_str.contains("Règle brief épisode 1"));

    // 4. Plan Projet Vivant sur Épisode #1
    let refined = fx
        .store
        .planner
        .update_step(
            "proj_ep1",
            "hook_draft",
            &json!({
                "objective": "Hook resserré sur archive primaire",
                "note": "Affinage E2E",
                "agentId": "e2e-agent"
            }),
        )
        .expect("update_step");
    assert!(refined.receipts.iter().any(|r| r.outcome == "refined"));

    let inserted = fx
        .store
        .planner
        .insert_step(
            "proj_ep1",
            Some(&json!({
                "afterStepKey": "project_brief_lock",
                "stepKey": "fact_check_archives",
                "phase": "script",
                "title": "Vérifier les archives primaires",
                "objective": "Valider chaque source primaire",
                "autoChecks": [{ "kind": "non_empty_artifact", "label": "Artefact non vide", "operator": "eq", "value": true }]
            })),
        )
        .expect("insert_step");
    assert_eq!(inserted.steps.len(), 20);

    // Décision humaine ◆ -> Skill Projet
    let blocked = fx
        .store
        .planner
        .block_step(
            "proj_ep1",
            "project_brief_lock",
            Some(&json!({
                "reason": "Validation éditoriale requise",
                "requestDecision": true
            })),
        )
        .expect("block_step");
    let decision_id = blocked
        .decision_id
        .clone()
        .expect("blocking decision id");
    let resolution = fx
        .store
        .planner
        .autopilot
        .resolve_decision(
            &decision_id,
            &json!({
                "responseText": "Afficher la source d'archive en bas à droite",
                "saveAsProjectSkill": true,
                "projectSkillScope": "phase"
            }),
        )
        .expect("resolve decision");
    let candidate = resolution
        .project_skill_candidate
        .clone()
        .expect("project_skill_candidate");
    let saved_ps = fx
        .store
        .planner
        .upsert_project_skill(
            "proj_ep1",
            &json!({
                "slug": "human-decision-ideation",
                "scopeKind": candidate.scope_kind,
                "scopeValue": candidate.scope_value,
                "title": "Décision humaine",
                "objective": candidate.directive_text,
                "rulesAdd": [candidate.directive_text],
                "origin": "human_decision",
                "originDecisionId": candidate.decision_id,
            }),
        )
        .expect("upsert project skill from decision");

    let effective_assembly = fx
        .store
        .planner
        .resolve_effective_skill("proj_ep1", "timeline_rough_cut")
        .expect("effective assembly");
    assert_eq!(effective_assembly.global_hints.len(), 2);

    let effective_brief = fx
        .store
        .planner
        .resolve_effective_skill("proj_ep1", "project_brief_lock")
        .expect("effective brief");
    let pos_human = effective_brief
        .rules
        .iter()
        .position(|r| {
            r.source == "human_decision"
                && r.text.contains("Afficher la source d'archive en bas à droite")
        })
        .expect("human_decision rule present");
    if let Some(pos_niche) = effective_brief.rules.iter().position(|r| r.source == "niche") {
        assert!(pos_human < pos_niche, "human_decision must precede niche");
    }

    // Boucle Petit Agent complète jusqu'à completed
    let artifact = write_artifact(&fx.root, "e2e-artifact.txt");
    save_clean_composition(&fx.store, "proj_ep1");

    for _ in 0..80 {
        let (packet, _) = fx
            .store
            .planner
            .next_mission_with_sync(Some("proj_ep1"))
            .expect("next_mission");
        assert!(
            serde_json::to_vec(&packet).expect("vec").len() <= 6_000,
            "packet > 6000 bytes"
        );
        if packet.plan_status == "completed" {
            break;
        }
        let step = packet.step.expect("active step");
        if let Some(dec_id) = step.linked_decision_id.as_deref() {
            let _ = fx
                .store
                .planner
                .autopilot
                .resolve_decision(dec_id, &json!({ "responseText": "OK" }));
        }
        if let Some(dec_id) =
            complete_current_step(&mut fx.store, "proj_ep1", &step.step_key, &artifact, json!({}))
        {
            let _ = fx
                .store
                .planner
                .autopilot
                .resolve_decision(&dec_id, &json!({ "responseText": "OK" }));
        }
    }

    let detail1 = fx.store.planner.show_plan("proj_ep1").expect("show_plan");
    assert_eq!(detail1.plan.status, "completed");
    let board_after_ep1 = fx.store.board(None, None, None).expect("board");
    let ep1_board = board_after_ep1
        .items
        .iter()
        .find(|i| i.item_id == ep1.item_id)
        .expect("ep1 in board");
    assert_eq!(ep1_board.status, "ready_to_publish");

    // Reprise reopen_step après complétion
    let reopened = fx
        .store
        .planner
        .reopen_step(
            "proj_ep1",
            "final_export_and_archive",
            &json!({ "reason": "Corriger le générique de fin", "agentId": "e2e-agent" }),
        )
        .expect("reopen_step");
    let reopened_step_id = reopened
        .steps
        .iter()
        .find(|s| s.step_key == "final_export_and_archive")
        .expect("reopened step")
        .step_id
        .clone();
    assert!(
        reopened
            .receipts
            .iter()
            .any(|r| r.step_id == reopened_step_id && r.outcome == "passed")
    );
    assert!(
        reopened
            .receipts
            .iter()
            .any(|r| r.step_id == reopened_step_id && r.outcome == "reopened")
    );

    let board_reopened = fx.store.board(None, None, None).expect("board reopened");
    assert_eq!(
        board_reopened
            .items
            .iter()
            .find(|i| i.item_id == ep1.item_id)
            .expect("ep1")
            .status,
        "in_production"
    );

    for _ in 0..5 {
        let (packet, _) = fx
            .store
            .planner
            .next_mission_with_sync(Some("proj_ep1"))
            .expect("next_mission reclose");
        if packet.plan_status == "completed" {
            break;
        }
        let step = packet.step.expect("reopened step");
        if let Some(dec_id) = complete_current_step(
            &mut fx.store,
            "proj_ep1",
            &step.step_key,
            &artifact,
            json!({}),
        ) {
            let _ = fx
                .store
                .planner
                .autopilot
                .resolve_decision(&dec_id, &json!({ "responseText": "OK" }));
        }
    }
    let board_reclosed = fx.store.board(None, None, None).expect("board reclosed");
    assert_eq!(
        board_reclosed
            .items
            .iter()
            .find(|i| i.item_id == ep1.item_id)
            .expect("ep1")
            .status,
        "ready_to_publish"
    );

    // 5. Double Boucle d'Apprentissage Ascendante (Projet -> Chaîne)
    let promoted_skill = fx
        .store
        .planner
        .promote_project_skill_to_niche(
            "proj_ep1",
            &saved_ps.project_skill_id,
            Some(&json!({ "phase": "ideation" })),
        )
        .expect("promote project skill");
    assert!(
        promoted_skill
            .niche_skill
            .rules
            .iter()
            .any(|r| r.contains("Afficher la source d'archive en bas à droite"))
    );
    assert!(
        promoted_skill
            .project_skill
            .promoted_to_niche_skill_id
            .is_some()
    );

    let promoted_step = fx
        .store
        .planner
        .promote_step_to_template(
            "proj_ep1",
            "fact_check_archives",
            Some(&json!({ "afterStepKey": "project_brief_lock" })),
        )
        .expect("promote step");
    assert!(promoted_step.created_new_template_step);
    assert_eq!(promoted_step.template.steps.len(), 20);

    // 6. Launch Atomique Épisode #2 (proj_ep2) & Vérification de l'Héritage + Isolation
    register_project(&fx.store, "proj_ep2");
    let report2 = fx
        .store
        .launch_item_with_creator(None, &ep2.item_id, None, |_| {
            Ok(json!({ "projectId": "proj_ep2", "folderId": "folder-ep2" }))
        })
        .expect("launch ep2");
    assert_eq!(report2.step_count, 20);

    let detail2 = fx.store.planner.show_plan("proj_ep2").expect("show_plan ep2");
    assert!(
        detail2
            .steps
            .iter()
            .any(|s| s.step_key == "fact_check_archives")
    );

    let effective_ep2 = fx
        .store
        .planner
        .resolve_effective_skill("proj_ep2", "project_brief_lock")
        .expect("effective ep2");
    assert!(effective_ep2.rules.iter().any(|r| {
        r.source == "niche" && r.text.contains("Afficher la source d'archive en bas à droite")
    }));

    let ep2_skills = fx
        .store
        .planner
        .list_project_skills("proj_ep2", None, false)
        .expect("ep2 project skills");
    assert!(
        !ep2_skills
            .iter()
            .any(|s| s.rules_add.iter().any(|r| r.contains("Règle brief épisode 1"))),
        "Aucune fuite de proj_ep1 vers proj_ep2"
    );

    let mission2 = fx
        .store
        .planner
        .next_mission_with_sync(Some("proj_ep2"))
        .expect("mission2");
    assert!(serde_json::to_vec(&mission2).expect("vec").len() <= 6_000);

    fx.cleanup();
}

#[test]
fn unified_r1_r4_ssot_registry_parity_contract() {
    let entries = crate::agent_registry::registry();
    let count_family = |prefix: &str| -> usize {
        let matching: Vec<_> = entries
            .iter()
            .filter(|e| e.id.starts_with(prefix))
            .collect();
        for entry in &matching {
            assert_eq!(
                entry.ui_rpc_equivalents.len(),
                1,
                "1:1 RPC parity expected for {}",
                entry.id
            );
            if let Some(schema_id) = entry.schema_id.as_deref() {
                assert!(
                    crate::agent_cli::schemas::find(schema_id).is_ok(),
                    "schema {} missing for {}",
                    schema_id,
                    entry.id
                );
            }
        }
        matching.len()
    };

    let niche_forge = count_family("cli.niche_forge.");
    let channel_plan = count_family("cli.channel_plan.");
    let active_planner = count_family("cli.active_planner.");
    let autopilot = count_family("cli.autopilot.");

    assert_eq!(niche_forge, 12);
    assert_eq!(channel_plan, 13);
    assert_eq!(active_planner, 21);
    assert_eq!(autopilot, 10);
    assert_eq!(niche_forge + channel_plan + active_planner + autopilot, 56);
}
