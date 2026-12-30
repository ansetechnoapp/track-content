//! Tests hors-ligne de la Forge de niche sur bases SQLite temporaires isolées.

use super::store::NicheForgeStore;
use rusqlite::params;
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

fn isolated() -> (NicheForgeStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("niche-forge-{}", Uuid::new_v4()));
    let store = NicheForgeStore::from_path(&root).expect("isolated forge store opens");
    (store, root)
}

fn uc(letter: &str) -> String {
    format!("UC{}", letter.repeat(22))
}

fn channel_url(letter: &str) -> String {
    format!("https://www.youtube.com/channel/{}", uc(letter))
}

fn import_two_creators(store: &mut NicheForgeStore) -> Vec<String> {
    let report = store
        .import_channels_batch(None, &json!({ "urls": [channel_url("a"), channel_url("b")] }))
        .expect("two creators imported");
    assert_eq!(report.added_count, 2);
    report.items.iter().filter_map(|item| item.creator_id.clone()).collect()
}

fn insert_video(store: &NicheForgeStore, creator_id: &str, id: &str, short: bool, views: i64, ratio: f64) {
    let context = store.active_context(None).expect("context");
    store
        .database
        .connection
        .execute(
            "INSERT INTO radar_videos (video_id,account_id,channel_id,creator_id,youtube_video_id,
                creator_title,title,description,thumbnail_url,video_url,published_at_ms,duration_sec,
                is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,
                source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,created_at_ms,
                updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,'C',?6,'','','',1000,?7,?8,?9,0,0,?10,0,'rss','inbox',0,'','[]',1,1,1)",
            params![
                id, context.account_id, context.channel_id, creator_id, id,
                format!("Vidéo {id}"), if short { 30 } else { 600 }, short, views, ratio
            ],
        )
        .expect("video inserted");
}

fn style_payload(creators: usize, status: &str) -> Value {
    let sources: Vec<Value> = (0..creators)
        .map(|index| json!({
            "creatorId": format!("cr_{index}"),
            "creatorTitle": format!("Créateur {index}"),
            "adoptedStrengths": ["Accroche courte"]
        }))
        .collect();
    json!({
        "title": "Style archive noir",
        "status": status,
        "editorialIdentity": "Archives et mystères",
        "sourceCreators": sources,
        "pacingRules": { "maxStaticSpanSec": 3.0, "targetCutIntervalSec": 2.5 },
        "audioSignature": { "targetLufs": -15.0 },
        "visualGrammar": { "defaultWorldId": "noir-archive" },
        "avoidRules": ["Pas de clone"]
    })
}

fn skill_payload(slug: &str, phase: &str, priority: i64) -> Value {
    json!({
        "slug": slug, "phase": phase, "title": "Skill", "objective": "Objectif",
        "rules": ["Règle impérative"], "priority": priority,
        "autoChecks": [{ "kind": "min_word_count", "operator": "gte", "value": 100, "label": "100 mots" }]
    })
}

#[test]
fn batch_import_parses_raw_text_deduplicates_skips_existing_and_reports_invalid_urls() {
    let (mut store, _root) = isolated();
    let raw = format!(
        "# commentaire ignoré\n{}\n{}, {}\nhttps://example.com/pas-youtube",
        channel_url("a"), uc("b"), channel_url("a")
    );
    let payload = json!({ "rawText": raw, "notes": "Niche test" });
    let first = store.import_channels_batch(None, &payload).expect("first import");
    assert_eq!((first.total_submitted, first.added_count, first.existing_count, first.failed_count), (3, 2, 0, 1));
    let failed = first.items.iter().find(|item| item.status == "failed").expect("failed item");
    assert!(failed.error.is_some());
    let second = store.import_channels_batch(None, &payload).expect("second import");
    assert_eq!((second.added_count, second.existing_count, second.failed_count), (0, 2, 1));
    assert!(store.import_channels_batch(None, &json!({ "rawText": "# rien" })).is_err());
}

#[test]
fn study_pack_aggregates_multi_creator_videos_and_patterns_for_active_niche() {
    let (mut store, _root) = isolated();
    let single = store.study_pack(None, 8, None, false).expect("empty pack");
    assert!(!single.ready_for_multi_creator_synthesis);
    let ids = import_two_creators(&mut store);
    insert_video(&store, &ids[0], "vid_low", false, 100, 1.0);
    insert_video(&store, &ids[0], "vid_top", false, 50, 3.0);
    insert_video(&store, &ids[0], "vid_short", true, 9999, 9.0);
    insert_video(&store, &ids[1], "vid_other", false, 70, 2.0);
    store
        .creators
        .add_pattern(None, "vid_top", &json!({ "start_sec": 0, "end_sec": 5, "category": "hook", "title": "Accroche" }))
        .expect("pattern added");
    let pack = store.study_pack(None, 1, Some(0), false).expect("pack");
    assert!(pack.ready_for_multi_creator_synthesis);
    assert_eq!((pack.creator_count, pack.creators_with_videos_count, pack.studied_pattern_count), (2, 2, 1));
    let first = pack.creators.iter().find(|bundle| bundle.creator.creator_id == ids[0]).expect("bundle");
    assert_eq!(first.top_videos.len(), 1);
    assert_eq!(first.top_videos[0].video_id, "vid_top");
    assert_eq!(first.patterns.len(), 1);
    assert!(store.study_pack(None, 26, None, false).is_err());
}

#[test]
fn style_profile_enforces_multi_creator_rule_for_ready_status_and_versions_updates() {
    let (mut store, _root) = isolated();
    let error = store.save_style(None, &style_payload(1, "ready")).expect_err("single creator rejected");
    assert_eq!(error.code, "multi_creator_required");
    let mut allowed = style_payload(1, "ready");
    allowed["allowSingleCreator"] = json!(true);
    assert!(store.save_style(None, &allowed).is_ok());
    let (mut store, _root) = isolated();
    let first = store.save_style(None, &style_payload(2, "ready")).expect("two creators accepted");
    assert_eq!(first.version, 1);
    let mut update = style_payload(2, "needs_refresh");
    update["title"] = json!("Style v2");
    let second = store.save_style(None, &update).expect("update");
    assert_eq!((second.version, second.profile_id.as_str()), (2, first.profile_id.as_str()));
    assert_eq!(second.created_at_ms, first.created_at_ms);
    assert_eq!(second.pacing_rules.max_static_span_sec, 3.0);
    assert!(store.save_style(None, &json!({ "title": "x", "pacingRules": { "maxSilenceMs": 10 } })).is_err());
    assert!(store.style_get(None).expect("get").is_some());
}

#[test]
fn niche_skills_upsert_list_filter_and_delete_preserve_isolation() {
    let (mut store, _root) = isolated();
    let script = store.upsert_skill(None, &skill_payload("Hook-Rules", "script", 80)).expect("script skill");
    assert_eq!(script.slug, "hook-rules");
    store.upsert_skill(None, &skill_payload("assembly-cuts", "assembly", 40)).expect("assembly skill");
    let mut disabled = skill_payload("old-assembly", "assembly", 10);
    disabled["enabled"] = json!(false);
    store.upsert_skill(None, &disabled).expect("disabled skill");
    assert_eq!(store.skills_list(None, None, false).expect("all").len(), 3);
    assert_eq!(store.skills_list(None, Some("assembly"), false).expect("phase").len(), 2);
    assert_eq!(store.skills_list(None, Some("assembly"), true).expect("enabled").len(), 1);
    let again = store.upsert_skill(None, &skill_payload("hook-rules", "script", 90)).expect("idempotent");
    assert_eq!((again.skill_id.as_str(), again.created_at_ms, again.priority), (script.skill_id.as_str(), script.created_at_ms, 90));
    assert_eq!(store.skills_list(None, None, false).expect("count").len(), 3);
    store.delete_skill(&script.skill_id).expect("deleted");
    assert_eq!(store.delete_skill(&script.skill_id).expect_err("gone").code, "skill_not_found");
    assert_eq!(store.skills_list(None, None, false).expect("remaining").len(), 2);
}

#[test]
fn niche_skills_reject_invalid_phase_check_kind_or_overlong_rules() {
    let (mut store, _root) = isolated();
    let mut bad = skill_payload("bad-phase", "montage", 50);
    assert!(store.upsert_skill(None, &bad).is_err());
    bad = skill_payload("bad-check", "script", 50);
    bad["autoChecks"][0]["kind"] = json!("inconnu");
    assert!(store.upsert_skill(None, &bad).is_err());
    bad = skill_payload("missing-check-value", "script", 50);
    bad["autoChecks"][0].as_object_mut().expect("check object").remove("value");
    assert!(store.upsert_skill(None, &bad).is_err());
    bad = skill_payload("too-many", "script", 50);
    bad["rules"] = json!(vec!["règle"; 13]);
    assert!(store.upsert_skill(None, &bad).is_err());
    bad = skill_payload("long-rule", "script", 50);
    bad["rules"] = json!(["x".repeat(241)]);
    assert!(store.upsert_skill(None, &bad).is_err());
    bad = skill_payload("x", "script", 50);
    assert!(store.upsert_skill(None, &bad).is_err());
    bad = skill_payload("bad-priority", "script", 101);
    assert!(store.upsert_skill(None, &bad).is_err());
    assert!(store.skills_list(None, None, false).expect("none persisted").is_empty());
}

#[test]
fn template_auto_compile_generates_19_ordered_steps_bound_to_niche_skills_and_style_thresholds() {
    let (mut store, _root) = isolated();
    store.save_style(None, &style_payload(2, "ready")).expect("style");
    store.upsert_skill(None, &skill_payload("hook_draft", "script", 70)).expect("slug skill");
    store.upsert_skill(None, &skill_payload("assembly-cuts", "assembly", 60)).expect("phase skill");
    let template = store.compile_template(None, None).expect("compiled");
    assert_eq!((template.steps.len(), template.version, template.compiled_from_profile_version), (19, 1, 1));
    for (index, step) in template.steps.iter().enumerate() {
        assert_eq!(step.order_index as usize, index + 1);
    }
    let phases: Vec<&str> = template.steps.iter().map(|step| step.phase.as_str()).collect();
    assert_eq!(phases.first(), Some(&"ideation"));
    assert_eq!(phases.last(), Some(&"delivery"));
    let step = |key: &str| template.steps.iter().find(|step| step.step_key == key).expect("step");
    let visual_shot_list = step("visual_shot_list");
    assert!(
        visual_shot_list.allowed_commands.iter().any(|command| {
            command == "editing-studio skills show visual_research visual_production_director"
        })
    );
    assert!(
        visual_shot_list
            .allowed_commands
            .iter()
            .any(|command| command.starts_with("editing-studio visual-formats recommend "))
    );
    assert_eq!(step("hook_draft").skill_slug.as_deref(), Some("hook_draft"));
    assert_eq!(step("script_full_draft").skill_slug.as_deref(), Some("hook_draft"));
    assert_eq!(step("timeline_rough_cut").skill_slug.as_deref(), Some("assembly-cuts"));
    assert!(step("idea_angle_selection").requires_human_gate);
    assert_eq!(step("final_export_and_archive").decision_kind.as_deref(), Some("unlock_gate"));
    let gate_a = step("visual_shot_list").auto_checks.iter().find(|c| c.kind == "storyboard_intention_ready").expect("gate_a");
    assert_eq!(gate_a.value, json!(true));
    let gate_b = step("visual_coverage_check").auto_checks.iter().find(|c| c.kind == "storyboard_illustrated_audited").expect("gate_b");
    assert_eq!(gate_b.value, json!(true));
    let span = step("timeline_rough_cut").auto_checks.iter().find(|c| c.kind == "max_static_span_sec").expect("span");
    assert_eq!(span.value, json!(3.0));
    let lufs = step("audio_lufs_mix").auto_checks.iter().find(|c| c.kind == "target_lufs_range").expect("lufs");
    assert_eq!(lufs.value, json!([-16.5, -13.5]));
    let world = step("stage_25d_and_motion_pass").auto_checks.iter().find(|c| c.kind == "has_world_applied").expect("world");
    assert_eq!(world.value, json!("noir-archive"));
    assert_eq!(store.template_get(None).expect("get").expect("stored").steps.len(), 19);
}

#[test]
fn template_custom_compile_validates_unique_step_keys_and_increments_version() {
    let (mut store, _root) = isolated();
    let step = |key: &str, phase: &str| json!({ "stepKey": key, "phase": phase, "title": key });
    let valid = json!({ "mode": "custom", "title": "Plan court", "steps": [
        step("one", "ideation"), step("two", "script"), step("three", "delivery") ] });
    let first = store.compile_template(None, Some(&valid)).expect("custom compiled");
    assert_eq!((first.version, first.steps.len(), first.title.as_str()), (1, 3, "Plan court"));
    let duplicate = json!({ "mode": "custom", "steps": [
        step("one", "ideation"), step("one", "script"), step("three", "delivery") ] });
    assert!(store.compile_template(None, Some(&duplicate)).is_err());
    let too_short = json!({ "mode": "custom", "steps": [step("one", "ideation")] });
    assert!(store.compile_template(None, Some(&too_short)).is_err());
    let second = store.compile_template(None, Some(&valid)).expect("recompiled");
    assert_eq!((second.version, second.template_id.as_str()), (2, first.template_id.as_str()));
    assert_eq!(store.compile_template(None, None).expect("auto").version, 3);
}

#[test]
fn sync_dna_projects_style_metrics_and_enabled_skills_into_workspace_channel_dna() {
    let (mut store, _root) = isolated();
    assert_eq!(store.sync_dna(None).expect_err("no style").code, "style_not_found");
    store.save_style(None, &style_payload(2, "ready")).expect("style");
    store.upsert_skill(None, &skill_payload("low", "audio", 10)).expect("low");
    store.upsert_skill(None, &skill_payload("high", "script", 90)).expect("high");
    let mut off = skill_payload("off", "audio", 100);
    off["enabled"] = json!(false);
    store.upsert_skill(None, &off).expect("disabled");
    let report = store.sync_dna(None).expect("synced");
    assert_eq!(report.synced_skill_slugs, vec!["high", "low"]);
    let dna = store.hub.bootstrap_summary().expect("summary").active_channel.dna;
    assert_eq!(dna.target_cut_interval_sec, 2.5);
    assert_eq!(dna.target_lufs, -15.0);
    assert_eq!(dna.default_world_id.as_deref(), Some("noir-archive"));
    assert_eq!(dna.avoid_rules, vec!["Pas de clone"]);
    assert_eq!(dna.preferred_skills, vec!["high", "low"]);
    assert_eq!(dna.editorial_promise, "Archives et mystères");
}

#[test]
fn niche_forge_data_is_strictly_isolated_per_channel_and_blocked_when_account_locked() {
    let (mut store, _root) = isolated();
    let first_channel = store.active_context(None).expect("first").channel_id;
    store.save_style(None, &style_payload(2, "ready")).expect("style A");
    store.upsert_skill(None, &skill_payload("only-a", "script", 50)).expect("skill A");
    store.compile_template(None, None).expect("template A");
    let second = store.hub.create_channel(&json!({ "name": "Finance", "slug": "finance" }), false).expect("niche B");
    assert!(store.style_get(Some(&second.channel_id)).expect("style B").is_none());
    assert!(store.skills_list(Some(&second.channel_id), None, false).expect("skills B").is_empty());
    assert!(store.template_get(Some(&second.channel_id)).expect("template B").is_none());
    assert_eq!(store.summary(Some(&second.channel_id)).expect("summary B").skill_count, 0);
    assert_eq!(store.summary(Some(&first_channel)).expect("summary A").skill_count, 1);
    assert_eq!(store.skills_list(Some("inconnue"), None, false).expect_err("foreign").code, "channel_not_found");
    store.hub
        .create_account(&json!({ "handle": "protected", "display_name": "Protégé", "pin": "1234" }), true)
        .expect("protected account");
    store.hub.lock_account().expect("locked");
    let locked = |code: &str| assert_eq!(code, "account_locked");
    locked(store.import_channels_batch(None, &json!({ "rawText": uc("c") })).expect_err("import").code);
    locked(store.save_style(None, &style_payload(2, "draft")).expect_err("style").code);
    locked(store.upsert_skill(None, &skill_payload("locked", "script", 50)).expect_err("skill").code);
    locked(store.delete_skill("skl_x").expect_err("delete").code);
    locked(store.compile_template(None, None).expect_err("template").code);
    locked(store.sync_dna(None).expect_err("dna").code);
}

#[test]
fn niche_forge_request_payloads_validate_against_all_four_v1_schemas() {
    let validator = |raw: &str| {
        let schema: Value = serde_json::from_str(raw).expect("schema parses");
        jsonschema::validator_for(&schema).expect("schema compiles")
    };
    let batch = validator(include_str!("../../schemas/niche-forge-channels-batch.v1.schema.json"));
    assert!(batch.is_valid(&json!({ "urls": [channel_url("a")], "syncAfter": true })));
    assert!(batch.is_valid(&json!({ "rawText": "@atelier" })));
    assert!(!batch.is_valid(&json!({ "notes": "sans entrée" })));
    assert!(!batch.is_valid(&json!({ "urls": ["x"], "inconnu": 1 })));
    let style = validator(include_str!("../../schemas/niche-forge-style-request.v1.schema.json"));
    assert!(style.is_valid(&style_payload(2, "ready")));
    assert!(!style.is_valid(&json!({ "status": "ready" })));
    assert!(!style.is_valid(&json!({ "title": "x", "audioSignature": { "sfxDensity": "extreme" } })));
    let skill = validator(include_str!("../../schemas/niche-forge-skill-request.v1.schema.json"));
    assert!(skill.is_valid(&skill_payload("hook-rules", "script", 50)));
    assert!(!skill.is_valid(&skill_payload("hook-rules", "montage", 50)));
    assert!(!skill.is_valid(&json!({
        "slug": "hook-rules", "phase": "script", "title": "Skill", "objective": "Objectif",
        "rules": ["Règle"], "autoChecks": [{ "kind": "min_word_count", "operator": "gte", "label": "100 mots" }]
    })));
    assert!(!skill.is_valid(&json!({ "slug": "ab", "phase": "script", "title": "t", "objective": "o", "rules": [] })));
    let template = validator(include_str!("../../schemas/niche-forge-template-request.v1.schema.json"));
    assert!(template.is_valid(&json!({ "mode": "auto" })));
    assert!(template.is_valid(&json!({ "mode": "custom", "steps": [
        { "stepKey": "one", "phase": "script", "title": "t" },
        { "stepKey": "two", "phase": "audio", "title": "t" },
        { "stepKey": "three", "phase": "delivery", "title": "t" } ] })));
    assert!(!template.is_valid(&json!({ "mode": "turbo" })));
}

#[test]
fn study_pack_excludes_stale_filters_old_videos_and_preserves_patterned_videos() {
    let (store, _root) = isolated();
    let now = crate::creators_radar::now_ms();
    let day = 86_400_000_i64;

    let c_active = store
        .creators
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000031", "title": "Active", "reference_tier": "local_leaders" }),
        )
        .expect("c_active");
    let c_stale = store
        .creators
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000032", "title": "Stale", "reference_tier": "us_vanguard" }),
        )
        .expect("c_stale");

    store.database.connection.execute(
        "UPDATE radar_creators SET freshness_status='fresh' WHERE creator_id=?1",
        rusqlite::params![c_active.creator_id],
    ).expect("u1");
    store.database.connection.execute(
        "UPDATE radar_creators SET freshness_status='stale' WHERE creator_id=?1",
        rusqlite::params![c_stale.creator_id],
    ).expect("u2");

    store.database.connection.execute(
        "INSERT INTO radar_videos
         (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,title,video_url,published_at_ms,duration_sec,is_short,view_count,source_kind,status,synced_at_ms,created_at_ms,updated_at_ms)
         VALUES('v_recent',?1,?2,?3,'yt_a1','Active','Recent','https://youtube.com/watch?v=yt_a1',?4,600,0,1000,'rss','inbox',?5,?5,?5),
               ('v_old_plain',?1,?2,?3,'yt_a2','Active','Old Plain','https://youtube.com/watch?v=yt_a2',?6,600,0,1000,'rss','inbox',?5,?5,?5),
               ('v_old_pat',?1,?2,?3,'yt_a3','Active','Old Patterned','https://youtube.com/watch?v=yt_a3',?6,600,0,1000,'rss','inbox',?5,?5,?5)",
        rusqlite::params![c_active.account_id, c_active.channel_id, c_active.creator_id, now - 10 * day, now, now - 300 * day],
    ).expect("insert videos");
    store
        .creators
        .add_pattern(
            None,
            "v_old_pat",
            &json!({ "start_sec": 0, "end_sec": 8, "category": "hook", "title": "Pinned" }),
        )
        .expect("add pattern");

    let pack = store.study_pack(None, 8, Some(180), false).expect("study pack");
    assert_eq!(pack.window_days_applied, 180);
    assert_eq!(pack.stale_creators_excluded.len(), 1);
    assert_eq!(pack.stale_creators_excluded[0].creator_id, c_stale.creator_id);
    assert_eq!(pack.creators.len(), 1);
    assert_eq!(pack.creators[0].top_videos.len(), 2);
    assert_eq!(pack.tier_coverage.local_leaders_count, 1);
    assert_eq!(pack.tier_groups.local_calibration_creator_ids, vec![c_active.creator_id]);
}

#[test]
fn import_batch_applies_tier_on_new_and_existing_creators() {
    let (mut store, _root) = isolated();
    let first = store
        .import_channels_batch(
            None,
            &json!({
                "urls": ["https://www.youtube.com/channel/UC0000000000000000000041"],
                "referenceTier": "us_vanguard",
                "marketLang": "en"
            }),
        )
        .expect("first import");
    assert_eq!(first.added_count, 1);

    let second = store
        .import_channels_batch(
            None,
            &json!({
                "urls": ["https://www.youtube.com/channel/UC0000000000000000000041"],
                "referenceTier": "local_leaders",
                "marketLang": "fr"
            }),
        )
        .expect("second import");
    assert_eq!(second.existing_count, 1);
    let list = store.creators.list_creators(None).expect("list");
    assert_eq!(list[0].reference_tier, "local_leaders");
    assert_eq!(list[0].market_lang, "fr");

    let invalid = store
        .import_channels_batch(
            None,
            &json!({
                "urls": ["https://www.youtube.com/channel/UC0000000000000000000041"],
                "referenceTier": "invalid_tier"
            }),
        )
        .expect("invalid tier import");
    assert_eq!(invalid.failed_count, 1);
    assert_eq!(invalid.existing_count, 0);
}

#[test]
fn compiled_postmortem_step_has_six_postmortem_commands() {
    let (mut store, _root) = isolated();
    let template = store.compile_template(None, None).expect("compile");
    let postmortem = template
        .steps
        .iter()
        .find(|s| s.step_key == "episode_postmortem_skill_upgrade")
        .expect("postmortem step");
    assert_eq!(
        postmortem.allowed_commands,
        vec![
            "active-planner receipts <project-id>".to_owned(),
            "active-planner project-skills upsert <project-id> <request.json>".to_owned(),
            "active-planner project-skills promote <project-id> <skill-id> <request.json>".to_owned(),
            "benchmark skill-proposals create <request.json>".to_owned(),
            "niche-forge style golden-save <request.json>".to_owned(),
            "benchmark gaps upsert <request.json>".to_owned(),
        ]
    );
}

#[test]
fn style_profile_persists_domain_archetype_and_style_variations_with_guards() {
    let (mut store, root) = isolated();
    let mut payload = style_payload(2, "ready");
    payload["domainArchetype"] = json!("product_review_comparison");
    payload["styleVariations"] = json!([
        {
            "variationId": "clean-bench",
            "title": "Banc de test clair",
            "preferredFormatIds": ["spec_table_scorecard", "split_screen_ab"],
            "avoidFormatIds": ["comic_manga_panel_flow"],
            "whenToUse": "Comparatifs produits haut de gamme"
        },
        {
            "variationId": "studio-dark",
            "title": "Studio sombre tech",
            "preferredFormatIds": ["bento_grid_focus"],
            "avoidFormatIds": [],
            "whenToUse": "Tests nocturnes et écrans"
        }
    ]);
    let saved = store.save_style(None, &payload).expect("save style with variations");
    assert_eq!(saved.domain_archetype, "product_review_comparison");
    assert_eq!(saved.style_variations.len(), 2);

    let loaded = store.style_get(None).expect("get style").expect("some style");
    assert_eq!(loaded.domain_archetype, "product_review_comparison");
    assert_eq!(loaded.style_variations.len(), 2);
    assert_eq!(loaded.style_variations[0].variation_id, "clean-bench");
    assert_eq!(loaded.style_variations[1].variation_id, "studio-dark");

    // > 10 variations must fail
    let mut too_many = payload.clone();
    let eleven: Vec<Value> = (0..11)
        .map(|i| json!({ "variationId": format!("var-{i:02}"), "title": format!("Var {i}") }))
        .collect();
    too_many["styleVariations"] = Value::Array(eleven);
    assert!(store.save_style(None, &too_many).is_err());

    // Duplicate variationId must fail
    let mut dup = payload.clone();
    dup["styleVariations"] = json!([
        { "variationId": "same-id", "title": "First" },
        { "variationId": "same-id", "title": "Second" }
    ]);
    assert!(store.save_style(None, &dup).is_err());

    // Unknown domainArchetype must fail
    let mut bad_domain = payload;
    bad_domain["domainArchetype"] = json!("unknown_domain");
    assert!(store.save_style(None, &bad_domain).is_err());

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn bootstrap_niche_creates_full_niche_idempotently_across_forge_and_channel_plan() {
    let (mut store, root) = isolated();
    let previous_channel = store
        .hub
        .bootstrap_summary()
        .expect("workspace summary")
        .active_channel
        .channel_id;
    let mut style = style_payload(2, "ready");
    style["title"] = json!("BenchLab Comparatifs");
    style["domainArchetype"] = json!("product_review_comparison");
    style["visualGrammar"]["defaultWorldId"] = json!("benchlab_clean_test");
    style["styleVariations"] = json!([
        {
            "variationId": "clean-bench",
            "title": "Banc de test clair",
            "preferredFormatIds": ["spec_table_scorecard"],
            "avoidFormatIds": ["comic_manga_panel_flow"],
            "whenToUse": "Comparaisons mesurées"
        },
        {
            "variationId": "studio-dark",
            "title": "Studio sombre",
            "preferredFormatIds": ["split_screen_ab"],
            "avoidFormatIds": [],
            "whenToUse": "Tests en conditions nocturnes"
        }
    ]);
    let request = json!({
        "channel": {
            "name": "BenchLab Bootstrap",
            "slug": "benchlab-bootstrap",
            "nicheTopic": "Comparatifs logiciels et outils IA"
        },
        "activate": true,
        "restorePreviousChannel": true,
        "style": style,
        "skills": [
            skill_payload("analysis", "script", 80),
            skill_payload("visuals", "visuals", 90)
        ],
        "pillars": [
            {
                "slug": "software-tests",
                "title": "Tests logiciels",
                "targetSharePct": 60,
                "defaultFormat": "comparison",
                "priority": 80
            },
            {
                "slug": "ai-workflows",
                "title": "Workflows IA",
                "targetSharePct": 40,
                "defaultFormat": "deep_dive",
                "priority": 60
            }
        ],
        "items": [
            {
                "title": "Comparer deux éditeurs vidéo",
                "pillarId": "software-tests",
                "styleVariationId": "clean-bench"
            },
            {
                "title": "Automatiser une veille avec l'IA",
                "pillarId": "ai-workflows",
                "styleVariationId": "studio-dark"
            }
        ]
    });

    let first = store.bootstrap_niche(&request).expect("first bootstrap");
    assert!(first.created_channel);
    assert_eq!(first.channel_slug, "benchlab-bootstrap");
    assert_eq!(first.imported_creators_added, 0);
    assert_eq!(first.imported_creators_existing, 0);
    assert_eq!(first.imported_creators_failed, 0);
    assert_eq!(first.stale_creators_pruned, 0);
    assert_eq!(first.style_version, Some(1));
    assert_eq!(first.style_status.as_deref(), Some("ready"));
    assert_eq!(
        first.domain_archetype.as_deref(),
        Some("product_review_comparison")
    );
    assert_eq!(first.style_variation_count, 2);
    assert_eq!(first.skills_upserted, 2);
    assert_eq!(first.template_version, Some(1));
    assert_eq!(first.template_step_count, 19);
    assert_eq!(first.pillars_upserted, 2);
    assert_eq!(first.items_upserted, 2);
    assert!(first.warnings.is_empty());
    assert_eq!(
        store
            .hub
            .bootstrap_summary()
            .expect("restored workspace")
            .active_channel
            .channel_id,
        previous_channel
    );

    let plan = crate::channel_plan::store::ChannelPlanStore::from_path(&root)
        .expect("isolated channel plan store");
    let pillars = plan
        .list_pillars(Some(&first.channel_id), false)
        .expect("pillars");
    let items = plan
        .list_items(Some(&first.channel_id), None, Some("all"))
        .expect("items");
    assert_eq!(pillars.len(), 2);
    assert_eq!(items.len(), 2);
    assert_eq!(
        items
            .iter()
            .find(|item| item.title == "Comparer deux éditeurs vidéo")
            .expect("first item")
            .style_variation_id,
        "clean-bench"
    );

    let second = store.bootstrap_niche(&request).expect("second bootstrap");
    assert!(!second.created_channel);
    assert_eq!(second.channel_id, first.channel_id);
    assert_eq!(
        store
            .hub
            .list_channels(None, false)
            .expect("channels")
            .iter()
            .filter(|channel| channel.slug == "benchlab-bootstrap")
            .count(),
        1
    );
    assert_eq!(
        plan.list_pillars(Some(&first.channel_id), false)
            .expect("idempotent pillars")
            .len(),
        2
    );
    assert_eq!(
        plan.list_items(Some(&first.channel_id), None, Some("all"))
            .expect("idempotent items")
            .len(),
        2
    );
    assert_eq!(
        store
            .skills_list(Some(&first.channel_id), None, false)
            .expect("idempotent skills")
            .len(),
        2
    );

    drop(plan);
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn bootstrap_niche_autopopulates_sources_and_downgrades_underpopulated_ready_style() {
    let (mut store, root) = isolated();
    let mut style = style_payload(0, "ready");
    style["title"] = json!("Style source auto");
    let request = json!({
        "channel": {
            "name": "Niche auto sources",
            "slug": "niche-auto-sources"
        },
        "referenceBatches": [
            { "urls": [channel_url("c")] }
        ],
        "style": style,
        "compileTemplate": false
    });

    let report = store.bootstrap_niche(&request).expect("bootstrap sources");
    assert_eq!(report.imported_creators_added, 1);
    assert_eq!(report.style_status.as_deref(), Some("draft"));
    let profile = store
        .style_get(Some(&report.channel_id))
        .expect("style read")
        .expect("style profile");
    let creators = store
        .creators
        .list_creators(Some(&report.channel_id))
        .expect("imported creator");
    assert_eq!(profile.source_creators.len(), 1);
    assert_eq!(profile.source_creators[0].creator_id, creators[0].creator_id);
    assert!(!profile.source_creators[0].adopted_strengths.is_empty());

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}
