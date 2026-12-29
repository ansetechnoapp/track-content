use super::contract::{
    EvidenceKind, FabricationKind, FindingSeverity, HookSecondEntry, MissionKind, MissionState,
    MissionVideoRef, NarrativeSummary, PartKind, ShotBreakdown, ShotFinding, SourceKind,
    TargetKind, ViewingMeta, VisionCorrectionItem, VisionReportPartPayload,
};
use super::facts::{LocalVideoFacts, default_closed_tool_list, generate_control_codes};
use super::store::{EnsureMissionRequest, VisionMissionStore};
use super::validate::{ValidationOutcome, validate_report_part};
use uuid::Uuid;

pub(super) fn temp_store() -> (VisionMissionStore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tc_vision_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let store = VisionMissionStore::open_at(&dir.join("app.db")).expect("open store");
    (store, dir)
}

pub(super) fn sample_hook_request(mission_hint: &str) -> EnsureMissionRequest {
    let codes = generate_control_codes(mission_hint, "rev1", 30_000);
    let facts = LocalVideoFacts {
        expected_duration_ms: 30_000,
        control_codes: codes,
        clip_boundaries_ms: vec![0, 5_000, 12_000, 20_000, 30_000],
        expected_on_screen_tokens: vec!["benchlab".into(), "10000".into(), "taches".into()],
        expected_transcript_tokens: Vec::new(),
        allowed_tools: default_closed_tool_list(),
        is_our_video: true,
        is_vertical_short: false,
        distinct_reference_creators: 0,
    };
    EnsureMissionRequest {
        account_id: "acc_1".to_owned(),
        channel_id: "ch_benchlab".to_owned(),
        project_id: "proj_ep01".to_owned(),
        project_folder_id: "00000020".to_owned(),
        target_kind: TargetKind::Project,
        mission_kind: MissionKind::Hook30sGate,
        title: "Audit Hook 30s EP01".to_owned(),
        source_fingerprint: "rev_179_sha_abc".to_owned(),
        videos: vec![MissionVideoRef {
            video_ref: "hook_30s".to_owned(),
            source_kind: SourceKind::CompositionPreview,
            label: "Hook 0-30s".to_owned(),
            creator_id: None,
            creator_title: None,
            url: None,
            local_path: Some("hook_30s_360p.mp4".to_owned()),
            duration_ms: 30_000,
            is_our_video: true,
            is_vertical_short: false,
        }],
        facts: Some(facts),
    }
}

pub(super) fn build_valid_part(mission_id: &str, codes: Vec<String>) -> VisionReportPartPayload {
    let mut hook_seconds = Vec::new();
    for sec in 0..30u32 {
        hook_seconds.push(HookSecondEntry {
            second: sec,
            visual: format!("Plan animé BenchLab seconde {sec}"),
            on_screen_text: if sec == 2 { "BenchLab 10000 taches".into() } else { format!("Repère {sec}") },
            voice: format!("Phrase narration {sec}"),
            sound: "SFX léger".into(),
            open_question: if sec == 0 { "Lequel coûte 10x moins cher ?".into() } else { String::new() },
        });
    }
    VisionReportPartPayload {
        schema_version: 1,
        mission_id: mission_id.to_owned(),
        video_ref: "hook_30s".to_owned(),
        part_key: "01-hook".to_owned(),
        part_kind: PartKind::Hook,
        range_start_ms: 0,
        range_end_ms: 30_000,
        project_folder_id: Some("00000020".to_owned()),
        source_fingerprint: Some("rev_179_sha_abc".to_owned()),
        viewing: ViewingMeta {
            model: "gemini-3.8-flash".to_owned(),
            ranges_ms: vec![[0, 30_000]],
            fps_sampled: 5.0,
            audio_heard: true,
            control_codes_seen: codes,
        },
        narrative: Some(NarrativeSummary {
            promise: "Comparer n8n, Make et Zapier sur 10 000 tâches réelles".into(),
            acts: vec!["Hook chiffré".into()],
            continuous_summary: "Ouverture dynamique sur comparaison de coûts.".into(),
        }),
        hook_seconds,
        shots: vec![
            ShotBreakdown {
                id: "p001".into(),
                start_ms: 0,
                end_ms: 5_000,
                fabrication: FabricationKind::Code,
                framing: "plan large interface".into(),
                subject: "Tableau comparatif coûts n8n vs Zapier".into(),
                camera: "push-in léger".into(),
                motion: "entrée carte + compteur animé 400ms".into(),
                on_screen_text: vec!["BenchLab".into(), "10000 taches".into()],
                transition: "whip_pan".into(),
                sounds: vec!["whoosh à 0.2s".into()],
                role: "promesse".into(),
                evidence: EvidenceKind::Seen,
                finding: None,
            },
            ShotBreakdown {
                id: "p002".into(),
                start_ms: 5_000,
                end_ms: 12_000,
                fabrication: FabricationKind::ScreenCapture,
                framing: "focus tarification".into(),
                subject: "Page prix Zapier surlignée".into(),
                camera: "zoom progressif".into(),
                motion: "surlignage progressif 600ms".into(),
                on_screen_text: vec!["129 $".into()],
                transition: "hard_cut".into(),
                sounds: vec!["click 5.1s".into()],
                role: "preuve".into(),
                evidence: EvidenceKind::Seen,
                finding: None,
            },
            ShotBreakdown {
                id: "p003".into(),
                start_ms: 12_000,
                end_ms: 20_000,
                fabrication: FabricationKind::Code,
                framing: "split screen".into(),
                subject: "Flux n8n auto-hébergé vs Make".into(),
                camera: "statique contrôlé".into(),
                motion: "noeuds animés en cascade".into(),
                on_screen_text: vec!["n8n".into(), "Make".into()],
                transition: "match_cut".into(),
                sounds: vec!["riser 19.5s".into()],
                role: "contraste".into(),
                evidence: EvidenceKind::Seen,
                finding: None,
            },
            ShotBreakdown {
                id: "p004".into(),
                start_ms: 20_000,
                end_ms: 30_000,
                fabrication: FabricationKind::Code,
                framing: "scorecard".into(),
                subject: "Récapitulatif coûts fin de hook".into(),
                camera: "léger dezoom".into(),
                motion: "apparition 3 colonnes".into(),
                on_screen_text: vec!["Verdict".into()],
                transition: "hard_cut".into(),
                sounds: vec!["impact 29.2s".into()],
                role: "boucle ouverte".into(),
                evidence: EvidenceKind::Seen,
                finding: Some(ShotFinding {
                    severity: FindingSeverity::P1,
                    why: "Maintien légèrement long sur la dernière colonne".into(),
                    change: "Ajouter une mise en valeur chiffrée à 26 s".into(),
                    tool: "kinetic_stat_hero".into(),
                    acceptance: "Aucun plan fixe > 2 s entre 25 et 30 s".into(),
                }),
            },
        ],
        audio: None,
        style: None,
        retention: None,
        surpass_entries: Vec::new(),
        corrections: vec![VisionCorrectionItem {
            start_ms: 25_000,
            end_ms: 29_000,
            severity: FindingSeverity::P1,
            observation: "Fin de Hook un peu sage visuellement".into(),
            reason: "Relance nécessaire avant le passage à l'Acte 1".into(),
            exact_change: "Animer le ratio 10x avec kinetic_stat_hero".into(),
            tool: "kinetic_stat_hero".into(),
            acceptance: "Animation visible à 26 s sans masquer la voix".into(),
            target_kind: "timeline_fix".into(),
        }],
        unknowns: Vec::new(),
        vertical_notes: None,
    }
}

#[test]
fn atomic_reservation_allows_only_one_winner_and_protects_in_chat_from_api() {
    let (mut store, dir) = temp_store();
    let mission = store
        .ensure_mission(sample_hook_request("race"))
        .expect("ensure");
    assert_eq!(mission.state, MissionState::Queued);
    assert!(store.move_to_ready_chat(&mission.mission_id, "429").expect("ready"));

    let first = store.reserve_for_chat_batch(&[mission.mission_id.clone()], None);
    assert!(first.is_ok(), "first chat reservation must win");
    let second = store.reserve_for_chat_batch(&[mission.mission_id.clone()], None);
    assert!(second.is_err(), "second simultaneous reservation must fail");

    // API quota recovery must NEVER steal an `in_chat` mission
    let api_stole = store
        .reserve_for_api(&mission.mission_id, None)
        .expect("api reserve call");
    assert!(!api_stole, "API must never touch in_chat missions");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn validator_rejects_hollow_report_missing_codes_or_unknown_tool() {
    let req = sample_hook_request("hollow");
    let facts = req.facts.clone().unwrap();
    let mut part = build_valid_part("vm_1", Vec::new());
    part.corrections[0].tool = "super_plugin_imaginaire".to_owned();

    let verdict = validate_report_part(&part, &facts, MissionKind::Hook30sGate);
    assert_eq!(verdict.outcome, ValidationOutcome::Rejected);
    assert!(verdict.issues.iter().any(|i| i.code == "MISSING_CONTROL_CODES"));
    assert!(verdict.issues.iter().any(|i| i.code == "UNKNOWN_LOCAL_TOOL"));
}

#[test]
fn validator_marks_missing_control_code_range_as_partial_for_targeted_retry() {
    let req = sample_hook_request("partial");
    let facts = req.facts.clone().unwrap();
    let only_first_two: Vec<String> = facts
        .control_codes
        .iter()
        .take(2)
        .map(|w| w.code.clone())
        .collect();
    let part = build_valid_part("vm_partial", only_first_two);
    let verdict = validate_report_part(&part, &facts, MissionKind::Hook30sGate);
    assert_eq!(verdict.outcome, ValidationOutcome::Partial);
    assert_eq!(verdict.missing_control_codes.len(), 1);
    assert_eq!(verdict.missing_ranges_ms, vec![[20_000, 30_000]]);
}

#[test]
fn ingest_valid_report_assembles_json_and_md_and_archives_stale_late_reports() {
    let (mut store, dir) = temp_store();
    let mission = store
        .ensure_mission(sample_hook_request("valid"))
        .expect("ensure");
    let codes: Vec<String> = mission
        .facts
        .control_codes
        .iter()
        .map(|w| w.code.clone())
        .collect();
    let part = build_valid_part(&mission.mission_id, codes);
    let raw = serde_json::to_string(&part).expect("json");

    let out = store
        .ingest_report_part(&raw, Some(&dir.join("out")))
        .expect("ingest");
    assert_eq!(out.mission.state, MissionState::Accepted);
    assert!(!out.superseded);
    assert!(out.assembled_report.is_some());
    assert!(std::path::Path::new(&out.mission.assembled_report_path).is_file());

    // Bounded reader for small agents
    let corr_view = store
        .show_section(&mission.mission_id, None, "corrections", Some(24_000), Some(30_000))
        .expect("show corrections");
    assert_eq!(corr_view["corrections"].as_array().map(Vec::len), Some(1));

    // Late report arriving after acceptance is archived as `superseded` without overwriting
    let mut late = part;
    late.part_key = "01-hook-late".to_owned();
    let late_out = store
        .ingest_report_part(&serde_json::to_string(&late).unwrap(), None)
        .expect("ingest late");
    assert!(late_out.superseded);
    assert_eq!(late_out.part_status, "superseded");
    assert_eq!(late_out.mission.assembled_report_sha256, out.mission.assembled_report_sha256);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tiktok_needs_media_auto_promotes_to_queued_once_mp4_attached() {
    let (mut store, dir) = temp_store();
    let url = "https://www.tiktok.com/@creator/video/7400000000000000001";
    let mission = store
        .ensure_mission(EnsureMissionRequest {
            account_id: "acc_1".to_owned(),
            channel_id: "ch_1".to_owned(),
            project_id: String::new(),
            project_folder_id: String::new(),
            target_kind: TargetKind::Niche,
            mission_kind: MissionKind::NicheInspiration,
            title: "Inspiration TikTok".to_owned(),
            source_fingerprint: "tk_1".to_owned(),
            videos: vec![MissionVideoRef {
                video_ref: "tk_1".to_owned(),
                source_kind: SourceKind::TiktokUrl,
                label: "Ref TikTok".to_owned(),
                creator_id: Some("c_tk".to_owned()),
                creator_title: Some("Creator TK".to_owned()),
                url: Some(url.to_owned()),
                local_path: None,
                duration_ms: 45_000,
                is_our_video: false,
                is_vertical_short: true,
            }],
            facts: None,
        })
        .expect("ensure tiktok");
    assert_eq!(mission.state, MissionState::NeedsMedia);

    let (_asset, promoted) = store
        .attach_asset(url, "C:\\videos\\tiktok_ref.mp4", 45_000, "sha_tk")
        .expect("attach mp4");
    assert_eq!(promoted, 1);

    let refreshed = store.get_mission(&mission.mission_id).expect("get").unwrap();
    assert_eq!(refreshed.state, MissionState::Queued);
    assert_eq!(
        refreshed.videos[0].local_path.as_deref(),
        Some("C:\\videos\\tiktok_ref.mp4")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_names_match_the_published_schema_and_the_stored_names() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../schemas/vision-mission-ensure-request.v1.schema.json"
    ))
    .expect("schema");
    let kinds = schema["properties"]["missionKind"]["enum"]
        .as_array()
        .expect("missionKind enum");
    assert_eq!(kinds.len(), 3);
    for name in kinds {
        let kind: MissionKind = serde_json::from_value(name.clone())
            .unwrap_or_else(|error| panic!("{name} refusé : {error}"));
        assert_eq!(serde_json::to_value(kind).unwrap(), *name);
        assert_eq!(name.as_str(), Some(kind.as_str()));
    }
    let minimal = serde_json::json!({
        "channelId": "ch_1",
        "targetKind": "project",
        "missionKind": "hook_30s_gate",
        "title": "Hook",
        "videos": [{"videoRef": "v1", "sourceKind": "local_mp4", "label": "V1"}]
    });
    for field in schema["required"].as_array().expect("required") {
        assert!(minimal.get(field.as_str().unwrap()).is_some(), "{field}");
    }
    serde_json::from_value::<EnsureMissionRequest>(minimal)
        .expect("les seuls champs obligatoires du schéma suffisent");
    let sources = &schema["properties"]["videos"]["items"]["properties"]["sourceKind"]["enum"];
    for name in sources.as_array().expect("sourceKind enum") {
        let source: SourceKind = serde_json::from_value(name.clone()).expect("sourceKind");
        assert_eq!(name.as_str(), Some(source.as_str()));
    }
}
