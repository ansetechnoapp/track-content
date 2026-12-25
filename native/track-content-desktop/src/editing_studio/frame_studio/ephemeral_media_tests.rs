//! Tests des moteurs éphémères : transport simulé, 0 réseau, 0 écriture Keyring.

use std::path::Path;

use image::{Rgba, RgbaImage};
use serde_json::{Value, json};

use super::cloud_http::*;
use super::creative_quota::*;
use super::decompose::{DecomposeRequest, apply_cloud_cutout};
use super::ephemeral_enhance::*;
use super::ephemeral_media::*;
use super::ephemeral_test_support::*;
use super::*;

#[test]
fn cloudinary_credentials_validators_enforce_lowercase_cloud_name_and_mask() {
    assert_eq!(validate_cloudinary_cloud_name(" mon-cloud_1 ").unwrap(), "mon-cloud_1");
    for bad in ["", "Demo", "a/b", "a b", "é", &"a".repeat(65)] {
        assert!(validate_cloudinary_cloud_name(bad).is_err(), "{bad:?}");
    }
    assert!(validate_cloudinary_api_key("12345").is_err());
    assert!(validate_cloudinary_api_key("123456").is_ok());
    assert!(validate_cloudinary_api_secret("onze-signes").is_err());
    assert!(validate_cloudinary_api_secret(SECRET).is_ok());

    let full = [Some((SECRET.to_owned(), "keyring")), Some((SECRET.to_owned(), "keyring"))];
    let probe = ephemeral_probe("cloudinary", "Cloudinary", &full);
    assert_eq!((&probe["configured"], &probe["maskedHint"]), (&json!(true), &json!("SECR…6789")));
    assert!(!probe.to_string().contains(SECRET));
}

#[test]
fn imagekit_credentials_validators_require_https_ik_imagekit_io_endpoint() {
    for good in [ENDPOINT, "https://ik.imagekit.io/demo/", " https://IK.imagekit.io/demo "] {
        assert_eq!(validate_imagekit_url_endpoint(good).unwrap(), ENDPOINT, "{good}");
    }
    for bad in [
        "",
        "demo",
        "http://ik.imagekit.io/demo",
        "https://ik.imagekit.io/",
        "https://ik.imagekit.io/a/b",
        "https://ik.imagekit.io/a/../demo",
        "https://ik.imagekit.io:8443/demo",
        "https://user:pass@ik.imagekit.io/demo",
        "https://ik.imagekit.io.evil.com/demo",
        "https://ik.imagekit.io/demo?tr=x",
    ] {
        assert!(validate_imagekit_url_endpoint(bad).is_err(), "{bad}");
    }
    assert!(validate_imagekit_private_key("private_court").is_err());
    assert!(validate_imagekit_private_key("private_FACTICE0123").is_ok());
    let partial = [Some((SECRET.to_owned(), "keyring")), None];
    let probe = ephemeral_probe("imagekit", "ImageKit", &partial);
    assert_eq!((&probe["configured"], &probe["stored"]), (&json!(false), &json!(true)));
}

#[test]
fn cloudinary_transform_urls_cover_bg_removal_enhance_and_sanitized_bg_replace() {
    let url = |transform: &str| build_cloudinary_transform_url("demo", "tc_tmp_a1", transform);
    let base = "https://res.cloudinary.com/demo/image/upload";
    for simple in ["e_background_removal", "e_enhance"] {
        assert_eq!(url(simple).unwrap(), format!("{base}/{simple}/f_png/tc_tmp_a1.png"));
    }
    let replace = cloudinary_bg_replace_transform(" vieux/bureau, 1950: été ").unwrap();
    assert_eq!(replace, "e_gen_background_replace:prompt_vieux%20bureau%201950%20%C3%A9t%C3%A9");
    assert_eq!(url(&replace).unwrap(), format!("{base}/{replace}/f_png/tc_tmp_a1.png"));
    for bad in ["", "ab", "/,:", &"x".repeat(241)] {
        assert!(cloudinary_bg_replace_transform(bad).is_err(), "{bad:?}");
    }
    for paid in ["e_upscale", "e_enhance/w_9000", "e_gen_background_replace:prompt_a/b", "e_enhance:prompt_a", ""] {
        assert!(url(paid).unwrap_err().starts_with("BILLING_REQUIRED_BLOCKED"), "{paid}");
    }
    assert!(build_cloudinary_transform_url("demo", "photo", "e_enhance").is_err());
    assert!(build_cloudinary_transform_url("Demo", "tc_tmp_a1", "e_enhance").is_err());
}

#[test]
fn imagekit_transform_urls_allow_bgremove_upscale_retouch_and_block_removedotbg_with_billing_code() {
    let file = format!("{ENDPOINT}/tc_tmp/a.png");
    for (transform, cost) in [("e-bgremove", 10), ("e-upscale", 5), ("e-retouch", 5)] {
        assert_eq!(assert_allowed_imagekit_transform(transform).unwrap(), cost);
        assert_eq!(build_imagekit_transform_url(&file, transform).unwrap(), format!("{file}?tr={transform},f-png"));
    }
    let versioned = build_imagekit_transform_url(&format!("{file}?v=1"), "e-upscale").unwrap();
    assert!(versioned.ends_with("?v=1&tr=e-upscale,f-png"));
    for paid in ["e-removedotbg", "e-upscale:e-removedotbg", "e-genfill", ""] {
        let error = build_imagekit_transform_url(&file, paid).unwrap_err();
        assert!(error.starts_with("BILLING_REQUIRED_BLOCKED"), "{error}");
    }
    assert!(build_imagekit_transform_url("https://evil.com/a.png", "e-upscale").is_err());
}

#[test]
fn cloudinary_upload_and_multipart_builders_produce_valid_rfc7578_and_parse_public_id() {
    let image = cutout_png();
    let fields = [("public_id", "tc_tmp_a"), ("overwrite", "true")];
    let body = build_multipart_body("limite", &fields, "file", "tc_tmp_a.png", &image);
    let text = String::from_utf8_lossy(&body);
    assert_eq!(text.matches("--limite\r\n").count(), 3);
    assert!(text.ends_with("\r\n--limite--\r\n"));
    assert!(text.contains("name=\"public_id\"\r\n\r\ntc_tmp_a\r\n"));
    assert!(text.contains("name=\"overwrite\"\r\n\r\ntrue\r\n"));
    assert!(text.contains("name=\"file\"; filename=\"tc_tmp_a.png\"\r\nContent-Type: image/png\r\n\r\n"));
    assert!(body.windows(image.len()).any(|window| window == image));

    assert_eq!(parse_cloudinary_upload_response(&json!({ "public_id": "tc_tmp_a" })).unwrap(), "tc_tmp_a");
    for bad in [json!({}), json!({ "public_id": "photo" }), json!({ "public_id": "tc_tmp_a/../b" })] {
        assert!(parse_cloudinary_upload_response(&bad).is_err(), "{bad}");
    }
}

#[test]
fn imagekit_upload_and_multipart_builders_produce_valid_rfc7578_and_parse_file_id() {
    let dir = temp();
    let transport = FakeTransport::with(vec![reply(200, false, &cutout_png())]);
    let source = source_file(dir.path());
    cutout_cascade_at(&engines(&transport, dir.path(), false, true), &source, "imagekit_cutout_free", false, no_poof)
        .unwrap();
    assert_eq!(transport.uploads.borrow()[0], "https://upload.imagekit.io/api/v1/files/upload");

    let fields = [("fileName", "tc_tmp_a.jpg"), ("folder", "/tc_tmp"), ("useUniqueFileName", "true")];
    let body = build_multipart_body("limite", &fields, "file", "tc_tmp_a.jpg", b"\xff\xd8\xffphoto");
    let text = String::from_utf8_lossy(&body);
    assert_eq!(text.matches("--limite\r\n").count(), 4);
    assert!(text.contains("name=\"folder\"\r\n\r\n/tc_tmp\r\n"));
    assert!(text.contains("Content-Type: image/jpeg\r\n\r\n"));

    let url = format!("{ENDPOINT}/tc_tmp/a.png");
    let parse = |value: Value| parse_imagekit_upload_response(&value, ENDPOINT);
    assert_eq!(parse(json!({ "fileId": "f1", "url": url })).unwrap(), ("f1".to_owned(), url.clone()));
    for bad in [
        json!({ "url": url }),
        json!({ "fileId": "f1" }),
        json!({ "fileId": "../f1", "url": url }),
        json!({ "fileId": "f1", "url": "https://ik.imagekit.io/demo2/a.png" }),
        json!({ "fileId": "f1", "url": "https://evil.com/a.png" }),
    ] {
        assert!(parse(bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn cloudinary_polling_retries_on_423_and_420_then_succeeds_on_200_png() {
    let image = cutout_png();
    let transport =
        FakeTransport::with(vec![reply(423, false, b""), reply(420, false, b""), reply(200, false, &image)]);
    assert_eq!(poll_transformed_png(&transport, "https://x", &[2, 3, 4, 5, 5]).unwrap(), image);
    assert_eq!((transport.fetched.borrow().len(), transport.waited.get()), (3, 5));

    // ImageKit : 200 et page HTML tant que l'image se prépare.
    let transport = FakeTransport::with(vec![reply(200, true, b"<html>"), reply(200, false, &image)]);
    assert_eq!(poll_transformed_png(&transport, "https://x", &[3]).unwrap(), image);

    for (bad, expected) in [(reply(200, false, b"<html>"), "PNG"), (reply(404, false, b""), "HTTP 404")] {
        let transport = FakeTransport::with(vec![bad]);
        assert!(poll_transformed_png(&transport, "https://x", &[2]).unwrap_err().contains(expected));
        assert_eq!(transport.waited.get(), 0, "une erreur définitive n'attend pas");
    }
}

#[test]
fn cloudinary_polling_fails_cleanly_after_max_attempts_without_charging_quota() {
    let dir = temp();
    let source = source_file(dir.path());
    let transport = FakeTransport::with((0..20).map(|_| reply(423, false, b"")).collect());
    let engines = engines(&transport, dir.path(), true, false);
    let result = cutout_cascade_at(&engines, &source, "cloudinary_cutout_free", false, no_poof);
    let error = result.err().unwrap();
    assert!(error.contains("toujours en cours"), "{error}");
    assert_eq!(transport.fetched.borrow().len(), 6);
    assert!(transport.waited.get() <= 25);
    assert_eq!(engines.paths.quota().cloudinary_tx_used(NOW), 0);
    assert_eq!(transport.removed.borrow().len(), 1);
}

#[test]
fn ephemeral_guard_always_invokes_remote_delete_on_success_and_on_error() {
    let dir = temp();
    let source = source_file(dir.path());
    let run = |transport: &FakeTransport, strategy: &str| {
        let engines = engines(transport, dir.path(), true, true);
        cutout_cascade_at(&engines, &source, strategy, false, no_poof).is_ok()
    };
    let (cloudinary, imagekit) = ("cloudinary_cutout_free", "imagekit_cutout_free");
    const IMAGEKIT_FILE: &str = "https://api.imagekit.io/v1/files/file123";

    let ok = || vec![reply(200, false, &cutout_png())];
    let success = FakeTransport::with(ok());
    assert!(run(&success, cloudinary));
    assert!(success.removed.borrow()[0].starts_with("tc_tmp_"));
    let success = FakeTransport::with(ok());
    assert!(run(&success, imagekit));
    assert_eq!(*success.removed.borrow(), [IMAGEKIT_FILE]);

    // Téléchargement coupé, HTTP 500 ou réponse qui n'est pas une image.
    for replies in [vec![], vec![reply(500, false, b"")], vec![reply(200, false, b"<html>")]] {
        let count = replies.len();
        let failed = FakeTransport::with(replies);
        assert!(!run(&failed, imagekit), "cas {count}");
        assert_eq!(*failed.removed.borrow(), [IMAGEKIT_FILE]);
    }
    // URL étrangère au compte : le fichier envoyé est tout de même supprimé.
    let foreign = FakeTransport { upload_url: Some("https://ik.imagekit.io/autre/a.png"), ..FakeTransport::default() };
    assert!(!run(&foreign, imagekit));
    assert_eq!(*foreign.removed.borrow(), [IMAGEKIT_FILE]);
    // Réponse d'envoi perdue : le nom Cloudinary est connu d'avance.
    let lost = FakeTransport { lose_upload_reply: true, ..FakeTransport::default() };
    assert!(!run(&lost, cloudinary));
    assert_eq!(lost.removed.borrow().len(), 1);

    // Suppression refusée : deux essais, puis un résultat honnête.
    let stuck = FakeTransport { refuse_removal: true, ..FakeTransport::default() };
    let file = RemoteFile { url: IMAGEKIT_FILE.to_owned(), auth: None, form: Vec::new() };
    assert!(!EphemeralRemoteGuard::new(&stuck, file).finish());
    assert_eq!(stuck.removed.borrow().len(), 2);
}

#[test]
fn cloudinary_rolling_30d_quota_evicts_old_events_and_enforces_22000_tx_cap() {
    let dir = temp();
    let path = dir.path().join("quotas.json");
    // Fichier écrit par le lot FREE-3 : les nouveaux compteurs partent de zéro.
    let old = json!({ "utcDay": "2026-12-25", "utcMonth": "2026-12", "poofCutoutsUsed": 7 });
    std::fs::write(&path, old.to_string()).unwrap();
    let mut store = CreativeQuotaStore::load_from(&path);
    assert_eq!((store.poof_used(NOW), store.cloudinary_tx_used(NOW)), (7, 0));

    store.record_cloudinary(20_000, NOW - 29 * DAY).unwrap();
    store.record_cloudinary(1_925, NOW).unwrap();
    let store = CreativeQuotaStore::load_from(&path);
    assert_eq!(store.cloudinary_tx_remaining(NOW), 75);
    store.check_cloudinary(75, NOW).unwrap();
    assert!(store.check_cloudinary(100, NOW).unwrap_err().contains("22000"));
    let two_days_later = NOW + 2 * DAY;
    assert_eq!(store.cloudinary_tx_used(two_days_later), 1_925);
    store.check_cloudinary(230, two_days_later).unwrap();
}

#[test]
fn imagekit_monthly_quota_resets_on_new_month_and_enforces_620_units_cap() {
    let dir = temp();
    let path = dir.path().join("quotas.json");
    let mut store = CreativeQuotaStore::load_from(&path);
    store.record_imagekit(615, NOW).unwrap();
    store.record_cloudinary(75, NOW).unwrap();
    store.check_imagekit(5, NOW).unwrap();
    assert!(store.check_imagekit(10, NOW).unwrap_err().contains("620"));
    assert_eq!(store.imagekit_units_remaining(NOW + DAY), 5, "même mois");
    let january = NOW + 10 * DAY;
    assert_eq!(store.imagekit_units_remaining(january), IMAGEKIT_SAFE_UNITS_LIMIT);
    assert_eq!(store.cloudinary_tx_used(january), 75, "la fenêtre glissante ignore le mois");
}

#[test]
fn auto_cloud_cutout_cascade_falls_back_cloudinary_to_imagekit_to_poof() {
    let dir = temp();
    let mut doc = document(dir.path());
    let source = Path::new(&doc.source_frame_path).to_owned();
    const AUTO: &str = "auto_cloud_cutout";

    let transport = FakeTransport::with(vec![reply(200, false, &cutout_png())]);
    let ready = engines(&transport, dir.path(), true, true);
    let first = cutout_cascade_at(&ready, &source, AUTO, false, no_poof).ok().unwrap();
    assert_eq!((first.strategy, first.skipped.is_none()), ("cloudinary_cutout_free", true));
    assert_eq!(ready.paths.quota().cloudinary_tx_used(NOW), 75);

    // Cloudinary échoue, ImageKit prend le relais : seul ImageKit est compté.
    let transport = FakeTransport::with(vec![reply(500, false, b""), reply(200, false, &cutout_png())]);
    let ready = engines(&transport, dir.path(), true, true);
    let second = cutout_cascade_at(&ready, &source, AUTO, false, no_poof).ok().unwrap();
    assert_eq!(second.strategy, "imagekit_cutout_free");
    assert!(second.skipped.unwrap().contains("Cloudinary : réponse inattendue (HTTP 500)"));
    let quota = ready.paths.quota();
    assert_eq!((quota.cloudinary_tx_used(NOW), quota.imagekit_units_used(NOW)), (75, 10));

    let transport = FakeTransport::default();
    let nothing = engines(&transport, dir.path(), false, false);
    let subject = image::load_from_memory(&cutout_png()).unwrap().to_rgba8();
    let third = cutout_cascade_at(&nothing, &source, AUTO, false, || Ok(Some(subject))).ok().unwrap();
    assert_eq!(third.strategy, "poof_cutout_free");

    // Rien de prêt : bascule Flow et pur Rust, avec la raison de chaque moteur.
    let failed = cutout_cascade_at(&nothing, &source, AUTO, false, || Err("Clé Poof absente".to_owned()));
    let req: DecomposeRequest = serde_json::from_value(json!({ "docId": doc.doc_id, "strategy": AUTO })).unwrap();
    let outcome = apply_cloud_cutout(&mut doc, dir.path(), &req, failed.map(|found| found.image)).unwrap();
    let reason = outcome.fallback_reason.unwrap();
    for part in ["Cloudinary : non configuré", "ImageKit : non configuré", "Clé Poof absente"] {
        assert!(reason.contains(part), "{reason}");
    }
    assert!(outcome.flow_handoff_path.is_some() && outcome.layers.is_some());

    // En simulation, aucun moteur n'est appelé.
    let ready = engines(&transport, dir.path(), true, true);
    let dry = cutout_cascade_at(&ready, &source, AUTO, true, no_poof).ok().unwrap();
    assert!(dry.image.is_none() && transport.uploads.borrow().is_empty());
}

#[test]
fn enhance_dry_run_validates_modes_prompts_and_returns_exact_cost_without_network() {
    let dir = temp();
    let doc = document(dir.path());
    let transport = FakeTransport::default();
    let quote = |cloudinary: bool, imagekit: bool, mut value: Value| {
        value["docId"] = json!(doc.doc_id);
        value["dryRun"] = json!(true);
        enhance_frame_document_at(&engines(&transport, dir.path(), cloudinary, imagekit), &request(value))
    };
    for (mode, provider, cost, after) in [
        ("auto_upscale", "imagekit", 5, 615),
        ("imagekit_retouch", "imagekit", 5, 615),
        ("cloudinary_enhance", "cloudinary", 100, 21_900),
    ] {
        let report = quote(true, true, json!({ "mode": mode })).unwrap();
        assert_eq!(report["providerPlanned"], provider, "{mode}");
        assert_eq!((&report["estimatedCost"], &report["remainingQuotaAfter"]), (&json!(cost), &json!(after)));
        assert_eq!((&report["dryRun"], &report["providerConfigured"]), (&json!(true), &json!(true)));
    }
    let replace = json!({ "mode": "cloudinary_bg_replace", "prompt": "bureau ancien" });
    let report = quote(false, false, replace).unwrap();
    assert_eq!(report["estimatedCostLabel"], "230 transformations Cloudinary");
    assert_eq!(report["providerConfigured"], false);
    // Sans clé ImageKit, le mode automatique annonce Cloudinary.
    assert_eq!(quote(true, false, json!({})).unwrap()["providerPlanned"], "cloudinary");

    for bad in [
        json!({ "mode": "inconnu" }),
        json!({ "mode": "cloudinary_bg_replace" }),
        json!({ "mode": "cloudinary_bg_replace", "prompt": "ab" }),
        json!({ "mode": "auto_upscale", "prompt": "bureau ancien" }),
        json!({ "targetLayerId": "absent" }),
    ] {
        assert!(quote(true, true, bad.clone()).is_err(), "{bad}");
    }
    let absent = request(json!({ "docId": "fdoc_absent", "dryRun": true }));
    assert!(enhance_frame_document_at(&engines(&transport, dir.path(), true, true), &absent).is_err());
    assert!(serde_json::from_value::<EnhanceFrameRequest>(json!({ "docId": "a", "dry": true })).is_err());
    assert!(transport.uploads.borrow().is_empty() && transport.fetched.borrow().is_empty());
    assert_eq!(store::load_document(&doc.doc_id).unwrap().revision, doc.revision);
}

#[test]
fn enhance_applies_result_to_document_versioned_png_and_preserves_source() {
    let dir = temp();
    let doc = document(dir.path());
    let source = std::fs::read(&doc.source_frame_path).unwrap();
    let restored = png(&RgbaImage::from_pixel(192, 108, Rgba([9, 9, 9, 255])));
    let transport = FakeTransport::with(vec![reply(200, true, b"<html>"), reply(200, false, &restored)]);
    let ready = engines(&transport, dir.path(), true, true);
    let report = enhance_frame_document_at(&ready, &request(json!({ "docId": doc.doc_id }))).unwrap();

    assert_eq!((&report["providerUsed"], &report["cleanedRemote"]), (&json!("imagekit"), &json!(true)));
    assert_eq!((&report["width"], &report["height"]), (&json!(192), &json!(108)));
    let output = report["outputPath"].as_str().unwrap();
    assert!(output.ends_with(&format!("enhanced_auto_upscale_v{}.png", doc.revision + 1)));
    assert_eq!(std::fs::read(output).unwrap(), restored);
    assert_eq!(std::fs::read(&doc.source_frame_path).unwrap(), source, "source intacte");
    assert_eq!(ready.paths.quota().imagekit_units_used(NOW), 5);

    let mut saved = store::load_document(&doc.doc_id).unwrap();
    assert_eq!((saved.revision, saved.layers.len()), (doc.revision + 1, doc.layers.len()));
    assert_eq!(report["layerId"], "layer_base");
    assert_eq!(saved.layers[0].asset_path.as_deref(), Some(output));

    // Après un détourage, le fond reconstruit est repris : jamais l'image qui contient encore le sujet.
    let mut plate = saved.layers[0].clone();
    plate.layer_id = "layer_bg_clean".to_owned();
    let plate_path = dir.path().join("plate.png");
    std::fs::write(&plate_path, cutout_png()).unwrap();
    plate.asset_path = Some(plate_path.to_string_lossy().into_owned());
    saved.layers.insert(0, plate);
    store::save_document(&saved).unwrap();
    let transport = FakeTransport::with(vec![reply(200, false, &restored)]);
    let ready = engines(&transport, dir.path(), true, false);
    let report = enhance_frame_document_at(&ready, &request(json!({ "docId": doc.doc_id }))).unwrap();
    assert_eq!((&report["layerId"], &report["providerUsed"]), (&json!("layer_bg_clean"), &json!("cloudinary")));
    assert!(report["fallbackReason"].as_str().unwrap().contains("ImageKit"));
}
