use super::embeddings::{CF_BGE_M3_MODEL, decode_f32_vec, encode_f32_vec};
use super::query::{format_hits_for_prompt, search_hybrid};
use super::store::{MemoryIndexStore, UpsertOutcome};
use super::verified_facts::{VerifiedFactRecord, append_verified_fact, read_verified_facts};
use super::*;
use serde_json::json;

fn open_temp_mem() -> (MemoryIndexStore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "tc-memory-index-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let store = MemoryIndexStore::open_at(&dir.join(MEMORY_INDEX_DB_FILE)).expect("open mem db");
    (store, dir)
}

fn sample_doc(id: &str, col: MemoryCollection, channel: &str, title: &str, body: &str) -> MemoryDocInput {
    MemoryDocInput {
        doc_id: id.to_owned(),
        collection: col,
        account_id: "acc_1".to_owned(),
        channel_id: channel.to_owned(),
        project_id: "proj_1".to_owned(),
        entity_id: id.to_owned(),
        title: title.to_owned(),
        body: body.to_owned(),
        tags: "tag1".to_owned(),
        commercial_safe: true,
        media_sha256: None,
        expires_at_ms: None,
        metadata_json: json!({}),
    }
}

#[test]
fn fts5_handles_french_diacritics_incremental_sha_and_superseded_flag() {
    let (mut store, dir) = open_temp_mem();
    let doc = sample_doc(
        "ep:1",
        MemoryCollection::EditorialEpisodes,
        "chn_tech",
        "ASML et la lithographie extrême",
        "Décryptage détaillé des machines EUV à Eindhoven.",
    );
    assert_eq!(store.upsert_doc(&doc).unwrap(), UpsertOutcome::InsertedOrUpdated);
    assert_eq!(store.upsert_doc(&doc).unwrap(), UpsertOutcome::Unchanged);

    let res = search_hybrid(
        &store,
        &MemorySearchRequest {
            query: "lithographie extreme".to_owned(),
            channel_id: Some("chn_tech".to_owned()),
            limit: 5,
            ..Default::default()
        },
        None,
    )
    .expect("fts search");
    assert_eq!(res.hits.len(), 1);
    assert_eq!(res.mode, "fts5_bm25");

    // Marquer obsolète -> invisible par défaut.
    assert!(store.set_doc_status("ep:1", "superseded").unwrap());
    let after = search_hybrid(
        &store,
        &MemorySearchRequest {
            query: "lithographie".to_owned(),
            channel_id: Some("chn_tech".to_owned()),
            limit: 5,
            ..Default::default()
        },
        None,
    )
    .expect("fts after supersede");
    assert!(after.hits.is_empty());

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn media_30d_cooldown_penalizes_same_channel_but_allows_cross_channel() {
    let (mut store, dir) = open_temp_mem();
    let mut doc = sample_doc(
        "media:1",
        MemoryCollection::MediaAssets,
        "chn_a",
        "Usine semi-conducteurs salle blanche",
        "Plan drone salle blanche lithographie",
    );
    doc.media_sha256 = Some("a".repeat(64));
    store.upsert_doc(&doc).unwrap();
    store
        .record_media_usage("chn_a", &"a".repeat(64), now_ms())
        .unwrap();

    let same_ch = search_hybrid(
        &store,
        &MemorySearchRequest {
            query: "salle blanche".to_owned(),
            channel_id: Some("chn_a".to_owned()),
            exclude_recent_media_on_channel: true,
            limit: 5,
            ..Default::default()
        },
        None,
    )
    .unwrap();
    assert!(same_ch.hits.is_empty());

    let other_ch = search_hybrid(
        &store,
        &MemorySearchRequest {
            query: "salle blanche".to_owned(),
            channel_id: Some("chn_b".to_owned()),
            exclude_recent_media_on_channel: true,
            limit: 5,
            ..Default::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(other_ch.hits.len(), 1);
    assert!(!other_ch.hits[0].used_recently_on_channel);

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hybrid_rrf_combines_fts5_and_pure_rust_cosine_vectors_strictly_by_model_and_dim() {
    let (mut store, dir) = open_temp_mem();
    let d1 = sample_doc("doc:1", MemoryCollection::LessonsGolden, "chn_1", "Hook rapide", "Coupe dès 1.2s");
    let d2 = sample_doc("doc:2", MemoryCollection::LessonsGolden, "chn_1", "Intro visuelle", "Démarrage dynamique");
    store.upsert_doc(&d1).unwrap();
    store.upsert_doc(&d2).unwrap();

    let v1 = vec![0.1_f32, 0.9, 0.0, 0.0];
    let v2 = vec![0.95_f32, 0.05, 0.0, 0.0];
    assert_eq!(decode_f32_vec(&encode_f32_vec(&v1)).unwrap(), v1);
    store.save_vector("doc:1", 0, CF_BGE_M3_MODEL, &v1).unwrap();
    store.save_vector("doc:2", 0, CF_BGE_M3_MODEL, &v2).unwrap();

    let q_vec = vec![1.0_f32, 0.0, 0.0, 0.0];
    let res = search_hybrid(
        &store,
        &MemorySearchRequest {
            query: "accroche".to_owned(),
            channel_id: Some("chn_1".to_owned()),
            limit: 5,
            ..Default::default()
        },
        Some((CF_BGE_M3_MODEL, &q_vec)),
    )
    .unwrap();
    assert!(res.mode.starts_with("hybrid_rrf:"));
    assert_eq!(res.hits[0].doc_id, "doc:2");
    assert!(format_hits_for_prompt(&res.hits).len() <= MAX_PROMPT_INJECTION_BYTES);

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn verified_facts_quarantine_rejects_computed_and_missing_urls() {
    let dir = std::env::temp_dir().join(format!(
        "tc-vfacts-test-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();

    let bad_computed = VerifiedFactRecord {
        fact_id: "f1".to_owned(),
        account_id: "acc_1".to_owned(),
        channel_id: "chn_1".to_owned(),
        project_id: "proj_1".to_owned(),
        claim: "Prix calculé estimé à 16 dollars par mois.".to_owned(),
        source_url: "https://example.com/pricing".to_owned(),
        source_title: "Pricing".to_owned(),
        extraction_kind: "computed".to_owned(),
        freshness_policy: "expiring_90d".to_owned(),
        captured_at_ms: now_ms(),
        tags: vec![],
    };
    assert!(append_verified_fact(&dir, bad_computed).is_err());

    let good = VerifiedFactRecord {
        fact_id: "f2".to_owned(),
        account_id: "acc_1".to_owned(),
        channel_id: "chn_1".to_owned(),
        project_id: "proj_1".to_owned(),
        claim: "ASML a livré 42 systèmes EUV en 2025 selon le rapport annuel.".to_owned(),
        source_url: "https://www.asml.com/en/investors/annual-report".to_owned(),
        source_title: "ASML Annual Report".to_owned(),
        extraction_kind: "quoted_page".to_owned(),
        freshness_policy: "evergreen".to_owned(),
        captured_at_ms: now_ms(),
        tags: vec!["asml".to_owned(), "euv".to_owned()],
    };
    append_verified_fact(&dir, good).expect("valid quoted fact");
    let loaded = read_verified_facts(&dir);
    assert_eq!(loaded.len(), 1);
    assert!(loaded[0].to_memory_doc().is_ok());

    let _ = std::fs::remove_dir_all(&dir);
}
