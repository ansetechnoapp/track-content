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

    // Remove and ensure tombstone prevents re-mirroring.
    let after_remove = remove_extension(&profile.0, id).unwrap();
    assert!(after_remove.tombstones.contains(&id.to_owned()));
    let report2 =
        sync_webstore_extensions(&profile.0, &["default".into(), uuid_session.into()]).unwrap();
    assert!(!report2.changed);
    assert!(!report2.catalog.items.iter().any(|e| e.id == id));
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
