use super::super::super::composition::{CompositionTrack, TextAlignment, TextClip};
use super::super::span_compiler::{SpanPlan, compile_span_plan};
use super::*;
use std::collections::HashSet;

const SECOND: i64 = 1_000_000;

fn text(id: &str, track: &str, start: i64) -> TextClip {
    TextClip {
        clip_id: id.into(),
        track_id: track.into(),
        start_us: start * SECOND,
        duration_us: 2 * SECOND,
        text: format!("Texte {id}"),
        font_size_px: 40.0,
        color_hex: "#ffffff".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    }
}

/// Trente titres de deux secondes : 1 800 images, donc deux segments de fond uni.
fn titles() -> Composition {
    let mut composition = Composition::blank("projet", "Titres");
    composition.tracks = vec![CompositionTrack {
        track_id: "titres".into(),
        name: "Titres".into(),
        locked: false,
        visible: true,
        muted: false,
    }];
    composition.text_clips =
        (0..30).map(|index| text(&format!("titre-{index}"), "titres", index * 2)).collect();
    composition
}

fn plan(composition: &Composition) -> SpanPlan {
    compile_span_plan(composition, None, &HashSet::new()).unwrap()
}

fn signatures(composition: &Composition) -> Vec<String> {
    plan(composition)
        .spans
        .iter()
        .map(|span| {
            let reduced = span_composition(composition, span);
            span_signature(&reduced, span, (1920, 1080), "moteur").unwrap()
        })
        .collect()
}

#[test]
fn signatures_are_stable_and_one_edit_touches_one_span() {
    let original = titles();
    let before = signatures(&original);
    assert_eq!(before.len(), 2);
    assert_eq!(before, signatures(&original));

    let mut edited = original.clone();
    edited.text_clips[20].text = "Corrigé".into();
    let after = signatures(&edited);
    assert_eq!(after[0], before[0]);
    assert_ne!(after[1], before[1]);

    // Ni la révision, ni le nom, ni une piste vide ne changent l'image.
    let mut renamed = original.clone();
    renamed.revision += 5;
    renamed.name = "Autre nom".into();
    renamed.updated_at_ms += 1;
    let mut spare = renamed.tracks[0].clone();
    spare.track_id = "libre".into();
    renamed.tracks.insert(0, spare);
    assert_eq!(signatures(&renamed), before);
}

#[test]
fn a_moved_span_is_recognized() {
    let mut composition = titles();
    composition.text_clips.truncate(3);
    let reference = signatures(&composition);
    for clip in &mut composition.text_clips {
        clip.start_us += 30 * SECOND;
    }
    let moved = signatures(&composition);
    assert_eq!(moved.last(), reference.last());
}

#[test]
fn the_encoder_and_the_output_size_are_part_of_the_signature() {
    let composition = titles();
    let span = &plan(&composition).spans[0];
    let reduced = span_composition(&composition, span);
    let sign = |size, engine| span_signature(&reduced, span, size, engine).unwrap();
    assert_ne!(sign((1920, 1080), "a"), sign((1920, 1080), "b"));
    assert_ne!(sign((1920, 1080), "a"), sign((960, 540), "a"));
}

#[test]
fn the_page_job_holds_only_what_the_span_shows() {
    let composition = titles();
    let span = &plan(&composition).spans[1];
    let reduced = span_composition(&composition, span);
    let job = page_job(&reduced, span, (1280, 720), &BTreeMap::new()).unwrap();
    assert_eq!(job["mode"], "overlay");
    assert_eq!(job["baseClipId"], Value::Null);
    assert_eq!((&job["startFrame"], &job["endFrame"]), (&json!(900), &json!(1800)));
    assert_eq!(job["outputWidth"], 1280);
    assert_eq!(job["composition"]["text_clips"].as_array().unwrap().len(), 15);
    assert!(job["composition"]["audio_clips"].as_array().unwrap().is_empty());
}

#[test]
fn file_urls_escape_accents_spaces_and_hashes() {
    assert_eq!(
        file_url(Path::new(r"C:\Vidéos\plan #1 100%.png")),
        "file:///C:/Vid%C3%A9os/plan%20%231%20100%25.png"
    );
    assert_eq!(file_url(Path::new(r"\\?\C:\a\b.jpg")), "file:///C:/a/b.jpg");
}
