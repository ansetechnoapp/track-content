//! Tests du Coffre : aucun appel réseau, aucune écriture dans le Keyring.

use std::collections::{BTreeSet, HashSet};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::*;
use super::{b2_backup::*, cache::*, downloader::*, edge_sync::*, keyring::*, manifest::*};
use crate::editing_studio::catalog::{StudioCatalogQuery, search_studio_catalog_with_context};
use crate::editing_studio::catalog_sources::{collect_vault_assets_at, merge_vault_assets};
use crate::editing_studio::sfx_pack::materialize_sfx_in_dir;

const NOW: i64 = 1_798_200_000;

fn temp() -> TempDirCleanup {
    TempDirCleanup::create("tc_vault_test").expect("dossier temporaire")
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn entry(slug: &str, domain: &str, extension: &str, bytes: &[u8]) -> VaultAssetEntry {
    VaultAssetEntry {
        slug: slug.to_owned(),
        domain: domain.to_owned(),
        category: "Coffre".to_owned(),
        title: format!("Actif {slug}"),
        subtitle: "Test".to_owned(),
        tags: vec!["test".to_owned()],
        aspect_ratio: None,
        duration_sec: None,
        license: "cc0_vault".to_owned(),
        sha256: sha256(bytes),
        size_bytes: bytes.len() as u64,
        extension: extension.to_owned(),
        source: bucket("sfx/clip.wav"),
        preview_style: None,
    }
}

fn bucket(path: &str) -> VaultAssetSource {
    VaultAssetSource::HfBucket {
        owner: "moi".to_owned(),
        bucket: "coffre".to_owned(),
        path: path.to_owned(),
    }
}

fn manifest_of(assets: Vec<VaultAssetEntry>) -> VaultManifest {
    VaultManifest {
        schema_version: 1,
        updated_at: "2026-12-25".to_owned(),
        assets,
    }
}

/// Pose un fichier dans le cache et l'enregistre à la date voulue.
fn put_in_cache(store: &mut VaultCacheStore, root: &Path, bytes: &[u8], at: i64) -> String {
    let sha = sha256(bytes);
    std::fs::create_dir_all(root.join("cache")).unwrap();
    std::fs::write(root.join("cache").join(format!("{sha}.wav")), bytes).unwrap();
    store.register(&sha, "wav", "actif", at).unwrap();
    sha
}

fn reply(status: u16, range_start: Option<u64>, body: &[u8]) -> Result<RangeResponse, String> {
    Ok(RangeResponse {
        status,
        content_range_start: range_start,
        body: Box::new(Cursor::new(body.to_vec())),
    })
}

/// Donne quelques octets, puis coupe la connexion.
struct CutStream(Cursor<Vec<u8>>);

impl Read for CutStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.0.read(buf)? {
            0 => Err(std::io::Error::from(std::io::ErrorKind::ConnectionReset)),
            count => Ok(count),
        }
    }
}

fn never_download(_: &DownloadSpec<'_>) -> Result<PathBuf, String> {
    panic!("un actif déjà en cache ne doit rien télécharger")
}

#[test]
fn manifest_validates_hf_bucket_hf_dataset_and_github_release_urls() {
    let resolve =
        |source: &VaultAssetSource, token| resolve_download_target(source, token).unwrap();
    let target = resolve(&bucket("sfx/été 1.wav"), false);
    assert_eq!(
        target.url,
        "https://huggingface.co/buckets/moi/coffre/resolve/sfx/%C3%A9t%C3%A9%201.wav"
    );
    assert_eq!(target.auth, VaultAuth::HuggingFace);

    let dataset: VaultAssetSource = serde_json::from_value(json!({
        "provider": "hf_dataset", "owner": "moi", "repo": "packs", "path": "luts/a.cube"
    }))
    .unwrap();
    assert_eq!(
        resolve(&dataset, false).url,
        "https://huggingface.co/datasets/moi/packs/resolve/main/luts/a.cube"
    );

    let release: VaultAssetSource = serde_json::from_value(json!({
        "provider": "github_release", "owner": "moi", "repo": "packs", "tag": "v1",
        "assetName": "boom.wav", "assetId": 42
    }))
    .unwrap();
    let public = resolve(&release, false);
    assert_eq!(
        public.url,
        "https://github.com/moi/packs/releases/download/v1/boom.wav"
    );
    assert_eq!(public.auth, VaultAuth::None);
    let private = resolve(&release, true);
    assert_eq!(
        private.url,
        "https://api.github.com/repos/moi/packs/releases/assets/42"
    );
    assert_eq!(private.auth, VaultAuth::Github);
    assert_eq!(private.accept, Some("application/octet-stream"));

    for url in [&target.url, &public.url, &private.url] {
        assert_allowed_free_vault_host(url).unwrap();
    }
    validate_manifest(&manifest_of(vec![entry("boom", "audio_sfx", "wav", b"x")])).unwrap();
}

#[test]
fn manifest_rejects_path_traversal_bad_sha256_and_duplicate_slugs() {
    let base = || entry("boom", "audio_sfx", "wav", b"x");
    let rejects = |change: &dyn Fn(&mut VaultAssetEntry)| {
        let mut asset = base();
        change(&mut asset);
        assert!(
            validate_manifest(&manifest_of(vec![asset.clone()])).is_err(),
            "accepté à tort : {asset:?}"
        );
    };
    for path in [
        "../x", "a/../b", "a//b", "/abs", "a\\b", "a/./b", "", "a\nb",
    ] {
        rejects(&|asset| asset.source = bucket(path));
    }
    rejects(&|asset| asset.sha256 = format!("{}A", &asset.sha256[..63]));
    rejects(&|asset| asset.sha256 = "abc".to_owned());
    rejects(&|asset| asset.size_bytes = 0);
    rejects(&|asset| asset.size_bytes = manifest::MAX_VAULT_ASSET_BYTES + 1);
    rejects(&|asset| asset.extension = ".wav".to_owned());
    rejects(&|asset| asset.domain = "inconnu".to_owned());
    rejects(&|asset| asset.slug = "Majuscule".to_owned());
    assert!(validate_manifest(&manifest_of(vec![base(), base()])).is_err());

    assert!(parse_manifest(br#"{ "schemaVersion": 2 }"#).is_err());
    let error = parse_manifest(b"{ \"secret\": \"valeur-privee\" ").unwrap_err();
    assert!(!error.contains("valeur-privee"));
}

#[test]
fn host_whitelist_allows_free_providers_and_blocks_paid_s3_r2_with_billing_code() {
    for url in [
        "https://huggingface.co/buckets/a/b/resolve/c",
        "https://us.aws.cdn.hf.co/x",
        "https://release-assets.githubusercontent.com/x",
        "https://f001.backblazeb2.com/file/x",
    ] {
        assert_allowed_free_vault_host(url).unwrap();
    }
    for url in [
        "https://compte.r2.cloudflarestorage.com/x",
        "https://bucket.s3.amazonaws.com/x",
        "https://storage.googleapis.com/x",
        "https://compte.blob.core.windows.net/x",
        "https://gateway.storjshare.io/x",
    ] {
        let error = assert_allowed_free_vault_host(url).unwrap_err();
        assert!(error.starts_with("BILLING_REQUIRED_BLOCKED"), "{error}");
    }
    for url in [
        "http://huggingface.co/x",
        "file:///c:/x",
        "https://user:pass@huggingface.co/x",
        "https://huggingface.co:8443/x",
        "https://huggingface.co.pirate.example/x",
        "https://fauxhuggingface.co/x",
        "https://exemple.org/x",
    ] {
        let error = assert_allowed_free_vault_host(url).unwrap_err();
        assert!(!error.starts_with("BILLING_REQUIRED_BLOCKED"), "{error}");
        assert!(!error.contains("pass"), "{error}");
    }
    // Un jeton n'accompagne que son propre fournisseur.
    let auth = |url: &str| manifest_target(url).unwrap().auth;
    assert_eq!(auth("https://huggingface.co/x"), VaultAuth::HuggingFace);
    assert_eq!(auth("https://f001.backblazeb2.com/x"), VaultAuth::None);
    assert_eq!(
        auth("https://raw.githubusercontent.com/x"),
        VaultAuth::Github
    );
}

#[test]
fn cache_lru_evicts_oldest_unpinned_and_protects_pinned_assets() {
    let dir = temp();
    let mut store = VaultCacheStore::open_at(dir.path());
    let oldest = put_in_cache(&mut store, dir.path(), &[1; 100], NOW - 300);
    let middle = put_in_cache(&mut store, dir.path(), &[2; 100], NOW - 200);
    let recent = put_in_cache(&mut store, dir.path(), &[3; 100], NOW - 100);
    let pinned = BTreeSet::from([oldest.clone()]);

    let result = store.prune(200, &pinned, false, false, NOW).unwrap();
    assert_eq!((result.before_bytes, result.after_bytes), (300, 200));
    assert_eq!((result.evicted_count, result.pinned_skipped_count), (1, 1));
    assert!(store.contains_sha256(&oldest) && store.contains_sha256(&recent));
    assert!(!store.contains_sha256(&middle));

    store.get_cached_path(&oldest, "wav", NOW).unwrap().unwrap();
    store
        .prune(100, &BTreeSet::new(), false, false, NOW)
        .unwrap();
    assert!(store.contains_sha256(&oldest) && !store.contains_sha256(&recent));

    assert_eq!(
        store
            .prune(0, &pinned, false, false, NOW)
            .unwrap()
            .after_bytes,
        100
    );
    assert_eq!(
        store
            .prune(0, &pinned, true, false, NOW)
            .unwrap()
            .after_bytes,
        0
    );
}

#[test]
fn cache_missing_file_on_disk_triggers_rehydration_cleanly() {
    let dir = temp();
    let paths = VaultPaths::at(dir.path());
    let bytes = b"contenu de l'actif".to_vec();
    let asset = entry("boom", "audio_sfx", "wav", &bytes);
    let download = |spec: &DownloadSpec<'_>| {
        download_verified_with_resume(spec, &mut |_| reply(200, None, &bytes))
    };

    let first = materialize_entry(&paths, asset.clone(), download).unwrap();
    assert!(first.downloaded);
    let again = materialize_entry(&paths, asset.clone(), never_download).unwrap();
    assert!(!again.downloaded);

    std::fs::remove_file(&first.path).unwrap();
    let mut store = VaultCacheStore::open_at(dir.path());
    assert!(
        store
            .get_cached_path(&asset.sha256, "wav", NOW)
            .unwrap()
            .is_none()
    );
    assert_eq!(store.total_bytes(), 0);
    let restored = materialize_entry(&paths, asset.clone(), download).unwrap();
    assert!(restored.downloaded);
    assert_eq!(restored.path, first.path);

    std::fs::write(&first.path, b"tronc").unwrap();
    let repaired = materialize_entry(&paths, asset, download).unwrap();
    assert!(repaired.downloaded);
    assert_eq!(std::fs::read(&repaired.path).unwrap(), bytes);
}

#[test]
fn cache_prune_removes_stale_orphan_part_files_and_supports_dry_run() {
    let dir = temp();
    let mut store = VaultCacheStore::open_at(dir.path());
    put_in_cache(&mut store, dir.path(), &[7; 50], NOW);
    let part = dir.path().join("cache").join("abandon.part");
    std::fs::write(&part, b"x").unwrap();
    let real_now = time::OffsetDateTime::now_utc().unix_timestamp();
    let tomorrow = real_now + 25 * 3_600;

    let preview = store
        .prune(0, &BTreeSet::new(), false, true, tomorrow)
        .unwrap();
    assert!(preview.dry_run);
    assert_eq!((preview.evicted_count, preview.orphans_removed), (1, 1));
    assert_eq!((preview.freed_bytes, preview.after_bytes), (50, 0));
    assert!(
        part.exists() && store.total_bytes() == 50,
        "simulation inoffensive"
    );

    let recent = store
        .prune(1_000, &BTreeSet::new(), false, false, real_now)
        .unwrap();
    assert_eq!(
        recent.orphans_removed, 0,
        "un téléchargement récent est gardé"
    );
    let real = store
        .prune(1_000, &BTreeSet::new(), false, false, tomorrow)
        .unwrap();
    assert_eq!((real.orphans_removed, real.evicted_count), (1, 0));
    assert!(!part.exists());
}

#[test]
fn sha256_streaming_verifier_accepts_valid_and_deletes_corrupted_part() {
    let dir = temp();
    let bytes: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
    let sha = sha256(&bytes);
    let spec = DownloadSpec {
        cache_dir: dir.path(),
        sha256: &sha,
        extension: "WAV",
        size_bytes: bytes.len() as u64,
    };
    let part = dir.path().join(format!("{sha}.part"));

    let mut corrupted = bytes.clone();
    corrupted[1_000] ^= 1;
    let error =
        download_verified_with_resume(&spec, &mut |_| reply(200, None, &corrupted)).unwrap_err();
    assert!(error.contains("SHA-256"), "{error}");
    assert!(!part.exists());

    let path = download_verified_with_resume(&spec, &mut |_| reply(200, None, &bytes)).unwrap();
    assert_eq!(path, dir.path().join(format!("{sha}.wav")));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(!part.exists());

    std::fs::write(&part, &bytes).unwrap();
    download_verified_with_resume(&spec, &mut |_| panic!("aucune requête attendue")).unwrap();
}

#[test]
fn range_resume_state_machine_handles_206_200_416_and_size_overflow() {
    assert_eq!(plan_resume(0, 10), ResumePlan::Fresh);
    assert_eq!(plan_resume(4, 10), ResumePlan::Resume(4));
    assert_eq!(plan_resume(10, 10), ResumePlan::VerifyExisting);
    assert_eq!(plan_resume(11, 10), ResumePlan::Restart);
    assert_eq!(content_range_start("bytes 100-199/200"), Some(100));
    assert_eq!(content_range_start("bytes */200"), None);
    assert_eq!(classify_response(206, 4, Some(4)), ResponseAction::Append);
    assert_eq!(
        classify_response(206, 4, Some(0)),
        ResponseAction::RetryFromZero
    );
    assert_eq!(classify_response(200, 4, None), ResponseAction::Rewrite);
    assert_eq!(
        classify_response(416, 4, None),
        ResponseAction::RetryFromZero
    );
    assert!(
        matches!(classify_response(403, 0, None), ResponseAction::Fail(m) if m.contains("jeton"))
    );

    let dir = temp();
    let bytes = b"0123456789".to_vec();
    let sha = sha256(&bytes);
    let spec = DownloadSpec {
        cache_dir: dir.path(),
        sha256: &sha,
        extension: "bin",
        size_bytes: 10,
    };
    let part = dir.path().join(format!("{sha}.part"));

    // Coupure après 4 octets, puis reprise exacte par Range.
    let mut asked = Vec::new();
    download_verified_with_resume(&spec, &mut |offset| {
        asked.push(offset);
        match offset {
            None => Ok(RangeResponse {
                status: 200,
                content_range_start: None,
                body: Box::new(CutStream(Cursor::new(bytes[..4].to_vec()))),
            }),
            Some(at) => reply(206, Some(at), &bytes[at as usize..]),
        }
    })
    .unwrap();
    assert_eq!(asked, [None, Some(4)]);

    // Range ignoré : le fichier est réécrit, pas prolongé.
    std::fs::write(&part, b"XXXX").unwrap();
    download_verified_with_resume(&spec, &mut |_| reply(200, None, &bytes)).unwrap();

    // 416 : un seul nouveau départ depuis zéro.
    std::fs::write(&part, b"XXXX").unwrap();
    download_verified_with_resume(&spec, &mut |offset| match offset {
        Some(_) => reply(416, None, b""),
        None => reply(200, None, &bytes),
    })
    .unwrap();
    std::fs::write(&part, b"XXXX").unwrap();
    assert!(download_verified_with_resume(&spec, &mut |_| reply(416, None, b"")).is_err());

    // Flux trop long : arrêt immédiat et nettoyage.
    let _ = std::fs::remove_file(&part);
    let error = download_verified_with_resume(&spec, &mut |_| reply(200, None, b"0123456789ABC"))
        .unwrap_err();
    assert!(error.contains("dépasse"), "{error}");
    assert!(!part.exists());

    // Réseau absent : les octets déjà reçus sont conservés.
    std::fs::write(&part, &bytes[..4]).unwrap();
    assert!(download_verified_with_resume(&spec, &mut |_| Err("hors ligne".to_owned())).is_err());
    assert_eq!(std::fs::read(&part).unwrap(), &bytes[..4]);
}

#[test]
fn b2_backup_dry_run_creates_valid_wal_safe_sqlite_snapshot_with_hashes() {
    let dir = temp();
    let source = Connection::open(dir.path().join("source.db")).unwrap();
    source
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))
        .unwrap();
    source
        .execute_batch("CREATE TABLE t (v TEXT); INSERT INTO t VALUES ('dans le WAL');")
        .unwrap();
    assert!(dir.path().join("source.db-wal").exists());

    let out = dir.path().join("copie");
    std::fs::create_dir_all(&out).unwrap();
    let snapshot = backup_sqlite_from_conn(&source, &out, NOW).unwrap();
    let bytes = std::fs::read(&snapshot.path).unwrap();
    assert_eq!(snapshot.size_bytes, bytes.len() as u64);
    assert_eq!(snapshot.sha256, sha256(&bytes));
    assert_eq!(snapshot.sha1, sha1_hex(&bytes));
    assert_eq!(snapshot.file_name, backup_file_name(NOW));
    assert_eq!(
        backup_file_name(1_798_106_400),
        "backups/track-content-20261224-100000.sqlite"
    );
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        1,
        "un seul fichier"
    );
    let value: String = Connection::open(&snapshot.path)
        .unwrap()
        .query_row("SELECT v FROM t", [], |row| row.get(0))
        .unwrap();
    assert_eq!(value, "dans le WAL");
}

#[test]
fn keyring_validators_reject_invalid_secrets_and_mask_without_leaking() {
    const HF: &str = "hf_FACTICE0123456789abcd";
    const B2: &str = "K001FACTICE0123456789wxyz";
    assert_eq!(validate_hf_token(&format!("  {HF} ")).unwrap(), HF);
    for bad in [
        "",
        "court",
        "hf_avec espace 0123456789",
        "hf_accentué0123456789",
        "hf_\u{7}0123456789abc",
    ] {
        assert!(validate_hf_token(bad).is_err(), "{bad:?}");
    }
    assert!(validate_b2_bucket_id("abc/../def0123").is_err());

    let error = check_secret_input(
        VaultProvider::BackblazeB2,
        &SecretInput {
            app_key: Some(B2),
            bucket_id: Some("pas valide !"),
            ..SecretInput::default()
        },
    )
    .unwrap_err();
    assert!(!error.contains("pas valide"));
    assert!(check_secret_input(VaultProvider::HuggingFace, &SecretInput::default()).is_err());

    let credentials = VaultCredentials {
        hf_token: Some((HF.to_owned(), "keyring")),
        github_token: None,
        b2: Some((
            B2Credentials {
                key_id: "001facticekeyid".to_owned(),
                app_key: B2.to_owned(),
                bucket_id: "bucketfactice01".to_owned(),
            },
            "env_process",
        )),
        edge_token: Some((EDGE_TOKEN.to_owned(), "env_process")),
    };
    let probes = build_provider_probes(&credentials);
    let text = serde_json::to_string(&probes).unwrap();
    assert!(!text.contains(HF) && !text.contains(B2) && !text.contains(EDGE_TOKEN));
    assert_eq!(probes[0].masked_hint.as_deref(), Some("hf_F…abcd"));
    assert!(!probes[1].configured && probes[2].configured);
    let redacted = credentials.redact(&format!("échec avec {HF}, {B2} et {EDGE_TOKEN}"));
    assert!(!redacted.contains(HF) && !redacted.contains(B2) && !redacted.contains(EDGE_TOKEN));
}

#[test]
fn vault_sync_from_local_manifest_exposes_items_in_studio_catalog_without_duplicates() {
    let dir = temp();
    let paths = VaultPaths::at(dir.path());
    assert!(collect_vault_assets_at(&paths, &HashSet::new()).is_empty());

    let mut lut = entry("nuit_bleue", "filters_worlds", "cube", b"lut");
    lut.preview_style = Some(json!({
        "bgHex": "#112233", "colorHex": "url(https://pirate.example)", "gradientHex": "red"
    }));
    let file = dir.path().join("source.json");
    let source = manifest_of(vec![entry("boom", "audio_sfx", "wav", b"son"), lut]);
    std::fs::write(&file, serde_json::to_vec(&source).unwrap()).unwrap();
    store_manifest(&paths, &manifest::read_manifest_file(&file).unwrap()).unwrap();
    let mut store = VaultCacheStore::open_at(dir.path());
    put_in_cache(&mut store, dir.path(), b"son", NOW);
    assert_eq!(cached_file_names(dir.path()).len(), 1);

    let favorites = HashSet::from(["vault:boom".to_owned()]);
    let items = collect_vault_assets_at(&paths, &favorites);
    assert_eq!(items.len(), 2);
    assert!(items[0].favorite);
    assert_eq!(items[0].preview_style["vaultCached"], true);
    assert_eq!(items[0].preview_style["pill"], "WAV");
    let style = &items[1].preview_style;
    assert_eq!(style["vaultCached"], false);
    assert_eq!(style["vaultProvider"], "hf_bucket");
    assert_eq!(style["bgHex"], "#112233");
    assert!(style.get("colorHex").is_none() && style.get("gradientHex").is_none());

    let query = StudioCatalogQuery::default();
    let mut all =
        search_studio_catalog_with_context(&query, &HashSet::new(), None, None, None, None)
            .unwrap()
            .items;
    all.retain(|item| !item.id.starts_with(CATALOG_PREFIX));
    let before = all.len();
    merge_vault_assets(&mut all, items.clone(), None);
    merge_vault_assets(&mut all, items.clone(), None);
    assert_eq!(all.len(), before + 2);
    let mut audio = Vec::new();
    merge_vault_assets(&mut audio, items, Some("audio_sfx"));
    assert_eq!((audio.len(), audio[0].id.as_str()), (1, "vault:boom"));
}

#[test]
fn apply_cached_vault_sfx_inserts_audio_clip_into_composition() {
    let dir = temp();
    let paths = VaultPaths::at(dir.path().join("asset-vault"));
    let wav = materialize_sfx_in_dir(dir.path(), "boom_sub").unwrap();
    let bytes = std::fs::read(wav).unwrap();
    let mut store = VaultCacheStore::open_at(paths.root());
    put_in_cache(&mut store, paths.root(), &bytes, NOW);
    let sfx = entry("boom", "audio_sfx", "wav", &bytes);
    save_local_manifest(&paths.manifest(), &manifest_of(vec![sfx])).unwrap();

    let found = find_entry(&paths, "vault:boom").unwrap();
    assert!(find_entry(&paths, "vault:absent").is_err() && find_entry(&paths, "../x").is_err());
    let asset = materialize_entry(&paths, found, never_download).unwrap();

    let mut comp = Composition::blank("proj_1", "Démo");
    assert!(insert_asset_in_composition(&mut comp, &asset, 2_000_000).unwrap());
    assert!(insert_asset_in_composition(&mut comp, &asset, 5_000_000).unwrap());
    assert_eq!((comp.audio_clips.len(), comp.assets.len()), (2, 1));
    let clip = &comp.audio_clips[0];
    assert_eq!(clip.kind, AudioClipKind::Effect);
    assert_eq!(
        (clip.start_us, clip.asset_id.as_str()),
        (2_000_000, comp.assets[0].asset_id.as_str())
    );
    assert!(
        (1_000_000..=1_200_000).contains(&clip.duration_us),
        "{}",
        clip.duration_us
    );
    assert_eq!(comp.assets[0].path, asset.path.to_string_lossy());
    comp.validate().unwrap();

    // Une LUT reste un fichier local : la composition n'est pas touchée.
    let before = comp.clone();
    let lut = MaterializedAsset {
        entry: entry("lut", "filters_worlds", "cube", b"lut"),
        path: dir.path().join("lut.cube"),
        downloaded: false,
    };
    assert!(!insert_asset_in_composition(&mut comp, &lut, 0).unwrap());
    assert_eq!(comp, before);
}

const EDGE: &str = "https://demo.exemple.workers.dev";
const EDGE_TOKEN: &str = "edge_FACTICE0123456789abcd";

#[test]
fn edge_index_host_allows_workers_dev_and_blocks_r2_with_billing_code() {
    for url in [EDGE, &format!("{EDGE}/"), &format!("{EDGE}/v1/manifest")] {
        assert_eq!(assert_allowed_edge_index_url(url).unwrap(), EDGE);
        let target = manifest_target(url).unwrap();
        assert_eq!(target.url, format!("{EDGE}/v1/manifest"));
        assert_eq!(target.auth, VaultAuth::EdgeIndex);
    }
    for url in ["https://pub-1.r2.dev", "https://a.r2.cloudflarestorage.com"] {
        let error = assert_allowed_edge_index_url(url).unwrap_err();
        assert!(error.starts_with("BILLING_REQUIRED_BLOCKED"), "{error}");
    }
    for url in [
        "https://workers.dev",
        "https://exemple.workers.dev",
        "https://a.b.c.workers.dev",
        "https://demo.exemple.workers.dev.pirate.example",
        "http://demo.exemple.workers.dev",
        "https://moi:secret@demo.exemple.workers.dev",
        "https://demo.exemple.workers.dev:8443",
        "https://demo.exemple.workers.dev/autre",
        "https://demo.exemple.workers.dev/?a=1",
        "https://huggingface.co",
    ] {
        assert!(assert_allowed_edge_index_url(url).is_err(), "{url}");
    }
    // Le jeton ne part que vers l'adresse enregistrée.
    let mut settings = VaultSettings::default();
    let auth = |settings: &VaultSettings| {
        restrict_edge_token(settings, manifest_target(EDGE).unwrap()).auth
    };
    assert_eq!(auth(&settings), VaultAuth::None);
    settings.edge_index_url = Some("https://autre.exemple.workers.dev".to_owned());
    assert_eq!(auth(&settings), VaultAuth::None);
    settings.edge_index_url = Some(EDGE.to_owned());
    assert_eq!(auth(&settings), VaultAuth::EdgeIndex);
}

#[test]
fn edge_sync_honors_etag_304_without_overwriting_local_manifest() {
    let dir = temp();
    let paths = VaultPaths::at(dir.path());
    let url = manifest_endpoint(EDGE);
    let bytes =
        serde_json::to_vec(&manifest_of(vec![entry("boom", "audio_sfx", "wav", b"x")])).unwrap();
    let fresh = |etag: &str| {
        Ok(ManifestFetch::Fresh {
            bytes: bytes.clone(),
            etag: Some(etag.to_owned()),
        })
    };
    let first = sync_from_remote(&paths, &url, |known| {
        assert_eq!(known, None);
        fresh("\"v1\"")
    });
    assert_eq!(first.unwrap()["notModified"], false);

    let before = std::fs::read(paths.manifest()).unwrap();
    let second = sync_from_remote(&paths, &url, |known| {
        assert_eq!(known, Some("\"v1\""));
        Ok(ManifestFetch::NotModified)
    })
    .unwrap();
    assert_eq!(
        (&second["notModified"], &second["assetCount"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(std::fs::read(paths.manifest()).unwrap(), before);

    // Autre adresse, ou fichier local supprimé : pas d'ETag, donc téléchargement complet.
    sync_from_remote(
        &paths,
        "https://autre.exemple.workers.dev/v1/manifest",
        |known| {
            assert_eq!(known, None);
            fresh("\"v2\"")
        },
    )
    .unwrap();
    std::fs::remove_file(paths.manifest()).unwrap();
    let missing = sync_from_remote(
        &paths,
        "https://autre.exemple.workers.dev/v1/manifest",
        |known| {
            assert_eq!(known, None);
            Ok(ManifestFetch::NotModified)
        },
    );
    assert!(missing.is_err());
}

#[test]
fn edge_push_manifest_dry_run_validates_endpoint_and_hashes_payload() {
    let dir = temp();
    let paths = VaultPaths::at(dir.path());
    let never = |_: &PushPlan| -> Result<String, String> { panic!("aucun envoi attendu") };
    let dry = |url: Option<&str>| push_manifest_from(&paths, url, None, true, false, never);
    assert!(
        dry(Some(EDGE))
            .unwrap_err()
            .contains("Aucun manifeste local")
    );
    let manifest = manifest_of(vec![entry("boom", "audio_sfx", "wav", b"x")]);
    save_local_manifest(&paths.manifest(), &manifest).unwrap();
    assert!(dry(None).unwrap_err().contains("--edge-url"));
    assert!(
        dry(Some("https://pub-1.r2.dev"))
            .unwrap_err()
            .starts_with("BILLING_REQUIRED_BLOCKED")
    );
    let payload = serde_json::to_vec(&manifest).unwrap();
    let report = dry(Some(EDGE)).unwrap();
    assert_eq!(report["endpoint"], format!("{EDGE}/v1/manifest"));
    assert_eq!(report["sha256"], sha256(&payload));
    assert_eq!(
        (&report["payloadBytes"], &report["assetCount"]),
        (&json!(payload.len()), &json!(1))
    );
    assert!(VaultSettings::load(&paths).edge_manifest_etag.is_none());

    // Après un envoi réel, l'ETag n'est gardé que si le manifeste local est celui publié.
    let push = |path: Option<&str>| {
        push_manifest_from(&paths, Some(EDGE), path, false, true, |plan| {
            assert_eq!(plan.payload, payload);
            parse_push_reply(br#"{ "ok": true, "etag": "\"abc\"" }"#)
        })
    };
    assert_eq!(push(None).unwrap()["etag"], "\"abc\"");
    assert!(VaultSettings::load(&paths).edge_manifest_etag.is_some());
    let other = dir.path().join("autre.json");
    std::fs::write(&other, &payload).unwrap();
    push(other.to_str()).unwrap();
    assert!(VaultSettings::load(&paths).edge_manifest_etag.is_none());
    assert!(parse_push_reply(b"<html>").is_err());
}
