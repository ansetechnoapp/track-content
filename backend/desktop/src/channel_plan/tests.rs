//! 12 tests hors-ligne du plan de chaîne, sur SQLite temporaire isolée.

use super::store::ChannelPlanStore;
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
    let root = std::env::temp_dir().join(format!("channel-plan-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp root");
    let store = ChannelPlanStore::from_path(&root).expect("channel plan store");
    Fixture { store, root }
}

fn create_item(store: &mut ChannelPlanStore, payload: Value) -> super::ChannelPlanItemRecord {
    store.upsert_item(None, &payload).expect("item created")
}

fn approve(store: &mut ChannelPlanStore, item_id: &str) {
    store
        .set_item_status(None, item_id, "approved", None)
        .expect("item approved");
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

fn launch(
    store: &mut ChannelPlanStore,
    item_id: &str,
    project_id: &'static str,
) -> super::LaunchItemReport {
    register_project(store, project_id);
    store
        .launch_item_with_creator(None, item_id, None, |_title| {
            Ok(json!({ "projectId": project_id, "folderId": format!("folder-{project_id}") }))
        })
        .expect("item launched")
}

fn simple_template(store: &mut ChannelPlanStore) {
    store
        .planner
        .forge
        .compile_template(
            None,
            Some(&json!({
                "mode": "custom",
                "title": "Gabarit plan chaîne",
                "steps": [
                    {
                        "stepKey": "project_brief_lock",
                        "phase": "ideation",
                        "title": "Verrouiller le brief",
                        "objective": "Figer la promesse.",
                        "requiresHumanGate": false
                    },
                    {
                        "stepKey": "hook_draft",
                        "phase": "script",
                        "title": "Rédiger l'accroche",
                        "objective": "Écrire l'accroche.",
                        "requiresHumanGate": false
                    },
                    {
                        "stepKey": "final_export_and_archive",
                        "phase": "delivery",
                        "title": "Export final",
                        "objective": "Exporter la vidéo.",
                        "requiresHumanGate": false
                    }
                ]
            })),
        )
        .expect("custom template");
}

fn finish_plan(store: &mut ChannelPlanStore, project_id: &str) {
    for _ in 0..60 {
        let packet = store
            .planner
            .next_mission(Some(project_id))
            .expect("mission");
        if packet.plan_status == "completed" {
            break;
        }
        let Some(step) = packet.step else {
            break;
        };
        store
            .planner
            .complete_step(
                project_id,
                &step.step_key,
                Some(&json!({ "summary": "Étape terminée", "agentId": "test" })),
            )
            .expect("step completed");
    }
}

#[test]
fn pillars_crud_cap_and_safe_delete_detaches_items() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    for index in 0..super::MAX_PILLARS_PER_CHANNEL {
        store
            .upsert_pillar(
                None,
                &json!({ "slug": format!("serie-{index}"), "title": format!("Série {index}") }),
            )
            .expect("pillar created");
    }
    let updated = store
        .upsert_pillar(None, &json!({ "slug": "serie-0", "title": "Série renommée" }))
        .expect("idempotent upsert");
    assert_eq!(updated.title, "Série renommée");
    let limit = store
        .upsert_pillar(None, &json!({ "slug": "serie-extra", "title": "Trop" }))
        .expect_err("cap enforced");
    assert_eq!(limit.code, "pillar_limit_reached");
    let item = create_item(store, json!({ "title": "Sujet", "pillarId": "serie-0" }));
    assert_eq!(item.pillar_id.as_deref(), Some(updated.pillar_id.as_str()));
    let deleted = store.delete_pillar(None, "serie-0").expect("pillar deleted");
    assert_eq!(deleted["detachedItems"], json!(1));
    let reloaded = store.get_item(None, &item.item_id).expect("item reloaded");
    assert!(reloaded.pillar_id.is_none());
    let channel_a = store.summary(None).expect("summary").channel_id;
    store
        .hub
        .create_channel(&json!({ "name": "Chaîne B" }), true)
        .expect("channel B");
    let shared = store
        .upsert_pillar(None, &json!({ "slug": "serie-1", "title": "Série B" }))
        .expect("same slug in another channel");
    assert_eq!(shared.slug, "serie-1");
    assert_ne!(shared.channel_id, channel_a);
    let pillars_a = store
        .list_pillars(Some(&channel_a), true)
        .expect("channel A pillars");
    assert_eq!(pillars_a.len(), super::MAX_PILLARS_PER_CHANNEL - 1);
    assert!(pillars_a.iter().any(|pillar| pillar.slug == "serie-1"));
    fixture.cleanup();
}

#[test]
fn items_crud_scoping_and_validation_guards() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    let item = create_item(
        store,
        json!({
            "title": "Sujet A",
            "angle": "Angle A",
            "sourceVideoIds": ["video-1", "video-1"]
        }),
    );
    assert_eq!(item.source_video_ids, vec!["video-1".to_owned()]);
    let forced = store
        .upsert_item(None, &json!({ "title": "Interdit", "status": "in_production" }))
        .expect_err("launch required");
    assert_eq!(forced.code, "invalid_status_transition");
    let pillar = store
        .upsert_pillar(None, &json!({ "slug": "serie-a", "title": "Série A" }))
        .expect("pillar");
    let updated = store
        .upsert_item(
            None,
            &json!({ "itemId": item.item_id, "title": "Sujet A modifié", "pillarId": "serie-a" }),
        )
        .expect("item updated");
    assert_eq!(updated.pillar_id.as_deref(), Some(pillar.pillar_id.as_str()));
    assert_eq!(updated.title, "Sujet A modifié");
    assert_eq!(updated.angle, "Angle A");
    assert_eq!(updated.source_video_ids, vec!["video-1".to_owned()]);
    let publish_guard = store
        .upsert_item(
            None,
            &json!({ "itemId": item.item_id, "title": "Sujet A modifié", "status": "published" }),
        )
        .expect_err("project required");
    assert_eq!(publish_guard.code, "project_required_for_publish");
    let bad_date = store
        .upsert_item(
            None,
            &json!({ "itemId": item.item_id, "title": "Sujet A modifié", "plannedPublishDate": "2026-13-40" }),
        )
        .expect_err("impossible date");
    assert_eq!(bad_date.code, "invalid_payload");
    let channel_b = store
        .hub
        .create_channel(&json!({ "name": "Chaîne B" }), true)
        .expect("channel B");
    assert!(!channel_b.channel_id.is_empty());
    let leaked = store.get_item(None, &item.item_id).expect_err("isolated");
    assert_eq!(leaked.code, "item_not_found");
    fixture.cleanup();
}

#[test]
fn items_status_transitions_and_delete_guard_for_in_production() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    let item = create_item(store, json!({ "title": "Sujet statut" }));
    let launch_guard = store
        .set_item_status(None, &item.item_id, "in_production", None)
        .expect_err("launch required");
    assert_eq!(launch_guard.code, "use_launch_required");
    let publish_guard = store
        .set_item_status(None, &item.item_id, "ready_to_publish", None)
        .expect_err("project required");
    assert_eq!(publish_guard.code, "project_required_for_publish");
    approve(store, &item.item_id);
    store
        .database
        .connection
        .execute(
            "UPDATE channel_plan_items SET status='in_production', linked_project_id='projet-x'
             WHERE item_id=?1",
            [&item.item_id],
        )
        .expect("forced production fixture");
    let guard = store
        .delete_item(None, &item.item_id)
        .expect_err("production protected");
    assert_eq!(guard.code, "item_in_production");
    fixture.cleanup();
}

#[test]
fn reorder_items_updates_priorities_atomically_and_rejects_foreign_ids() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    let first = create_item(store, json!({ "title": "Sujet 1" }));
    let second = create_item(store, json!({ "title": "Sujet 2" }));
    let third = create_item(store, json!({ "title": "Sujet 3" }));
    let ordered = store
        .reorder_items(
            None,
            &json!({ "itemIds": [third.item_id, first.item_id, second.item_id] }),
        )
        .expect("reorder");
    let ids: Vec<&str> = ordered.iter().map(|item| item.item_id.as_str()).collect();
    assert_eq!(ids, vec![third.item_id.as_str(), first.item_id.as_str(), second.item_id.as_str()]);
    assert_eq!(ordered[0].priority, 100);
    assert_eq!(ordered[2].priority, 98);
    let channel_a = store.summary(None).expect("summary").channel_id;
    store
        .hub
        .create_channel(&json!({ "name": "Chaîne B" }), true)
        .expect("channel B");
    let foreign = create_item(store, json!({ "title": "Étranger" }));
    store.hub.activate_channel(&channel_a).expect("channel A");
    let error = store
        .reorder_items(
            None,
            &json!({ "itemIds": [first.item_id, foreign.item_id] }),
        )
        .expect_err("foreign id rejected");
    assert_eq!(error.code, "item_not_found");
    let unchanged = store.get_item(None, &first.item_id).expect("item");
    assert_eq!(unchanged.priority, 99);
    fixture.cleanup();
}

#[test]
fn create_item_from_video_imports_outlier_and_patterns_into_topic_seed() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    let video = store
        .creators
        .add_video_by_url(
            None,
            "https://youtu.be/video000001",
            "inbox",
            Some("Vidéo étalon"),
            Some("Créateur suivi"),
        )
        .expect("video");
    store
        .creators
        .add_pattern(
            None,
            &video.video_id,
            &json!({
                "start_sec": 0,
                "end_sec": 5,
                "category": "hook",
                "title": "Accroche rapide",
                "technique_notes": "Coupe sèche après deux secondes"
            }),
        )
        .expect("pattern");
    let item = store
        .create_item_from_video(None, &video.video_id, None)
        .expect("item from video");
    assert_eq!(item.source_video_ids, vec![video.video_id.clone()]);
    assert!((60..=3600).contains(&item.target_duration_sec));
    assert!(item.angle.contains("Outlier"));
    assert_eq!(item.project_skill_seed.rules_add.len(), 1);
    assert!(item.project_skill_seed.rules_add[0].contains("Coupe sèche"));
    fixture.cleanup();
}

#[test]
fn board_aggregates_pillars_status_counts_and_open_capability_gaps() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    store
        .upsert_pillar(None, &json!({ "slug": "serie-board", "title": "Série board" }))
        .expect("pillar");
    store
        .capability_lab
        .create_gap(
            None,
            &json!({
                "title": "Écart de rendu",
                "layer": "rust",
                "severity": "high",
                "symptom": "Rendu incomplet",
                "proposed_solution": "Ajouter la capacité"
            }),
        )
        .expect("gap");
    let item = create_item(store, json!({ "title": "Sujet prêt" }));
    approve(store, &item.item_id);
    let board = store.board(None, None, None).expect("board");
    assert_eq!(board.summary.open_gaps_count, 1);
    assert_eq!(board.open_gaps.len(), 1);
    assert_eq!(board.pillars.len(), 1);
    assert_eq!(
        board.summary.next_ready_item.as_ref().map(|item| item.item_id.as_str()),
        Some(item.item_id.as_str())
    );
    fixture.cleanup();
}

#[test]
fn launch_item_enforces_approval_and_prevents_double_launch() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    let idea = create_item(store, json!({ "title": "Sujet idée" }));
    let not_approved = store
        .launch_item_with_creator(None, &idea.item_id, None, |_| Ok(json!({})))
        .expect_err("approval required");
    assert_eq!(not_approved.code, "item_not_approved");
    store
        .set_item_status(None, &idea.item_id, "dropped", None)
        .expect("dropped");
    let dropped = store
        .launch_item_with_creator(None, &idea.item_id, Some(&json!({ "force": true })), |_| {
            Ok(json!({}))
        })
        .expect_err("dropped rejected");
    assert_eq!(dropped.code, "item_dropped");
    let approved = create_item(store, json!({ "title": "Sujet approuvé" }));
    approve(store, &approved.item_id);
    let report = launch(store, &approved.item_id, "projet-7");
    assert_eq!(report.project_id, "projet-7");
    let second = store
        .launch_item_with_creator(None, &approved.item_id, None, |_| Ok(json!({})))
        .expect_err("double launch rejected");
    assert_eq!(second.code, "item_already_launched");
    let (extracted, body) = super::extract_channel_id(&json!({ "channelId": "c1", "force": true }))
        .expect("channelId extracted");
    assert_eq!(extracted.as_deref(), Some("c1"));
    assert_eq!(body, json!({ "force": true }));
    let channel_a = store.summary(None).expect("summary").channel_id;
    let other = create_item(store, json!({ "title": "Sujet autre chaîne" }));
    approve(store, &other.item_id);
    store
        .hub
        .create_channel(&json!({ "name": "Chaîne B" }), true)
        .expect("channel B");
    let inactive = store
        .launch_item_with_creator(Some(&channel_a), &other.item_id, Some(&json!({ "force": true })), |_| {
            Ok(json!({}))
        })
        .expect_err("inactive channel rejected");
    assert_eq!(inactive.code, "channel_not_active");
    fixture.cleanup();
}

#[test]
fn launch_item_atomically_creates_plan_contextualizes_steps_and_seeds_topic_skill() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    let item = create_item(
        store,
        json!({
            "title": "Sujet riche",
            "angle": "Angle éditorial",
            "hookSeed": "Accroche forte",
            "thumbnailConcept": "Miniature contrastée",
            "projectSkillSeed": { "rulesAdd": ["Règle de sujet"] }
        }),
    );
    approve(store, &item.item_id);
    let report = launch(store, &item.item_id, "projet-18");
    assert!(report.created_new_project);
    assert_eq!(report.folder_id.as_deref(), Some("folder-projet-18"));
    assert_eq!(report.step_count, 19);
    assert_eq!(report.plan.total_steps, 19);
    assert!(report.contextualized_steps.contains(&"project_brief_lock".to_owned()));
    assert!(report.contextualized_steps.contains(&"hook_draft".to_owned()));
    assert!(report.topic_seed_skill.is_some());
    let role: String = store
        .database
        .connection
        .query_row(
            "SELECT role FROM workspace_channel_projects WHERE project_id=?1",
            ["projet-18"],
            |row| row.get(0),
        )
        .expect("production binding");
    assert_eq!(role, "production");
    let packet = store
        .planner
        .next_mission(Some("projet-18"))
        .expect("mission");
    let bytes = serde_json::to_vec(&packet).expect("packet json");
    assert!(bytes.len() <= 6_000);
    assert!(String::from_utf8_lossy(&bytes).contains("topic-seed"));
    fixture.cleanup();
}

#[test]
fn completing_launched_plan_auto_marks_channel_plan_item_ready_to_publish() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    simple_template(store);
    let item = create_item(store, json!({ "title": "Sujet complet" }));
    approve(store, &item.item_id);
    let report = launch(store, &item.item_id, "projet-9");
    finish_plan(store, &report.project_id);
    let reloaded = store.get_item(None, &item.item_id).expect("item");
    assert_eq!(reloaded.status, "ready_to_publish");
    fixture.cleanup();
}

#[test]
fn reopening_completed_plan_reverts_item_to_in_production_then_ready_again() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    simple_template(store);
    let item = create_item(store, json!({ "title": "Sujet repris" }));
    approve(store, &item.item_id);
    let report = launch(store, &item.item_id, "projet-10");
    finish_plan(store, &report.project_id);
    store
        .planner
        .reopen_step(
            &report.project_id,
            "final_export_and_archive",
            &json!({ "reason": "Améliorer la fin", "agentId": "test" }),
        )
        .expect("reopened");
    let reopened = store.get_item(None, &item.item_id).expect("item");
    assert_eq!(reopened.status, "in_production");
    finish_plan(store, &report.project_id);
    let closed = store.get_item(None, &item.item_id).expect("item");
    assert_eq!(closed.status, "ready_to_publish");
    fixture.cleanup();
}

#[test]
fn pin_lock_and_cross_channel_isolation_guard_all_mutations() {
    let mut fixture = fixture();
    let store = &mut fixture.store;
    store
        .hub
        .create_account(
            &json!({ "handle": "verrou", "display_name": "Compte verrouillé", "pin": "1234" }),
            true,
        )
        .expect("account with pin");
    let channel_a = store.summary(None).expect("summary").channel_id;
    store
        .upsert_pillar(None, &json!({ "slug": "serie-lock", "title": "Série verrou" }))
        .expect("pillar");
    let item = create_item(store, json!({ "title": "Sujet verrou" }));
    store.hub.lock_account().expect("account locked");
    assert_eq!(
        store
            .upsert_pillar(None, &json!({ "slug": "serie-x", "title": "X" }))
            .expect_err("locked pillar")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .upsert_item(None, &json!({ "title": "X" }))
            .expect_err("locked item")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .reorder_items(None, &json!({ "itemIds": [item.item_id] }))
            .expect_err("locked reorder")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .launch_item_with_creator(None, &item.item_id, Some(&json!({ "force": true })), |_| {
                Ok(json!({}))
            })
            .expect_err("locked launch")
            .code,
        "account_locked"
    );
    store.hub.unlock_account(Some("1234")).expect("unlocked");
    store
        .hub
        .create_channel(&json!({ "name": "Chaîne isolée" }), true)
        .expect("other channel");
    let leaked = store
        .get_item(None, &item.item_id)
        .expect_err("cross channel hidden");
    assert_eq!(leaked.code, "item_not_found");
    let other = store.list_pillars(None, true).expect("channel B pillars");
    assert!(other.is_empty());
    let original = store
        .list_pillars(Some(&channel_a), true)
        .expect("channel A pillars");
    assert_eq!(original.len(), 1);
    fixture.cleanup();
}

#[test]
fn r2_v1_schemas_validate_real_and_reject_invalid_payloads() {
    fn validator(content: &str) -> jsonschema::Validator {
        let schema: Value = serde_json::from_str(content).expect("schema json");
        jsonschema::validator_for(&schema).expect("schema compiles")
    }
    let pillar = validator(include_str!(
        "../../schemas/channel-plan-pillar-request.v1.schema.json"
    ));
    assert!(pillar.is_valid(&json!({ "slug": "serie-a", "title": "Série A" })));
    assert!(!pillar.is_valid(&json!({ "slug": "A", "title": "Série A" })));
    assert!(!pillar.is_valid(&json!({ "slug": "serie-a" })));
    let item = validator(include_str!(
        "../../schemas/channel-plan-item-request.v1.schema.json"
    ));
    assert!(item.is_valid(&json!({
        "title": "Sujet",
        "status": "approved",
        "projectSkillSeed": {
            "rulesAdd": ["Règle"],
            "autoChecksOverride": [
                { "kind": "non_empty_artifact", "operator": "exists", "value": true, "label": "Artefact" }
            ]
        }
    })));
    assert!(!item.is_valid(&json!({ "title": "Sujet", "status": "invalide" })));
    assert!(!item.is_valid(&json!({ "angle": "Sans titre" })));
    let reorder = validator(include_str!(
        "../../schemas/channel-plan-reorder-request.v1.schema.json"
    ));
    assert!(reorder.is_valid(&json!({ "itemIds": ["a", "b"] })));
    assert!(!reorder.is_valid(&json!({ "itemIds": [] })));
    assert!(!reorder.is_valid(&json!({ "itemIds": ["a", "a"] })));
    let launch = validator(include_str!(
        "../../schemas/channel-plan-launch-request.v1.schema.json"
    ));
    assert!(launch.is_valid(&json!({ "force": true, "maxAttemptsPerStep": 2 })));
    assert!(launch.is_valid(&json!({})));
    assert!(!launch.is_valid(&json!({ "maxAttemptsPerStep": 0 })));
    assert!(!launch.is_valid(&json!({ "projectId": 3 })));
}

#[test]
fn monetization_plan_guards_hook_slot_and_seeds_launch_only_when_enabled() {
    let _root = std::env::temp_dir().join(format!("qrm_cp_mon_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&_root);
    std::fs::create_dir_all(&_root).unwrap();
    let mut store = ChannelPlanStore::from_path(&_root).unwrap();
    let bad = store.upsert_item(
        None,
        &json!({
            "title": "Bad Slot",
            "monetizationPlan": {
                "mode": "adsense_plus_affiliate",
                "offerName": "ProtonVPN",
                "targetSlotSec": 30
            }
        }),
    );
    assert!(bad.is_err());

    let adsense = store
        .upsert_item(
            None,
            &json!({
                "title": "AdSense Only",
                "status": "approved"
            }),
        )
        .unwrap();
    let rep_adsense = launch(&mut store, &adsense.item_id, "proj-adsense-only");
    assert!(rep_adsense.topic_seed_skill.is_none());

    let aff = store
        .upsert_item(
            None,
            &json!({
                "title": "Affiliate Video",
                "status": "approved",
                "monetizationPlan": {
                    "mode": "adsense_plus_affiliate",
                    "offerName": "ProtonVPN",
                    "targetSlotSec": 90
                }
            }),
        )
        .unwrap();
    let rep_aff = launch(&mut store, &aff.item_id, "proj-aff-90");
    let seed = rep_aff.topic_seed_skill.expect("topic_seed_skill");
    assert!(seed
        .rules_add
        .iter()
        .any(|r| r.contains("organic_affiliate_sponsor_slot")));
    assert!(seed
        .allowed_commands_add
        .iter()
        .any(|c| c == "editing-studio skills show workflow_delivery organic_affiliate_sponsor_slot"));
    let _ = std::fs::remove_dir_all(&_root);
}

#[test]
fn a_short_channel_plans_and_monetizes_videos_under_ninety_seconds() {
    let mut fx = fixture();
    let channel_id = fx
        .store
        .hub
        .create_channel(&json!({ "name": "Courte", "platform": "tiktok" }), true)
        .expect("tiktok channel")
        .channel_id;
    let inherited = create_item(&mut fx.store, json!({ "title": "Durée de la chaîne" }));
    assert_eq!(inherited.channel_id, channel_id);
    assert_eq!(inherited.target_duration_sec, 60);

    let shortest = create_item(&mut fx.store, json!({ "title": "Minimum", "targetDurationSec": 10 }));
    assert_eq!(shortest.target_duration_sec, 10);
    let too_short = json!({ "title": "Trop courte", "targetDurationSec": 9 });
    assert!(fx.store.upsert_item(None, &too_short).is_err());

    let sponsored = |slot: u32, duration: u32| {
        json!({
            "title": format!("Offre à {slot} s sur {duration} s"),
            "targetDurationSec": duration,
            "status": "approved",
            "monetizationPlan": {
                "mode": "adsense_plus_affiliate",
                "offerName": "Offre",
                "targetSlotSec": slot,
            },
        })
    };
    let accepted = create_item(&mut fx.store, sponsored(20, 45));
    for (slot, duration) in [(4, 45), (45, 45), (44, 90)] {
        let refused = fx.store.upsert_item(None, &sponsored(slot, duration));
        assert!(refused.is_err(), "{slot} s sur {duration} s doit être refusé");
    }

    let report = launch(&mut fx.store, &accepted.item_id, "proj-short-offer");
    let rules = report.topic_seed_skill.expect("topic seed").rules_add;
    assert!(
        rules.iter().any(|rule| rule.contains("t >= 20 s") && rule.contains("0-3 s")),
        "{rules:?}"
    );
    fx.cleanup();
}

#[test]
fn the_slot_given_to_the_edit_always_fits_the_current_duration() {
    let plan = |slot| super::MonetizationPlan {
        mode: "adsense_plus_sponsor".to_owned(),
        target_slot_sec: slot,
        ..Default::default()
    };
    assert_eq!(plan(None).slot_guidance(600).0, 60);
    assert_eq!(plan(Some(20)).slot_guidance(600).0, 45, "sujet rallongé après la saisie");
    assert_eq!(plan(None).slot_guidance(30).0, 15);
    assert_eq!(plan(Some(60)).slot_guidance(30).0, 29, "sujet raccourci après la saisie");
    assert_eq!(plan(None).slot_guidance(10).0, 5);
}

#[test]
fn launch_rotates_style_variations_without_repeat_and_seeds_topic_skill() {
    let root = std::env::temp_dir().join(format!(
        "vd2_cp_rot_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut store = ChannelPlanStore::from_path(&root).unwrap();
    store
        .planner
        .forge
        .save_style(
            None,
            &json!({
                "title": "Style Edu Dev",
                "status": "draft",
                "allowSingleCreator": true,
                "domainArchetype": "education_tutorial",
                "styleVariations": [
                    { "variationId": "clean-code", "title": "Code clair", "preferredFormatIds": ["code_terminal_walkthrough"] },
                    { "variationId": "whiteboard-lab", "title": "Tableau blanc", "preferredFormatIds": ["whiteboard_sketch_draw"] },
                    { "variationId": "terminal-deep-dive", "title": "Terminal profond", "preferredFormatIds": ["screencast_ui_zoom"] }
                ]
            }),
        )
        .expect("save edu style");

    let item1 = store
        .upsert_item(
            None,
            &json!({ "title": "Episode 1", "status": "approved" }),
        )
        .expect("item1");
    let item2 = store
        .upsert_item(
            None,
            &json!({ "title": "Episode 2", "status": "approved" }),
        )
        .expect("item2");
    let item3 = store
        .upsert_item(
            None,
            &json!({
                "title": "Episode 3",
                "status": "approved",
                "styleVariationId": "terminal-deep-dive"
            }),
        )
        .expect("item3");

    let rep1 = launch(&mut store, &item1.item_id, "proj-var-1");
    assert_eq!(rep1.item.style_variation_id, "clean-code");
    let seed1 = rep1.topic_seed_skill.expect("seed1");
    assert_eq!(
        seed1.parameters_override["domainArchetype"],
        json!("education_tutorial")
    );
    assert_eq!(seed1.parameters_override["styleVariationId"], json!("clean-code"));
    assert!(seed1.allowed_commands_add.iter().any(|c| {
        c == "editing-studio visual-formats recommend --intent <intent> --domain education_tutorial"
    }));

    std::thread::sleep(std::time::Duration::from_millis(5));
    let rep2 = launch(&mut store, &item2.item_id, "proj-var-2");
    assert_eq!(rep2.item.style_variation_id, "whiteboard-lab");
    let next_bytes = serde_json::to_vec(&store.planner.next_mission(Some("proj-var-2")).unwrap())
        .unwrap()
        .len();
    assert!(next_bytes <= 6_000, "next_mission exceeded 6000 B: {next_bytes}");

    let rep3 = launch(&mut store, &item3.item_id, "proj-var-3");
    assert_eq!(rep3.item.style_variation_id, "terminal-deep-dive");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_published_link_is_kept_without_a_made_up_date_and_removed_whole() {
    let mut fx = fixture();
    let item = create_item(
        &mut fx.store,
        json!({ "title": "Publiée", "publishedUrl": "https://youtu.be/video000001" }),
    );
    assert_eq!(item.published_external_id.as_deref(), Some("video000001"));
    assert_eq!(
        item.published_url.as_deref(),
        Some("https://www.youtube.com/watch?v=video000001")
    );
    assert_eq!(item.published_at_ms, None, "coller un lien ne date pas la publication");

    let mut edit = |fields: Value| {
        let mut payload = json!({ "itemId": item.item_id, "title": "Publiée" });
        payload.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        create_item(&mut fx.store, payload)
    };
    assert_eq!(edit(json!({ "publishedAtMs": 1_700_000_000_000_i64 })).published_at_ms, Some(1_700_000_000_000));
    let kept = edit(json!({ "notes": "Relue" }));
    assert_eq!(kept.published_external_id.as_deref(), Some("video000001"));
    assert_eq!(kept.published_at_ms, Some(1_700_000_000_000));
    let replaced = edit(json!({ "publishedUrl": "https://youtu.be/video000002" }));
    assert_eq!(replaced.published_at_ms, None, "la date appartenait à l’autre vidéo");

    let duplicate = json!({ "title": "Doublon", "publishedExternalId": "video000002" });
    let error = fx.store.upsert_item(None, &duplicate).expect_err("one topic per video");
    assert_eq!(error.code, "published_video_already_linked");

    let removed = create_item(
        &mut fx.store,
        json!({ "itemId": item.item_id, "title": "Publiée", "publishedExternalId": "" }),
    );
    assert_eq!(
        (removed.published_external_id, removed.published_url, removed.published_at_ms),
        (None, None, None)
    );
    fx.cleanup();
}

#[test]
fn a_topic_without_style_takes_the_one_of_its_pillar_at_launch() {
    let mut fx = fixture();
    fx.store
        .planner
        .forge
        .save_style(
            None,
            &json!({
                "title": "Deux styles",
                "status": "draft",
                "allowSingleCreator": true,
                "styleVariations": [
                    { "variationId": "clean-code", "title": "Code clair" },
                    { "variationId": "whiteboard-lab", "title": "Tableau blanc" }
                ]
            }),
        )
        .expect("style");
    let pillar = |style: Option<&str>| {
        let mut payload = json!({ "slug": "tests", "title": "Tests" });
        if let Some(style) = style {
            payload["defaultStyleVariationId"] = json!(style);
        }
        payload
    };
    fx.store.upsert_pillar(None, &pillar(Some("whiteboard-lab"))).expect("pillar");
    let saved = fx.store.upsert_pillar(None, &pillar(None)).expect("edit without the field");
    assert_eq!(saved.default_style_variation_id, "whiteboard-lab");

    let item = create_item(
        &mut fx.store,
        json!({ "title": "Hérite", "pillarId": saved.pillar_id, "status": "approved" }),
    );
    assert_eq!(item.style_variation_id, "", "le sujet hérite, il ne copie pas");
    let report = launch(&mut fx.store, &item.item_id, "proj-inherited-style");
    assert_eq!(report.item.style_variation_id, "whiteboard-lab");

    let cleared = fx.store.upsert_pillar(None, &pillar(Some(""))).expect("clear");
    assert_eq!(cleared.default_style_variation_id, "");
    fx.cleanup();
}

#[test]
fn a_pillar_losing_its_audience_reaches_the_summary_and_the_board() {
    use crate::channel_analytics::{
        AnalyticsPlatform, DriftStatus, VideoAnalyticsSnapshot, store::ChannelAnalyticsStore,
    };
    let mut fx = fixture();
    let analytics = ChannelAnalyticsStore::open_at(&fx.root).expect("analytics store");
    let pillar = |slug: &str| json!({ "slug": slug, "title": format!("Pilier {slug}") });
    let weak = fx.store.upsert_pillar(None, &pillar("faible")).expect("weak pillar");
    fx.store.upsert_pillar(None, &pillar("neuf")).expect("new pillar");
    assert!(fx.store.summary(None).expect("summary").pillar_alerts.is_empty());

    for index in 1..=3 {
        let id = format!("video00000{index}");
        let item = create_item(
            &mut fx.store,
            json!({ "title": id, "pillarId": weak.pillar_id, "publishedExternalId": id }),
        );
        let mut snapshot = VideoAnalyticsSnapshot::unknown(
            &item.account_id,
            &item.channel_id,
            AnalyticsPlatform::Youtube,
            id.clone(),
        );
        snapshot.published_at_ms = Some(super::now_ms() - 10 * 86_400_000);
        snapshot.views = Some(5_000);
        snapshot.subscribers_gained = Some(5);
        analytics.upsert_video_snapshot(&snapshot).expect("measures");
    }
    let board = fx.store.board(None, None, None).expect("board");
    assert_eq!(board.pillar_drifts.len(), 2, "un avis par pilier");
    let alerts = board.summary.pillar_alerts;
    assert_eq!(alerts.len(), 1, "seul le pilier à revoir est signalé");
    assert_eq!((alerts[0].title.as_str(), alerts[0].status), ("Pilier faible", DriftStatus::Warning));
    fx.cleanup();
}

#[test]
fn a_tiktok_reference_becomes_a_topic_without_borrowed_numbers() {
    let mut fx = fixture();
    let radar = &fx.store.creators;
    let link = crate::creators_radar::tiktok_oembed::parse_video_url(
        "https://www.tiktok.com/@benchlab/video/7345678901234567890",
    )
    .expect("link");
    let context = radar.active_context(None).expect("niche");
    let video = radar
        .save_tiktok_pin(&context, &link, "to_study", Some("Test 30 s"), &Default::default())
        .expect("pin");
    let item = fx.store.create_item_from_video(None, &video.video_id, None).expect("topic");
    assert!(item.angle.starts_with("Référence TikTok : https://www.tiktok.com/@benchlab/"));
    let plain = create_item(&mut fx.store, json!({ "title": "Durée de la chaîne" }));
    assert_eq!(item.target_duration_sec, plain.target_duration_sec);
    fx.cleanup();
}

#[test]
fn item_upsert_persists_style_variation_id_and_rejects_values_over_64_chars() {
    let mut fixture = fixture();
    let created = fixture
        .store
        .upsert_item(
            None,
            &json!({
                "title": "Sujet avec variation",
                "styleVariationId": "  clean-code  "
            }),
        )
        .expect("item with style variation");
    assert_eq!(created.style_variation_id, "clean-code");

    let reloaded = fixture
        .store
        .get_item(None, &created.item_id)
        .expect("item reloaded");
    assert_eq!(reloaded.style_variation_id, "clean-code");

    let preserved = fixture
        .store
        .upsert_item(
            None,
            &json!({ "itemId": created.item_id, "title": created.title }),
        )
        .expect("item updated without replacing variation");
    assert_eq!(preserved.style_variation_id, "clean-code");

    let error = fixture
        .store
        .upsert_item(
            None,
            &json!({
                "title": "Variation trop longue",
                "styleVariationId": "x".repeat(65)
            }),
        )
        .expect_err("overlong style variation rejected");
    assert_eq!(
        error.message,
        "styleVariationId accepte 64 caractères maximum."
    );
    fixture.cleanup();
}
