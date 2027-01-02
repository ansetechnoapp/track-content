use serde_json::json;

use super::contract::check_contracts;
use super::observation::{
    Observation, SeenTile, bind_descriptions, check_observations, missing_terms, plan_tiles,
};
use super::placement::check_placement;
use super::test_support::fill_contracts;
use super::words::{cited_brands, cites_key_figure, copies_sentence};
use super::{RepresentationMode as Mode, VoiceImageContract, VoiceImageFinding};
use crate::editing_studio::{
    Composition, ScriptVisualDocument, VisualDecision, VisualTargetMedium,
};

const BEAT_US: i64 = 3_000_000;

fn document(sentences: &[&str]) -> ScriptVisualDocument {
    let mut document = ScriptVisualDocument::new_for_composition("proj", Some("comp"));
    for (index, text) in sentences.iter().enumerate() {
        let start = index as i64 * BEAT_US;
        document.passages.push(
            serde_json::from_value(json!({
                "passage_id": format!("p{index}"), "start_char": 0, "end_char": text.chars().count(),
                "text": text, "meaning": "", "intent": "",
                "start_us": start, "end_us": start + BEAT_US, "timing_basis": "imported",
                "target_medium": "local_image"
            }))
            .unwrap(),
        );
    }
    document
}

/// Une image fixe par phrase, dans l'ordre des noms fournis.
fn montage(files: &[String]) -> Composition {
    let mut composition = Composition::blank("proj", "Test");
    composition.tracks = serde_json::from_value(json!([
        { "track_id": "v", "name": "Images", "kind": "video", "visible": true, "muted": false, "locked": false }
    ]))
    .unwrap();
    for (index, file) in files.iter().enumerate() {
        let asset_id = format!("a{index}");
        composition.assets.push(
            serde_json::from_value(json!({
                "asset_id": asset_id, "kind": "image", "name": file, "path": format!("C:\\m\\{file}"),
                "sha256": "", "duration_us": BEAT_US
            }))
            .unwrap(),
        );
        composition.image_clips.push(
            serde_json::from_value(json!({
                "clip_id": format!("c{index}"), "track_id": "v", "asset_id": asset_id,
                "start_us": index as i64 * BEAT_US, "duration_us": BEAT_US
            }))
            .unwrap(),
        );
    }
    composition
}

fn link(document: &mut ScriptVisualDocument, passage: usize, file: &str) {
    document.candidates.push(
        serde_json::from_value(json!({
            "candidate_id": format!("m{passage}-{file}"), "kind": "image", "title": file,
            "media_path": format!("c:/m/{file}"), "passage_ids": [format!("p{passage}")]
        }))
        .unwrap(),
    );
}

fn codes(findings: &[VoiceImageFinding]) -> Vec<&str> {
    findings.iter().map(|f| f.code.as_str()).collect()
}

fn contract(mode: Mode, shown: &str, must_show: &[&str], trigger: &str) -> VoiceImageContract {
    VoiceImageContract {
        mode,
        shown: shown.to_owned(),
        must_show: must_show.iter().map(|term| (*term).to_owned()).collect(),
        trigger_word: trigger.to_owned(),
        ..Default::default()
    }
}

fn seen(objects: &[&str], logos: &[&str], text: &[&str]) -> SeenTile {
    let own = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
    SeenTile {
        code: "V001".to_owned(),
        objects: own(objects),
        logos: own(logos),
        text: own(text),
        ..Default::default()
    }
}

#[test]
fn undeclared_voice_and_endless_passages_are_refused() {
    let files: Vec<String> = ["a.png", "b.png"].map(String::from).to_vec();
    let mut composition = montage(&files);
    let mut doc = document(&["Un camion roule.", "Il freine."]);
    link(&mut doc, 0, "a.png");
    link(&mut doc, 1, "b.png");
    composition.audio_clips.push(
        serde_json::from_value(json!({
            "clip_id": "vo", "track_id": "voix", "asset_id": "vo", "kind": "voiceover",
            "start_us": 0, "source_in_us": 0, "duration_us": 2 * BEAT_US, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0, "narration_text": ""
        }))
        .unwrap(),
    );
    assert!(check_placement(&doc, &composition).is_empty());
    composition.audio_clips[0].duration_us = 60_000_000;
    let findings = check_placement(&doc, &composition);
    assert_eq!(codes(&findings), ["VOICE_NOT_DECLARED"]);
    assert_eq!(findings[0].start_us, Some(2 * BEAT_US));
    doc.passages[1].end_us = Some(60_000_000);
    composition.image_clips[1].duration_us = 57_000_000;
    assert_eq!(codes(&check_placement(&doc, &composition)), ["PASSAGE_TOO_LONG"]);
}

#[test]
fn a_sentence_without_contract_blocks() {
    assert_eq!(codes(&check_contracts(&document(&[]))), ["VISUALS_DOCUMENT_EMPTY"]);
    assert_eq!(
        codes(&check_contracts(&document(&["Un camion roule."]))),
        ["CONTRACT_MISSING"]
    );
}

#[test]
fn a_truck_is_shown_not_written() {
    let mut doc = document(&["Un camion roule dans la nuit."]);
    doc.passages[0].contract = contract(Mode::LiteralSubject, "Un camion de face", &["camion"], "camion");
    assert!(check_contracts(&doc).is_empty());
    doc.passages[0].target_medium = VisualTargetMedium::TextGraphic;
    assert_eq!(codes(&check_contracts(&doc)), ["WORD_INSTEAD_OF_IMAGE"]);
}

#[test]
fn copied_voice_and_absent_trigger_are_refused() {
    let mut doc = document(&["Un camion roule dans la nuit."]);
    doc.passages[0].contract =
        contract(Mode::LiteralSubject, "un camion roule dans la nuit", &["camion"], "voiture");
    assert_eq!(
        codes(&check_contracts(&doc)),
        ["SHOWN_COPIES_VOICE", "TRIGGER_WORD_ABSENT"]
    );
}

#[test]
fn a_cited_brand_or_figure_is_shown_or_explained() {
    let mut doc = document(&["Et avec Make, tu gagnes 15 % de remise."]);
    doc.passages[0].contract =
        contract(Mode::DataDiagram, "Une étiquette de prix", &["étiquette"], "remise");
    assert_eq!(
        codes(&check_contracts(&doc)),
        ["BRAND_NOT_SHOWN", "FIGURE_NOT_SHOWN"]
    );
    doc.passages[0].contract.must_show = vec!["logo Make".into(), "15 %".into()];
    assert!(check_contracts(&doc).is_empty());
    doc.passages[0].contract.must_show = vec!["étiquette".into()];
    doc.passages[0].contract.rationale =
        "Make et ses 15 % restent affichés depuis le plan précédent.".into();
    assert!(check_contracts(&doc).is_empty());
}

#[test]
fn make_opening_a_sentence_counts_once_the_video_is_about_make() {
    let mut doc = document(&["Et chez Make, on paie.", "Make compte des crédits."]);
    fill_contracts(&mut doc);
    assert_eq!(codes(&check_contracts(&doc)), ["BRAND_NOT_SHOWN", "BRAND_NOT_SHOWN"]);
}

#[test]
fn common_words_are_not_brands_and_years_are_figures() {
    let slugs = |text| cited_brands(text).iter().map(|b| b.slug).collect::<Vec<_>>();
    assert!(slugs("La notion de stripe, ça make sense.").is_empty());
    assert!(slugs("Notion importante.").is_empty());
    assert_eq!(slugs("On ouvre Google et n8n."), ["n8n", "google"]);
    assert!(cites_key_figure("quinze pour cent de moins"));
    assert!(!cites_key_figure("les 3 outils"));
    assert!(!copies_sentence("Un camion", "Un camion roule dans la nuit."));
}

#[test]
fn exemptions_and_text_screens_are_capped() {
    let sentences = ["Une phrase simple."; 10];
    let mut doc = document(&sentences);
    fill_contracts(&mut doc);
    assert!(check_contracts(&doc).is_empty());
    for passage in &mut doc.passages[..3] {
        passage.decision = VisualDecision::NoVisual;
    }
    assert_eq!(codes(&check_contracts(&doc)), ["TOO_MANY_WITHOUT_IMAGE"]);
}

#[test]
fn the_planned_media_must_be_on_screen_during_its_sentence() {
    let mut doc = document(&["Un camion roule.", "Un homme court."]);
    fill_contracts(&mut doc);
    let files = ["camion.png".to_owned(), "coureur.png".to_owned()];
    assert_eq!(
        codes(&check_placement(&doc, &montage(&files))),
        ["MEDIA_NOT_LINKED", "MEDIA_NOT_LINKED"]
    );
    link(&mut doc, 0, "camion.png");
    link(&mut doc, 1, "coureur.png");
    assert!(check_placement(&doc, &montage(&files)).is_empty());
    let swapped = [files[1].clone(), files[0].clone()];
    assert_eq!(
        codes(&check_placement(&doc, &montage(&swapped))),
        ["PLANNED_MEDIA_NOT_ON_SCREEN", "PLANNED_MEDIA_NOT_ON_SCREEN"]
    );
}

/// EP01 BenchLab : 32 cartes posées dans l'ordre, puis reposées à rebours.
#[test]
fn benchlab_backward_fill_is_detected_even_when_linked() {
    let order: Vec<u32> = (1..=32).chain((1..=26).rev()).collect();
    let files: Vec<String> = order.iter().map(|n| format!("card_{n:02}.png")).collect();
    let sentences = vec!["Une phrase simple."; files.len()];
    let mut doc = document(&sentences);
    fill_contracts(&mut doc);
    for (index, file) in files.iter().enumerate() {
        link(&mut doc, index, file);
    }
    assert_eq!(codes(&check_placement(&doc, &montage(&files))), ["BACKWARD_FILE_ORDER"]);
}

#[test]
fn a_written_word_is_not_a_picture_nor_a_logo() {
    let truck = contract(Mode::LiteralSubject, "", &["camion|poids lourd"], "");
    assert!(missing_terms(&truck, &seen(&["un poids lourd rouge"], &[], &[])).is_empty());
    assert_eq!(missing_terms(&truck, &seen(&["carte"], &[], &["CAMION"])).len(), 1);
    let mut brand = contract(Mode::DataDiagram, "", &["logo Google", "15 %"], "");
    assert_eq!(missing_terms(&brand, &seen(&[], &[], &["Google", "-15 %"])), ["logo Google"]);
    assert!(missing_terms(&brand, &seen(&[], &["Google"], &["-15 %"])).is_empty());
    brand.must_show = vec!["≠|signe différent".to_owned()];
    assert!(missing_terms(&brand, &seen(&[], &[], &["1 tâche ≠ 1 crédit"])).is_empty());
    assert_eq!(missing_terms(&brand, &seen(&[], &[], &["1 tâche = 1 crédit"])).len(), 1);
}

#[test]
fn a_look_expires_when_the_picture_or_the_contract_changes() {
    let mut doc = document(&["Un camion roule.", "Un homme court."]);
    fill_contracts(&mut doc);
    let files = ["a.png".to_owned(), "b.png".to_owned()];
    let composition = montage(&files);
    let tiles = plan_tiles(&doc, &composition, &[], "graine");
    assert_eq!(tiles.len(), 2);
    // 3 s de phrase : début, milieu et fin, dans l’ordre.
    assert!(tiles.iter().all(|tile| {
        tile.views_us.len() >= 3 && tile.views_us.windows(2).all(|pair| pair[0] < pair[1])
    }));
    let describe = |tile: &super::observation::TileRef| SeenTile {
        code: tile.code.to_lowercase(),
        objects: doc
            .passages
            .iter()
            .find(|p| p.passage_id == tile.passage_id)
            .unwrap()
            .contract
            .must_show
            .clone(),
        ..Default::default()
    };
    let descriptions: Vec<SeenTile> = tiles.iter().map(describe).collect();
    assert!(bind_descriptions(&tiles, descriptions[..1].to_vec(), "x", false).is_err());
    let looks: Vec<Observation> = bind_descriptions(&tiles, descriptions, "x", false).unwrap();
    assert!(check_observations(&doc, &composition, &looks).is_empty());
    assert!(plan_tiles(&doc, &composition, &looks, "graine").is_empty());

    let changed = montage(&["a.png".to_owned(), "c.png".to_owned()]);
    assert_eq!(codes(&check_observations(&doc, &changed, &looks)), ["LOOK_OUTDATED"]);
    doc.passages[0].contract.must_show.push("remorque".into());
    assert_eq!(codes(&check_observations(&doc, &composition, &looks)), ["LOOK_OUTDATED"]);
}

#[test]
fn an_old_plan_cannot_skip_the_checks_nor_place_pictures_early() {
    use super::plan_gate::refuse_early_visuals;
    use crate::niche_forge::mandatory_checks::with_mandatory_checks;

    let kinds: Vec<String> = with_mandatory_checks("visual_shot_list", Vec::new())
        .into_iter()
        .map(|check| check.kind)
        .collect();
    assert_eq!(kinds, ["storyboard_intention_ready", "voice_image_contract_ready"]);

    let connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE active_plans(plan_id TEXT, project_id TEXT, status TEXT);
             CREATE TABLE active_plan_steps(plan_id TEXT, step_key TEXT, status TEXT);
             INSERT INTO active_plans VALUES('pl', 'proj', 'active');
             INSERT INTO active_plan_steps VALUES('pl', 'visual_coverage_check', 'pending');",
        )
        .unwrap();
    let database = crate::storage::Database { connection };
    let before = montage(&["a.png".to_owned()]);
    let after = montage(&["a.png".to_owned(), "b.png".to_owned()]);
    let error = refuse_early_visuals(&database, &before, &after, None).unwrap_err();
    assert!(error.starts_with("VOICE_IMAGE_GATE_CLOSED"), "{error}");
    assert!(refuse_early_visuals(&database, &after, &before, None).is_ok());
    let reason = Some("La personne veut tester le hook");
    assert!(refuse_early_visuals(&database, &before, &after, reason).is_ok());
    database
        .connection
        .execute("UPDATE active_plan_steps SET status='done'", [])
        .unwrap();
    assert!(refuse_early_visuals(&database, &before, &after, None).is_ok());
}
