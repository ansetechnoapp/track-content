use super::store::CapabilityLabStore;
use crate::{
    creators_radar::store::CreatorsRadarStore, storage::Database,
    workspace_hub::store::WorkspaceHubStore,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

struct Fixture {
    store: CapabilityLabStore,
    radar: CreatorsRadarStore,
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
    let root = std::env::temp_dir().join(format!("capability-lab-{}", Uuid::new_v4()));
    let hub = WorkspaceHubStore::from_database(
        Database::open_at(&root).expect("workspace fixture database"),
    )
    .expect("workspace fixture");
    let radar = CreatorsRadarStore::from_isolated(
        Database::open_at(&root).expect("radar fixture database"),
        WorkspaceHubStore::from_database(
            Database::open_at(&root).expect("radar workspace database"),
        )
        .expect("radar workspace"),
    )
    .expect("radar fixture");
    let store = CapabilityLabStore::from_isolated(
        Database::open_at(&root).expect("Capability Lab fixture database"),
        hub,
    )
    .expect("Capability Lab fixture");
    Fixture { store, radar, root }
}

fn blueprint_payload(video_id: &str, title: &str) -> Value {
    json!({
        "video_id": video_id,
        "reference_title": title,
        "required_capabilities": ["cutting", "motion"],
        "upgrade_opportunities": ["transitions"]
    })
}

fn benchmark_payload(video_id: &str, project_id: Option<&str>) -> Value {
    let mut payload = json!({
        "video_id": video_id,
        "title": "Reproduction locale",
        "segment_start_sec": 0,
        "segment_end_sec": 15
    });
    if let Some(project_id) = project_id {
        payload["project_id"] = json!(project_id);
    }
    payload
}

fn gap_payload(title: &str, layer: &str, severity: &str) -> Value {
    json!({
        "title": title,
        "layer": layer,
        "severity": severity,
        "symptom": "Écart visible à la comparaison",
        "proposed_solution": "Ajouter une capacité de rendu"
    })
}

fn add_project(store: &CapabilityLabStore, project_id: &str) {
    store
        .database
        .connection
        .execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms)
             VALUES(?1,'Projet benchmark',1,1)",
            [project_id],
        )
        .expect("project fixture inserted");
}

#[test]
fn blueprint_upsert_persists_updates_and_validates_bounds() {
    let fixture = fixture();
    let first = fixture
        .store
        .upsert_blueprint(
            None,
            &blueprint_payload("video000001", "Première référence"),
        )
        .expect("blueprint created");
    let mut update = blueprint_payload("video000001", "Référence mise à jour");
    update["required_capabilities"] = json!(["audio"]);
    update["upgrade_opportunities"] = json!(["pacing", "caption"]);
    let second = fixture
        .store
        .upsert_blueprint(None, &update)
        .expect("blueprint updated");
    assert_eq!(first.blueprint_id, second.blueprint_id);
    assert_eq!(second.reference_title, "Référence mise à jour");
    assert_eq!(second.required_capabilities, ["audio"]);
    assert_eq!(second.upgrade_opportunities, ["pacing", "caption"]);
    fixture.cleanup();
}

#[test]
fn benchmark_lifecycle_updates_video_status_and_project_role() {
    let mut fixture = fixture();
    let project_id = format!("project-{}", Uuid::new_v4().simple());
    add_project(&fixture.store, &project_id);
    let video = fixture
        .radar
        .add_video_by_url(
            None,
            "video000001",
            "to_study",
            Some("Référence"),
            Some("Créateur"),
        )
        .expect("local reference inserted");
    let benchmark = fixture
        .store
        .create_benchmark(None, &benchmark_payload(&video.video_id, Some(&project_id)))
        .expect("benchmark created");
    assert_eq!(benchmark.video_id.as_deref(), Some(video.video_id.as_str()));
    let status: String = fixture
        .store
        .database
        .connection
        .query_row(
            "SELECT status FROM radar_videos WHERE video_id=?1",
            [&video.video_id],
            |row| row.get(0),
        )
        .expect("video status");
    assert_eq!(status, "benchmarked");
    let role: String = fixture
        .store
        .database
        .connection
        .query_row(
            "SELECT role FROM workspace_channel_projects WHERE project_id=?1",
            [&project_id],
            |row| row.get(0),
        )
        .expect("project role");
    assert_eq!(role, "benchmark");
    fixture.cleanup();
}

#[test]
fn benchmark_evaluate_computes_overall_score_and_creates_inline_gap() {
    let mut fixture = fixture();
    let benchmark = fixture
        .store
        .create_benchmark(None, &benchmark_payload("video000002", None))
        .expect("benchmark created");
    let evaluated = fixture
        .store
        .evaluate_benchmark(
            None,
            &benchmark.benchmark_id,
            &json!({
                "verdict": "missing_gap",
                "score_visual": 40,
                "score_pacing": 70,
                "score_audio": 85,
                "gap": gap_payload("Rendu incomplet", "webgl", "high")
            }),
        )
        .expect("benchmark evaluated");
    assert_eq!(evaluated.score_overall, Some(65));
    let gaps = fixture
        .store
        .list_gaps(None, Some("open"), None, None)
        .expect("inline gap listed");
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0].benchmark_id.as_deref(),
        Some(benchmark.benchmark_id.as_str())
    );
    fixture.cleanup();
}

#[test]
fn gaps_filter_by_status_layer_severity_and_export_markdown_backlog() {
    let fixture = fixture();
    let critical = fixture
        .store
        .create_gap(None, &gap_payload("Erreur vidéo", "webgl", "critical"))
        .expect("critical gap");
    fixture
        .store
        .create_gap(None, &gap_payload("Commande absente", "cli", "high"))
        .expect("high gap");
    fixture
        .store
        .create_gap(None, &gap_payload("Workflow lent", "workflow", "medium"))
        .expect("medium gap");
    fixture
        .store
        .update_gap(None, &critical.gap_id, &json!({"status":"resolved"}))
        .expect("resolve critical gap");
    assert_eq!(
        fixture
            .store
            .list_gaps(None, Some("open"), Some("cli"), Some("high"))
            .expect("filtered gaps")
            .len(),
        1
    );
    let backlog = fixture
        .store
        .export_gaps_backlog(None, Some("all"), None, None)
        .expect("backlog exported");
    assert_eq!(backlog.total_gaps, 3);
    assert!(backlog.markdown.contains("## Critique"));
    assert!(backlog.markdown.contains("## Haut"));
    assert!(backlog.markdown.contains("## Moyen"));
    assert!(backlog.markdown.contains("| Sévérité | Couche | Statut | Timecode référence | Preuve A/B | Symptôme | Piste de solution |"));
    fixture.cleanup();
}

#[test]
fn capability_lab_is_strictly_isolated_per_niche_and_account() {
    let mut fixture = fixture();
    fixture
        .store
        .upsert_blueprint(None, &blueprint_payload("video000003", "Niche initiale"))
        .expect("initial blueprint");
    fixture
        .store
        .create_benchmark(None, &benchmark_payload("video000003", None))
        .expect("initial benchmark");
    fixture
        .store
        .create_gap(None, &gap_payload("Manque initial", "ui", "low"))
        .expect("initial gap");
    let channel = fixture
        .store
        .hub
        .create_channel(&json!({"name":"Autre niche","slug":"autre-niche"}), false)
        .expect("second niche");
    fixture
        .store
        .hub
        .activate_channel(&channel.channel_id)
        .expect("second niche activated");
    assert_eq!(
        fixture
            .store
            .summary(None)
            .expect("summary")
            .benchmark_count,
        0
    );
    assert!(
        fixture
            .store
            .list_blueprints(None)
            .expect("blueprints")
            .is_empty()
    );
    assert!(
        fixture
            .store
            .list_gaps(None, Some("all"), None, None)
            .expect("gaps")
            .is_empty()
    );
    let account = fixture
        .store
        .hub
        .create_account(
            &json!({"handle":"other-account","display_name":"Autre compte"}),
            false,
        )
        .expect("second account");
    fixture
        .store
        .hub
        .login_account(&account.account_id, None)
        .expect("second account active");
    assert_eq!(
        fixture
            .store
            .summary(None)
            .expect("account summary")
            .benchmark_count,
        0
    );
    assert!(
        fixture
            .store
            .list_blueprints(None)
            .expect("account blueprints")
            .is_empty()
    );
    assert!(
        fixture
            .store
            .list_gaps(None, Some("all"), None, None)
            .expect("account gaps")
            .is_empty()
    );
    fixture.cleanup();
}

#[test]
fn locked_account_blocks_capability_lab_mutations() {
    let mut fixture = fixture();
    let benchmark = fixture
        .store
        .create_benchmark(None, &benchmark_payload("video000004", None))
        .expect("benchmark created before lock");
    let account = fixture
        .store
        .hub
        .create_account(
            &json!({"handle":"pinned","display_name":"Compte protégé","pin":"9876"}),
            false,
        )
        .expect("pinned account");
    fixture
        .store
        .hub
        .login_account(&account.account_id, Some("9876"))
        .expect("pinned account activated");
    fixture.store.hub.lock_account().expect("account locked");
    let error = fixture
        .store
        .upsert_blueprint(None, &blueprint_payload("video000005", "Bloqué"))
        .expect_err("blueprint mutation blocked");
    assert_eq!(error.code, "account_locked");
    assert_eq!(
        fixture
            .store
            .create_benchmark(None, &benchmark_payload("video000005", None))
            .expect_err("benchmark mutation blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        fixture
            .store
            .evaluate_benchmark(None, &benchmark.benchmark_id, &json!({"verdict":"fragile"}))
            .expect_err("evaluation blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        fixture
            .store
            .create_gap(None, &gap_payload("Bloqué", "ui", "high"))
            .expect_err("gap mutation blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        fixture
            .store
            .update_gap(None, "missing-gap", &json!({"status":"planned"}))
            .expect_err("gap update blocked")
            .code,
        "account_locked"
    );
    fixture.cleanup();
}

#[test]
fn capability_lab_payloads_validate_against_v1_schemas() {
    for (schema_raw, valid, invalid) in [
        (
            include_str!("../../schemas/capability-blueprint-request.v1.schema.json"),
            json!({"video_id":"video000006"}),
            json!({"video_id":"video000006","unknown":true}),
        ),
        (
            include_str!("../../schemas/capability-benchmark-request.v1.schema.json"),
            json!({"segment_start_sec":0,"segment_end_sec":15}),
            json!({"score_visual":101}),
        ),
        (
            include_str!("../../schemas/capability-gap-request.v1.schema.json"),
            gap_payload("Manque valide", "rust", "medium"),
            json!({"status":"planned","unknown":true}),
        ),
    ] {
        let schema: Value = serde_json::from_str(schema_raw).expect("schema JSON");
        let validator = jsonschema::validator_for(&schema).expect("schema compiles");
        assert!(validator.is_valid(&valid));
        assert!(!validator.is_valid(&invalid));
        assert!(super::store::validate_payload(&valid, schema_raw).is_ok());
        assert!(super::store::validate_payload(&invalid, schema_raw).is_err());
    }
}

#[test]
fn benchmark_rejects_invalid_segment_and_out_of_range_scores() {
    let mut fixture = fixture();
    assert!(
        fixture
            .store
            .create_benchmark(
                None,
                &json!({
                    "title":"Plage invalide",
                    "segment_start_sec":16,
                    "segment_end_sec":15
                })
            )
            .is_err()
    );
    assert!(
        fixture
            .store
            .create_benchmark(None, &json!({"score_visual":105}))
            .is_err()
    );
    assert!(
        fixture
            .store
            .create_gap(None, &gap_payload("Couche invalide", "unknown", "high"))
            .is_err()
    );
    fixture.cleanup();
}
#[test]
fn tech_watch_parser_extracts_tag_summary_and_highlights() {
    let payload = json!({
        "tag_name": "v1.4.0",
        "name": "Motion Blocks Update",
        "published_at": "2026-12-10T10:00:00Z",
        "html_url": "https://github.com/heygen-com/hyperframes/releases/tag/v1.4.0",
        "body": "Intro line.\n- New spring easing\n* Faster DOM audit\n• Lower memory footprint\n- Extra 4\n- Extra 5\n- Extra 6"
    });
    let parsed = super::tech_watch::parse_github_release_json("heygen-com/hyperframes", &payload)
        .expect("parse release");
    assert_eq!(parsed.release_tag, "v1.4.0");
    assert_eq!(parsed.title, "Motion Blocks Update");
    assert_eq!(parsed.highlights.len(), 5);
    assert!(parsed.summary.contains("Intro line."));
}

#[test]
fn tech_watch_summary_stays_within_500_unicode_characters() {
    let payload = json!({
        "tag_name": "v1",
        "body": "é".repeat(501)
    });
    let parsed = super::tech_watch::parse_github_release_json("owner/repo", &payload)
        .expect("parse release");
    assert_eq!(parsed.summary.chars().count(), 500);
    assert!(parsed.summary.ends_with('…'));
}

#[test]
fn tech_watch_dedup_never_resurfaces_ignored_or_archived_release() {
    let mut fixture = fixture();
    let payload = json!({
        "tag_name": "v3.13.0",
        "name": "GSAP 3.13",
        "published_at": "2026-12-01T00:00:00Z",
        "html_url": "https://github.com/greensock/GSAP/releases/tag/v3.13.0",
        "body": "- Better timeline scrubbing"
    });
    let parsed = super::tech_watch::parse_github_release_json("greensock/GSAP", &payload)
        .expect("parse release");
    let inserted = fixture
        .store
        .upsert_discovered_release(&parsed)
        .expect("insert")
        .expect("new row");
    assert_eq!(inserted.status, "new");

    fixture
        .store
        .update_tech_watch_status(&inserted.watch_id, "ignored")
        .expect("ignore");
    let duplicate = fixture
        .store
        .upsert_discovered_release(&parsed)
        .expect("upsert duplicate");
    assert!(duplicate.is_none());
    let still_ignored = fixture
        .store
        .get_tech_watch(&inserted.watch_id)
        .expect("fetch");
    assert_eq!(still_ignored.status, "ignored");
    assert_eq!(fixture.store.count_new_tech_watch().expect("count"), 0);
    fixture.cleanup();
}

#[test]
fn tech_watch_promote_creates_software_gap_and_marks_promoted() {
    let mut fixture = fixture();
    let payload = json!({
        "tag_name": "r172",
        "name": "Three.js r172",
        "published_at": "2026-12-05T00:00:00Z",
        "html_url": "https://github.com/mrdoob/three.js/releases/tag/r172",
        "body": "- WebGPU instancing improvements"
    });
    let parsed = super::tech_watch::parse_github_release_json("mrdoob/three.js", &payload)
        .expect("parse release");
    let inserted = fixture
        .store
        .upsert_discovered_release(&parsed)
        .expect("insert")
        .expect("new row");

    let (promoted, gap) = fixture
        .store
        .promote_tech_watch_to_gap(None, &inserted.watch_id)
        .expect("promote");
    assert_eq!(promoted.status, "promoted");
    assert_eq!(promoted.promoted_gap_id.as_deref(), Some(gap.gap_id.as_str()));
    assert_eq!(gap.layer, "webgl");
    assert!(gap.title.contains("[Veille Tech]"));

    let again = fixture
        .store
        .promote_tech_watch_to_gap(None, &inserted.watch_id);
    assert_eq!(again.expect_err("already promoted").code, "already_promoted");
    fixture.cleanup();
}

#[test]
fn tech_watch_status_validation_rejects_unknown_status() {
    let mut fixture = fixture();
    let payload = json!({
        "tag_name": "n7.1",
        "name": "FFmpeg 7.1",
        "html_url": "https://github.com/FFmpeg/FFmpeg/releases/tag/n7.1",
        "body": "- Faster HW decode"
    });
    let parsed = super::tech_watch::parse_github_release_json("FFmpeg/FFmpeg", &payload)
        .expect("parse release");
    let inserted = fixture
        .store
        .upsert_discovered_release(&parsed)
        .expect("insert")
        .expect("new row");
    let err = fixture
        .store
        .update_tech_watch_status(&inserted.watch_id, "unknown_status")
        .expect_err("invalid status");
    assert_eq!(err.code, "invalid_tech_watch_status");
    fixture.cleanup();
}
