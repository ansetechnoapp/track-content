use super::super::super::composition::{
    ClipMaskShape, ClipVisualVariations, CompositionAsset, CompositionAssetKind,
    CompositionClipMask, CompositionTrack, ImageClip, TextAlignment, TextClip, VideoClip,
};
use super::super::super::stage_director::{StageActionClip, StageCameraKey, StageUnifiedEasing};
use super::super::super::visual_fx_ir::{ClipTransition, ColorGradeSpec, TransitionKind};
use super::*;

const SECOND: i64 = 1_000_000;

fn opaque(composition: &Composition) -> HashSet<String> {
    composition.assets.iter().map(|asset| asset.asset_id.clone()).collect()
}

fn canvas(tracks: usize) -> Composition {
    let mut composition = Composition::blank("projet", "Montage");
    (composition.width, composition.height) = (1920, 1080);
    (composition.fps_num, composition.fps_den) = (30, 1);
    composition.tracks = (0..tracks)
        .map(|index| CompositionTrack {
            track_id: format!("piste-{index}"),
            name: String::new(),
            locked: false,
            visible: true,
            muted: false,
        })
        .collect();
    composition
}

fn add_asset(composition: &mut Composition, id: &str, kind: CompositionAssetKind, size: (u32, u32)) {
    composition.assets.push(CompositionAsset {
        asset_id: id.into(),
        kind,
        name: id.into(),
        path: format!("C:/medias/{id}"),
        sha256: "0".repeat(64),
        duration_us: 60 * SECOND,
        width: size.0,
        height: size.1,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
}

fn add_video(composition: &mut Composition, id: &str, track: usize, start: i64, seconds: i64) {
    add_asset(composition, id, CompositionAssetKind::Video, (1920, 1080));
    composition.video_clips.push(VideoClip {
        clip_id: id.into(),
        asset_id: id.into(),
        track_id: format!("piste-{track}"),
        start_us: start * SECOND,
        source_in_us: 0,
        duration_us: seconds * SECOND,
    });
}

fn add_text(composition: &mut Composition, id: &str, track: usize, start: i64, seconds: i64) {
    composition.text_clips.push(TextClip {
        clip_id: id.into(),
        track_id: format!("piste-{track}"),
        start_us: start * SECOND,
        duration_us: seconds * SECOND,
        text: "Bonjour".into(),
        font_size_px: 48.0,
        color_hex: "#ffffff".into(),
        x_percent: 50.0,
        y_percent: 80.0,
        alignment: TextAlignment::Center,
        bold: false,
        box_style: None,
    });
}

fn shape(composition: &Composition) -> Vec<(SpanClass, u32, u32)> {
    let plan = compile_span_plan(composition, None, &opaque(composition)).unwrap();
    assert_eq!(plan.spans.first().unwrap().start_frame, 0);
    assert_eq!(plan.spans.last().unwrap().end_frame, plan.total_frames);
    assert!(plan.spans.windows(2).all(|pair| pair[0].end_frame == pair[1].start_frame));
    plan.spans
        .iter()
        .map(|span| (span.class, span.start_frame, span.end_frame))
        .collect()
}

#[test]
fn grid_never_drifts_and_inverts_exactly() {
    for (fps_num, fps_den) in [(30, 1), (60, 1), (24_000, 1001), (30_000, 1001)] {
        let grid = FrameGrid { fps_num, fps_den };
        for frame in [0, 1, 2, 29, 30, 1_799, 107_892, 647_352] {
            assert_eq!(grid.first_frame_at(grid.time_us(frame)), frame);
            assert_eq!(grid.first_frame_at(grid.time_us(frame) + 1), frame + 1);
        }
    }
    let grid = FrameGrid { fps_num: 30, fps_den: 1 };
    assert_eq!(grid.first_frame_at(12 * SECOND), 360);
    // Une borne arrondie vers le bas ou vers le haut désigne la même image.
    assert_eq!(grid.first_frame_at(33_333), 1);
    assert_eq!(grid.first_frame_at(33_334), 1);
}

#[test]
fn a_bare_clip_is_direct_and_a_long_subtitle_makes_a_layered_span() {
    let mut composition = canvas(2);
    add_video(&mut composition, "rush", 1, 0, 20);
    assert_eq!(shape(&composition), [(SpanClass::ClassA, 0, 600)]);
    add_text(&mut composition, "titre", 0, 8, 4);
    assert_eq!(
        shape(&composition),
        [
            (SpanClass::ClassA, 0, 240),
            (SpanClass::ClassB, 240, 360),
            (SpanClass::ClassA, 360, 600)
        ]
    );
}

#[test]
fn short_gaps_between_subtitles_stay_in_one_layered_span() {
    let mut composition = canvas(2);
    add_video(&mut composition, "rush", 1, 0, 12);
    for index in 0..4 {
        add_text(&mut composition, &format!("sous-titre-{index}"), 0, index * 3, 2);
    }
    assert_eq!(shape(&composition), [(SpanClass::ClassB, 0, 360)]);
}

#[test]
fn long_spans_are_split_so_one_edit_recomputes_little() {
    let mut composition = canvas(1);
    add_video(&mut composition, "rush", 0, 0, 60);
    assert_eq!(shape(&composition).len(), 2);
    composition.clip_masks.insert(
        "rush".into(),
        CompositionClipMask { shape: ClipMaskShape::Ellipse, ..CompositionClipMask::default() },
    );
    let masked = shape(&composition);
    assert_eq!(masked.len(), 8);
    assert!(masked.iter().all(|(class, from, to)| *class == SpanClass::ClassC && to - from <= 240));
}

#[test]
fn transitions_only_composite_their_own_window() {
    let mut composition = canvas(1);
    add_video(&mut composition, "avant", 0, 0, 5);
    add_video(&mut composition, "apres", 0, 5, 5);
    composition.clip_transitions.push(ClipTransition {
        transition_id: "fondu".into(),
        from_clip_id: "avant".into(),
        to_clip_id: "apres".into(),
        track_id: "piste-0".into(),
        kind: TransitionKind::CrossDissolve,
        duration_us: SECOND,
    });
    assert_eq!(
        shape(&composition),
        [
            (SpanClass::ClassA, 0, 135),
            (SpanClass::ClassC, 135, 165),
            (SpanClass::ClassA, 165, 300)
        ]
    );
}

#[test]
fn an_opaque_cover_hides_everything_below_it() {
    let mut composition = canvas(3);
    add_video(&mut composition, "fond", 2, 0, 10);
    add_text(&mut composition, "cache", 1, 0, 10);
    add_video(&mut composition, "illustration", 0, 0, 10);
    let plan = compile_span_plan(&composition, None, &opaque(&composition)).unwrap();
    assert_eq!(plan.spans.len(), 1);
    assert_eq!(plan.spans[0].class, SpanClass::ClassA);
    assert_eq!(plan.spans[0].hidden, BTreeSet::from(["cache", "fond"].map(str::to_owned)));
    // Sans garantie d'opacité, les deux vidéos restent visibles : image complète.
    let unknown = compile_span_plan(&composition, None, &HashSet::new()).unwrap();
    assert!(unknown.spans.iter().all(|span| span.class == SpanClass::ClassC));
}

#[test]
fn framing_and_grade_stay_in_ffmpeg() {
    let mut composition = canvas(1);
    add_video(&mut composition, "portrait", 0, 0, 6);
    composition.assets[0].width = 1080;
    composition.assets[0].height = 1920;
    composition.canvas_background_modes.insert("portrait".into(), CanvasBackgroundMode::Blur);
    composition.clip_color_grades.insert(
        "portrait".into(),
        ColorGradeSpec { exposure: 0.2, ..ColorGradeSpec::default() },
    );
    let spans = compile_span_plan(&composition, None, &opaque(&composition)).unwrap().spans;
    assert_eq!(spans.len(), 1);
    assert_eq!((spans[0].class, spans[0].has_overlay), (SpanClass::ClassB, false));
    let SpanBase::Media { background, steps, .. } = &spans[0].base else {
        panic!("le plan doit rester dans FFmpeg")
    };
    assert_eq!((*background, steps.len()), (Background::Blur, 1));
    // Le vignettage dépend de la position : la page le dessine.
    composition.clip_color_grades.get_mut("portrait").unwrap().vignette = 0.4;
    let spans = compile_span_plan(&composition, None, &opaque(&composition)).unwrap().spans;
    assert!(spans[0].has_overlay);
    // Zoomer un plan sans zoomer son fond flou demande la page.
    composition
        .clip_visual_variations
        .insert("portrait".into(), ClipVisualVariations { slow_zoom: true, ..Default::default() });
    assert_eq!(shape(&composition)[0].0, SpanClass::ClassC);
}

#[test]
fn stage_actions_composite_only_while_they_move_the_shot() {
    let mut composition = canvas(1);
    add_video(&mut composition, "rush", 0, 0, 10);
    composition.stage_actions.push(StageActionClip {
        action_id: "respire".into(),
        target_clip_id: "rush".into(),
        kind: StageActionKind::Breathing,
        start_us: 4 * SECOND,
        duration_us: SECOND,
        easing: StageUnifiedEasing::Smooth,
        intensity: 1.0,
    });
    assert_eq!(
        shape(&composition),
        [
            (SpanClass::ClassA, 0, 120),
            (SpanClass::ClassC, 120, 151),
            (SpanClass::ClassA, 151, 300)
        ]
    );
    composition.stage_camera.keyframes.push(StageCameraKey {
        frame: 0,
        pan_x: 0.0,
        pan_y: 0.0,
        zoom: 1.2,
        tilt_deg: 0.0,
    });
    assert!(shape(&composition).iter().all(|(class, _, _)| *class == SpanClass::ClassC));
}

#[test]
fn empty_canvas_and_hidden_tracks_use_a_plain_background() {
    let mut composition = canvas(2);
    add_video(&mut composition, "rush", 1, 0, 4);
    add_text(&mut composition, "titre", 0, 4, 2);
    composition.tracks[1].visible = false;
    let spans = compile_span_plan(&composition, None, &opaque(&composition)).unwrap().spans;
    assert_eq!(spans.len(), 1);
    assert_eq!((spans[0].class, &spans[0].base), (SpanClass::ClassB, &SpanBase::Color));
}

#[test]
fn image_with_transparency_is_drawn_by_the_page() {
    let mut composition = canvas(1);
    add_asset(&mut composition, "logo", CompositionAssetKind::Image, (1920, 1080));
    composition.image_clips.push(ImageClip {
        clip_id: "logo".into(),
        asset_id: "logo".into(),
        track_id: "piste-0".into(),
        start_us: 0,
        duration_us: 2 * SECOND,
        design_frame_id: None,
        scene_id: None,
        auto_timing: false,
    });
    assert_eq!(shape(&composition), [(SpanClass::ClassA, 0, 60)]);
    let plan = compile_span_plan(&composition, None, &HashSet::new()).unwrap();
    assert_eq!(plan.spans[0].class, SpanClass::ClassC);
}

#[test]
fn a_requested_range_keeps_absolute_frames() {
    let mut composition = canvas(1);
    add_video(&mut composition, "rush", 0, 0, 10);
    let range = Some((2 * SECOND, 5 * SECOND));
    let plan = compile_span_plan(&composition, range, &opaque(&composition)).unwrap();
    assert_eq!((plan.spans[0].start_frame, plan.spans[0].end_frame), (60, 150));
    assert_eq!(plan.total_frames, 90);
    assert!(compile_span_plan(&composition, Some((5, 5)), &HashSet::new()).is_err());
}
