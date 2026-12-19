use super::*;
use image::{Rgba, RgbaImage};
use rusqlite::Connection;

fn test_doc(source_path: String) -> FrameCanvasDocument {
    let now = now_ms();
    FrameCanvasDocument {
        schema_version: FRAME_CANVAS_SCHEMA_VERSION.to_owned(),
        doc_id: "fdoc_test_1".to_owned(),
        project_id: "proj_test".to_owned(),
        composition_id: "comp_main".to_owned(),
        timecode_us: 2_500_000,
        width: 320,
        height: 180,
        title: "Test Frame".to_owned(),
        source_frame_path: source_path.clone(),
        clean_plate_path: None,
        flow_handoff_path: None,
        vision_analysis_summary: None,
        strategy_used: "native_rust".to_owned(),
        layers: vec![FrameLayer {
            layer_id: "layer_bg".to_owned(),
            name: "Fond".to_owned(),
            kind: FrameLayerKind::BackgroundCleanPlate,
            role: StageSemanticRole::Background,
            z_depth: -0.65,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend_mode: "normal".to_owned(),
            clip_to_below: false,
            behind_characters: true,
            x_norm: 0.0,
            y_norm: 0.0,
            w_norm: 1.0,
            h_norm: 1.0,
            scale_x: 1.15,
            scale_y: 1.15,
            rotation_deg: 0.0,
            asset_path: Some(source_path),
            mask_path: None,
            text: None,
            vector: None,
            component: None,
            grade: FrameLayerGrade::default(),
        }],
        camera_preview: FrameCameraPreview::default(),
        overscan: OverscanReport::default(),
        parallax_grid_verified: false,
        last_inspect_path: None,
        materialized_clip_ids: Vec::new(),
        materialized_subproject_id: None,
        revision: 1,
        created_at_ms: now,
        updated_at_ms: now,
    }
}

#[test]
fn probe_confirms_zero_local_ai_zero_cost_policy_and_flow_cef_ready() {
    let p = decompose::probe_frame_studio_runtime();
    assert!(p.zero_local_ai);
    assert!(p.zero_cost_policy);
    assert!(p.native_rust_ready);
    assert!(p.google_flow_cef_ready);
    assert!(!p.gemini_image_api_free_tier_available);
}

#[test]
fn store_crud_persists_and_lists_documents_by_project() {
    let conn = Connection::open_in_memory().expect("in-memory db");
    let doc = test_doc("C:/tmp/fake.png".to_owned());
    store::save_document_in_conn(&conn, &doc).expect("save");
    let loaded = store::load_document_in_conn(&conn, &doc.doc_id).expect("load");
    assert_eq!(loaded.doc_id, doc.doc_id);
    let list = store::list_documents_in_conn(&conn, Some("proj_test")).expect("list");
    assert_eq!(list.len(), 1);
}

#[test]
fn inpaint_native_rust_fills_without_transparent_holes() {
    let img = RgbaImage::from_pixel(24, 24, Rgba([40, 80, 120, 255]));
    let mut mask = vec![false; 24 * 24];
    mask[12 * 24 + 12] = true;
    let out = decompose::inpaint_zone_native_rust(&img, &mask, 2, 4);
    assert_eq!(out.get_pixel(12, 12)[3], 255);
}

#[test]
fn overscan_calculator_detects_unsafe_background() {
    let mut doc = test_doc("fake.png".to_owned());
    doc.layers[0].scale_x = 1.0;
    doc.layers[0].scale_y = 1.0;
    let report = inspect::compute_required_overscan(&doc);
    assert!(report.required_scale >= 1.06);
    assert!(!report.overscan_safe);
}

#[test]
fn cloud_blocks_paid_gemini_image_without_opt_in() {
    let doc = test_doc("fake.png".to_owned());
    let err = cloud::try_paid_image_or_layered(&doc, std::path::Path::new("."), "gemini_image_paid", false)
        .expect_err("must block paid api");
    assert!(err.starts_with("BILLING_REQUIRED_BLOCKED"));
}

#[test]
fn cloud_parses_strict_gemini_vision_json() {
    let raw = r#"{"subjectLabel":"présentateur","subjectBboxNorm":[0.2,0.1,0.5,0.8],"safeTitlePlacement":"behind_subject","flowCleanPlatePrompt":"bg","flowSubjectPrompt":"subj"}"#;
    let parsed = cloud::parse_gemini_vision_json(raw).expect("parse vision");
    assert_eq!(parsed.subject_label, "présentateur");
    assert_eq!(parsed.safe_title_placement, "behind_subject");
}

#[test]
fn components_catalog_has_six_items_and_renders_valid_svg() {
    let cat = components::editorial_components_catalog();
    assert_eq!(cat.len(), 6);
    for item in cat {
        let spec = FrameComponentSpec {
            component_id: item.id.to_owned(),
            props: item.default_props,
            accent_hex: Some("#38bdf8".to_owned()),
            surface_hex: Some("#0f172a".to_owned()),
            text_hex: Some("#f8fafc".to_owned()),
        };
        let svg = components::render_component_svg(&spec, 320, 120);
        assert!(svg.starts_with("<svg"));
        assert!(svg.ends_with("</svg>"));
    }
}
