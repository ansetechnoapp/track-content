//! Tests des connecteurs créatifs : aucun appel réseau, aucune écriture dans le Keyring.

use std::path::{Path, PathBuf};

use base64::Engine;
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};

use super::creative_cloud::*;
use super::creative_quota::*;
use super::decompose::{DecomposeRequest, apply_cloud_cutout, decompose_frame_document};
use super::ops::{OpenFrameRequest, open_frame_document_at};
use super::*;
use crate::editing_studio::cloud_stt::chunker::TempDirCleanup;

/// 25 décembre 2026, 12:00 UTC.
const NOW: i64 = 1_798_200_000;
const DAY: i64 = 86_400;
const KEY: &str = "pk_FACTICE0123456789wxyz";

fn temp() -> TempDirCleanup {
    TempDirCleanup::create("tc_creative_test").expect("dossier temporaire")
}

fn encode(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let image = image::DynamicImage::ImageRgba8(image.clone());
    if format == ImageFormat::Jpeg {
        image.to_rgb8().write_to(&mut out, format).unwrap();
    } else {
        image.write_to(&mut out, format).unwrap();
    }
    out.into_inner()
}

fn request(value: Value) -> GenerateBgRequest {
    serde_json::from_value(value).expect("requête valide")
}

fn write_stt_quota(root: &Path, day: &str, audio_seconds: f64) {
    let state = json!({ "utcDay": day, "cloudflare": { "audioSeconds": audio_seconds } });
    std::fs::write(root.join("cloud-stt-quotas.json"), state.to_string()).unwrap();
}

/// Carré opaque de sujet au centre d'une image transparente.
fn cutout(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let inside =
            (width / 3..width * 2 / 3).contains(&x) && (height / 3..height * 2 / 3).contains(&y);
        Rgba([220, 30, 30, if inside { 255 } else { 0 }])
    })
}

fn document(dir: &Path) -> (FrameCanvasDocument, PathBuf) {
    let source = dir.join("source_test.png");
    RgbaImage::from_pixel(96, 54, Rgba([20, 90, 200, 255]))
        .save(&source)
        .unwrap();
    let doc = open_frame_document_at(&OpenFrameRequest {
        project_id: "proj_creative_test".to_owned(),
        composition_id: "main".to_owned(),
        timecode_sec: 1.0,
        source_path: Some(source.to_string_lossy().into_owned()),
        title: None,
    })
    .expect("document de test");
    (doc, source)
}

fn no_flux(_: &str, _: u32) -> Result<Vec<u8>, String> {
    panic!("aucun appel à Cloudflare n'est attendu")
}

fn no_poof(_: &str, _: &[u8]) -> Result<Vec<u8>, String> {
    panic!("aucun appel à Poof n'est attendu")
}

#[test]
fn cf_image_model_whitelist_allows_flux_schnell_and_blocks_paid_models() {
    assert_free_cf_image_model("@cf/black-forest-labs/flux-1-schnell").unwrap();
    for model in [
        "@cf/black-forest-labs/flux-1-dev",
        "@cf/black-forest-labs/flux-2-klein-9b",
        "gemini-nano-banana-3",
        "",
    ] {
        let error = assert_free_cf_image_model(model).unwrap_err();
        assert!(error.starts_with("BILLING_REQUIRED_BLOCKED"), "{error}");
    }
}

#[test]
fn flux_neurons_estimator_matches_cloudflare_tile_and_step_pricing() {
    assert_eq!(estimate_flux_neurons(1024, 1024, 4), 57.6);
    assert_eq!(estimate_flux_neurons(512, 512, 4), 43.2);
    assert_eq!(estimate_flux_neurons(768, 512, 1), 19.2);
    assert_eq!(estimate_flux_neurons(1024, 1024, 8), 96.0);
}

#[test]
fn stt_neurons_reserve_3000_is_always_protected_against_flux_generation() {
    let dir = temp();
    let paths = CreativePaths::at(dir.path());
    assert_eq!(paths.remaining_neurons(NOW), 7_000.0);
    write_stt_quota(dir.path(), "2026-12-25", 6_000.0);
    assert_eq!(paths.remaining_neurons(NOW), 2_337.0);
    write_stt_quota(dir.path(), "2026-12-24", 6_000.0);
    assert_eq!(paths.remaining_neurons(NOW), 7_000.0, "consommation d'hier");

    paths.quota().record_flux(6_950.0, NOW).unwrap();
    assert_eq!(paths.remaining_neurons(NOW), 50.0);
    for dry_run in [true, false] {
        let req = request(json!({ "prompt": "papier sombre", "dryRun": dry_run }));
        let error = generate_background_at(&paths, &req, true, NOW, no_flux).unwrap_err();
        assert!(error.contains("3 000 Neurons"), "{error}");
    }
    write_stt_quota(dir.path(), "2026-12-25", 600_000.0);
    assert_eq!(paths.remaining_neurons(NOW), 0.0, "jamais négatif");
}

#[test]
fn creative_quota_store_resets_daily_for_flux_and_monthly_for_poof() {
    let dir = temp();
    let path = dir.path().join("quotas.json");
    let mut store = CreativeQuotaStore::load_from(&path);
    store.record_flux(57.6, NOW).unwrap();
    for _ in 0..POOF_SAFE_LIMIT {
        store.record_poof(NOW).unwrap();
    }
    let store = CreativeQuotaStore::load_from(&path);
    assert_eq!(store.flux_neurons_used(NOW), 57.6);
    assert!(store.check_poof(NOW).unwrap_err().contains("95/100"));

    let tomorrow = NOW + DAY;
    assert_eq!(store.flux_neurons_used(tomorrow), 0.0);
    assert_eq!(store.poof_used(tomorrow), POOF_SAFE_LIMIT, "même mois");
    let january = NOW + 10 * DAY;
    assert_eq!(store.poof_used(january), 0);
    store.check_poof(january).unwrap();
}

#[test]
fn poof_multipart_builder_produces_valid_rfc7578_payload() {
    let image = encode(&cutout(4, 4), ImageFormat::Png);
    let body = build_poof_multipart_body("limite", "a\"b\r\nc.png", &image);
    let text = String::from_utf8_lossy(&body);
    assert_eq!(text.matches("--limite\r\n").count(), 3);
    assert!(text.ends_with("\r\n--limite--\r\n"));
    assert!(text.contains("name=\"format\"\r\n\r\npng\r\n"));
    assert!(text.contains("name=\"channels\"\r\n\r\nrgba\r\n"));
    assert!(text.contains(
        "name=\"image_file\"; filename=\"a_b__c.png\"\r\nContent-Type: image/png\r\n\r\n"
    ));
    assert!(body.windows(image.len()).any(|window| window == image));
}

#[test]
fn poof_png_magic_validator_rejects_html_or_json_errors() {
    let dir = temp();
    let paths = CreativePaths::at(dir.path());
    let source = dir.path().join("source.png");
    std::fs::write(&source, b"image").unwrap();
    let png = encode(&cutout(6, 6), ImageFormat::Png);
    let run = |reply: Result<Vec<u8>, String>| {
        remove_background_at(&paths, &source, Some(KEY), NOW, |_, _| reply)
    };
    assert!(run(Ok(b"<html>".to_vec())).is_err());
    assert!(run(Ok(b"{\"error\":1}".to_vec())).is_err());
    assert!(run(Err("HTTP 500".to_owned())).is_err());
    assert_eq!(paths.quota().poof_used(NOW), 0, "un échec ne coûte rien");
    assert_eq!(run(Ok(png)).unwrap().dimensions(), (6, 6));
    assert_eq!(paths.quota().poof_used(NOW), 1);
}

#[test]
fn poof_key_validator_rejects_bad_secrets_and_never_leaks_in_probe() {
    assert_eq!(validate_poof_key(&format!(" {KEY} ")).unwrap(), KEY);
    for bad in [
        "",
        "court",
        "clé accentuée 0123456789",
        "pk_\u{7}0123456789abcdef",
    ] {
        assert!(validate_poof_key(bad).is_err(), "{bad:?}");
    }
    let probe = poof_probe(Some((KEY, "keyring")));
    assert_eq!(probe["maskedHint"], "pk_F…wxyz");
    assert!(!probe.to_string().contains(KEY));
    assert_eq!(poof_probe(None)["configured"], false);

    let check = |value: Value| check_config_request(&serde_json::from_value(value).unwrap());
    assert!(!check(json!({})).unwrap());
    assert!(check(json!({ "provider": "poof", "apiKey": KEY })).unwrap());
    assert!(check(json!({ "provider": "poof", "delete": true })).unwrap());
    assert!(check(json!({ "provider": "poof", "apiKey": KEY, "delete": true })).is_err());
    assert!(check(json!({ "provider": "cloudflare", "apiKey": KEY })).is_err());
    let error = check(json!({ "apiKey": KEY })).unwrap_err();
    assert!(!error.contains(KEY));
}

#[test]
fn cf_flux_response_parser_decodes_json_base64_and_raw_image_bytes() {
    let jpeg = encode(&cutout(16, 16), ImageFormat::Jpeg);
    let encoded = base64::engine::general_purpose::STANDARD.encode(&jpeg);
    let reply =
        |image: String| json!({ "success": true, "result": { "image": image } }).to_string();
    assert_eq!(
        parse_cf_flux_image_bytes(reply(encoded.clone()).as_bytes()).unwrap(),
        jpeg
    );
    let data_uri = reply(format!("data:image/jpeg;base64,{encoded}"));
    assert_eq!(
        parse_cf_flux_image_bytes(data_uri.as_bytes()).unwrap(),
        jpeg
    );
    assert_eq!(parse_cf_flux_image_bytes(&jpeg).unwrap(), jpeg);
    let text = base64::engine::general_purpose::STANDARD.encode("pas une image");
    for bad in [
        reply(text),
        reply("***".to_owned()),
        "{}".to_owned(),
        "<html>".to_owned(),
    ] {
        assert!(parse_cf_flux_image_bytes(bad.as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn generate_bg_dry_run_checks_model_and_returns_exact_neurons_quote() {
    let dir = temp();
    let paths = CreativePaths::at(dir.path());
    let quote = |value: Value| generate_background_at(&paths, &request(value), false, NOW, no_flux);
    let report = quote(json!({ "prompt": "dark paper texture", "dryRun": true })).unwrap();
    assert_eq!(report["estimatedNeurons"], 57.6);
    assert_eq!(report["remainingForImagesAfter"], 6_942.4);
    assert_eq!(report["sttReservedNeurons"], 3_000.0);
    assert_eq!(report["cloudflareConfigured"], false);
    // Flux rend toujours 1024×1024 : demander moins ne coûte pas moins.
    let small = quote(json!({ "prompt": "abc", "width": 512, "height": 512, "dryRun": true }));
    assert_eq!(small.unwrap()["estimatedNeurons"], 57.6);
    let paid =
        json!({ "prompt": "abc", "model": "@cf/black-forest-labs/flux-1-dev", "dryRun": true });
    assert!(
        quote(paid)
            .unwrap_err()
            .starts_with("BILLING_REQUIRED_BLOCKED")
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        0,
        "rien n'est écrit"
    );
}

#[test]
fn generate_bg_rejects_invalid_dimensions_steps_or_empty_prompt() {
    let dir = temp();
    let paths = CreativePaths::at(dir.path());
    for bad in [
        json!({ "prompt": "  " }),
        json!({ "prompt": "x".repeat(601) }),
        json!({ "prompt": "abc", "width": 640 }),
        json!({ "prompt": "abc", "height": 4096 }),
        json!({ "prompt": "abc", "steps": 0 }),
        json!({ "prompt": "abc", "steps": 9 }),
    ] {
        assert!(generate_background_at(&paths, &request(bad), true, NOW, no_flux).is_err());
    }
    assert!(
        serde_json::from_value::<GenerateBgRequest>(json!({ "prompt": "abc", "dry": true }))
            .is_err()
    );
}

#[test]
fn generate_bg_adds_a_cropped_layer_below_the_subject_and_counts_neurons() {
    let dir = temp();
    let paths = CreativePaths::at(dir.path());
    let (doc, _) = document(dir.path());
    let image = encode(
        &RgbaImage::from_pixel(1024, 1024, Rgba([9, 9, 9, 255])),
        ImageFormat::Jpeg,
    );
    let req = request(json!({ "docId": doc.doc_id, "prompt": "papier", "layerName": "Papier" }));
    let report = generate_background_at(&paths, &req, true, NOW, |prompt, steps| {
        assert_eq!((prompt, steps), ("papier", 4));
        Ok(image.clone())
    })
    .unwrap();
    assert_eq!(
        (report["width"].as_u64(), report["height"].as_u64()),
        (Some(1024), Some(576))
    );
    assert_eq!(paths.quota().flux_neurons_used(NOW), 57.6);

    let saved = store::load_document(&doc.doc_id).unwrap();
    assert_eq!(saved.revision, doc.revision + 1);
    let added = &saved.layers[1];
    assert_eq!(
        (added.name.as_str(), &added.kind),
        ("Papier", &FrameLayerKind::ImageLayer)
    );
    assert_eq!(report["layerId"], added.layer_id);
    let path = added.asset_path.as_deref().unwrap();
    assert_eq!(image::image_dimensions(path).unwrap(), (1024, 576));

    let mut empty = saved.clone();
    empty.layers.clear();
    insert_generated_background(&mut empty, path, None);
    assert_eq!(empty.layers[0].kind, FrameLayerKind::BackgroundCleanPlate);
    assert!(empty.overscan.overscan_safe);
}

#[test]
fn decompose_poof_without_key_falls_back_cleanly_to_flow_and_native_rust() {
    let dir = temp();
    let paths = CreativePaths::at(dir.path());
    let (mut doc, source) = document(dir.path());
    let req: DecomposeRequest =
        serde_json::from_value(json!({ "docId": doc.doc_id, "strategy": "poof_cutout_free" }))
            .unwrap();
    let missing = remove_background_at(&paths, &source, None, NOW, no_poof).map(Some);
    let outcome = apply_cloud_cutout(&mut doc, dir.path(), &req, missing).unwrap();
    assert!(
        outcome
            .fallback_reason
            .unwrap()
            .contains("Clé Poof absente")
    );
    assert!(Path::new(&outcome.flow_handoff_path.unwrap()).is_file());
    let (clean, subject) = outcome.layers.unwrap();
    assert!(Path::new(&clean).is_file() && Path::new(&subject).is_file());

    for _ in 0..POOF_SAFE_LIMIT {
        paths.quota().record_poof(NOW).unwrap();
    }
    let exhausted = remove_background_at(&paths, &source, Some(KEY), NOW, no_poof).unwrap_err();
    assert!(exhausted.contains("Quota mensuel Poof"));
    assert_eq!(
        paths.quota().poof_used(NOW),
        POOF_SAFE_LIMIT,
        "0 crédit décompté"
    );
    // Un sujet introuvable bascule aussi, sans calque vide.
    let empty = Ok(Some(RgbaImage::new(96, 54)));
    let outcome = apply_cloud_cutout(&mut doc, dir.path(), &req, empty).unwrap();
    assert!(outcome.fallback_reason.unwrap().contains("aucun sujet"));

    let flow: DecomposeRequest =
        serde_json::from_value(json!({ "docId": doc.doc_id, "strategy": "google_flow_cef" }))
            .unwrap();
    let result = decompose_frame_document(&flow).unwrap();
    assert_eq!(result.strategy_used, "google_flow_cef");
    assert!(result.clean_plate_path.is_some() && result.flow_handoff_path.is_some());
}

#[test]
fn poof_cutout_replaces_layers_and_hides_the_opaque_source() {
    let dir = temp();
    let (mut doc, _) = document(dir.path());
    let req: DecomposeRequest = serde_json::from_value(json!({ "docId": doc.doc_id })).unwrap();
    // Poof peut rendre une autre taille : le sujet est remis à celle de la source.
    let outcome = apply_cloud_cutout(&mut doc, dir.path(), &req, Ok(Some(cutout(48, 27)))).unwrap();
    assert!(outcome.fallback_reason.is_none());
    let (clean, subject) = outcome.layers.unwrap();
    assert_eq!(image::image_dimensions(&clean).unwrap(), (96, 54));
    assert_eq!(image::image_dimensions(&subject).unwrap(), (96, 54));
    let visible = |id: &str| {
        doc.layers
            .iter()
            .find(|l| l.layer_id == id)
            .unwrap()
            .visible
    };
    assert!(visible("layer_bg_clean") && visible("layer_subject") && !visible("layer_base"));
}

#[test]
fn clean_plate_from_alpha_mask_fills_subject_without_transparent_holes() {
    let mut source = RgbaImage::from_pixel(48, 48, Rgba([20, 90, 200, 255]));
    let subject = cutout(48, 48);
    for (x, y, pixel) in subject.enumerate_pixels() {
        if pixel[3] > 0 {
            source.put_pixel(x, y, *pixel);
        }
    }
    let plate = clean_plate_from_alpha_mask(&source, &subject);
    assert!(plate.pixels().all(|pixel| pixel[3] == 255));
    let center = plate.get_pixel(24, 24);
    assert!(
        center[2] > 150 && center[0] < 60,
        "le sujet rouge a disparu : {center:?}"
    );
}

#[test]
fn cloud_config_accepts_only_the_fields_of_its_provider() {
    const SECRET: &str = "SECRET-factice-0123456789";
    let check = |value: Value| check_config_request(&serde_json::from_value(value).unwrap());
    let all = json!({ "provider": "cloudinary", "cloudName": "demo", "apiKey": "123456", "apiSecret": SECRET });
    assert!(check(all).unwrap());
    assert!(check(json!({ "provider": "cloudinary", "delete": true })).unwrap());
    assert!(!check(json!({ "provider": "cloudinary" })).unwrap());
    for bad in [
        json!({ "provider": "cloudinary", "cloudName": "Demo", "apiKey": "123456" }),
        json!({ "provider": "cloudinary", "privateKey": SECRET }),
        json!({ "provider": "cloudinary", "apiSecret": SECRET, "delete": true }),
        json!({ "provider": "publitio", "apiKey": SECRET }),
        json!({ "apiSecret": SECRET }),
    ] {
        assert!(!check(bad).unwrap_err().contains(SECRET));
    }
}
