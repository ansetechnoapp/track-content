use super::*;
use zip::write::SimpleFileOptions;

struct TempProfile(PathBuf);
impl TempProfile {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("tc-ext-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for TempProfile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

fn write_manifest(dir: &Path, name: &str, version: &str) {
    fs::create_dir_all(dir).unwrap();
    let content = json!({
        "manifest_version": 3,
        "name": name,
        "version": version
    });
    fs::write(dir.join("manifest.json"), content.to_string()).unwrap();
}

fn encode_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn build_crx2(pubkey: &[u8], sig: &[u8], zip_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"Cr24");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(pubkey.len() as u32).to_le_bytes());
    out.extend_from_slice(&(sig.len() as u32).to_le_bytes());
    out.extend_from_slice(pubkey);
    out.extend_from_slice(sig);
    out.extend_from_slice(zip_bytes);
    out
}

fn build_crx3(crx_id_16: &[u8; 16], zip_bytes: &[u8]) -> Vec<u8> {
    let mut signed_data = Vec::new();
    encode_varint((1u64 << 3) | 2, &mut signed_data);
    encode_varint(16, &mut signed_data);
    signed_data.extend_from_slice(crx_id_16);

    let mut header = Vec::new();
    encode_varint((10000u64 << 3) | 2, &mut header);
    encode_varint(signed_data.len() as u64, &mut header);
    header.extend_from_slice(&signed_data);

    let mut out = Vec::new();
    out.extend_from_slice(b"Cr24");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(zip_bytes);
    out
}

#[test]
fn catalog_roundtrips_and_rejects_corrupted_or_oversized_files() {
    let profile = TempProfile::new();
    assert_eq!(load_catalog(&profile.0).unwrap().items.len(), 0);

    let mut catalog = Catalog::default();
    catalog.items.push(ExtensionRecord {
        id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        name: "Sample".into(),
        version: "1.0.0".into(),
        source: ExtensionSource::WebStore,
        enabled: true,
        relative_dir: "store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0.0".into(),
        discovered_from_session: Some("default".into()),
        installed_at_ms: 42,
    });
    save_catalog(&profile.0, &catalog).unwrap();
    assert_eq!(load_catalog(&profile.0).unwrap(), catalog);

    fs::write(catalog_path(&profile.0), b"{broken").unwrap();
    assert!(load_catalog(&profile.0).is_err());

    fs::write(
        catalog_path(&profile.0),
        vec![b' '; (MAX_CATALOG_BYTES + 1) as usize],
    )
    .unwrap();
    assert!(load_catalog(&profile.0).is_err());
}

#[test]
fn local_dir_install_validates_manifest_and_excludes_private_files() {
    let profile = TempProfile::new();
    let src = profile.0.join("src-ext");
    write_manifest(&src, "__MSG_extName__", "2.1.0");
    fs::create_dir_all(src.join("_locales/fr")).unwrap();
    fs::write(
        src.join("_locales/fr/messages.json"),
        json!({ "extName": { "message": "Mon Extension FR" } }).to_string(),
    )
    .unwrap();
    fs::write(src.join("content.js"), "console.log('ok');").unwrap();
    fs::write(src.join("Cookies"), "secret").unwrap();
    fs::write(src.join("Secure Preferences"), "secret").unwrap();
    fs::create_dir_all(src.join("Local Storage")).unwrap();
    fs::write(src.join("Local Storage/leveldb"), "secret").unwrap();

    let record = install_local_path(&profile.0, &src).unwrap();
    assert_eq!(record.name, "Mon Extension FR");
    assert_eq!(record.source, ExtensionSource::LocalDir);
    let installed = safe_extension_dir(&profile.0, &record.relative_dir).unwrap();
    assert!(installed.join("manifest.json").is_file());
    assert!(installed.join("content.js").is_file());
    assert!(!installed.join("Cookies").exists());
    assert!(!installed.join("Secure Preferences").exists());
    assert!(!installed.join("Local Storage").exists());

    let invalid = profile.0.join("invalid-ext");
    fs::create_dir_all(&invalid).unwrap();
    assert!(install_local_path(&profile.0, &invalid).is_err());
}

#[test]
fn crx2_and_crx3_unpack_and_reject_bad_headers_or_zip_slip() {
    let profile = TempProfile::new();
    let zip_ok = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":3,"name":"CRX Test","version":"1.2.3"}"#,
    )]);

    let crx2_path = profile.0.join("sample2.crx");
    fs::write(&crx2_path, build_crx2(b"fake-pubkey", b"fake-sig", &zip_ok)).unwrap();
    let rec2 = install_local_path(&profile.0, &crx2_path).unwrap();
    assert_eq!(rec2.source, ExtensionSource::LocalCrx);
    assert!(is_chrome_extension_id(&rec2.id));

    let crx3_path = profile.0.join("sample3.crx");
    let expected_id = [0x01u8; 16];
    fs::write(&crx3_path, build_crx3(&expected_id, &zip_ok)).unwrap();
    let rec3 = install_local_path(&profile.0, &crx3_path).unwrap();
    assert_eq!(rec3.id, chrome_id_from_digest(&expected_id));

    let bad_path = profile.0.join("bad.crx");
    fs::write(&bad_path, b"NOT_A_CRX_FILE").unwrap();
    assert!(install_local_path(&profile.0, &bad_path).is_err());

    let zip_slip = build_zip(&[
        (
            "manifest.json",
            br#"{"manifest_version":3,"name":"Evil","version":"1.0"}"#,
        ),
        ("../evil.txt", b"pwned"),
    ]);
    let slip_path = profile.0.join("slip.crx");
    fs::write(&slip_path, build_crx3(&[0x02u8; 16], &zip_slip)).unwrap();
    assert!(install_local_path(&profile.0, &slip_path).is_err());
    assert!(!profile.0.join("evil.txt").exists());
}

#[test]
fn webstore_sync_picks_newest_version_and_respects_tombstones() {
    let profile = TempProfile::new();
    let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
    let uuid_session = "11111111-2222-3333-4444-555555555555";
    let def_old = profile.0.join("Default/Extensions").join(id).join("1.2.9_0");
    let def_new = profile.0.join("Default/Extensions").join(id).join("1.2.10_0");
    write_manifest(&def_old, "uBlock Lite", "1.2.9");
    write_manifest(&def_new, "uBlock Lite", "1.2.10");
    fs::write(profile.0.join("Default/Cookies"), "private").unwrap();
    fs::write(profile.0.join("Default/Secure Preferences"), "private").unwrap();

    let id2 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let uuid_ext = profile
        .0
        .join(uuid_session)
        .join("Extensions")
        .join(id2)
        .join("0.5.0_0");
    write_manifest(&uuid_ext, "Session Ext", "0.5.0");

    let report =
        sync_webstore_extensions(&profile.0, &["default".into(), uuid_session.into()]).unwrap();
    assert!(report.changed);
    assert_eq!(report.synced_count, 2);
    let item = report.catalog.items.iter().find(|e| e.id == id).unwrap();
    assert_eq!(item.version, "1.2.10_0");

    // No private files copied anywhere under shared-extensions.
    let shared = shared_root(&profile.0);
    assert!(!shared.join("Cookies").exists());
    assert!(!shared.join("Secure Preferences").exists());

    // Remove and ensure tombstone prevents re-mirroring while native folder still exists.
    let after_remove = remove_extension(&profile.0, id).unwrap();
    assert!(after_remove.tombstones.contains(&id.to_owned()));
    let report2 =
        sync_webstore_extensions(&profile.0, &["default".into(), uuid_session.into()]).unwrap();
    assert!(!report2.changed);
    assert!(!report2.catalog.items.iter().any(|e| e.id == id));
}

#[test]
fn webstore_sync_prunes_uninstalled_extension_and_allows_reinstall() {
    let profile = TempProfile::new();
    let id = "nngceckbapebfimnlniiiahkandclblb";
    let uuid_session = "22222222-3333-4444-5555-666666666666";
    let ext_root = profile.0.join(uuid_session).join("Extensions").join(id);
    write_manifest(&ext_root.join("2026.11.2_0"), "Bitwarden", "2026.11.2");

    let sessions = vec!["default".to_owned(), uuid_session.to_owned()];
    let report1 = sync_webstore_extensions(&profile.0, &sessions).unwrap();
    assert!(report1.changed);
    assert_eq!(report1.synced_count, 1);
    let mirrored = safe_extension_dir(&profile.0, &report1.catalog.items[0].relative_dir).unwrap();
    assert!(mirrored.join("manifest.json").is_file());

    // Simule une désinstallation native dans Chromium ("Remove from Chrome").
    fs::remove_dir_all(&ext_root).unwrap();
    let report2 = sync_webstore_extensions(&profile.0, &sessions).unwrap();
    assert!(report2.changed);
    assert_eq!(report2.synced_count, 0);
    assert_eq!(report2.removed_count, 1);
    assert!(report2.catalog.items.is_empty());
    assert!(report2.catalog.tombstones.is_empty());
    // Une session ouverte peut encore lire la copie : elle part au démarrage suivant.
    assert!(mirrored.exists());
    purge_unreferenced_dirs(&profile.0);
    assert!(!mirrored.exists());

    // Réinstallation ultérieure depuis le Chrome Web Store.
    write_manifest(&ext_root.join("2026.12.0_0"), "Bitwarden", "2026.12.0");
    let report3 = sync_webstore_extensions(&profile.0, &sessions).unwrap();
    assert!(report3.changed);
    assert_eq!(report3.synced_count, 1);
    assert_eq!(report3.catalog.items.len(), 1);
    assert_eq!(report3.catalog.items[0].version, "2026.12.0_0");
}

const BITWARDEN: &str = "nngceckbapebfimnlniiiahkandclblb";
const OTHER_SESSION: &str = "22222222-3333-4444-5555-666666666666";

/// `location` : 1 = Web Store, 8 = `--load-extension`, `None` = fiche vidée.
fn write_native_state(profile: &Path, folder: &str, location: Option<i64>) {
    let entry = match location {
        Some(location) => json!({ "location": location, "path": "ext" }),
        // Contenu observé dans CEF 154 après « Supprimer ».
        None => json!({ "disable_reasons": [] }),
    };
    let dir = profile.join(folder);
    fs::create_dir_all(&dir).unwrap();
    // La taille varie avec l’état : le cache ne dépend pas de la précision de la date.
    let padding = "x".repeat(usize::try_from(location.unwrap_or(0)).unwrap());
    let prefs = json!({ "extensions": { "settings": { BITWARDEN: entry } }, "padding": padding });
    fs::write(dir.join("Secure Preferences"), prefs.to_string()).unwrap();
}

fn shared_bitwarden() -> (TempProfile, Vec<String>) {
    let profile = TempProfile::new();
    let sessions = vec!["default".to_owned(), OTHER_SESSION.to_owned()];
    let native = profile.0.join(OTHER_SESSION).join("Extensions").join(BITWARDEN);
    write_manifest(&native.join("2026.11.2_0"), "Bitwarden", "2026.11.2");
    write_native_state(&profile.0, OTHER_SESSION, Some(1));
    assert_eq!(sync_webstore_extensions(&profile.0, &sessions).unwrap().synced_count, 1);
    prepare_launch(&profile.0);
    std::thread::sleep(std::time::Duration::from_millis(5));
    // Après la relance, la copie partagée remplace l’installation native.
    write_native_state(&profile.0, OTHER_SESSION, Some(8));
    write_native_state(&profile.0, "Default", Some(8));
    assert!(!sync_webstore_extensions(&profile.0, &sessions).unwrap().changed);
    (profile, sessions)
}

#[test]
fn removal_after_restart_applies_from_any_session_despite_the_native_folder() {
    for folder in ["Default", OTHER_SESSION] {
        let (profile, sessions) = shared_bitwarden();
        let before = compute_extensions_dir_fingerprint(&profile.0, &sessions);
        write_native_state(&profile.0, folder, None);
        assert_ne!(before, compute_extensions_dir_fingerprint(&profile.0, &sessions));
        let report = sync_webstore_extensions(&profile.0, &sessions).unwrap();
        assert!(report.changed && report.catalog.items.is_empty(), "{folder}");
        assert_eq!(report.removed_count, 1, "{folder}");
        assert!(profile.0.join(OTHER_SESSION).join("Extensions").join(BITWARDEN).exists());
        // Relances suivantes : l’extension ne revient pas.
        for _ in 0..2 {
            assert!(prepare_launch(&profile.0).0.is_empty());
            let again = sync_webstore_extensions(&profile.0, &sessions).unwrap();
            assert!(!again.changed && again.catalog.items.is_empty(), "{folder}");
        }
    }
}

#[test]
fn a_removal_made_before_any_background_scan_is_kept() {
    let profile = TempProfile::new();
    let sessions = vec!["default".to_owned(), OTHER_SESSION.to_owned()];
    let native = profile.0.join(OTHER_SESSION).join("Extensions").join(BITWARDEN);
    write_manifest(&native.join("2026.11.2_0"), "Bitwarden", "2026.11.2");
    write_native_state(&profile.0, OTHER_SESSION, Some(1));
    sync_webstore_extensions(&profile.0, &sessions).unwrap();
    assert_eq!(prepare_launch(&profile.0).0.len(), 1);
    std::thread::sleep(std::time::Duration::from_millis(5));
    write_native_state(&profile.0, OTHER_SESSION, None);
    assert!(sync_webstore_extensions(&profile.0, &sessions).unwrap().catalog.items.is_empty());
}

#[test]
fn reinstall_after_removal_is_kept_even_with_a_stale_session() {
    let (profile, sessions) = shared_bitwarden();
    write_native_state(&profile.0, "Default", None);
    assert!(sync_webstore_extensions(&profile.0, &sessions).unwrap().catalog.items.is_empty());
    write_native_state(&profile.0, OTHER_SESSION, Some(1));
    assert_eq!(sync_webstore_extensions(&profile.0, &sessions).unwrap().catalog.items.len(), 1);
    // `Default` n’a pas été rouverte : son ancienne fiche vidée ne compte pas.
    std::thread::sleep(std::time::Duration::from_millis(5));
    prepare_launch(&profile.0);
    write_native_state(&profile.0, OTHER_SESSION, Some(8));
    for _ in 0..2 {
        assert_eq!(sync_webstore_extensions(&profile.0, &sessions).unwrap().catalog.items.len(), 1);
    }
}

#[test]
fn a_shared_extension_survives_the_cleanup_of_its_native_folder() {
    let (profile, sessions) = shared_bitwarden();
    fs::remove_dir_all(profile.0.join(OTHER_SESSION).join("Extensions")).unwrap();
    assert_eq!(sync_webstore_extensions(&profile.0, &sessions).unwrap().catalog.items.len(), 1);
}

#[test]
fn crx3_import_writes_the_key_that_keeps_the_store_identifier() {
    let profile = TempProfile::new();
    let key = b"cle-publique-de-test";
    let digest = Sha256::digest(key);
    let id = chrome_id_from_digest(&digest);
    let field = |number: u64, value: &[u8]| {
        let mut out = Vec::new();
        encode_varint(number << 3 | 2, &mut out);
        encode_varint(value.len() as u64, &mut out);
        out.extend_from_slice(value);
        out
    };
    let mut header = field(2, &field(1, b"une-autre-cle"));
    header.extend(field(2, &field(1, key)));
    header.extend(field(10000, &field(1, &digest[..16])));
    let manifest = json!({ "manifest_version": 3, "name": "Sans clé", "version": "1.0" }).to_string();
    let mut crx = b"Cr24".to_vec();
    crx.extend(3u32.to_le_bytes());
    crx.extend((header.len() as u32).to_le_bytes());
    crx.extend(header);
    crx.extend(build_zip(&[("manifest.json", manifest.as_bytes())]));
    let path = profile.0.join("ext.crx");
    fs::write(&path, crx).unwrap();
    let record = install_local_path(&profile.0, &path).unwrap();
    assert_eq!(record.id, id);
    let dir = safe_extension_dir(&profile.0, &record.relative_dir).unwrap();
    assert_eq!(validate_manifest(&dir, "").unwrap().key_id, Some(id));
}

#[test]
fn toggle_enabled_updates_dirs_and_pending_restart_state() {
    let profile = TempProfile::new();
    let src = profile.0.join("ext-one");
    write_manifest(&src, "Toggle Ext", "1.0.0");
    let rec = install_local_path(&profile.0, &src).unwrap();

    let (dirs, enabled_ids) = enabled_extension_dirs(&profile.0);
    assert_eq!(dirs.len(), 1);
    assert!(enabled_ids.contains(&rec.id));

    let empty_loaded = HashSet::new();
    let snap_pending =
        extensions_snapshot(&load_catalog(&profile.0).unwrap(), &empty_loaded, false, None);
    assert_eq!(snap_pending["pendingRestart"], true);

    let snap_loaded =
        extensions_snapshot(&load_catalog(&profile.0).unwrap(), &enabled_ids, false, None);
    assert_eq!(snap_loaded["pendingRestart"], false);

    set_enabled(&profile.0, &rec.id, false).unwrap();
    let (dirs_after, _) = enabled_extension_dirs(&profile.0);
    assert!(dirs_after.is_empty());
    let snap_disabled =
        extensions_snapshot(&load_catalog(&profile.0).unwrap(), &enabled_ids, false, None);
    assert_eq!(snap_disabled["pendingRestart"], true);
}

#[test]
fn version_comparison_handles_multi_digit_segments() {
    assert!(is_newer_version("1.2.10_0", "1.2.9_0"));
    assert!(is_newer_version("2.0.0", "1.99.99"));
    assert!(!is_newer_version("1.2.9_0", "1.2.10_0"));
    assert!(!is_newer_version("1.0.0_0", "1.0.0_0"));
}

#[test]
fn fingerprint_changes_when_new_extension_directory_appears() {
    let profile = TempProfile::new();
    let sessions = vec!["default".to_owned()];
    let fp1 = compute_extensions_dir_fingerprint(&profile.0, &sessions);
    let id = "cccccccccccccccccccccccccccccccc";
    write_manifest(
        &profile.0.join("Default/Extensions").join(id).join("1.0.0_0"),
        "FP",
        "1.0.0",
    );
    let fp2 = compute_extensions_dir_fingerprint(&profile.0, &sessions);
    assert_ne!(fp1, fp2);
}

#[test]
fn relative_dir_validator_blocks_traversal_and_private_names() {
    assert!(is_valid_relative_dir("store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0.0"));
    assert!(is_valid_relative_dir("local/local-0123456789abcdef"));
    assert!(!is_valid_relative_dir("../Cookies"));
    assert!(!is_valid_relative_dir("store/../local/local-0123456789abcdef"));
    assert!(!is_valid_relative_dir("local/Cookies"));
    assert!(!is_valid_relative_dir("C:/Windows/System32"));
}

#[test]
fn a_local_extension_is_followed_through_its_chromium_identifier() {
    let profile = TempProfile::new();
    let source = profile.0.join("source");
    write_manifest(&source, "Locale", "1.0.0");
    let record = install_local_path(&profile.0, &source).unwrap();
    assert!(record.id.starts_with("local-"));
    prepare_launch(&profile.0);
    std::thread::sleep(std::time::Duration::from_millis(5));

    let settings = json!({ chromium_id(&profile.0, &record): { "disable_reasons": [] } });
    fs::create_dir_all(profile.0.join("Default")).unwrap();
    fs::write(
        profile.0.join("Default/Secure Preferences"),
        json!({ "extensions": { "settings": settings } }).to_string(),
    )
    .unwrap();
    let report = sync_webstore_extensions(&profile.0, &["default".to_owned()]).unwrap();
    assert!(report.catalog.items.is_empty());
}

#[test]
fn chromium_builtin_and_component_extensions_are_ignored_and_purged() {
    let profile = TempProfile::new();
    let sessions = vec!["default".to_owned()];
    let builtin_id = "lmjegmlicamnimmfhcmpkclmigmmcbeh";
    let component_id = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    write_manifest(
        &profile.0.join("Default/Extensions").join(builtin_id).join("3.10_0"),
        "Drive Launcher",
        "3.10",
    );
    write_manifest(
        &profile.0.join("Default/Extensions").join(component_id).join("1.0.0_0"),
        "Component Ext",
        "1.0.0",
    );
    let prefs = json!({
        "extensions": {
            "settings": {
                builtin_id: { "location": 1, "path": "ext" },
                component_id: { "location": 5, "path": "comp" }
            }
        }
    });
    fs::write(profile.0.join("Default/Secure Preferences"), prefs.to_string()).unwrap();

    // Aucun des deux ne doit entrer dans le catalogue.
    let report = sync_webstore_extensions(&profile.0, &sessions).unwrap();
    assert!(!report.changed);
    assert_eq!(report.synced_count, 0);
    assert_eq!(report.removed_count, 0);
    assert!(report.catalog.items.is_empty());

    // Une entrée préexistante de l’extension interne doit être purgée dès le scan suivant.
    let mut catalog = Catalog::default();
    catalog.items.push(ExtensionRecord {
        id: builtin_id.into(),
        name: "Drive Launcher".into(),
        version: "3.10_0".into(),
        source: ExtensionSource::WebStore,
        enabled: true,
        relative_dir: format!("store/{builtin_id}/3.10_0"),
        discovered_from_session: Some("default".into()),
        installed_at_ms: 1,
    });
    save_catalog(&profile.0, &catalog).unwrap();
    let purged = sync_webstore_extensions(&profile.0, &sessions).unwrap();
    assert!(purged.changed);
    assert_eq!(purged.synced_count, 0);
    assert_eq!(purged.removed_count, 1);
    assert!(purged.catalog.items.is_empty());
}

#[cfg(windows)]
#[test]
fn the_path_identifier_matches_the_one_chromium_computes() {
    let profile = TempProfile::new();
    let source = profile.0.join("source");
    write_manifest(&source, "Locale", "1.0.0");
    let mut record = install_local_path(&profile.0, &source).unwrap();
    record.relative_dir = "local/local-00a7913c2784070f".to_owned();
    // Même calcul que celui relevé dans CEF 154 : SHA-256 du chemin en UTF-16.
    for root in ["C:\\Profil", "c:\\Profil"] {
        assert_eq!(chromium_id(Path::new(root), &record), "dnngfjiglgbkpcjikhmogheflklbnffi");
    }
}
