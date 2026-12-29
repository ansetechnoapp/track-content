//! Clôture d'une mission : toutes les vidéos, toutes les tranches, et l'accord de l'utilisateur.

use super::assembly::required_passes;
use super::batch_queue::{fill_attachments_dir, reserve_and_build_next_chat_batch};
use super::contract::*;
use super::engine_gemini::{GeminiPartCallOutcome, GeminiPartCallRequest};
use super::facts::{default_closed_tool_list, facts_for_video};
use super::facts::generate_control_codes;
use super::inbox_watcher::{InboxPollReport, InboxStabilityTracker, ingest_inbox_bytes};
use super::preview::{resolve_ffmpeg_executable, transcode_light_with_control_bar};
use super::quota::VisionQuotaState;
use super::rubric::{build_mission_rubric, example_report_part};
use super::runner::{apply_report_with, run_mission_passes};
use super::store::{EnsureMissionRequest, VisionMissionRecord, VisionMissionStore};
use super::tests::{build_valid_part, sample_hook_request, temp_store};
use super::validate::{ValidationOutcome, validate_assembled_report};
use super::{VisionError, VisionResult, reject_if_locked, sha256_hex};
use serde_json::{Value, json};

fn youtube_mission(store: &mut VisionMissionStore, durations_ms: &[i64]) -> VisionMissionRecord {
    let videos = durations_ms
        .iter()
        .enumerate()
        .map(|(index, duration_ms)| MissionVideoRef {
            video_ref: format!("yt_{index}"),
            source_kind: SourceKind::YoutubePublic,
            label: format!("Référence {index}"),
            creator_id: Some(format!("cr_{index}")),
            creator_title: Some(format!("Créateur {index}")),
            url: Some(format!("https://www.youtube.com/watch?v=vid0000000{index}")),
            local_path: None,
            duration_ms: *duration_ms,
            is_our_video: false,
            is_vertical_short: false,
        })
        .collect();
    store
        .ensure_mission(EnsureMissionRequest {
            account_id: "acc".into(),
            channel_id: "ch".into(),
            project_id: String::new(),
            project_folder_id: String::new(),
            target_kind: TargetKind::Niche,
            mission_kind: MissionKind::NicheInspiration,
            title: "Références".into(),
            source_fingerprint: "refs".into(),
            videos,
            facts: None,
        })
        .unwrap()
}

/// Tranche détaillée et complète de la plage demandée.
fn detailed_part(
    mission_id: &str,
    video_ref: &str,
    key: &str,
    kind: PartKind,
    start_ms: i64,
    end_ms: i64,
) -> VisionReportPartPayload {
    let mut part = example_report_part(mission_id, video_ref, &default_closed_tool_list()[0]);
    let template = part.shots[0].clone();
    part.part_key = key.to_owned();
    part.part_kind = kind;
    part.range_start_ms = start_ms;
    part.range_end_ms = end_ms;
    part.viewing.ranges_ms = vec![[start_ms, end_ms]];
    part.corrections.clear();
    part.surpass_entries[0].source_creator = format!("Créateur {video_ref}");
    part.surpass_entries[0].timecode_sec = (start_ms / 1_000) as u32;
    part.narrative.as_mut().unwrap().continuous_summary = format!("Résumé de {key}.");
    part.shots = (start_ms..end_ms)
        .step_by(5_000)
        .enumerate()
        .map(|(index, at)| ShotBreakdown {
            id: format!("p{index:03}"),
            start_ms: at,
            end_ms: (at + 5_000).min(end_ms),
            subject: format!("{video_ref} : objet montré à {at} ms dans {key}"),
            motion: format!("mouvement distinct numéro {at}"),
            ..template.clone()
        })
        .collect();
    let seconds = if kind == PartKind::Hook { (end_ms / 1_000) as u32 } else { 0 };
    part.hook_seconds = (0..seconds)
        .map(|second| HookSecondEntry {
            second,
            visual: format!("Image {second} de {video_ref}"),
            on_screen_text: format!("Texte {second}"),
            voice: format!("Phrase {second}"),
            sound: format!("Son {second}"),
            open_question: String::new(),
        })
        .collect();
    part
}

fn to_json(part: &VisionReportPartPayload) -> String {
    serde_json::to_string(part).unwrap()
}

#[test]
fn three_videos_close_only_when_every_one_is_validated() {
    let (mut store, dir) = temp_store();
    let mission = youtube_mission(&mut store, &[60_000, 60_000, 60_000]);
    let id = mission.mission_id.clone();
    let out = dir.join("reports");
    for index in 0..3 {
        let video = format!("yt_{index}");
        for (key, kind, end) in [("01-hook", PartKind::Hook, 30_000), ("00-global", PartKind::Global, 60_000)] {
            let part = detailed_part(&id, &video, key, kind, 0, end);
            let result = store.ingest_report_part(&to_json(&part), Some(&out)).unwrap();
            let verdict = result.validation.expect("tranche examinée, jamais archivée");
            assert_eq!(verdict.outcome, ValidationOutcome::Accepted, "{:?}", verdict.issues);
            let last = index == 2 && kind == PartKind::Global;
            assert_eq!(result.mission.state == MissionState::Accepted, last, "{video} {key}");
            assert_eq!(result.mission.assembled_report_sha256.is_empty(), !last);
        }
        for file in ["report.json", "report.md"] {
            assert!(out.join(&id).join(&video).join(file).is_file(), "{video}/{file}");
        }
    }
    let closed = store.get_mission(&id).unwrap().unwrap();
    assert_eq!(std::path::Path::new(&closed.assembled_report_path), out.join(&id));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_video_needs_all_its_slices() {
    let (mut store, dir) = temp_store();
    let mission = youtube_mission(&mut store, &[600_000]);
    let id = mission.mission_id.clone();
    let facts = facts_for_video(&mission.facts, &mission.videos[0]);
    let passes = required_passes(mission.mission_kind, "yt_0", 600_000);
    let keys: Vec<&str> = passes.iter().map(|pass| pass.part_key.as_str()).collect();
    assert_eq!(
        keys,
        ["01-hook", "tranche-0000-0240", "tranche-0240-0480", "tranche-0480-0600"]
    );
    for (index, pass) in passes.iter().enumerate() {
        let part = detailed_part(
            &id, "yt_0", &pass.part_key, pass.part_kind, pass.range_start_ms, pass.range_end_ms,
        );
        let result = store.ingest_report_part(&to_json(&part), None).unwrap();
        let report = store.assemble_video_report(&result.mission, "yt_0").unwrap();
        let verdict = validate_assembled_report(&report, &facts);
        if index + 1 < passes.len() {
            assert_eq!(verdict.outcome, ValidationOutcome::Partial, "{:?}", verdict.issues);
            assert_ne!(result.mission.state, MissionState::Accepted);
            let missing = store.mission_progress(&result.mission).unwrap().missing_passes();
            assert_eq!(missing, passes[index + 1..], "seul le reste est redemandé");
        } else {
            assert_eq!(verdict.outcome, ValidationOutcome::Accepted, "{:?}", verdict.issues);
            assert_eq!(result.mission.state, MissionState::Accepted);
            assert!(report.narrative.continuous_summary.contains("tranche-0480-0600"));
            assert_eq!(report.hook_seconds.len(), 30);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_video_of_unknown_length_is_not_closed_by_its_hook() {
    let (mut store, dir) = temp_store();
    let id = youtube_mission(&mut store, &[0]).mission_id;
    let hook = detailed_part(&id, "yt_0", "01-hook", PartKind::Hook, 0, 30_000);
    let after_hook = store.ingest_report_part(&to_json(&hook), None).unwrap().mission;
    assert_ne!(after_hook.state, MissionState::Accepted);
    let missing = store.mission_progress(&after_hook).unwrap().missing_passes();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].part_key, "00-global");
    let global = detailed_part(&id, "yt_0", "00-global", PartKind::Global, 0, 95_000);
    let done = store.ingest_report_part(&to_json(&global), None).unwrap().mission;
    assert_eq!(done.state, MissionState::Accepted, "{}", done.last_error);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_short_tail_joins_the_previous_slice_and_a_hook_gate_needs_one_pass() {
    let passes = required_passes(MissionKind::FinalAbAudit, "v", 250_000);
    assert_eq!(passes.len(), 2);
    assert_eq!(passes[1].range_end_ms, 250_000);
    let hook = required_passes(MissionKind::Hook30sGate, "v", 12_000);
    assert_eq!((hook.len(), hook[0].range_end_ms), (1, 12_000));
}

#[test]
fn control_codes_are_only_expected_on_our_own_video() {
    let (mut store, dir) = temp_store();
    let mission = store.ensure_mission(sample_hook_request("codes")).unwrap();
    assert!(!facts_for_video(&mission.facts, &mission.videos[0]).control_codes.is_empty());
    let mut reference = mission.videos[0].clone();
    reference.is_our_video = false;
    reference.duration_ms = 90_000;
    let facts = facts_for_video(&mission.facts, &reference);
    assert!(facts.control_codes.is_empty() && facts.clip_boundaries_ms.is_empty());
    assert_eq!(facts.expected_duration_ms, 90_000);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Mission Hook du projet, rapport complet reçu avec une correction P1.
fn accepted_project_mission(store: &mut VisionMissionStore) -> String {
    let mission = store.ensure_mission(sample_hook_request("apply")).unwrap();
    let codes = mission.facts.control_codes.iter().map(|w| w.code.clone()).collect();
    let mut part = build_valid_part(&mission.mission_id, codes);
    let mut fix = example_report_part("m", "v", &default_closed_tool_list()[0]).corrections.remove(0);
    (fix.start_ms, fix.end_ms) = (4_000, 6_000);
    part.corrections = vec![fix];
    let result = store.ingest_report_part(&to_json(&part), None).unwrap();
    assert_eq!(result.mission.state, MissionState::Accepted, "{}", result.mission.last_error);
    mission.mission_id
}

fn state_of(store: &VisionMissionStore, id: &str) -> MissionState {
    store.get_mission(id).unwrap().unwrap().state
}

#[test]
fn the_users_click_applies_a_waiting_mission() {
    let (mut store, dir) = temp_store();
    let id = accepted_project_mission(&mut store);
    let channel = Some("ch_benchlab");

    let auto = apply_report_with(&mut store, &id, false, channel, &mut |_, _| {
        panic!("rien ne doit être ajouté au plan sans accord")
    })
    .unwrap();
    assert!(!auto.applied);
    assert_eq!(state_of(&store, &id), MissionState::WaitingHuman);
    assert!(apply_report_with(&mut store, &id, false, channel, &mut |_, _| Ok(())).is_err());

    let refused = apply_report_with(&mut store, &id, true, channel, &mut |_, _| {
        Err("plan verrouillé".into())
    })
    .unwrap();
    assert!(!refused.applied && !refused.grouped_fix_step_inserted);
    assert!(refused.notes.join(" ").contains("plan verrouillé"));
    assert_eq!(state_of(&store, &id), MissionState::WaitingHuman);

    let deferred = apply_report_with(&mut store, &id, true, Some("autre"), &mut |_, _| Ok(())).unwrap();
    assert!(deferred.deferred_other_niche && !deferred.applied);

    let mut steps = Vec::new();
    let applied = apply_report_with(&mut store, &id, true, channel, &mut |project, payload| {
        steps.push((project.to_owned(), payload.clone()));
        Ok(())
    })
    .unwrap();
    assert!(applied.applied && applied.grouped_fix_step_inserted);
    assert_eq!(state_of(&store, &id), MissionState::Applied);
    assert_eq!(steps.len(), 1, "une seule étape groupée");
    assert_eq!(steps[0].0, "proj_ep01");
    let step = &steps[0].1;
    assert!(step["title"].as_str().unwrap().chars().count() <= 100);
    assert!(step["objective"].as_str().unwrap().chars().count() <= 300);
    crate::active_planner::store_ops::check_insert_step_payload(step).expect("étape lisible par le plan");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_incomplete_report_is_never_applied() {
    let (mut store, dir) = temp_store();
    let mission = youtube_mission(&mut store, &[60_000, 60_000]);
    let id = mission.mission_id;
    let hollow = r#"{"schemaVersion":1,"missionId":"ID","videoRef":"yt_0","partKey":"00-global","partKind":"global","rangeStartMs":0,"rangeEndMs":60000,"viewing":{"model":"m","audioHeard":true,"controlCodesSeen":[]}}"#
        .replace("ID", &id);
    for _ in 0..=MAX_PARTIAL_RETRIES * 2 {
        store.ingest_report_part(&hollow, None).unwrap();
    }
    assert_eq!(state_of(&store, &id), MissionState::WaitingHuman);
    let refused = apply_report_with(&mut store, &id, true, None, &mut |_, _| Ok(())).unwrap_err();
    assert!(refused.message.contains("incomplet"), "{}", refused.message);
    assert_eq!(state_of(&store, &id), MissionState::WaitingHuman);
    store.reserve_for_chat_batch(&[id], None).expect("la mission peut être recopiée");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn common_fabrication_synonyms_are_understood() {
    for (word, expected) in [
        ("3d", FabricationKind::ThreeD),
        ("three_d", FabricationKind::ThreeD),
        ("animation", FabricationKind::Code),
        ("Motion Graphics", FabricationKind::Code),
        ("motion_graphics", FabricationKind::Code),
        ("ai", FabricationKind::AiGenerated),
        ("screen-capture", FabricationKind::ScreenCapture),
        ("hologramme", FabricationKind::Mixed),
    ] {
        let read: FabricationKind = serde_json::from_value(json!(word)).unwrap();
        assert_eq!(read, expected, "{word}");
    }
}

fn drop_file(
    store: &mut VisionMissionStore,
    tracker: &mut InboxStabilityTracker,
    bytes: &[u8],
) -> InboxPollReport {
    let mut report = InboxPollReport::default();
    ingest_inbox_bytes(
        store, tracker, "entry", "rapport.json", bytes, &sha256_hex(bytes), None, &mut report,
    )
    .unwrap();
    report
}

#[test]
fn an_unfinished_inbox_file_is_retried_before_being_refused() {
    let (mut store, dir) = temp_store();
    let mission = youtube_mission(&mut store, &[60_000]);
    let part = detailed_part(&mission.mission_id, "yt_0", "01-hook", PartKind::Hook, 0, 30_000);
    let full = format!("```json\n{}\n```", to_json(&part));
    let cut = &full.as_bytes()[..full.len() / 2];
    let mut tracker = InboxStabilityTracker::default();

    for _ in 0..4 {
        let report = drop_file(&mut store, &mut tracker, cut);
        assert_eq!((report.warnings.len(), report.malformed_files.len()), (1, 0));
        assert!(!store.inbox_file_is_settled(&sha256_hex(cut)).unwrap());
    }
    // Le téléversement se termine : le fichier complet est lu, une seule fois.
    let report = drop_file(&mut store, &mut tracker, full.as_bytes());
    assert_eq!(report.reports_ingested, 1, "{:?}", report.warnings);
    assert_eq!(report.updated_mission_ids, [mission.mission_id.clone()]);
    assert!(store.inbox_file_is_settled(&sha256_hex(full.as_bytes())).unwrap());
    assert_eq!(drop_file(&mut store, &mut tracker, full.as_bytes()).reports_ingested, 0);

    // Le cinquième échec est définitif.
    let report = drop_file(&mut store, &mut tracker, cut);
    assert_eq!((report.warnings.len(), report.malformed_files.len()), (0, 1));
    assert!(store.inbox_file_is_settled(&sha256_hex(cut)).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_per_minute_limit_does_not_block_the_whole_day() {
    let now = 1_767_000_000_i64;
    let mut quota = VisionQuotaState::default();
    let per_minute = "RESOURCE_EXHAUSTED: Quota exceeded, GenerateRequestsPerMinutePerProjectPerModel-FreeTier";
    quota.record_http_error(now, 429, Some(30), per_minute);
    assert!(!quota.daily_exhausted);
    assert!(quota.can_call_api(now + 3_600).is_ok());
    quota.record_http_error(now, 429, None, "GenerateRequestsPerDayPerProjectPerModel-FreeTier");
    assert!(quota.daily_exhausted);
}

fn answer(request: &GeminiPartCallRequest<'_>) -> VisionResult<GeminiPartCallOutcome> {
    let part = detailed_part(
        request.mission_id,
        &request.video.video_ref,
        request.part_key,
        request.part_kind,
        request.range_start_ms,
        request.range_end_ms,
    );
    Ok(GeminiPartCallOutcome {
        raw_json: to_json(&part),
        model_used: "gemini-3.8-flash".into(),
        used_file_api: false,
    })
}

#[test]
fn the_api_reads_every_video_and_a_429_keeps_what_was_received() {
    let (mut store, dir) = temp_store();
    let mission = youtube_mission(&mut store, &[60_000, 300_000, 60_000]);
    let id = mission.mission_id;

    let mut asked = Vec::new();
    let first = run_mission_passes(
        &mut store,
        &id,
        None,
        &mut |request| {
            if asked.len() == 3 {
                return Err(VisionError::new("quota_exhausted", "429"));
            }
            asked.push(format!("{}/{}", request.video.video_ref, request.part_key));
            answer(request)
        },
        &mut || {},
    )
    .unwrap();
    assert_eq!(asked, ["yt_0/01-hook", "yt_0/00-global", "yt_1/01-hook"]);
    assert!(first.fallback_to_chat);
    assert_eq!((first.passes_received, first.mission.state), (3, MissionState::ReadyChat));

    // Le relais Chat ne redemande que le reste, puis l'API le termine.
    let batch = reserve_and_build_next_chat_batch(&mut store, None).unwrap();
    assert!(!batch.prompt_text.contains("`yt_0` · `partKey`"));
    assert!(batch.prompt_text.contains("`yt_1` · `partKey`: `tranche-0240-0300`"));
    store.release_chat_reservation(&id, true).unwrap();
    let mut asked = Vec::new();
    let done = run_mission_passes(
        &mut store,
        &id,
        None,
        &mut |request| {
            asked.push(format!("{}/{}", request.video.video_ref, request.part_key));
            answer(request)
        },
        &mut || {},
    )
    .unwrap();
    assert_eq!(
        asked,
        ["yt_1/tranche-0000-0240", "yt_1/tranche-0240-0300", "yt_2/01-hook", "yt_2/00-global"]
    );
    assert_eq!(done.mission.state, MissionState::Accepted, "{}", done.message);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_published_schema_the_prompt_and_the_reader_agree() {
    let schema: Value =
        serde_json::from_str(include_str!("../../schemas/vision-report-part.v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let tool = &default_closed_tool_list()[0];
    let example = serde_json::to_value(example_report_part("vm_1", "yt_0", tool)).unwrap();
    let problems: Vec<String> = validator.iter_errors(&example).map(|e| e.to_string()).collect();
    assert!(problems.is_empty(), "{problems:?}");

    // Chaque champ écrit par Rust est décrit dans le schéma, à tous les niveaux.
    fn check(schema: &Value, node: &Value, value: &Value, path: &str) {
        let node = match node.get("$ref").or_else(|| node.pointer("/anyOf/0/$ref")) {
            Some(target) => schema.pointer(&target.as_str().unwrap()[1..]).unwrap(),
            None => node,
        };
        match value {
            Value::Object(fields) => {
                for (name, inner) in fields {
                    let child = node["properties"].get(name);
                    assert!(child.is_some(), "champ absent du schéma : {path}.{name}");
                    check(schema, child.unwrap(), inner, &format!("{path}.{name}"));
                }
            }
            Value::Array(items) => items.iter().for_each(|item| check(schema, &node["items"], item, path)),
            _ => {}
        }
    }
    check(&schema, &schema, &example, "part");

    let (mut store, dir) = temp_store();
    let mission = youtube_mission(&mut store, &[60_000]);
    let rubric = build_mission_rubric("vm_1", mission.mission_kind, &mission.videos, &mission.facts);
    for (name, reread) in [
        ("fabrication", (|v| json!(serde_json::from_value::<FabricationKind>(v).unwrap())) as fn(Value) -> Value),
        ("evidence", |v| json!(serde_json::from_value::<EvidenceKind>(v).unwrap())),
        ("severity", |v| json!(serde_json::from_value::<FindingSeverity>(v).unwrap())),
    ] {
        for word in schema["$defs"][name]["enum"].as_array().unwrap() {
            assert_eq!(reread(word.clone()), *word, "{name}");
            assert!(rubric.markdown.contains(&format!("`{}`", word.as_str().unwrap())), "{word}");
        }
    }
    let shown = rubric.markdown.split("```json").nth(1).unwrap().split("```").next().unwrap();
    serde_json::from_str::<VisionReportPartPayload>(shown).expect("l'exemple de la consigne se lit");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn attachments_are_refreshed_and_long_videos_are_joined_in_pieces() {
    let (mut store, dir) = temp_store();
    let source = dir.join("full_rev3_360p.mp4");
    std::fs::write(&source, b"video").unwrap();
    let mut request = sample_hook_request("files");
    request.videos[0].local_path = Some(source.to_string_lossy().into_owned());
    let mission = store.ensure_mission(request).unwrap();
    let joined = dir.join("a_joindre");
    let names = |files: Vec<(String, std::path::PathBuf)>| -> Vec<String> {
        files.iter().map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    };

    assert_eq!(names(fill_attachments_dir(&joined, &mission).unwrap()), ["1_full_rev3_360p.mp4"]);
    std::fs::write(joined.join("1_full_rev3_360p.mp4"), b"ancienne version").unwrap();
    std::fs::write(joined.join("notes.txt"), b"a moi").unwrap();
    fill_attachments_dir(&joined, &mission).unwrap();
    assert_eq!(std::fs::read(joined.join("1_full_rev3_360p.mp4")).unwrap(), b"video");

    for piece in ["01", "00"] {
        std::fs::write(dir.join(format!("full_rev3_partie_{piece}_360p.mp4")), piece).unwrap();
    }
    assert_eq!(
        names(fill_attachments_dir(&joined, &mission).unwrap()),
        ["1_full_rev3_partie_00_360p.mp4", "2_full_rev3_partie_01_360p.mp4"]
    );
    assert!(!joined.join("1_full_rev3_360p.mp4").exists(), "la vidéo entière n'est plus à joindre");
    assert!(joined.join("notes.txt").exists(), "un fichier ajouté à la main reste");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_locked_account_blocks_decisions() {
    assert!(reject_if_locked(false).is_ok());
    assert_eq!(reject_if_locked(true).unwrap_err().code, "account_locked");
}

/// Vrai FFmpeg livré avec le logiciel ; sans lui (poste sans moteur), rien à vérifier ici.
#[test]
fn the_control_bar_is_burned_by_the_bundled_ffmpeg() {
    let ffmpeg = resolve_ffmpeg_executable();
    if !ffmpeg.is_file() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tc_vision_bar_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        crate::system_command::background_command(&ffmpeg).args(args).output().unwrap()
    };
    let source = dir.join("source.mp4");
    let made = run(&[
        "-v", "error", "-f", "lavfi", "-i", "testsrc=s=540x960:d=1:r=15", "-c:v", "mpeg4",
        source.to_str().unwrap(),
    ]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    // 10 s de codes passent en ligne de commande ; 40 min dépassent la limite de Windows.
    for (name, duration_ms) in [("court", 10_000), ("long", 2_400_000)] {
        let target = dir.join(format!("{name}_360p.mp4"));
        let codes = generate_control_codes("vm_bar", "rev1", duration_ms);
        transcode_light_with_control_bar(&source, &target, &codes).unwrap();
        let info = run(&["-hide_banner", "-i", target.to_str().unwrap()]);
        let info = String::from_utf8_lossy(&info.stderr).into_owned();
        assert!(info.contains("360x664"), "vertical 360 px + bande de 24 px : {info}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
