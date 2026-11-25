use std::time::Duration;

use super::{
    app_state::{EditingStudioUiState, TextAudioCompactPanel, TextAudioLeftTab},
    editing_studio_timeline_cursor::{
        TimelineClipHitTest, TimelineCursorContext, paint_clip_trim_feedback,
        TimelineHoverZone, paint_drag_delta_badge, paint_ruler_scrub_indicator,
        resolve_clip_cursor,
    },
    egui, panel_resize,
};
use crate::editing_studio::{
    BackgroundStyle, FrameStyle, MAX_TEXT_AUDIO_PASSAGES, OutlineStyle, PassageReviewState,
    ReviewIssue, ReviewRecord, ScriptTimelineItemKind, ScriptTimelineProjection, ShadowStyle,
    TextAccent, TextAnimation, TextAnimationKey, TextAnimationProperty, TextAnimationTarget,
    TextAudioEdit, TextDecoration, TextDecorationKind, TextPassage, TextRecipe, TextRole,
    TextToken, TextTreatment, TimingSource, TrackContentRole, Workspace as StudioWorkspace,
    track_content_role,
};

use super::editing_studio_theme::*;

const TEXT_AUDIO_TIMELINE_MIN_HEIGHT: f32 = 248.0;
const TIMELINE_HEADER_WIDTH: f32 = 130.0;
const TEXT_AUDIO_TIMELINE_COMPACT_TOOLBAR_WIDTH: f32 = 1_120.0;
const TIMELINE_SNAP_THRESHOLD_PX: f32 = 10.0;
#[cfg(feature = "gui-diagnostics")]
pub(super) use super::panel_resize::TEXT_AUDIO_SCRIPT_MAX_WIDTH;
pub(super) use super::panel_resize::TEXT_AUDIO_SCRIPT_MIN_WIDTH;
const TEXT_AUDIO_TIMELINE_MIN_ZOOM: f32 = 0.1;
const TEXT_AUDIO_TIMELINE_MAX_ZOOM: f32 = 64.0;
const TEXT_AUDIO_TIMELINE_MAX_CANVAS_WIDTH: f32 = 8_000.0;
/// Largeur de l'aperçu fantôme d'un texte déposée : la durée par défaut d'un clip texte.
const TEXT_DROP_PREVIEW_SECONDS: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct TextAudioTimelineScale {
    canvas_width: f32,
    pixels_per_second: f64,
    ruler_end_seconds: f64,
}

fn text_audio_timeline_max_zoom(viewport_width: f32) -> f32 {
    (TEXT_AUDIO_TIMELINE_MAX_CANVAS_WIDTH / viewport_width.max(1.0))
        .clamp(1.0, TEXT_AUDIO_TIMELINE_MAX_ZOOM)
}

fn text_audio_timeline_scale(
    viewport_width: f32,
    duration_seconds: f64,
    zoom: f32,
) -> TextAudioTimelineScale {
    let viewport_width = viewport_width.max(1.0);
    let zoom = zoom.clamp(
        TEXT_AUDIO_TIMELINE_MIN_ZOOM,
        text_audio_timeline_max_zoom(viewport_width),
    );
    let canvas_width = ((viewport_width as f64) * (zoom.max(1.0) as f64))
        .min(TEXT_AUDIO_TIMELINE_MAX_CANVAS_WIDTH.max(viewport_width) as f64)
        .max(viewport_width as f64) as f32;
    let duration_seconds = duration_seconds.max(0.1);
    let pixels_per_second = if zoom < 1.0 {
        viewport_width as f64 * zoom as f64 / duration_seconds
    } else {
        canvas_width as f64 / duration_seconds
    };

    TextAudioTimelineScale {
        canvas_width,
        pixels_per_second,
        ruler_end_seconds: canvas_width as f64 / pixels_per_second,
    }
}

fn text_audio_timeline_tick_step(pixels_per_second: f64) -> usize {
    let desired_step_seconds = 60.0 / pixels_per_second.max(f64::MIN_POSITIVE);
    [
        1_usize, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1_800, 3_600, 7_200, 14_400, 28_800,
    ]
    .into_iter()
    .find(|step| *step as f64 >= desired_step_seconds)
    .unwrap_or_else(|| {
        let magnitude = 10.0_f64.powf(desired_step_seconds.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|factor| factor * magnitude)
            .find(|step| *step >= desired_step_seconds)
            .unwrap_or(desired_step_seconds)
            .ceil() as usize
    })
}

#[cfg(test)]
mod text_audio_timeline_scale_tests {
    use super::super::editing_studio_skills_ui::parse_numbered_markdown_line;
    use super::super::panel_resize::TEXT_AUDIO_SCRIPT_MAX_WIDTH;
    use super::*;

    #[test]
    fn minimum_zoom_fits_the_duration_and_extends_the_ruler() {
        let scale = text_audio_timeline_scale(1_200.0, 600.0, TEXT_AUDIO_TIMELINE_MIN_ZOOM);

        assert_eq!(scale.canvas_width, 1_200.0);
        assert!((scale.pixels_per_second - 0.2).abs() < 1e-6);
        assert!((600.0 * scale.pixels_per_second - 120.0).abs() < 1e-3);
        assert!((scale.ruler_end_seconds - 6_000.0).abs() < 1e-3);
    }

    #[test]
    fn fit_and_zoom_in_scale_the_entire_duration_consistently() {
        let fit = text_audio_timeline_scale(1_200.0, 60.0, 1.0);
        let zoomed = text_audio_timeline_scale(1_200.0, 60.0, 2.0);

        assert_eq!(fit.canvas_width, 1_200.0);
        assert!((fit.ruler_end_seconds - 60.0).abs() < f64::EPSILON);
        assert_eq!(zoomed.canvas_width, 2_400.0);
        assert!((zoomed.ruler_end_seconds - 60.0).abs() < f64::EPSILON);
    }

    #[test]
    fn ruler_labels_stay_spaced_when_zoomed_out() {
        assert_eq!(text_audio_timeline_tick_step(0.2), 300);
        assert_eq!(text_audio_timeline_tick_step(20.0), 5);
        assert_eq!(text_audio_timeline_tick_step(0.00001), 10_000_000);
    }

    #[test]
    fn skills_and_partitions_ui_state_defaults() {
        let mut state = EditingStudioUiState::default();
        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Script);
        assert!(state.text_motion_skill_expanded.is_empty());
        assert!(state.text_motion_skill_guide_open.is_none());
        assert!(state.text_motion_skill_copied_notice.is_none());
        assert_eq!(state.creative_proposal_selected, 0);

        // Open Skills catalog and expand a card.
        state.text_audio_left_tab = TextAudioLeftTab::Skills;
        state
            .text_motion_skill_expanded
            .insert("kinetic_word_2d".into());
        state.text_motion_skill_guide_open = Some("kinetic_word_2d".into());
        state.text_motion_skill_copied_notice = Some("Consigne copiée !".into());

        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Skills);
        assert!(state.text_motion_skill_expanded.contains("kinetic_word_2d"));
        assert_eq!(
            state.text_motion_skill_guide_open.as_deref(),
            Some("kinetic_word_2d")
        );
        assert_eq!(
            state.text_motion_skill_copied_notice.as_deref(),
            Some("Consigne copiée !")
        );
        assert!(state.text_audio_skills_width_override.is_none());
        state.text_audio_skills_width_override = Some(980.0);
        assert_eq!(state.text_audio_skills_width_override, Some(980.0));
        assert!(state.text_motion_skills_deleted.is_empty());
        state
            .text_motion_skills_deleted
            .insert("framed_card".into());
        assert!(state.text_motion_skills_deleted.contains("framed_card"));
        assert!(state.text_motion_skill_last_deleted.is_none());
        assert!(state.video_montage_skill_last_deleted.is_none());
        assert!(state.video_montage_skills_deleted.is_empty());
        state.text_motion_skill_last_deleted = Some("framed_card".into());
        assert_eq!(
            state.text_motion_skill_last_deleted.as_deref(),
            Some("framed_card")
        );
    }

    #[test]
    fn skills_deleted_persistence_and_restore_round_trip() {
        use super::super::editing_studio_skills_ui::{
            AUDIO_SKILLS_DELETED_KEY, TEXT_MOTION_SKILLS_DELETED_KEY,
            VIDEO_MONTAGE_SKILLS_DELETED_KEY,
        };
        use std::collections::BTreeSet;

        let root = std::env::temp_dir().join(format!(
            "track-content-skills-test-{}",
            uuid::Uuid::new_v4()
        ));
        let mut database = crate::storage::Database::open_at(&root).expect("Database::open_at");

        let mut deleted_text: BTreeSet<String> = BTreeSet::new();
        deleted_text.insert("framed_card".into());
        deleted_text.insert("cinematic_title".into());
        let val_text = serde_json::to_value(&deleted_text).unwrap();
        database
            .set_setting_value(TEXT_MOTION_SKILLS_DELETED_KEY, &val_text)
            .unwrap();

        let mut deleted_video: BTreeSet<String> = BTreeSet::new();
        deleted_video.insert("jump_cut_silence".into());
        let val_video = serde_json::to_value(&deleted_video).unwrap();
        database
            .set_setting_value(VIDEO_MONTAGE_SKILLS_DELETED_KEY, &val_video)
            .unwrap();

        let mut deleted_audio: BTreeSet<String> = BTreeSet::new();
        deleted_audio.insert("gemini_tts_voice".into());
        let val_audio = serde_json::to_value(&deleted_audio).unwrap();
        database
            .set_setting_value(AUDIO_SKILLS_DELETED_KEY, &val_audio)
            .unwrap();

        let restored_text: Option<BTreeSet<String>> = database
            .setting_value(TEXT_MOTION_SKILLS_DELETED_KEY)
            .expect("read setting")
            .and_then(|v| serde_json::from_value(v).ok());
        assert_eq!(restored_text, Some(deleted_text));

        let restored_video: Option<BTreeSet<String>> = database
            .setting_value(VIDEO_MONTAGE_SKILLS_DELETED_KEY)
            .expect("read setting")
            .and_then(|v| serde_json::from_value(v).ok());
        assert_eq!(restored_video, Some(deleted_video));

        let restored_audio: Option<BTreeSet<String>> = database
            .setting_value(AUDIO_SKILLS_DELETED_KEY)
            .expect("read setting")
            .and_then(|v| serde_json::from_value(v).ok());
        assert_eq!(restored_audio, Some(deleted_audio));

        // Test restoring (clearing)
        let empty_set: BTreeSet<String> = BTreeSet::new();
        let val_empty = serde_json::to_value(&empty_set).unwrap();
        database
            .set_setting_value(TEXT_MOTION_SKILLS_DELETED_KEY, &val_empty)
            .unwrap();
        database
            .set_setting_value(VIDEO_MONTAGE_SKILLS_DELETED_KEY, &val_empty)
            .unwrap();
        database
            .set_setting_value(AUDIO_SKILLS_DELETED_KEY, &val_empty)
            .unwrap();

        let cleared_text: Option<BTreeSet<String>> = database
            .setting_value(TEXT_MOTION_SKILLS_DELETED_KEY)
            .expect("read setting")
            .and_then(|v| serde_json::from_value(v).ok());
        assert_eq!(cleared_text, Some(BTreeSet::new()));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parse_numbered_markdown_line_detects_numeric_prefixes() {
        assert_eq!(
            parse_numbered_markdown_line("1. **Entrée :** Glissement"),
            Some(("1", "**Entrée :** Glissement"))
        );
        assert_eq!(
            parse_numbered_markdown_line("12. Autre élément"),
            Some(("12", "Autre élément"))
        );
        assert_eq!(parse_numbered_markdown_line("- Liste à puces"), None);
        assert_eq!(parse_numbered_markdown_line("Texte normal."), None);
    }

    #[test]
    fn motion_skill_guide_modal_toggle_and_close() {
        let mut state = EditingStudioUiState::default();
        assert!(state.text_motion_skill_guide_open.is_none());

        // Clicking Guide opens modal for that skill
        state.text_motion_skill_guide_open = Some("kinetic_word_2d".into());
        assert_eq!(
            state.text_motion_skill_guide_open.as_deref(),
            Some("kinetic_word_2d")
        );

        // Clicking Masquer or backdrop closes modal
        state.text_motion_skill_guide_open = None;
        assert!(state.text_motion_skill_guide_open.is_none());
    }

    #[test]
    fn motion_skill_guide_modal_backdrop_click_closes_modal() {
        let ctx = egui::Context::default();
        let studio = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0));
        let click_pos = egui::pos2(20.0, 20.0);
        let workspace = StudioWorkspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.text_motion_skill_guide_open = Some("kinetic_word_2d".into());

        let mut render = |events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(studio),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        super::super::editing_studio_skills_ui::text_audio_skill_guide_modal(
                            ui,
                            ctx,
                            &workspace,
                            &mut editor_ui,
                        );
                    });
                },
            );
        };

        render(vec![egui::Event::PointerMoved(click_pos)]);
        render(vec![
            egui::Event::PointerMoved(click_pos),
            egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        render(vec![
            egui::Event::PointerMoved(click_pos),
            egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]);

        assert!(
            editor_ui.text_motion_skill_guide_open.is_none(),
            "clicking the backdrop outside the modal must close the skill guide modal"
        );
    }

    #[test]
    fn motion_skills_responsive_columns_scaling() {
        let cols_for_width = |w: f32| -> usize {
            super::super::editing_studio_skills_ui::motion_skills_columns_for_width(w)
        };
        assert_eq!(cols_for_width(1200.0), 4);
        assert_eq!(cols_for_width(960.0), 4);
        assert_eq!(cols_for_width(860.0), 4);
        assert_eq!(cols_for_width(760.0), 4);
        assert_eq!(cols_for_width(720.0), 4);
        assert_eq!(cols_for_width(640.0), 4);
        assert_eq!(cols_for_width(550.0), 4);
        assert_eq!(cols_for_width(480.0), 4);
        assert_eq!(cols_for_width(420.0), 2);
        assert_eq!(cols_for_width(360.0), 2);
        assert_eq!(cols_for_width(340.0), 2);
        assert_eq!(cols_for_width(240.0), 2);
    }

    #[test]
    fn timeline_drag_state_and_selection_round_trip() {
        let mut state = EditingStudioUiState::default();
        assert!(state.text_audio_timeline_drag.is_none());
        assert!(state.text_audio_selected_passage.is_none());

        state.text_audio_selected_passage = Some("passage-1".into());
        state.text_audio_timeline_drag = Some(super::super::app_state::TextAudioTimelineDrag {
            item_id: "clip-text-1".into(),
            row: 1,
            mode: super::super::app_state::TextAudioTimelineDragMode::Move,
            clip_id: Some("clip-text-1".into()),
            passage_id: Some("passage-1".into()),
            initial_start_us: 1_000_000,
            initial_end_us: 3_500_000,
            press_origin_x: 100.0,
        });

        assert_eq!(
            state.text_audio_selected_passage.as_deref(),
            Some("passage-1")
        );
        let drag = state.text_audio_timeline_drag.as_ref().unwrap();
        assert_eq!(drag.item_id, "clip-text-1");
        assert_eq!(
            drag.mode,
            super::super::app_state::TextAudioTimelineDragMode::Move
        );
        assert_eq!(drag.initial_start_us, 1_000_000);
        assert_eq!(drag.initial_end_us, 3_500_000);
    }

    #[test]
    fn timeline_passage_direct_manipulation_split_delete_add() {
        let mut workspace = StudioWorkspace::default();
        let mut composition =
            crate::editing_studio::Composition::blank("projet-test", "Test Direct Manipulation");
        composition.text_audio.script = "Script à préserver".to_string();
        composition.text_audio.script_revision = 7;
        let passage = TextPassage {
            passage_id: "test-passage-1".to_string(),
            text: "Un premier test de decoupage".to_string(),
            script_start_char: None,
            script_end_char: None,
            start_us: 1_000_000,
            end_us: 5_000_000,
            timing_source: TimingSource::Estimated,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::InProgress,
            linked_clip_ids: Vec::new(),
            source_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        };
        composition.text_audio.passages.push(passage);
        workspace.composition.active = Some(composition);

        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.text_audio_selected_passage = Some("test-passage-1".to_string());
        set_playhead(&mut workspace, 3_000_000);

        // Test Split on timeline
        let split_ok = split_selected_passage(&mut workspace, &mut editor_ui);
        assert!(split_ok);
        let passages = &workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .passages;
        assert_eq!(passages.len(), 2);
        assert_eq!(passages[0].start_us, 1_000_000);
        assert_eq!(passages[0].end_us, 3_000_000);
        assert_eq!(passages[1].start_us, 3_000_000);
        assert_eq!(passages[1].end_us, 5_000_000);

        // Test Delete selected passage on timeline
        let delete_result = delete_selected_passage(&mut workspace, &mut editor_ui);
        assert_eq!(delete_result, Ok(Some(())));
        let passages_after_del = &workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .passages;
        assert_eq!(passages_after_del.len(), 1);

        // Test Add passage at playhead on timeline
        set_playhead(&mut workspace, 6_000_000);
        let add_ok = add_passage_at_playhead(&mut workspace, &mut editor_ui);
        assert!(add_ok);
        let passages_after_add = &workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .text_audio
            .passages;
        assert_eq!(passages_after_add.len(), 2);
        assert_eq!(passages_after_add[1].start_us, 6_000_000);
        let active = workspace.composition.active.as_ref().unwrap();
        assert_eq!(active.text_audio.script, "Script à préserver");
        assert_eq!(active.text_audio.script_revision, 7);
    }

    #[test]
    fn deleting_passage_with_missing_link_is_atomic() {
        let mut workspace = StudioWorkspace::default();
        let mut composition =
            crate::editing_studio::Composition::blank("projet-test", "Test suppression atomique");
        composition.text_audio.script = "Script à préserver".to_string();
        composition.text_audio.script_revision = 7;
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-lie-introuvable".to_string(),
            text: "Passage lié à un clip absent".to_string(),
            script_start_char: None,
            script_end_char: None,
            start_us: 0,
            end_us: 2_000_000,
            timing_source: TimingSource::Estimated,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::InProgress,
            linked_clip_ids: vec!["clip-absent".to_string()],
            source_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });
        workspace.composition.active = Some(composition);
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.text_audio_selected_passage = Some("passage-lie-introuvable".to_string());

        let result = delete_selected_passage(&mut workspace, &mut editor_ui);

        assert!(result.is_err());
        let active = workspace.composition.active.as_ref().unwrap();
        assert_eq!(active.text_audio.passages.len(), 1);
        assert_eq!(active.text_audio.script, "Script à préserver");
        assert_eq!(active.text_audio.script_revision, 7);
        assert!(!workspace.composition.dirty);
        assert!(!workspace.composition.can_undo());
        assert_eq!(
            editor_ui.text_audio_selected_passage.as_deref(),
            Some("passage-lie-introuvable")
        );
    }

    #[test]
    fn deleting_passage_in_read_only_composition_changes_nothing() {
        let mut workspace = StudioWorkspace::default();
        let mut composition = crate::editing_studio::Composition::blank(
            "projet-test",
            "Test suppression en lecture seule",
        );
        composition.text_audio.script = "Script à préserver".to_string();
        composition.text_audio.script_revision = 7;
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-lecture-seule".to_string(),
            text: "Passage conservé".to_string(),
            script_start_char: None,
            script_end_char: None,
            start_us: 0,
            end_us: 2_000_000,
            timing_source: TimingSource::Estimated,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::InProgress,
            linked_clip_ids: Vec::new(),
            source_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });
        workspace.composition.active = Some(composition);
        workspace.composition.proposal_preview_read_only = true;
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.text_audio_selected_passage = Some("passage-lecture-seule".to_string());

        let result = delete_selected_passage(&mut workspace, &mut editor_ui);

        assert!(result.is_err());
        let active = workspace.composition.active.as_ref().unwrap();
        assert_eq!(active.text_audio.passages.len(), 1);
        assert_eq!(active.text_audio.script, "Script à préserver");
        assert_eq!(active.text_audio.script_revision, 7);
        assert!(!workspace.composition.dirty);
        assert!(!workspace.composition.can_undo());
        assert_eq!(
            editor_ui.text_audio_selected_passage.as_deref(),
            Some("passage-lecture-seule")
        );
    }

    #[test]
    fn script_panel_responsive_constraints_and_bounds() {
        // Script panel width minimum and maximum boundaries
        assert_eq!(TEXT_AUDIO_SCRIPT_MIN_WIDTH, 240.0);
        assert_eq!(TEXT_AUDIO_SCRIPT_MAX_WIDTH, 720.0);

        // Responsive max height clamp for script editor (80.0 to 200.0)
        let compute_max_height = |viewport_h: f32| (viewport_h * 0.35).clamp(80.0, 200.0);
        assert_eq!(compute_max_height(100.0), 80.0);
        assert_eq!(compute_max_height(400.0), 140.0);
        assert_eq!(compute_max_height(1000.0), 200.0);

        // Responsive desired rows calculation for text multiline editor
        let compute_rows = |text: &str| {
            if text.trim().is_empty() {
                3
            } else {
                text.lines().count().clamp(3, 8)
            }
        };
        assert_eq!(compute_rows(""), 3);
        assert_eq!(compute_rows("   \n  "), 3);
        assert_eq!(compute_rows("One line"), 3);
        assert_eq!(compute_rows("1\n2\n3\n4\n5"), 5);
        assert_eq!(compute_rows("1\n2\n3\n4\n5\n6\n7\n8\n9\n10"), 8);
    }

    #[test]
    fn select_passage_and_review_state_cycle() {
        let mut workspace = StudioWorkspace::default();
        let mut composition =
            crate::editing_studio::Composition::blank("projet-test", "Test Passage Navigation");
        let passage = TextPassage {
            passage_id: "passage-alpha".to_string(),
            text: "Ceci est un test de navigation interactive".to_string(),
            script_start_char: None,
            script_end_char: None,
            start_us: 2_500_000,
            end_us: 7_000_000,
            timing_source: TimingSource::Imported,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::ToPrepare,
            linked_clip_ids: Vec::new(),
            source_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        };
        composition.text_audio.passages.push(passage.clone());
        workspace.composition.active = Some(composition);

        let mut editor_ui = EditingStudioUiState::default();
        assert!(editor_ui.text_audio_selected_passage.is_none());

        // Selecting the passage should update selected ID and jump playhead
        select_passage(&mut workspace, &mut editor_ui, &passage);
        assert_eq!(
            editor_ui.text_audio_selected_passage.as_deref(),
            Some("passage-alpha")
        );
        assert_eq!(workspace.composition.playhead_us, 2_500_000);
        assert_eq!(workspace.current_time_seconds, 2.5);

        // Review state cycle
        assert_eq!(
            next_review_state(PassageReviewState::ToPrepare),
            PassageReviewState::InProgress
        );
        assert_eq!(
            next_review_state(PassageReviewState::InProgress),
            PassageReviewState::NeedsReview
        );
        assert_eq!(
            next_review_state(PassageReviewState::NeedsReview),
            PassageReviewState::Reviewed
        );
        assert_eq!(
            next_review_state(PassageReviewState::Reviewed),
            PassageReviewState::ToPrepare
        );
    }

    #[test]
    fn timeline_snapping_modes_and_targets() {
        let items = vec![
            TimelineItem {
                id: "item-1".into(),
                label: "First".into(),
                start: 1_000_000,
                end: 4_000_000,
                color: egui::Color32::WHITE,
                passage_id: None,
                token_id: None,
                clip_id: Some("clip-1".into()),
            },
            TimelineItem {
                id: "item-2".into(),
                label: "Second".into(),
                start: 6_000_000,
                end: 9_000_000,
                color: egui::Color32::WHITE,
                passage_id: None,
                token_id: None,
                clip_id: Some("clip-2".into()),
            },
        ];

        let threshold = 200_000; // 200ms

        // Move mode: snaps start to adjacent item end (4_000_000) and preserves duration
        let (s, e) = calculate_timeline_snap(
            4_150_000,
            6_150_000,
            &items,
            5_000_000,
            threshold,
            super::super::app_state::TextAudioTimelineDragMode::Move,
            "dragged",
        );
        assert_eq!(s, 4_000_000);
        assert_eq!(e, 6_000_000); // 2_000_000 duration preserved!

        // Move mode: snaps to playhead
        let (s, e) = calculate_timeline_snap(
            5_050_000,
            7_050_000,
            &items,
            5_000_000,
            threshold,
            super::super::app_state::TextAudioTimelineDragMode::Move,
            "dragged",
        );
        assert_eq!(s, 5_000_000);
        assert_eq!(e, 7_000_000);

        // Move mode: snaps to 0
        let (s, e) = calculate_timeline_snap(
            50_000,
            2_050_000,
            &items,
            5_000_000,
            threshold,
            super::super::app_state::TextAudioTimelineDragMode::Move,
            "dragged",
        );
        assert_eq!(s, 0);
        assert_eq!(e, 2_000_000);

        // TrimStart mode: snaps start only
        let (s, e) = calculate_timeline_snap(
            150_000,
            3_000_000,
            &items,
            5_000_000,
            threshold,
            super::super::app_state::TextAudioTimelineDragMode::TrimStart,
            "item-1",
        );
        assert_eq!(s, 0); // snaps to 0 target
        assert_eq!(e, 3_000_000);

        // TrimEnd mode: snaps end only
        let (s, e) = calculate_timeline_snap(
            1_000_000,
            5_950_000,
            &items,
            5_000_000,
            threshold,
            super::super::app_state::TextAudioTimelineDragMode::TrimEnd,
            "dragged",
        );
        assert_eq!(s, 1_000_000);
        assert_eq!(e, 6_000_000); // snaps to item-2 start (6_000_000)
    }

    #[test]
    fn timeline_collision_detection_and_clamping() {
        let items = vec![
            TimelineItem {
                id: "item-1".into(),
                label: "Clip 1".into(),
                start: 0,
                end: 7_000_000,
                color: egui::Color32::WHITE,
                passage_id: None,
                token_id: None,
                clip_id: Some("clip-1".into()),
            },
            TimelineItem {
                id: "item-2".into(),
                label: "Clip 2".into(),
                start: 20_000_000,
                end: 28_000_000,
                color: egui::Color32::WHITE,
                passage_id: None,
                token_id: None,
                clip_id: Some("clip-2".into()),
            },
        ];

        // Collision detection
        assert!(timeline_has_collision(
            650_000,
            8_650_000,
            &items,
            "clip-dragged"
        ));
        assert!(!timeline_has_collision(
            7_000_000,
            15_000_000,
            &items,
            "clip-dragged"
        ));
        // Self collision is ignored
        assert!(!timeline_has_collision(0, 7_000_000, &items, "item-1"));

        // Clamping to nearest edge: dragging clip of 8s into [650_000, 8_650_000]
        // Should clamp after item-1 ending at 7_000_000
        let clamped = timeline_clamp_to_nearest_edge(650_000, 8_650_000, &items, "clip-dragged");
        assert_eq!(clamped, Some((7_000_000, 15_000_000)));

        // When space is too small between obstacles, clamping returns None
        let tight_items = vec![
            TimelineItem {
                id: "item-a".into(),
                label: "A".into(),
                start: 0,
                end: 5_000_000,
                color: egui::Color32::WHITE,
                passage_id: None,
                token_id: None,
                clip_id: Some("clip-a".into()),
            },
            TimelineItem {
                id: "item-b".into(),
                label: "B".into(),
                start: 7_000_000,
                end: 12_000_000,
                color: egui::Color32::WHITE,
                passage_id: None,
                token_id: None,
                clip_id: Some("clip-b".into()),
            },
        ];
        // Gap is 2s (5s to 7s), but dragged clip is 4s (starts in [3s, 7s])
        let clamped_none =
            timeline_clamp_to_nearest_edge(3_000_000, 7_000_000, &tight_items, "clip-dragged");
        assert_eq!(clamped_none, None);
    }

    fn header_frame(
        ctx: &egui::Context,
        width: f32,
        events: Vec<egui::Event>,
        editor_ui: &mut EditingStudioUiState,
    ) -> (Vec<(String, egui::Rect)>, f32) {
        let mut workspace = StudioWorkspace::default();
        let mut height = 0.0_f32;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    height = script_panel_header(ui, &mut workspace, editor_ui);
                });
            },
        );
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            let mut stack = vec![&clipped.shape];
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::epaint::Shape::Text(text) => texts.push((
                        text.galley.text().to_owned(),
                        text.galley.rect.translate(text.pos.to_vec2()),
                    )),
                    egui::epaint::Shape::Vec(children) => stack.extend(children),
                    _ => {}
                }
            }
        }
        (texts, height)
    }

    /// Trois images — survol, appui, relâchement — sur l'onglet peignant `label`.
    fn click_header_tab(
        ctx: &egui::Context,
        width: f32,
        label: &str,
        editor_ui: &mut EditingStudioUiState,
    ) {
        let texts = header_frame(ctx, width, Vec::new(), editor_ui).0;
        let position = texts
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| panic!("l'onglet « {label} » doit être peint"));
        for events in [
            vec![egui::Event::PointerMoved(position)],
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ] {
            header_frame(ctx, width, events, editor_ui);
        }
    }

    #[test]
    fn the_tab_bar_stays_fully_painted_when_the_panel_narrows() {
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let tabs = ["SCRIPT", "Texte", "Sous-titres", "Skills", "Bibliothèque"];
        let rows = |texts: &[(String, egui::Rect)]| {
            let mut tops: Vec<f32> = tabs
                .iter()
                .filter_map(|label| {
                    texts
                        .iter()
                        .find(|(text, _)| text == label)
                        .map(|(_, rect)| rect.top())
                })
                .collect();
            tops.sort_by(f32::total_cmp);
            tops.dedup_by(|a, b| (*a - *b).abs() < 1.0);
            tops.len()
        };

        let (wide, wide_height) = header_frame(&ctx, 1_200.0, Vec::new(), &mut editor_ui);
        assert_eq!(rows(&wide), 1, "large, la barre tient sur une ligne");

        for width in [240.0, 150.0] {
            let (texts, height) = header_frame(&ctx, width, Vec::new(), &mut editor_ui);
            for label in tabs {
                let rect = texts
                    .iter()
                    .find(|(text, _)| text == label)
                    .map(|(_, rect)| *rect)
                    .unwrap_or_else(|| panic!("« {label} » doit rester peint à {width} px"));
                assert!(
                    rect.right() <= width,
                    "« {label} » déborde du panneau à {width} px : {rect:?}"
                );
            }
            if width < 200.0 {
                assert_eq!(rows(&texts), 2, "sous 200 px, la barre doit wrapping sur 2 lignes");
                assert!(
                    height > wide_height,
                    "une barre qui wraps doit prendre de la hauteur : {height} vs {wide_height}"
                );
            }
        }
    }

    #[test]
    fn clicking_an_header_tab_selects_it_and_library_toggles_back() {
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let width = 240.0;

        click_header_tab(&ctx, width, "Texte", &mut editor_ui);
        assert_eq!(editor_ui.text_audio_left_tab, TextAudioLeftTab::Text);

        click_header_tab(&ctx, width, "Sous-titres", &mut editor_ui);
        assert_eq!(
            editor_ui.text_audio_left_tab,
            TextAudioLeftTab::Captions,
            "un onglet doit rester sélectionné après un changement d'onglet"
        );

        click_header_tab(&ctx, width, "SCRIPT", &mut editor_ui);
        assert_eq!(editor_ui.text_audio_left_tab, TextAudioLeftTab::Script);
    }

    #[test]
    fn timeline_accepts_dropped_text_preset_on_new_track_and_rejects_locked_track() {
        use crate::editing_studio::{Composition, TextClip, TextPresetKind};

        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 320.0));
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project".into();
        workspace.composition.project_id = "project".into();
        workspace
            .composition
            .set_active(Composition::blank("project", "Drop texte"), false);
        let mut editor_ui = EditingStudioUiState::default();

        // 1. Démarrer un drag de preset texte sur une composition sans piste texte :
        // la rangée virtuelle "+ Nouvelle piste texte" doit apparaître et accepter le dépôt.
        let mut texts = Vec::new();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::DragAndDrop::set_payload(
                    ctx,
                    super::super::editing_studio_text_panel_ui::TextInsertDragPayload {
                        preset: TextPresetKind::AccentBadge,
                    },
                );
                egui::CentralPanel::default().show(ctx, |ui| {
                    timeline_panel(ui, ctx, &mut workspace, &mut editor_ui, 260.0);
                });
            },
        );
        for clipped in &output.shapes {
            let mut stack = vec![&clipped.shape];
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::epaint::Shape::Text(text) => texts.push((
                        text.galley.text().to_owned(),
                        text.galley.rect.translate(text.pos.to_vec2()),
                    )),
                    egui::epaint::Shape::Vec(children) => stack.extend(children),
                    _ => {}
                }
            }
        }
        let new_track_label_rect = texts
            .iter()
            .find(|(text, _)| text == "+ Nouvelle piste texte")
            .map(|(_, rect)| *rect)
            .expect("la rangée virtuelle + Nouvelle piste texte doit être peinte pendant le drag");
        let drop_pos = egui::pos2(screen.center().x.max(new_track_label_rect.right() + 80.0), new_track_label_rect.center().y);

        for events in [
            vec![egui::Event::PointerMoved(drop_pos)],
            vec![
                egui::Event::PointerMoved(drop_pos),
                egui::Event::PointerButton {
                    pos: drop_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::DragAndDrop::set_payload(
                        ctx,
                        super::super::editing_studio_text_panel_ui::TextInsertDragPayload {
                            preset: TextPresetKind::AccentBadge,
                        },
                    );
                    egui::CentralPanel::default().show(ctx, |ui| {
                        timeline_panel(ui, ctx, &mut workspace, &mut editor_ui, 260.0);
                    });
                },
            );
        }

        let active = workspace.composition.active.as_ref().unwrap();
        assert_eq!(active.text_clips.len(), 1);
        assert_eq!(active.text_audio.treatments.len(), 1);
        assert!(editor_ui.text_audio_open_text_inspector);

        // 2. Verrouiller la piste du clip posé puis tenter un drop dessus : aucun clip ajouté.
        let locked_track_id = active.text_clips[0].track_id.clone();
        if let Some(comp) = workspace.composition.active.as_mut() {
            comp.tracks
                .iter_mut()
                .find(|track| track.track_id == locked_track_id)
                .unwrap()
                .locked = true;
            // S'assurer que le clip verrouillé est seul sur cette piste pour le test.
            let _: &TextClip = &comp.text_clips[0];
        }
        let mut locked_texts = Vec::new();
        let locked_out = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::DragAndDrop::set_payload(
                    ctx,
                    super::super::editing_studio_text_panel_ui::TextInsertDragPayload {
                        preset: TextPresetKind::MainTitle,
                    },
                );
                egui::CentralPanel::default().show(ctx, |ui| {
                    timeline_panel(ui, ctx, &mut workspace, &mut editor_ui, 260.0);
                });
            },
        );
        for clipped in &locked_out.shapes {
            let mut stack = vec![&clipped.shape];
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::epaint::Shape::Text(text) => locked_texts.push((
                        text.galley.text().to_owned(),
                        text.galley.rect.translate(text.pos.to_vec2()),
                    )),
                    egui::epaint::Shape::Vec(children) => stack.extend(children),
                    _ => {}
                }
            }
        }
        let locked_row_y = locked_texts
            .iter()
            .find(|(text, _)| text.starts_with("Piste"))
            .map(|(_, rect)| rect.center().y)
            .unwrap_or(new_track_label_rect.center().y);
        let locked_drop_pos = egui::pos2(drop_pos.x, locked_row_y);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(locked_drop_pos),
                    egui::Event::PointerButton {
                        pos: locked_drop_pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                egui::DragAndDrop::set_payload(
                    ctx,
                    super::super::editing_studio_text_panel_ui::TextInsertDragPayload {
                        preset: TextPresetKind::MainTitle,
                    },
                );
                egui::CentralPanel::default().show(ctx, |ui| {
                    timeline_panel(ui, ctx, &mut workspace, &mut editor_ui, 260.0);
                });
            },
        );
        assert_eq!(
            workspace.composition.active.as_ref().unwrap().text_clips.len(),
            1,
            "une piste verrouillée ne doit pas accepter le drop"
        );
    }
}

pub(super) fn text_audio_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> Option<egui::Rect> {
    if editor_ui.text_audio_ui_project_id != workspace.project_id {
        editor_ui
            .text_audio_ui_project_id
            .clone_from(&workspace.project_id);
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        editor_ui.text_audio_selected_group = None;
        editor_ui.text_audio_timeline_zoom = None;
        editor_ui.text_audio_timeline_vertical_scroll = 0.0;
        editor_ui.text_audio_compact_panel = None;
        editor_ui.text_audio_left_tab = TextAudioLeftTab::default();
        editor_ui.text_audio_text_search.clear();
        editor_ui.text_audio_open_text_inspector = false;
        editor_ui.text_audio_review_note.clear();
    }
    reconcile_selected_passage(workspace, editor_ui);
    if !ctx.wants_keyboard_input() {
        let (undo, redo) = ctx.input(|input| {
            (
                input.modifiers.command
                    && input.key_pressed(egui::Key::Z)
                    && !input.modifiers.shift,
                input.modifiers.command
                    && (input.key_pressed(egui::Key::Y)
                        || (input.key_pressed(egui::Key::Z) && input.modifiers.shift)),
            )
        });
        if undo {
            workspace.composition.undo();
        } else if redo {
            workspace.composition.redo();
        }
        if ctx.input(|i| {
            i.key_pressed(egui::Key::S)
                && !i.modifiers.command
                && !i.modifiers.ctrl
                && !i.modifiers.alt
        }) {
            split_selected_passage(workspace, editor_ui);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            match delete_selected_passage(workspace, editor_ui) {
                Ok(Some(())) => {}
                Ok(None) => {
                    delete_selected_timeline_clip(workspace);
                }
                Err(error) => {
                    workspace.composition.error = Some(error);
                }
            }
        }
    }
    #[cfg(feature = "gui-diagnostics")]
    let script_source_snapshot = std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_SNAPSHOT").is_some();
    #[cfg(feature = "gui-diagnostics")]
    if script_source_snapshot {
        let requested_width = std::env::var("TRACK_GUI_SCRIPT_SOURCE_WIDTH")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|width| {
                width.is_finite() && (180.0..=TEXT_AUDIO_SCRIPT_MAX_WIDTH).contains(width)
            });
        editor_ui.text_audio_script_width_override = Some(requested_width.unwrap_or_else(|| {
            if std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_COMPACT").is_some() {
                TEXT_AUDIO_SCRIPT_MIN_WIDTH
            } else {
                TEXT_AUDIO_SCRIPT_MAX_WIDTH
            }
        }));
    }
    #[cfg(feature = "gui-diagnostics")]
    let script_minimum_width =
        if script_source_snapshot && std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_WIDTH").is_some() {
            180.0
        } else {
            TEXT_AUDIO_SCRIPT_MIN_WIDTH
        };
    #[cfg(not(feature = "gui-diagnostics"))]
    let script_minimum_width = TEXT_AUDIO_SCRIPT_MIN_WIDTH;
    #[cfg(feature = "gui-diagnostics")]
    match std::env::var("TRACK_GUI_STUDIO_TEXT_PANEL_FIXTURE").as_deref() {
        Ok("1") | Ok("text") => editor_ui.text_audio_left_tab = TextAudioLeftTab::Text,
        Ok("captions") => editor_ui.text_audio_left_tab = TextAudioLeftTab::Captions,
        _ => match std::env::var("TRACK_GUI_SNAPSHOT_SURFACE").as_deref() {
            Ok("editing-studio-text-audio") if !script_source_snapshot => {
                editor_ui.text_audio_left_tab = TextAudioLeftTab::Skills;
            }
            Ok("editing-studio-text-audio") => {
                editor_ui.text_audio_left_tab = TextAudioLeftTab::Script;
            }
            Ok("editing-studio-text-audio-compact") if !script_source_snapshot => {
                editor_ui.text_audio_left_tab = TextAudioLeftTab::Skills;
                editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Script);
            }
            Ok("editing-studio-text-audio-compact") => {
                editor_ui.text_audio_left_tab = TextAudioLeftTab::Script;
                editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Script);
            }
            _ => {}
        }
    }
    let compact = ui.available_width() < 920.0;
    #[cfg(not(windows))]
    {
        #[cfg(windows)]
        let inline_navigation =
            super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
        #[cfg(not(windows))]
        let inline_navigation = false;
        #[cfg(windows)]
        let navigation_header_in_previous_row = !inline_navigation
            && super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(
                workspace, editor_ui,
            );
        #[cfg(not(windows))]
        let navigation_header_in_previous_row = false;
        #[cfg(windows)]
        let separate_common_toolbar = ui.available_width() < 920.0;
        // Sous Windows, la barre de titre porte le titre, l'état et l'export ; la sidebar porte les vues.
        #[cfg(windows)]
        let views_in_sidebar = editor_ui.studio_views_in_sidebar;
        #[cfg(not(windows))]
        let views_in_sidebar = false;
        let titlebar_carries_header = cfg!(windows);
        let band_bounds = ui.available_rect_before_wrap();
        let band_shape = ui.painter().add(egui::Shape::Noop);
        let band = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                {
                    if !editor_ui.design_board_open
                        && !navigation_header_in_previous_row
                        && !titlebar_carries_header
                    {
                        if inline_navigation {
                            super::editing_studio_ui::studio_project_heading_inline(
                                ui,
                                project_title,
                            );
                        } else {
                            super::editing_studio_ui::studio_project_heading(ui, project_title);
                        }
                        ui.separator();
                    }
                }
                #[cfg(windows)]
                if inline_navigation && !views_in_sidebar {
                    super::editing_studio_editor_ui::render_studio_view_navigation_inline(
                        ui, workspace, editor_ui,
                    );
                }
                if !inline_navigation && !navigation_header_in_previous_row {
                    ui.heading(egui::RichText::new("Texte & audio").color(TEXT()));
                }
                let selector_in_this_row = inline_navigation || navigation_header_in_previous_row;
                if selector_in_this_row
                    && (!titlebar_carries_header || workspace.composition.compositions.len() > 1)
                {
                    super::editing_studio_composition_ui::composition_selector(
                        ui,
                        &mut workspace.composition,
                    );
                } else if !titlebar_carries_header {
                    if let Some(composition) = &workspace.composition.active {
                        ui.label(
                            egui::RichText::new(&composition.name)
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    }
                }
                if !titlebar_carries_header {
                    ui.add_enabled(
                        workspace.composition.dirty && !workspace.composition.saving,
                        egui::Button::new("Enregistrer"),
                    )
                    .clicked()
                    .then(|| workspace.composition.retry_save());
                    let status = if workspace.composition.loading {
                        "Chargement…"
                    } else if workspace.composition.saving {
                        "Sauvegarde…"
                    } else if workspace.composition.dirty {
                        "Modifications à enregistrer"
                    } else if workspace.composition.active.is_some() {
                        "Enregistré"
                    } else {
                        "Aucune composition"
                    };
                    ui.label(egui::RichText::new(status).small().color(TEXT_MUTED()));
                }
                #[cfg(windows)]
                if !editor_ui.design_board_open
                    && !separate_common_toolbar
                    && !titlebar_carries_header
                {
                    ui.separator();
                    super::editing_studio_ui::studio_action_bar(
                        ui, workspace, editor_ui, ctx, true, false,
                    );
                }
            });
            #[cfg(windows)]
            if !editor_ui.design_board_open && separate_common_toolbar && !titlebar_carries_header {
                ui.horizontal_wrapped(|ui| {
                    let action_row_width = ui.available_width();
                    ui.set_width(action_row_width);
                    super::editing_studio_ui::studio_action_bar(
                        ui, workspace, editor_ui, ctx, true, true,
                    );
                });
            }
        });
        let band_rect = egui::Rect::from_min_max(
            egui::pos2(band_bounds.left() - 10.0, band.response.rect.top() - 2.0),
            egui::pos2(
                band_bounds.right() + 10.0,
                band.response.rect.bottom() + 4.0,
            ),
        );
        ui.painter().set(
            band_shape,
            egui::Shape::rect_filled(band_rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP()),
        );
        ui.painter().line_segment(
            [band_rect.left_bottom(), band_rect.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
    }

    if !editor_ui.design_board_open {
        super::editing_studio_ui::composition_render_status_ui(ui, workspace);
    }

    if workspace.composition.active.is_none() {
        empty_workbench(ui, ctx, workspace);
        return None;
    }

    if compact {
        ui.horizontal_wrapped(|ui| {
            let active_panel = editor_ui
                .text_audio_compact_panel
                .unwrap_or(TextAudioCompactPanel::Preview);
            for (panel, label) in [
                (TextAudioCompactPanel::Script, "Script"),
                (TextAudioCompactPanel::Preview, "Aperçu"),
                (TextAudioCompactPanel::Inspector, "Inspecteur"),
            ] {
                let selected = active_panel == panel;
                if ui.selectable_label(selected, label).clicked() {
                    editor_ui.text_audio_compact_panel = Some(panel);
                }
            }
            ui.label(
                egui::RichText::new("Choisir un panneau · comparaison sous le lecteur")
                    .small()
                    .color(TEXT_MUTED()),
            );
        });
    }

    let available_height = ui.available_height().max(0.0);
    let timeline_min_height = if compact {
        160.0
    } else {
        TEXT_AUDIO_TIMELINE_MIN_HEIGHT
    };
    let body_min_height = if compact { 128.0 } else { 150.0 };
    let proposal_row_visible =
        super::editing_studio_creative_system_ui::proposal_row_visible(editor_ui);
    let proposal_row_height = if proposal_row_visible {
        super::editing_studio_creative_system_ui::proposal_row_height(compact)
    } else {
        0.0
    };
    let body_timeline_reserve = if proposal_row_visible {
        22.0 + proposal_row_height
    } else {
        16.0
    };
    let timeline_max_height =
        (available_height - body_min_height - body_timeline_reserve).max(timeline_min_height);
    let timeline_height = editor_ui
        .text_audio_timeline_height
        .unwrap_or_else(|| (available_height * 0.42).clamp(timeline_min_height, 340.0))
        .clamp(timeline_min_height, timeline_max_height);
    let body_height =
        (available_height - timeline_height - body_timeline_reserve).max(body_min_height);
    let body_size = egui::vec2(ui.available_width(), body_height);
    let (body_rect, _) = ui.allocate_exact_size(body_size, egui::Sense::hover());
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-body")
            .max_rect(body_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    body.spacing_mut().item_spacing.x = 0.0;
    let body_width = body_rect.width();
    let focused_panel = compact
        .then_some(editor_ui.text_audio_compact_panel)
        .flatten();
    let compact_side_width = body_width.min(330.0);
    let wide_left_tab = matches!(
        editor_ui.text_audio_left_tab,
        TextAudioLeftTab::Skills | TextAudioLeftTab::Text
    );
    let script_override = if wide_left_tab {
        editor_ui.text_audio_skills_width_override
    } else {
        editor_ui.text_audio_script_width_override
    };
    let inspector_override = editor_ui.text_audio_inspector_width_override;
    let widths = panel_resize::resolve_text_audio_widths(
        body_width,
        wide_left_tab,
        (script_minimum_width != TEXT_AUDIO_SCRIPT_MIN_WIDTH).then_some(script_minimum_width),
        script_override,
        inspector_override,
    );
    let script_width = if compact {
        compact_side_width
    } else {
        widths.script
    };
    let inspector_width = if compact {
        compact_side_width
    } else {
        widths.inspector
    };
    let center_width = if compact { body_width } else { widths.preview };
    let columns_fit = widths.columns_fit && !compact;
    let mut script_resize_delta = None;
    let mut inspector_resize_delta = None;
    let preview_rect = if compact {
        let active_panel = focused_panel.unwrap_or(TextAudioCompactPanel::Preview);
        let mut selected_panel = body.new_child(
            egui::UiBuilder::new()
                .id_salt("text-audio-compact-selected-panel")
                .max_rect(body_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        match active_panel {
            TextAudioCompactPanel::Script => {
                script_panel(
                    &mut selected_panel,
                    ctx,
                    workspace,
                    editor_ui,
                    body_height,
                    compact,
                );
                None
            }
            TextAudioCompactPanel::Preview => {
                let p_rect = super::editing_studio_composition_ui::preview_panel(
                    &mut selected_panel,
                    ctx,
                    workspace,
                    editor_ui,
                    project_title,
                    true,
                    body_height,
                );
                p_rect
                    .map(|rect| rect.intersect(body_rect))
                    .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0)
            }
            TextAudioCompactPanel::Inspector => {
                inspector_panel(&mut selected_panel, ctx, workspace, editor_ui);
                None
            }
        }
    } else if columns_fit {
        let rect =
            egui::Rect::from_min_size(body.cursor().min, egui::vec2(script_width, body_height));
        let mut child = body.new_child(
            egui::UiBuilder::new()
                .id_salt("text-audio-script")
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        script_panel(&mut child, ctx, workspace, editor_ui, body_height, false);
        body.advance_cursor_after_rect(rect);
        script_resize_delta = panel_resize::vertical_panel_resize_handle(
            &mut body,
            ctx,
            "text-audio-script-width-resize-handle",
            "Redimensionner la largeur du Script",
            "Glisser vers la droite élargit Script; vers la gauche, le réduit.",
        );

        let center_rect =
            egui::Rect::from_min_size(body.cursor().min, egui::vec2(center_width, body_height));
        let mut center = body.new_child(
            egui::UiBuilder::new()
                .id_salt("text-audio-preview")
                .max_rect(center_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let preview_panel_rect = super::editing_studio_composition_ui::preview_panel(
            &mut center,
            ctx,
            workspace,
            editor_ui,
            project_title,
            compact,
            body_height,
        );
        // STRICT INVARIANT: The player must NEVER leave its preview container (center_rect)!
        let preview_rect = preview_panel_rect
            .map(|rect| rect.intersect(center_rect))
            .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0);
        body.advance_cursor_after_rect(center_rect);

        inspector_resize_delta = panel_resize::vertical_panel_resize_handle(
            &mut body,
            ctx,
            "text-audio-inspector-width-resize-handle",
            "Redimensionner la largeur de l’Inspecteur",
            "Glisser vers la droite réduit l’Inspecteur; vers la gauche, l’élargit.",
        );
        let rect =
            egui::Rect::from_min_size(body.cursor().min, egui::vec2(inspector_width, body_height));
        let mut child = body.new_child(
            egui::UiBuilder::new()
                .id_salt("text-audio-inspector")
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inspector_panel(&mut child, ctx, workspace, editor_ui);
        body.advance_cursor_after_rect(rect);
        preview_rect
    } else {
        let script_height = (body_height * 1.1).clamp(280.0, 440.0);
        let preview_height = (body_width * 9.0 / 16.0 + 120.0).clamp(320.0, 560.0);
        let inspector_height = (body_height * 1.1).clamp(300.0, 460.0);
        let mut preview_rect = None;
        let focus_scroll_offset = match focused_panel {
            Some(TextAudioCompactPanel::Script) => Some(0.0),
            Some(TextAudioCompactPanel::Preview) => Some(script_height + 8.0),
            Some(TextAudioCompactPanel::Inspector) => Some(script_height + preview_height + 16.0),
            None => None,
        };
        let scroll_area = egui::ScrollArea::vertical()
            .id_salt("text-audio-stacked-columns")
            .auto_shrink([false, false])
            .max_height(body_height);
        let scroll_area = if let Some(offset) = focus_scroll_offset {
            scroll_area.vertical_scroll_offset(offset)
        } else {
            scroll_area
        };
        let scroll_output = scroll_area.show(&mut body, |ui| {
            ui.set_width(body_width);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, script_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| script_panel(ui, ctx, workspace, editor_ui, script_height, true),
            );
            if focused_panel == Some(TextAudioCompactPanel::Script) {
                editor_ui.text_audio_compact_panel = None;
            }
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, preview_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    preview_rect = super::editing_studio_composition_ui::preview_panel(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        project_title,
                        compact,
                        preview_height,
                    );
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, inspector_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| inspector_panel(ui, ctx, workspace, editor_ui),
            );
            if focused_panel == Some(TextAudioCompactPanel::Inspector) {
                editor_ui.text_audio_compact_panel = None;
            }
        });
        preview_rect = preview_rect
            .map(|rect| rect.intersect(scroll_output.inner_rect))
            .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0);
        preview_rect
    };

    if let Some(delta) = script_resize_delta {
        let script_min = if wide_left_tab {
            panel_resize::TEXT_AUDIO_SKILLS_MIN_WIDTH
        } else {
            script_minimum_width
        };
        let script_max = if wide_left_tab {
            panel_resize::TEXT_AUDIO_SKILLS_MAX_WIDTH
        } else {
            panel_resize::TEXT_AUDIO_SCRIPT_MAX_WIDTH
        };
        let max_w = panel_resize::maximum_panel_width(
            body_width,
            inspector_width,
            2,
            panel_resize::TEXT_AUDIO_PREVIEW_MIN_WIDTH,
            script_min,
            script_max,
        );
        let new_w = (script_width + delta).clamp(script_min, max_w);
        if (new_w - script_width).abs() > f32::EPSILON {
            if wide_left_tab {
                editor_ui.text_audio_skills_width_override = Some(new_w);
            } else {
                editor_ui.text_audio_script_width_override = Some(new_w);
            }
            ctx.request_repaint();
        }
    }
    if let Some(delta) = inspector_resize_delta {
        let max_w = panel_resize::maximum_panel_width(
            body_width,
            script_width,
            2,
            panel_resize::TEXT_AUDIO_PREVIEW_MIN_WIDTH,
            panel_resize::TEXT_AUDIO_INSPECTOR_MIN_WIDTH,
            panel_resize::TEXT_AUDIO_INSPECTOR_MAX_WIDTH,
        );
        let new_w =
            (inspector_width - delta).clamp(panel_resize::TEXT_AUDIO_INSPECTOR_MIN_WIDTH, max_w);
        if (new_w - inspector_width).abs() > f32::EPSILON {
            editor_ui.text_audio_inspector_width_override = Some(new_w);
            ctx.request_repaint();
        }
    }

    let (splitter_rect, splitter) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), egui::Sense::drag());
    ui.painter().rect_filled(
        egui::Rect::from_center_size(splitter_rect.center(), egui::vec2(42.0, 3.0)),
        egui::CornerRadius::same(RADIUS_PANEL),
        SEPARATOR(),
    );
    if splitter.dragged() {
        let current = editor_ui
            .text_audio_timeline_height
            .unwrap_or(timeline_height);
        editor_ui.text_audio_timeline_height = Some(
            (current - ctx.input(|input| input.pointer.delta().y))
                .clamp(timeline_min_height, timeline_max_height.min(520.0)),
        );
        ctx.request_repaint();
    }
    splitter
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text("Faire glisser pour redimensionner la timeline");
    super::editing_studio_creative_system_ui::proposal_timeline_row(
        ui, ctx, workspace, editor_ui, compact,
    );
    timeline_panel(ui, ctx, workspace, editor_ui, timeline_height);
    if let Some(error) = &workspace.composition.error {
        ui.colored_label(ERROR(), error);
    }
    if editor_ui.text_motion_skill_guide_open.is_some() {
        super::editing_studio_skills_ui::text_audio_skill_guide_modal(
            ui, ctx, workspace, editor_ui,
        );
    }
    let modal_open = editor_ui.text_motion_skill_guide_open.is_some();
    if modal_open {
        None
    } else {
        preview_rect
            .map(|rect| rect.intersect(body_rect))
            .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0)
    }
}

fn empty_workbench(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(28))
        .show(ui, |ui| {
            ui.set_min_height((ui.available_height() - 16.0).max(300.0));
            ui.vertical_centered(|ui| {
                ui.add_space(46.0);
                ui.heading("Prépare le récit avant de le mettre en mouvement");
                ui.label("Cet atelier partage le montage, la sélection et le curseur du Studio. Commence par écrire le script ou ouvrir une composition.");
                ui.add_space(20.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("＋ Nouvelle composition vide").clicked() {
                        workspace.composition.create_blank(&workspace.project_id);
                    }
                    if ui.button("＋ Importer une vidéo…").clicked() {
                        workspace.composition.request_video_import(ctx);
                    }
                });
                if workspace.composition.loading {
                    ui.add_space(12.0);
                    ui.spinner();
                    ui.label("Chargement des compositions…");
                    ctx.request_repaint_after(Duration::from_millis(150));
                } else if !workspace.composition.compositions.is_empty() {
                    ui.add_space(18.0);
                    ui.heading("Ouvrir une composition");
                    for composition in workspace.composition.compositions.clone() {
                        if ui.button(format!("{} · {} × {}", composition.name, composition.width, composition.height)).clicked() {
                            workspace.composition.select_composition(&composition.composition_id);
                        }
                    }
                }
            });
        });
}

fn panel(ui: &mut egui::Ui, id: &'static str, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());
            ui.label(egui::RichText::new(title).small().strong().color(ACCENT()));
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .show(ui, contents);
        });
}

fn script_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    panel_viewport_height: f32,
    compact: bool,
) {
    let design_board_open = editor_ui.design_board_open;
    let library_tab_available = !design_board_open
        && !workspace.project_id.is_empty()
        && workspace.composition.active.is_some()
        && !workspace.composition.loading;
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());
            let header_height = if library_tab_available {
                script_panel_header(ui, workspace, editor_ui)
            } else {
                let passive_title = match editor_ui.text_audio_left_tab {
                    TextAudioLeftTab::Script => "SCRIPT",
                    TextAudioLeftTab::Text => "TEXTE",
                    TextAudioLeftTab::Captions => "SOUS-TITRES",
                    TextAudioLeftTab::Skills => "SKILLS",
                };
                ui.label(
                    egui::RichText::new(passive_title)
                        .small()
                        .strong()
                        .color(ACCENT()),
                )
                .rect
                .height()
            };
            ui.add_space(6.0);
            let script_viewport_height = (panel_viewport_height - header_height - 28.0).max(0.0);
            match editor_ui.text_audio_left_tab {
                TextAudioLeftTab::Captions => {
                    egui::ScrollArea::vertical()
                        .id_salt("text-audio-captions-panel-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            super::editing_studio_capcut_ui::panel_contents(
                                ui,
                                &mut editor_ui.capcut_caption,
                                &mut workspace.composition,
                            );
                        });
                }
                TextAudioLeftTab::Skills => {
                    egui::ScrollArea::vertical()
                        .id_salt("text-audio-skills-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            super::editing_studio_skills_ui::text_audio_skills_panel_contents(
                                ui, ctx, workspace, editor_ui,
                            );
                        });
                }
                TextAudioLeftTab::Text => {
                    egui::ScrollArea::vertical()
                        .id_salt("text-audio-text-panel-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            super::editing_studio_text_panel_ui::panel_contents(
                                ui, workspace, editor_ui, compact,
                            );
                        });
                }
                TextAudioLeftTab::Script => {
                    egui::ScrollArea::vertical()
                        .id_salt("text-audio-script-panel-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_enabled_ui(
                                !workspace.composition.proposal_preview_read_only,
                                |ui| {
                                    script_panel_contents(
                                        ui,
                                        ctx,
                                        workspace,
                                        editor_ui,
                                        script_viewport_height,
                                    );
                                },
                            );
                        });
                }
            }
        });
}

fn script_panel_header(
    ui: &mut egui::Ui,
    _workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> f32 {
    const TABS: [(&str, TextAudioLeftTab, &str); 4] = [
        (
            "SCRIPT",
            TextAudioLeftTab::Script,
            "Le Script regroupe les textes de la timeline par ordre chronologique.",
        ),
        (
            "Texte",
            TextAudioLeftTab::Text,
            "Ajoute des titres et des styles de texte comme calques sur la timeline.",
        ),
        (
            "Sous-titres",
            TextAudioLeftTab::Captions,
            "Précontrôle, conversion sécurisée et import des sous-titres et légendes CapCut",
        ),
        (
            "Skills",
            TextAudioLeftTab::Skills,
            "Choisir un skill à demander à l’agent",
        ),
    ];
    let left_tab = editor_ui.text_audio_left_tab;
    let library_open = editor_ui.library_drawer_open;
    let mut tab_clicked: Option<TextAudioLeftTab> = None;
    let mut library_clicked = false;
    let tab_bar = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
        let mut underlines = Vec::with_capacity(TABS.len() + 1);
        for (label, tab, tooltip) in TABS {
            let selected = left_tab == tab && !library_open;
            let response = ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(label)
                            .small()
                            .strong()
                            .color(if selected { ACCENT() } else { TEXT() }),
                    )
                    .frame(false),
                )
                .on_hover_text(tooltip);
            if response.clicked() {
                tab_clicked = Some(tab);
            }
            underlines.push((response.rect, selected));
        }
        let response = ui
            .add(
                egui::Button::new(
                    egui::RichText::new("Bibliothèque")
                        .small()
                        .color(if library_open { ACCENT() } else { TEXT() }),
                )
                .frame(false),
            )
            .on_hover_text(if library_open {
                "Fermer la bibliothèque du projet"
            } else {
                "Ouvrir la bibliothèque du projet"
            });
        if response.clicked() {
            library_clicked = true;
        }
        underlines.push((response.rect, library_open));
        underlines
    });
    for (rect, selected) in tab_bar.inner.iter() {
        if *selected {
            let underline_y = rect.bottom() - 1.0;
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), underline_y),
                    egui::pos2(rect.right(), underline_y),
                ],
                egui::Stroke::new(2.0, ACCENT()),
            );
        }
    }
    let divider_y = tab_bar.response.rect.bottom() + 2.0;
    ui.painter().line_segment(
        [
            egui::pos2(tab_bar.response.rect.left(), divider_y),
            egui::pos2(ui.max_rect().right(), divider_y),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    if let Some(tab) = tab_clicked {
        editor_ui.select_text_audio_left_tab(tab);
        if tab == TextAudioLeftTab::Skills && !editor_ui.text_motion_skills_loaded {
            editor_ui.text_motion_skills_deleted =
                super::editing_studio_skills_ui::load_text_motion_skills_deleted();
            editor_ui.text_motion_skills_loaded = true;
        }
    }
    if library_clicked {
        editor_ui.library_drawer_open = !library_open;
    }
    tab_bar.response.rect.height()
}

fn script_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    script_viewport_height: f32,
) {
    let Some((needs_script_materialization, manual_script)) =
        workspace.composition.active.as_ref().map(|composition| {
            (
                composition.script_timeline_projection().segments.is_empty()
                    && !composition.text_audio.script.trim().is_empty(),
                composition.text_audio.script.clone(),
            )
        })
    else {
        return;
    };
    if needs_script_materialization && !workspace.composition.read_only() {
        apply_edit(
            workspace,
            TextAudioEdit::SetScript {
                text: manual_script,
            },
        );
    }
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let script_projection = composition.script_timeline_projection();
    let text_clip_count = script_projection
        .segments
        .iter()
        .filter(|segment| {
            segment.kind == ScriptTimelineItemKind::TextClip && !segment.text.trim().is_empty()
        })
        .count();
    let audio_narration_count = script_projection
        .segments
        .iter()
        .filter(|segment| {
            segment.kind == ScriptTimelineItemKind::AudioNarration
                && !segment.text.trim().is_empty()
        })
        .count();
    let script_source_count = text_clip_count + audio_narration_count;
    let text_track_count = script_projection
        .segments
        .iter()
        .map(|segment| segment.track_id.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let should_sync_script = !script_projection.segments.is_empty();
    if composition.text_audio.script_timeline_sync != should_sync_script {
        apply_edit(
            workspace,
            TextAudioEdit::SetScriptTimelineSync {
                enabled: should_sync_script,
            },
        );
    }
    if script_source_count > 0 {
        let source_hint = format!(
            "Synchronisation automatique : {text_clip_count} clip{} texte et {audio_narration_count} narration{} audio sur {text_track_count} piste{}. Modifier un élément garde son clip, sa piste et son départ. Les clips Script ajustent leur durée au texte; les suivants se décalent pour garder l’ordre. Ajouter une ligne ou une phrase après une ponctuation finale crée un clip Texte à la suite. Clique un mot pour sélectionner son clip dans la timeline.",
            if text_clip_count > 1 { "s" } else { "" },
            if audio_narration_count > 1 { "s" } else { "" },
            if text_track_count > 1 { "s" } else { "" }
        );
        ui.add(egui::Label::new(egui::RichText::new(source_hint).small().color(TEXT_MUTED())).wrap());
    } else if should_sync_script {
        ui.add(
            egui::Label::new(
                egui::RichText::new("Un clip texte ou vocal vide est disponible. Le premier texte le remplira sans le déplacer; une nouvelle ligne ou une phrase après une ponctuation finale crée ensuite un clip Texte chronologique.")
                    .small()
                    .color(ACCENT()),
            )
            .wrap(),
        );
    } else {
        ui.add(
            egui::Label::new(
                egui::RichText::new("Aucune source texte ou narration n’est encore présente. Le Script saisi crée automatiquement des clips Texte chronologiques à l’ouverture de l’onglet; chaque nouvelle ligne ou phrase après une ponctuation finale ajoute un clip à la suite, avec une durée estimée.")
                    .small()
                    .color(ACCENT()),
            )
            .wrap(),
        );
    }
    // --- SCRIPT EDITOR TOUJOURS ACCESSIBLE ET SYNCHRONISÉ EN DIRECT ---
    let mut script = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.text_audio.script.clone())
        .unwrap_or_default();
    let max_script_height = (script_viewport_height * 0.35).clamp(80.0, 200.0);
    let script_is_manual = !should_sync_script;
    let selected_clip_id = workspace.composition.selected_clip_id.clone();
    if selected_clip_id != editor_ui.text_audio_script_last_clip_id {
        editor_ui.text_audio_script_last_clip_id = selected_clip_id.clone();
        if let Some(clip_id) = selected_clip_id.as_ref()
            && script_projection
                .segments
                .iter()
                .any(|segment| &segment.clip_id == clip_id)
        {
            editor_ui.text_audio_script_focus_clip_id = Some(clip_id.clone());
        }
    }
    let desired_rows = if script.trim().is_empty() {
        3
    } else {
        script.lines().count().clamp(3, 8)
    };

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Script").strong().small());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(
                egui::RichText::new(if script_is_manual {
                    "⚡ Modifiable"
                } else {
                    "⚡ Synchro active · modifiable"
                })
                .color(ACCENT())
                .strong(),
            );
        });
    });

    let text_edit_output = egui::ScrollArea::vertical()
        .id_salt("text-audio-script-editor-scroll")
        .max_height(max_script_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::TextEdit::multiline(&mut script)
                .id_salt("text-audio-script-input")
                .desired_rows(desired_rows)
                .desired_width(f32::INFINITY)
                .interactive(true)
                .hint_text("Tous les textes des pistes et des voix, dans l’ordre chronologique…")
                .show(ui)
        })
        .inner;
    let text_edit_response = text_edit_output.response.clone().on_hover_text(
            "Modifier un élément garde son clip, sa piste et son départ. La durée des clips créés depuis Script suit le texte et peut décaler les clips Script suivants. Une nouvelle ligne ou une phrase après une ponctuation finale crée automatiquement un clip Texte à la suite. Cliquer un mot sélectionne son clip et rejoint son timecode importé s’il existe, sinon son début.",
    );
    if text_edit_response.changed() {
        apply_edit(
            workspace,
            TextAudioEdit::SetScript {
                text: script.clone(),
            },
        );
    }
    if let Some(clip_id) = editor_ui.text_audio_script_focus_clip_id.take()
        && let Some(segment) = script_projection
            .segments
            .iter()
            .find(|segment| segment.clip_id == clip_id)
    {
        let mut state = text_edit_output.state.clone();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(segment.char_start),
                egui::text::CCursor::new(segment.char_end),
            )));
        state.store(ctx, text_edit_response.id);
        text_edit_response.request_focus();
        ctx.request_repaint();
    }
    if text_edit_response.clicked()
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
        && text_edit_response.rect.contains(pointer)
    {
        let cursor = text_edit_output
            .galley
            .cursor_from_pos(pointer - text_edit_output.galley_pos);
        let target = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                let current_projection = composition.script_timeline_projection();
                script_timeline_target_at_character(
                    composition,
                    &current_projection,
                    &script,
                    cursor.index,
                )
            });
        if let Some((clip_id, time_us)) = target {
            workspace.composition.select_clip(Some(clip_id.clone()));
            editor_ui.text_audio_script_last_clip_id = Some(clip_id.clone());
            editor_ui.text_audio_timeline_reveal_clip_id = Some(clip_id);
            editor_ui.text_audio_selected_passage = None;
            editor_ui.text_audio_selected_token = None;
            set_playhead(workspace, time_us);
        }
    }
    let word_count = script.split_whitespace().count();
    ui.horizontal(|ui| {
        ui.small(
            egui::RichText::new(format!(
                "{} mot{} · {} élément{}",
                word_count,
                if word_count > 1 { "s" } else { "" },
                script_source_count,
                if script_source_count > 1 { "s" } else { "" }
            ))
            .color(TEXT_MUTED()),
        );
    });
    ui.add_space(2.0);

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    let passage_count = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.text_audio.passages.len())
        .unwrap_or(0);

    ui.horizontal(|ui| {
        ui.strong("Revue des repères temporels");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(
                egui::RichText::new(format!(
                    "{passage_count} repère{}",
                    if passage_count > 1 { "s" } else { "" }
                ))
                .color(ACCENT()),
            );
        });
    });

    // --- TRANSCRIPT INTERACTIF ET PASSAGES ---
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "💡 Clique un repère pour rejoindre son timecode et le sélectionner.",
            )
            .size(11.0)
            .color(TEXT_MUTED()),
        )
        .wrap(),
    );

    egui::CollapsingHeader::new(egui::RichText::new("Raccourcis timeline").size(11.0).color(TEXT_MUTED()))
            .id_salt("timeline-shortcuts-collapsing")
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("• Déplacer : cliquer et glisser un bloc horizontalement\n• Ajuster la durée : étirer ou rogner les extrémités\n• Scinder : curseur sur un clip → touche S\n• Supprimer : touche Suppr\n• Clic droit : menu contextuel rapide")
                            .size(10.5)
                            .color(TEXT_MUTED()),
                    )
                    .wrap(),
                );
            });

    ui.add_space(4.0);

    let passages: Vec<TextPassage> = workspace
        .composition
        .active
        .as_ref()
        .map(|c| c.text_audio.passages.clone())
        .unwrap_or_default();
    let playhead = workspace.composition.playhead_us;
    let selected_id = editor_ui.text_audio_selected_passage.clone();
    let is_playing = workspace.is_playing;

    if passages.is_empty() {
        egui::Frame::new()
                .fill(PANEL_RAISED())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(if script_is_manual {
                                "Aucun passage synchronisé. Ajoute des clips texte sur la timeline ou écris un script ci-dessus."
                            } else {
                                "Aucun passage enregistré. Les clips texte restent sur leurs pistes; la synchronisation du Script ne crée pas de passages."
                            })
                                .small()
                                .color(TEXT_MUTED()),
                        )
                        .wrap(),
                    );
                });
    } else {
        let mut clicked_passage = None;
        let mut jump_start_clicked = None;
        let mut split_clicked = false;
        let mut delete_clicked = false;
        let mut cycle_status_passage_id = None;
        let mut next_status = None;

        for passage in &passages {
            let is_selected = selected_id.as_deref() == Some(&passage.passage_id);
            let is_active_playback = passage.start_us <= playhead && playhead < passage.end_us;

            let (border_color, stroke_width, fill_color) = if is_selected {
                (ACCENT(), 1.5, PANEL_HEADER())
            } else if is_active_playback {
                (egui::Color32::from_rgb(255, 190, 60), 1.5, PANEL_RAISED())
            } else {
                (SEPARATOR(), 1.0, PANEL_RAISED())
            };

            let card_frame = egui::Frame::new()
                .fill(fill_color)
                .stroke(egui::Stroke::new(stroke_width, border_color))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 6));

            let card_id = egui::Id::new(("text-audio-passage-card", passage.passage_id.as_str()));
            // Zone de clic réservée avant les enfants : egui donne le click au dernier widget enregistré sur la même zone.
            ui.interact(
                egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
                card_id,
                egui::Sense::click(),
            );

            let card_response = card_frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    // Ligne supérieure : indicateur play + timecode + statut
                    ui.horizontal(|ui| {
                        if is_active_playback {
                            ui.label(egui::RichText::new("▶").small().strong().color(egui::Color32::from_rgb(255, 190, 60)));
                        }
                        let time_str = format!("{:.2}–{:.2} s", seconds(passage.start_us), seconds(passage.end_us));
                        ui.label(
                            egui::RichText::new(time_str)
                                .size(11.0)
                                .strong()
                                .color(if is_selected { ACCENT() } else { TEXT_MUTED() }),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let status_color = passage_status_color(passage.review_state);
                            if is_selected {
                                let status_btn = ui.add(
                                    egui::Button::new(
                                        egui::RichText::new(format!("{} ⟳", passage.review_state.label()))
                                            .size(11.0)
                                            .strong()
                                            .color(status_color),
                                    )
                                    .frame(false)
                                );
                                if status_btn.clicked() {
                                    cycle_status_passage_id = Some(passage.passage_id.clone());
                                    next_status = Some(next_review_state(passage.review_state));
                                }
                                status_btn.on_hover_text("Cliquer pour changer l’état de revue");
                            } else {
                                ui.small(
                                    egui::RichText::new(passage.review_state.label())
                                        .color(status_color)
                                        .strong(),
                                );
                            }
                        });
                    });

                    ui.add_space(2.0);

                    // Ligne de texte
                    let display_text = if passage.text.trim().is_empty() {
                        "(Passage sans texte)"
                    } else {
                        passage.text.as_str()
                    };
                    let text_color = if is_selected {
                        TEXT()
                    } else if is_active_playback {
                        egui::Color32::WHITE
                    } else {
                        TEXT()
                    };
                    if is_selected {
                        let mut text_buf = passage.text.clone();
                        let text_edit_resp = ui.add(
                            egui::TextEdit::singleline(&mut text_buf)
                                .desired_width(ui.available_width() - 4.0)
                                .hint_text("Modifier le texte de ce passage…"),
                        );
                        if text_edit_resp.changed() && text_buf != passage.text {
                            let mut updated_passage = passage.clone();
                            updated_passage.text = text_buf.clone();
                            let mut edits = vec![TextAudioEdit::UpsertPassage {
                                passage: updated_passage,
                            }];
                            for clip_id in &passage.linked_clip_ids {
                                if let Some(mut clip) = workspace
                                    .composition
                                    .active
                                    .as_ref()
                                    .and_then(|c| c.text_clips.iter().find(|clip| &clip.clip_id == clip_id).cloned())
                                {
                                    clip.text = text_buf.clone();
                                    edits.push(TextAudioEdit::UpdateTextClip { clip });
                                }
                            }
                            apply_edits(workspace, edits);
                        }
                    } else {
                        ui.add(egui::Label::new(egui::RichText::new(display_text).size(12.0).color(text_color)).wrap());
                    }

                    // Actions rapides contextuelles si sélectionné
                    if is_selected {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let can_split = playhead > passage.start_us && playhead < passage.end_us;
                            let split_btn = ui.add_enabled(
                                can_split,
                                egui::Button::new(egui::RichText::new("✂ Scinder").small()),
                            );
                            if split_btn.clicked() {
                                split_clicked = true;
                            }
                            if can_split {
                                split_btn.on_hover_text("Scinder ce passage à la position actuelle du curseur (touche S)");
                            } else {
                                split_btn.on_disabled_hover_text("Place la tête de lecture à l'intérieur du passage pour le scinder");
                            }

                            let del_btn = ui.add(
                                egui::Button::new(egui::RichText::new("🗑 Supprimer").small()),
                            );
                            if del_btn.clicked() {
                                delete_clicked = true;
                            }
                            del_btn.on_hover_text("Supprimer ce passage et son clip (touche Suppr)");

                            let jump_btn = ui.add(
                                egui::Button::new(egui::RichText::new("⏮ Début").small()),
                            );
                            if jump_btn.clicked() {
                                jump_start_clicked = Some(passage.start_us);
                            }
                            jump_btn.on_hover_text("Recaler la tête de lecture au début de ce passage");

                            let illustrate_btn = ui.add(
                                egui::Button::new(egui::RichText::new("🖼 Illustrer").small()),
                            );
                            if illustrate_btn.clicked() {
                                editor_ui.view =
                                    super::app_state::EditingStudioView::ScriptVisuals;
                                editor_ui.text_audio_selected_passage =
                                    Some(passage.passage_id.clone());
                            }
                            illustrate_btn
                                .on_hover_text("Ouvrir Visuels du script pour ce passage");

                            let sfx_btn = ui.add(
                                egui::Button::new(egui::RichText::new("🔊 Caler un son").small()),
                            );
                            if sfx_btn.clicked() {
                                editor_ui.view =
                                    super::app_state::EditingStudioView::AudioWorkshop;
                                editor_ui.text_audio_selected_passage =
                                    Some(passage.passage_id.clone());
                            }
                            sfx_btn.on_hover_text(
                                "Ouvrir l'atelier Audio pour ancrer un SFX sur ce passage",
                            );
                        });
                    }
                }).response;

            // Clic sur la carte : sélectionner et sauter au timecode (uniquement si non sélectionné pour préserver le scrubber)
            let interact = ui.interact(card_response.rect, card_id, egui::Sense::click());
            if interact.clicked()
                && !is_selected
                && !split_clicked
                && !delete_clicked
                && cycle_status_passage_id.is_none()
                && jump_start_clicked.is_none()
            {
                clicked_passage = Some(passage.clone());
            }
            if interact.hovered() && !is_selected {
                ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
            }

            // Défilement automatique fluide : uniquement lors d'une transition de passage en cours de lecture
            if is_playing && is_active_playback {
                let last_active = ui.data_mut(|d| {
                    d.get_temp::<String>(egui::Id::new("transcript_last_active_passage"))
                });
                if last_active.as_deref() != Some(&passage.passage_id) {
                    card_response.scroll_to_me(Some(egui::Align::Center));
                    ui.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new("transcript_last_active_passage"),
                            passage.passage_id.clone(),
                        )
                    });
                }
            }

            ui.add_space(4.0);
        }

        if let Some(passage) = clicked_passage {
            select_passage(workspace, editor_ui, &passage);
        }
        if let Some(start_us) = jump_start_clicked {
            set_playhead(workspace, start_us);
        }
        if split_clicked {
            split_selected_passage(workspace, editor_ui);
        }
        if delete_clicked {
            if let Err(error) = delete_selected_passage(workspace, editor_ui) {
                workspace.composition.error = Some(error);
            }
        }
        if let (Some(passage_id), Some(state)) = (cycle_status_passage_id, next_status) {
            apply_edit(
                workspace,
                TextAudioEdit::SetReviewState { passage_id, state },
            );
        }
    }

    let diagnostics = workspace
        .composition
        .active
        .as_ref()
        .map(|c| c.text_audio_diagnostics())
        .unwrap_or_default();
    if !diagnostics.is_empty() {
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "{} point{} à contrôler",
                    diagnostics.len(),
                    if diagnostics.len() > 1 { "s" } else { "" }
                ))
                .small()
                .color(TEXT_MUTED()),
            )
            .wrap(),
        );
    }
    let _ = ctx;
}

fn passage_status_color(state: PassageReviewState) -> egui::Color32 {
    match state {
        PassageReviewState::ToPrepare => TEXT_MUTED(),
        PassageReviewState::InProgress => ACCENT(),
        PassageReviewState::NeedsReview => WARNING(),
        PassageReviewState::Reviewed => TEXT(),
    }
}

fn next_review_state(state: PassageReviewState) -> PassageReviewState {
    match state {
        PassageReviewState::ToPrepare => PassageReviewState::InProgress,
        PassageReviewState::InProgress => PassageReviewState::NeedsReview,
        PassageReviewState::NeedsReview => PassageReviewState::Reviewed,
        PassageReviewState::Reviewed => PassageReviewState::ToPrepare,
    }
}

#[allow(dead_code)]
fn format_seconds(time_us: i64, decimal_places: usize) -> String {
    let scale = 10_i128.pow(decimal_places as u32);
    let time = i128::from(time_us);
    let rounded = if time >= 0 {
        (time * scale + 500_000) / 1_000_000
    } else {
        -((-time * scale + 500_000) / 1_000_000)
    };
    let magnitude = rounded.abs();
    let sign = if rounded < 0 { "-" } else { "" };
    if decimal_places == 0 {
        format!("{sign}{}", magnitude / scale)
    } else {
        format!(
            "{sign}{}.{:0width$}",
            magnitude / scale,
            magnitude % scale,
            width = decimal_places,
        )
    }
}

#[allow(dead_code)]
fn format_seconds_trimmed(time_us: i64, decimal_places: usize) -> String {
    let mut value = format_seconds(time_us, decimal_places);
    if value.contains('.') {
        while value.ends_with('0') {
            value.pop();
        }
        if value.ends_with('.') {
            value.pop();
        }
    }
    value
}

#[allow(dead_code)]
fn format_time_range(
    start_us: i64,
    end_us: i64,
    minimum_precision: usize,
    trim_zeroes: bool,
) -> String {
    let minimum_precision = minimum_precision.min(6);
    let precision = if end_us > start_us {
        (minimum_precision..=6)
            .find(|precision| {
                format_seconds(start_us, *precision) != format_seconds(end_us, *precision)
            })
            .unwrap_or(6)
    } else {
        minimum_precision
    };
    let format = |time_us| {
        if trim_zeroes {
            format_seconds_trimmed(time_us, precision)
        } else {
            format_seconds(time_us, precision)
        }
    };
    format!("{}–{}", format(start_us), format(end_us))
}

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    panel(ui, "text-audio-inspector-scroll", "INSPECTEUR", |ui| {
        egui::CollapsingHeader::new("Système créatif")
            .default_open(true)
            .show(ui, |ui| {
                super::editing_studio_creative_system_ui::creative_system_section(
                    ui, ctx, workspace, editor_ui,
                )
            });
        ui.collapsing("Compréhension", |ui| {
            understanding_section(ui, workspace, editor_ui)
        });
        let mut text_motion_header =
            egui::CollapsingHeader::new("Texte & mouvement").default_open(true);
        if editor_ui.text_audio_open_text_inspector {
            text_motion_header = text_motion_header.open(Some(true));
            editor_ui.text_audio_open_text_inspector = false;
        }
        text_motion_header.show(ui, |ui| text_motion_section(ui, workspace, editor_ui));
        ui.collapsing("Revue", |ui| review_section(ui, workspace, editor_ui));
    });
}

fn understanding_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(passage) = selected_passage(workspace, editor_ui) else {
        ui.label("Sélectionne un passage dans le script ou la partition.");
        return;
    };
    ui.label(egui::RichText::new(&passage.text).strong());
    let selected_tokens = if let Some(group_id) = editor_ui.text_audio_selected_group.as_deref() {
        passage
            .tokens
            .iter()
            .filter(|token| token.group_id.as_deref() == Some(group_id))
            .map(|token| token.token_id.clone())
            .collect::<Vec<_>>()
    } else {
        editor_ui
            .text_audio_selected_token
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    };
    if !selected_tokens.is_empty() {
        let accent_index = passage
            .accents
            .iter()
            .position(|accent| accent.token_ids == selected_tokens);
        let mut is_accent = accent_index.is_some();
        if ui
            .checkbox(
                &mut is_accent,
                "Accent de sens pour le mot ou groupe sélectionné",
            )
            .changed()
        {
            let mut updated = passage.clone();
            if is_accent {
                updated.accents.push(TextAccent {
                    token_ids: selected_tokens.clone(),
                    reason: String::new(),
                });
            } else {
                updated
                    .accents
                    .retain(|accent| accent.token_ids != selected_tokens);
            }
            apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
        }
        if let Some(index) = accent_index {
            let mut reason = passage.accents[index].reason.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut reason)
                        .hint_text("Pourquoi accentuer ce mot ou ce groupe ?"),
                )
                .changed()
            {
                let mut updated = passage.clone();
                updated.accents[index].reason = reason;
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
        }
    } else {
        ui.small("Sélectionne un mot ou un groupe pour annoter son accent de sens.");
    }
    let mut intent = passage.intent.clone();
    if ui
        .add(
            egui::TextEdit::multiline(&mut intent)
                .desired_rows(2)
                .hint_text("Intention et sens à faire comprendre"),
        )
        .changed()
    {
        let mut updated = passage.clone();
        updated.intent = intent;
        apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
    }
    let mut notes = passage.placement_notes.clone();
    if ui
        .add(
            egui::TextEdit::multiline(&mut notes)
                .desired_rows(2)
                .hint_text("Placement selon le contexte visuel"),
        )
        .changed()
    {
        let mut updated = passage.clone();
        updated.placement_notes = notes;
        apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
    }
    ui.label(format!(
        "Timing {} · {:.2}–{:.2} s",
        timing_label(passage.timing_source),
        seconds(passage.start_us),
        seconds(passage.end_us)
    ));
    let source_timing_locked = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            composition.text_audio.passage_source_track_id.is_some()
                && !passage.source_clip_ids.is_empty()
        });
    if source_timing_locked {
        ui.small(
            egui::RichText::new("Le minutage suit le clip source. Modifie le texte ou le timecode directement sur sa piste.")
                .color(TEXT_MUTED()),
        );
    } else {
        let mut passage_start = seconds(passage.start_us);
        let mut passage_end = seconds(passage.end_us);
        ui.horizontal_wrapped(|ui| {
            ui.label("Début s");
            ui.add(
                egui::DragValue::new(&mut passage_start)
                    .speed(0.05)
                    .range(0.0..=21_600.0),
            );
            ui.label("Fin s");
            ui.add(
                egui::DragValue::new(&mut passage_end)
                    .speed(0.05)
                    .range(0.001..=21_600.0),
            );
        });
        if (passage_start - seconds(passage.start_us)).abs() > f64::EPSILON
            || (passage_end - seconds(passage.end_us)).abs() > f64::EPSILON
        {
            let start_us = (passage_start.max(0.0) * 1_000_000.0).round() as i64;
            let end_us = (passage_end.max(0.001) * 1_000_000.0).round() as i64;
            if end_us > start_us {
                let mut updated = passage.clone();
                retime_passage(&mut updated, start_us, end_us);
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
        }
    }
    let mut state = passage.review_state;
    egui::ComboBox::from_id_salt("text-audio-review-state")
        .selected_text(state.label())
        .show_ui(ui, |ui| {
            for candidate in [
                PassageReviewState::ToPrepare,
                PassageReviewState::InProgress,
                PassageReviewState::NeedsReview,
                PassageReviewState::Reviewed,
            ] {
                ui.selectable_value(&mut state, candidate, candidate.label());
            }
        });
    if state != passage.review_state {
        apply_edit(
            workspace,
            TextAudioEdit::SetReviewState {
                passage_id: passage.passage_id.clone(),
                state,
            },
        );
    }
    if ui.small_button("Ajouter des mots à temps estimé").clicked() {
        let words = passage.text.split_whitespace().collect::<Vec<_>>();
        let count = words.len().max(1) as i64;
        let span = (passage.end_us - passage.start_us).max(count);
        let mut cursor = passage.start_us;
        let mut updated = passage.clone();
        updated.tokens = words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                let start = passage.start_us + span * index as i64 / count;
                let end = passage.start_us + span * (index as i64 + 1) / count;
                cursor = end;
                TextToken {
                    token_id: uuid::Uuid::new_v4().to_string(),
                    text: (*word).to_owned(),
                    start_us: start,
                    end_us: end.max(start + 1),
                    timing_source: TimingSource::Estimated,
                    group_id: None,
                }
            })
            .collect();
        let _ = cursor;
        updated.review_state = PassageReviewState::NeedsReview;
        apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
    }
    if let Some(token_id) = editor_ui.text_audio_selected_token.clone() {
        if let Some(token) = passage
            .tokens
            .iter()
            .find(|token| token.token_id == token_id)
        {
            ui.separator();
            ui.label(format!(
                "Mot sélectionné · {} · {}",
                token.text,
                timing_label(token.timing_source)
            ));
            let mut group = token.group_id.clone().unwrap_or_default();
            if ui.text_edit_singleline(&mut group).changed() {
                let mut updated = passage.clone();
                if let Some(selected) = updated
                    .tokens
                    .iter_mut()
                    .find(|item| item.token_id == token_id)
                {
                    selected.group_id = (!group.trim().is_empty()).then_some(group);
                }
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
            let mut token_start = seconds(token.start_us);
            let mut token_end = seconds(token.end_us);
            ui.horizontal(|ui| {
                ui.label("Mot début s");
                ui.add(egui::DragValue::new(&mut token_start).speed(0.01));
                ui.label("fin s");
                ui.add(egui::DragValue::new(&mut token_end).speed(0.01));
            });
            if (token_start - seconds(token.start_us)).abs() > f64::EPSILON
                || (token_end - seconds(token.end_us)).abs() > f64::EPSILON
            {
                let lower = passage.start_us as f64 / 1_000_000.0;
                let upper = passage.end_us as f64 / 1_000_000.0;
                token_start = token_start.clamp(lower, upper - 0.000001);
                token_end = token_end.clamp(token_start + 0.000001, upper);
                let mut updated = passage.clone();
                if let Some(selected) = updated
                    .tokens
                    .iter_mut()
                    .find(|item| item.token_id == token_id)
                {
                    selected.start_us = (token_start * 1_000_000.0).round() as i64;
                    selected.end_us = (token_end * 1_000_000.0).round() as i64;
                    selected.timing_source = TimingSource::Imported;
                }
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
        }
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let illustrate_btn = ui.button("🖼 Illustrer ce passage");
        if illustrate_btn.clicked() {
            editor_ui.view = super::app_state::EditingStudioView::ScriptVisuals;
            editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
        }
        illustrate_btn.on_hover_text("Ouvrir Visuels du script pour ce passage");

        let sfx_btn = ui.button("🔊 Caler un son / SFX");
        if sfx_btn.clicked() {
            editor_ui.view = super::app_state::EditingStudioView::AudioWorkshop;
            editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
        }
        sfx_btn.on_hover_text("Ouvrir l'atelier Audio pour ancrer un SFX sur ce passage");
    });
}

fn text_motion_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let selected_clip = workspace.composition.selected_clip_id.clone();
    let clip = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected_clip.as_deref().and_then(|id| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == id)
                    .cloned()
            })
        });
    let Some(clip) = clip else {
        ui.label("Sélectionne un clip texte ou ajoute-en un depuis l’onglet Texte.");
        return;
    };
    let mut text = clip.text.clone();
    if ui
        .add(
            egui::TextEdit::multiline(&mut text)
                .desired_rows(3)
                .hint_text("Texte affiché"),
        )
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-clip-text");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.text = text;
        }
        workspace.composition.mark_changed();
    }
    let mut font_size = clip.font_size_px;
    if ui
        .add(egui::Slider::new(&mut font_size, 8.0..=240.0).text("Taille px"))
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-font-size");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.font_size_px = font_size;
        }
        workspace.composition.mark_changed();
    }
    let mut treatment = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .text_audio
                .treatments
                .iter()
                .find(|item| item.clip_id == clip.clip_id)
                .cloned()
        })
        .unwrap_or_else(|| {
            let mut treatment = TextTreatment::neutral_for_clip(&clip.clip_id);
            treatment.font_weight = if clip.bold { 700 } else { 400 };
            treatment
        });
    egui::ComboBox::from_id_salt("text-audio-role")
        .selected_text(format!("Rôle · {:?}", treatment.role))
        .show_ui(ui, |ui| {
            for role in [TextRole::Narration, TextRole::Subtitle, TextRole::Graphic] {
                ui.selectable_value(&mut treatment.role, role, format!("{:?}", role));
            }
        });
    ui.horizontal(|ui| {
        ui.label("Police");
        ui.text_edit_singleline(treatment.font_family.get_or_insert_with(String::new));
    });
    ui.add(egui::Slider::new(&mut treatment.font_weight, 100..=900).text("Graisse"));
    ui.add(egui::Slider::new(&mut treatment.line_height, 0.7..=2.2).text("Interligne"));
    ui.add(egui::Slider::new(&mut treatment.letter_spacing_px, -8.0..=24.0).text("Espacement"));
    ui.add(
        egui::Slider::new(&mut treatment.max_width_percent, 20.0..=100.0).text("Largeur du bloc %"),
    );
    let mut wrapped = treatment.wrap;
    if ui
        .checkbox(&mut wrapped, "Retours à la ligne automatiques")
        .changed()
    {
        treatment.wrap = wrapped;
    }
    let mut outlined = treatment.outline.is_some();
    if ui.checkbox(&mut outlined, "Contour du texte").changed() {
        treatment.outline = outlined.then_some(OutlineStyle {
            color_hex: "#101719".into(),
            width_px: 3.0,
        });
    }
    if let Some(outline) = treatment.outline.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur contour");
            ui.text_edit_singleline(&mut outline.color_hex);
        });
        ui.add(egui::Slider::new(&mut outline.width_px, 0.0..=16.0).text("Épaisseur contour"));
    }
    let mut backgrounded = treatment.background.is_some();
    if ui
        .checkbox(&mut backgrounded, "Fond derrière le texte")
        .changed()
    {
        treatment.background = backgrounded.then_some(BackgroundStyle {
            color_hex: "#101719CC".into(),
            padding_x_px: 16.0,
            padding_y_px: 10.0,
            radius_px: 8.0,
        });
    }
    if let Some(background) = treatment.background.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur fond");
            ui.text_edit_singleline(&mut background.color_hex);
        });
        ui.add(
            egui::Slider::new(&mut background.padding_x_px, 0.0..=80.0).text("Marge horizontale"),
        );
        ui.add(egui::Slider::new(&mut background.padding_y_px, 0.0..=80.0).text("Marge verticale"));
        ui.add(egui::Slider::new(&mut background.radius_px, 0.0..=80.0).text("Arrondi fond"));
    }
    let mut framed = treatment.frame.is_some();
    if ui.checkbox(&mut framed, "Cadre attaché au texte").changed() {
        treatment.frame = if framed {
            Some(FrameStyle {
                color_hex: "#FFFFFF".into(),
                width_px: 2.0,
                padding_px: 18.0,
                radius_px: 10.0,
            })
        } else {
            None
        };
    }
    if let Some(frame) = treatment.frame.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur cadre");
            ui.text_edit_singleline(&mut frame.color_hex);
        });
        ui.add(egui::Slider::new(&mut frame.width_px, 0.5..=16.0).text("Trait cadre px"));
        ui.add(egui::Slider::new(&mut frame.padding_px, 0.0..=64.0).text("Marge cadre px"));
        ui.add(egui::Slider::new(&mut frame.radius_px, 0.0..=64.0).text("Arrondi cadre px"));
    }
    let mut shadowed = treatment.shadow.is_some();
    if ui.checkbox(&mut shadowed, "Ombre").changed() {
        treatment.shadow = if shadowed {
            Some(ShadowStyle {
                color_hex: "#000000".into(),
                blur_px: 5.0,
                offset_x_px: 0.0,
                offset_y_px: 2.0,
            })
        } else {
            None
        };
    }
    if let Some(shadow) = treatment.shadow.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur ombre");
            ui.text_edit_singleline(&mut shadow.color_hex);
        });
        ui.add(egui::Slider::new(&mut shadow.blur_px, 0.0..=64.0).text("Flou ombre px"));
        ui.add(egui::Slider::new(&mut shadow.offset_x_px, -64.0..=64.0).text("Décalage ombre X"));
        ui.add(egui::Slider::new(&mut shadow.offset_y_px, -64.0..=64.0).text("Décalage ombre Y"));
    }
    if ui.button("Enregistrer le traitement").clicked() {
        apply_edit(
            workspace,
            TextAudioEdit::SetTreatment {
                treatment: treatment.clone(),
            },
        );
    }

    let mut text_color = clip.color_hex.clone();
    if ui
        .horizontal(|ui| {
            ui.label("Couleur texte");
            ui.text_edit_singleline(&mut text_color)
        })
        .inner
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-color");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.color_hex = text_color;
        }
        workspace.composition.mark_changed();
    }
    let mut x = clip.x_percent;
    let mut y = clip.y_percent;
    let changed_x = ui
        .add(egui::Slider::new(&mut x, 0.0..=100.0).text("Position X %"))
        .changed();
    let changed_y = ui
        .add(egui::Slider::new(&mut y, 0.0..=100.0).text("Position Y %"))
        .changed();
    if changed_x || changed_y {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-position");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.x_percent = x;
            current.y_percent = y;
        }
        workspace.composition.mark_changed();
    }
    let mut alignment = clip.alignment;
    egui::ComboBox::from_id_salt("text-audio-alignment")
        .selected_text(format!("Alignement · {:?}", alignment))
        .show_ui(ui, |ui| {
            for option in [
                crate::editing_studio::TextAlignment::Left,
                crate::editing_studio::TextAlignment::Center,
                crate::editing_studio::TextAlignment::Right,
            ] {
                ui.selectable_value(&mut alignment, option, format!("{:?}", option));
            }
        });
    if alignment != clip.alignment {
        workspace.composition.snapshot_undo();
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.alignment = alignment;
        }
        workspace.composition.mark_changed();
    }

    ui.separator();
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("text-audio-recipe")
            .selected_text(
                editor_ui
                    .text_audio_recipe
                    .map_or("Recette…".to_owned(), |recipe| format!("{:?}", recipe)),
            )
            .show_ui(ui, |ui| {
                for recipe in TextRecipe::all() {
                    ui.selectable_value(
                        &mut editor_ui.text_audio_recipe,
                        Some(recipe),
                        format!("{:?}", recipe),
                    );
                }
            });
        let mut duration = editor_ui
            .text_audio_recipe_duration_frames
            .unwrap_or(18)
            .clamp(2, 90);
        if ui
            .add(egui::Slider::new(&mut duration, 2..=90).text("Entrée images"))
            .changed()
        {
            editor_ui.text_audio_recipe_duration_frames = Some(duration);
        }
        if ui.button("Appliquer").clicked() {
            if let Some(recipe) = editor_ui.text_audio_recipe {
                let target = match recipe {
                    TextRecipe::WordReveal | TextRecipe::WordEmphasis
                        if editor_ui.text_audio_selected_token.is_some() =>
                    {
                        TextAnimationTarget::Token
                    }
                    TextRecipe::GroupReveal if editor_ui.text_audio_selected_group.is_some() => {
                        TextAnimationTarget::Group
                    }
                    _ => TextAnimationTarget::Block,
                };
                let target_id = match target {
                    TextAnimationTarget::Token => editor_ui.text_audio_selected_token.clone(),
                    TextAnimationTarget::Group => editor_ui.text_audio_selected_group.clone(),
                    TextAnimationTarget::Block => None,
                };
                let fps = workspace.composition.active.as_ref().unwrap().fps_num as f64
                    / workspace
                        .composition
                        .active
                        .as_ref()
                        .unwrap()
                        .fps_den
                        .max(1) as f64;
                let clip_frames =
                    ((clip.duration_us as f64 / 1_000_000.0 * fps).round() as u32).max(2);
                let mut targets = vec![(target, target_id)];
                if let Some(passage) = selected_passage(workspace, editor_ui) {
                    match recipe {
                        TextRecipe::WordReveal | TextRecipe::WordEmphasis
                            if editor_ui.text_audio_selected_token.is_none() =>
                        {
                            let tokens = passage
                                .tokens
                                .iter()
                                .map(|token| token.token_id.clone())
                                .collect::<Vec<_>>();
                            if !tokens.is_empty() {
                                targets = tokens
                                    .into_iter()
                                    .map(|id| (TextAnimationTarget::Token, Some(id)))
                                    .collect();
                            }
                        }
                        TextRecipe::GroupReveal
                            if editor_ui.text_audio_selected_group.is_none() =>
                        {
                            let mut groups = passage
                                .tokens
                                .iter()
                                .filter_map(|token| token.group_id.clone())
                                .collect::<Vec<_>>();
                            groups.sort();
                            groups.dedup();
                            if !groups.is_empty() {
                                targets = groups
                                    .into_iter()
                                    .map(|id| (TextAnimationTarget::Group, Some(id)))
                                    .collect();
                            }
                        }
                        _ => {}
                    }
                }
                let intro = duration.min((clip_frames / 3).max(1));
                let outro = clip_frames
                    .saturating_sub(intro)
                    .max(intro.saturating_add(1));
                let mut animations = Vec::with_capacity(targets.len());
                for (target, target_id) in targets {
                    let mut keys = Vec::new();
                    let push = |keys: &mut Vec<TextAnimationKey>,
                                property,
                                frame,
                                value,
                                interpolation: &str| {
                        keys.push(TextAnimationKey {
                            property,
                            frame,
                            value,
                            interpolation: interpolation.into(),
                        });
                    };
                    match recipe {
                        TextRecipe::Fade => {
                            push(
                                &mut keys,
                                TextAnimationProperty::Opacity,
                                0,
                                0.0,
                                "cubic_bezier",
                            );
                            push(
                                &mut keys,
                                TextAnimationProperty::Opacity,
                                intro,
                                1.0,
                                "cubic_bezier",
                            );
                            if outro < clip_frames {
                                push(
                                    &mut keys,
                                    TextAnimationProperty::Opacity,
                                    outro,
                                    1.0,
                                    "hold",
                                );
                            }
                            push(
                                &mut keys,
                                TextAnimationProperty::Opacity,
                                clip_frames,
                                0.0,
                                "cubic_bezier",
                            );
                        }
                        TextRecipe::Slide => {
                            push(
                                &mut keys,
                                TextAnimationProperty::PositionY,
                                0,
                                -90.0,
                                "cubic_bezier",
                            );
                            push(
                                &mut keys,
                                TextAnimationProperty::PositionY,
                                intro,
                                0.0,
                                "cubic_bezier",
                            );
                            if outro < clip_frames {
                                push(
                                    &mut keys,
                                    TextAnimationProperty::PositionY,
                                    outro,
                                    0.0,
                                    "hold",
                                );
                            }
                            push(
                                &mut keys,
                                TextAnimationProperty::PositionY,
                                clip_frames,
                                90.0,
                                "cubic_bezier",
                            );
                        }
                        TextRecipe::WordEmphasis => {
                            for property in
                                [TextAnimationProperty::ScaleX, TextAnimationProperty::ScaleY]
                            {
                                push(&mut keys, property, 0, 1.0, "cubic_bezier");
                                let peak = (intro / 3).max(1);
                                let recover = intro.max(peak.saturating_add(1));
                                push(&mut keys, property, peak, 1.12, "cubic_bezier");
                                push(&mut keys, property, recover, 1.0, "cubic_bezier");
                                if recover < clip_frames {
                                    push(&mut keys, property, clip_frames, 1.0, "hold");
                                }
                            }
                        }
                        TextRecipe::WordReveal
                        | TextRecipe::GroupReveal
                        | TextRecipe::FrameReveal => {
                            push(
                                &mut keys,
                                TextAnimationProperty::RevealProgress,
                                0,
                                0.0,
                                "cubic_bezier",
                            );
                            push(
                                &mut keys,
                                TextAnimationProperty::RevealProgress,
                                intro,
                                1.0,
                                "cubic_bezier",
                            );
                            if outro < clip_frames {
                                push(
                                    &mut keys,
                                    TextAnimationProperty::RevealProgress,
                                    outro,
                                    1.0,
                                    "hold",
                                );
                            }
                            push(
                                &mut keys,
                                TextAnimationProperty::RevealProgress,
                                clip_frames,
                                0.0,
                                "cubic_bezier",
                            );
                        }
                    }
                    animations.push(TextAnimation {
                        animation_id: uuid::Uuid::new_v4().to_string(),
                        clip_id: clip.clip_id.clone(),
                        target,
                        target_id,
                        recipe: Some(recipe),
                        keys,
                    });
                }
                let mut operations = Vec::new();
                if recipe == TextRecipe::FrameReveal {
                    let mut treatment = workspace
                        .composition
                        .active
                        .as_ref()
                        .unwrap()
                        .text_audio
                        .treatments
                        .iter()
                        .find(|item| item.clip_id == clip.clip_id)
                        .cloned()
                        .unwrap_or_else(|| TextTreatment::neutral_for_clip(&clip.clip_id));
                    treatment.frame.get_or_insert(FrameStyle {
                        color_hex: "#FFFFFF".into(),
                        width_px: 2.0,
                        padding_px: 18.0,
                        radius_px: 10.0,
                    });
                    operations.push(TextAudioEdit::SetTreatment { treatment });
                }
                operations.push(TextAudioEdit::SetAnimations { animations });
                apply_edits(workspace, operations);
            }
        }
    });
    let animations = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio
        .animations
        .iter()
        .filter(|animation| animation.clip_id == clip.clip_id)
        .cloned()
        .collect::<Vec<_>>();
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let last_frame = (clip.duration_us as f64 / 1_000_000.0 * fps)
        .ceil()
        .max(1.0) as u32;
    for animation in animations {
        egui::CollapsingHeader::new(format!(
            "{:?} · {:?} · {} clés",
            animation.recipe,
            animation.target,
            animation.keys.len()
        ))
        .id_salt(format!("text-audio-animation-{}", animation.animation_id))
        .show(ui, |ui| {
            ui.small("Temps relatif au début du clip, exprimé en images.");
            let mut updated = animation.clone();
            let mut changed = false;
            let key_count = updated.keys.len();
            for index in 0..key_count {
                let mut remove_key = false;
                ui.horizontal(|ui| {
                    let key = &mut updated.keys[index];
                    let before_property = key.property;
                    egui::ComboBox::from_id_salt((
                        "animation-property",
                        &updated.animation_id,
                        index,
                    ))
                    .selected_text(format!("{:?}", key.property))
                    .show_ui(ui, |ui| {
                        for property in [
                            TextAnimationProperty::PositionX,
                            TextAnimationProperty::PositionY,
                            TextAnimationProperty::ScaleX,
                            TextAnimationProperty::ScaleY,
                            TextAnimationProperty::RotationDegrees,
                            TextAnimationProperty::Opacity,
                            TextAnimationProperty::RevealProgress,
                        ] {
                            ui.selectable_value(
                                &mut key.property,
                                property,
                                format!("{:?}", property),
                            );
                        }
                    });
                    changed |= key.property != before_property;
                    let before_frame = key.frame;
                    ui.add(
                        egui::DragValue::new(&mut key.frame)
                            .range(0..=last_frame)
                            .prefix("f"),
                    );
                    changed |= key.frame != before_frame;
                    let before_value = key.value;
                    ui.add(egui::DragValue::new(&mut key.value).speed(0.01).prefix("v"));
                    changed |= key.value != before_value;
                    let before_curve = key.interpolation.clone();
                    egui::ComboBox::from_id_salt(("animation-curve", &updated.animation_id, index))
                        .selected_text(&key.interpolation)
                        .show_ui(ui, |ui| {
                            for curve in ["hold", "linear", "cubic_bezier"] {
                                ui.selectable_value(&mut key.interpolation, curve.into(), curve);
                            }
                        });
                    changed |= key.interpolation != before_curve;
                    remove_key = ui
                        .add_enabled(key_count > 1, egui::Button::new("−"))
                        .clicked();
                });
                if remove_key {
                    updated.keys.remove(index);
                    changed = true;
                    break;
                }
            }
            let next_frame = updated
                .keys
                .iter()
                .map(|key| key.frame)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            if ui
                .add_enabled(
                    next_frame <= last_frame,
                    egui::Button::new("Ajouter une clé"),
                )
                .clicked()
            {
                if let Some(mut key) = updated.keys.last().cloned() {
                    key.frame = next_frame;
                    key.interpolation = "linear".into();
                    updated.keys.push(key);
                    changed = true;
                }
            }
            if changed {
                apply_edit(
                    workspace,
                    TextAudioEdit::SetAnimation { animation: updated },
                );
            }
        });
    }
    if let (Some(token_id), Some(passage)) = (
        editor_ui.text_audio_selected_token.as_ref(),
        selected_passage(workspace, editor_ui),
    ) {
        if passage
            .tokens
            .iter()
            .any(|token| token.token_id == *token_id)
        {
            ui.horizontal(|ui| {
                for kind in [TextDecorationKind::Underline, TextDecorationKind::Arrow] {
                    if ui
                        .small_button(if kind == TextDecorationKind::Underline {
                            "Souligner le mot"
                        } else {
                            "Flèche vers le mot"
                        })
                        .clicked()
                    {
                        let decoration = TextDecoration {
                            decoration_id: uuid::Uuid::new_v4().to_string(),
                            clip_id: clip.clip_id.clone(),
                            kind,
                            token_ids: vec![token_id.clone()],
                            color_hex: "#FFD34E".into(),
                            thickness_px: 3.0,
                            offset_px: 5.0,
                        };
                        apply_edit(workspace, TextAudioEdit::SetDecoration { decoration });
                    }
                }
            });
        }
    }
}

fn review_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(passage) = selected_passage(workspace, editor_ui) else {
        ui.label("Choisis un passage pour noter sa revue.");
        return;
    };
    let diagnostics = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio_diagnostics()
        .into_iter()
        .filter(|item| {
            item["item_id"] == passage.passage_id
                || passage
                    .tokens
                    .iter()
                    .any(|token| item["item_id"] == token.token_id)
                || passage
                    .linked_clip_ids
                    .iter()
                    .chain(passage.source_clip_ids.iter())
                    .any(|clip_id| {
                        item["item_id"].as_str() == Some(clip_id.as_str())
                            || item["clip_ids"].as_array().is_some_and(|ids| {
                                ids.iter().any(|id| id.as_str() == Some(clip_id.as_str()))
                            })
                    })
        })
        .collect::<Vec<_>>();
    if diagnostics.is_empty() {
        ui.label("Aucun problème structurel détecté pour ce passage.");
    }
    for diagnostic in diagnostics {
        ui.label(format!(
            "{} · {}",
            diagnostic["severity"].as_str().unwrap_or("note"),
            diagnostic["message"].as_str().unwrap_or("Diagnostic")
        ));
    }
    ui.add(
        egui::TextEdit::multiline(&mut editor_ui.text_audio_review_note)
            .desired_rows(3)
            .hint_text("Observation de revue"),
    );
    let can_record_review = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            composition.revision > 0
                && !workspace.composition.dirty
                && !workspace.composition.saving
        });
    if !can_record_review {
        ui.small("Enregistre d’abord le passage; la revue sera liée à sa révision enregistrée.");
    }
    if ui
        .add_enabled(
            can_record_review,
            egui::Button::new("Ajouter une observation"),
        )
        .clicked()
        && !editor_ui.text_audio_review_note.trim().is_empty()
    {
        let record = ReviewRecord {
            review_id: uuid::Uuid::new_v4().to_string(),
            revision: workspace.composition.active.as_ref().unwrap().revision,
            passage_id: Some(passage.passage_id.clone()),
            author: "user".into(),
            observation: editor_ui.text_audio_review_note.trim().to_owned(),
            issues: Vec::<ReviewIssue>::new(),
        };
        editor_ui.text_audio_review_note.clear();
        apply_edit(workspace, TextAudioEdit::AddReview { record });
    }
    let reviews = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio
        .reviews
        .iter()
        .filter(|record| record.passage_id.as_deref() == Some(passage.passage_id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    for review in reviews {
        ui.small(format!(
            "Rév. {} · {} · {}",
            review.revision, review.author, review.observation
        ));
    }
}

fn calculate_timeline_snap(
    requested_start_us: i64,
    requested_end_us: i64,
    row_items: &[TimelineItem],
    playhead_us: i64,
    snap_threshold_us: i64,
    mode: super::app_state::TextAudioTimelineDragMode,
    dragged_item_id: &str,
) -> (i64, i64) {
    let duration = (requested_end_us - requested_start_us).max(100_000);
    let mut targets = vec![0_i64, playhead_us];
    for item in row_items {
        if item.id == dragged_item_id {
            continue;
        }
        targets.push(item.start);
        targets.push(item.end);
    }

    match mode {
        super::app_state::TextAudioTimelineDragMode::Move => {
            let mut best_start_target = None;
            let mut best_delta_start = snap_threshold_us + 1;
            let mut best_end_target = None;
            let mut best_delta_end = snap_threshold_us + 1;

            for &target in &targets {
                let delta_start = (target - requested_start_us).abs();
                if delta_start < best_delta_start {
                    best_delta_start = delta_start;
                    best_start_target = Some(target);
                }
                let delta_end = (target - requested_end_us).abs();
                if delta_end < best_delta_end {
                    best_delta_end = delta_end;
                    best_end_target = Some(target);
                }
            }

            if best_delta_start <= snap_threshold_us && best_delta_start <= best_delta_end {
                let s = best_start_target.unwrap().max(0);
                (s, s + duration)
            } else if best_delta_end <= snap_threshold_us {
                let e = best_end_target.unwrap();
                let s = (e - duration).max(0);
                (s, s + duration)
            } else {
                (
                    requested_start_us.max(0),
                    requested_start_us.max(0) + duration,
                )
            }
        }
        super::app_state::TextAudioTimelineDragMode::TrimStart => {
            let mut snap_start = requested_start_us;
            let mut best_delta = snap_threshold_us + 1;
            for &target in &targets {
                let delta = (target - requested_start_us).abs();
                if delta < best_delta {
                    best_delta = delta;
                    snap_start = target;
                }
            }
            if best_delta > snap_threshold_us {
                snap_start = requested_start_us;
            }
            let s = snap_start.max(0).min(requested_end_us - 100_000);
            (s, requested_end_us)
        }
        super::app_state::TextAudioTimelineDragMode::TrimEnd => {
            let mut snap_end = requested_end_us;
            let mut best_delta = snap_threshold_us + 1;
            for &target in &targets {
                let delta = (target - requested_end_us).abs();
                if delta < best_delta {
                    best_delta = delta;
                    snap_end = target;
                }
            }
            if best_delta > snap_threshold_us {
                snap_end = requested_end_us;
            }
            let e = snap_end.max(requested_start_us + 100_000);
            (requested_start_us, e)
        }
    }
}

fn timeline_has_collision(
    ghost_start_us: i64,
    ghost_end_us: i64,
    row_items: &[TimelineItem],
    dragged_item_id: &str,
) -> bool {
    row_items.iter().any(|item| {
        item.id != dragged_item_id && item.start < ghost_end_us && item.end > ghost_start_us
    })
}

fn timeline_clamp_to_nearest_edge(
    ghost_start_us: i64,
    ghost_end_us: i64,
    row_items: &[TimelineItem],
    dragged_item_id: &str,
) -> Option<(i64, i64)> {
    let duration = ghost_end_us - ghost_start_us;
    let mut obstacles: Vec<(i64, i64)> = row_items
        .iter()
        .filter(|item| item.id != dragged_item_id)
        .map(|item| (item.start, item.end))
        .collect();
    obstacles.sort_by_key(|&(start, _)| start);

    let snap_left = obstacles
        .iter()
        .filter(|&&(_, obs_end)| obs_end <= ghost_start_us + duration)
        .map(|&(_, obs_end)| obs_end)
        .max()
        .unwrap_or(0);

    let snap_right = obstacles
        .iter()
        .filter(|&&(obs_start, _)| obs_start >= ghost_end_us - duration)
        .map(|&(obs_start, _)| obs_start)
        .min();

    if let Some(right) = snap_right {
        let gap = right - snap_left;
        if gap >= duration {
            let dist_left = (ghost_start_us - snap_left).abs();
            let dist_right = (right - duration - ghost_start_us).abs();
            let candidate_start = if dist_left < dist_right {
                snap_left
            } else {
                right - duration
            };
            return Some((candidate_start.max(0), candidate_start.max(0) + duration));
        }
    }
    let gap_after_left = obstacles
        .iter()
        .find(|&&(obs_start, _)| obs_start >= snap_left)
        .map_or(i64::MAX, |&(obs_start, _)| obs_start - snap_left);
    if gap_after_left >= duration {
        return Some((snap_left, snap_left + duration));
    }
    None
}

fn render_text_audio_timeline_zoom_controls(
    ui: &mut egui::Ui,
    playhead_us: i64,
    can_zoom: bool,
    max_zoom: f32,
    timeline_zoom: &mut f32,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 26.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
        ui.small(format!("Curseur · {:.3} s", seconds(playhead_us)));
        if ui
            .add_enabled(
                can_zoom && *timeline_zoom != 1.0,
                egui::Button::new("Tout ajuster"),
            )
            .on_hover_text("Afficher toute la durée à l’échelle ajustée")
            .clicked()
        {
            *timeline_zoom = 1.0;
        }
        let mut zoom_value = *timeline_zoom;
        ui.spacing_mut().slider_width = 78.0;
        if ui
            .add_enabled(
                can_zoom && max_zoom > TEXT_AUDIO_TIMELINE_MIN_ZOOM,
                egui::Slider::new(&mut zoom_value, TEXT_AUDIO_TIMELINE_MIN_ZOOM..=max_zoom)
                    .logarithmic(true)
                    .show_value(false),
            )
            .on_hover_text(format!("Zoom de la partition · {:.1}×", *timeline_zoom))
            .changed()
        {
            *timeline_zoom = zoom_value;
        }
        if ui
            .add_enabled(
                can_zoom && *timeline_zoom < max_zoom,
                egui::Button::new("+"),
            )
            .on_hover_text("Augmenter le zoom")
            .clicked()
        {
            *timeline_zoom = (*timeline_zoom * 1.4).min(max_zoom);
        }
        if ui
            .add_enabled(
                can_zoom && *timeline_zoom > TEXT_AUDIO_TIMELINE_MIN_ZOOM,
                egui::Button::new("−"),
            )
            .on_hover_text("Réduire le zoom")
            .clicked()
        {
            *timeline_zoom = (*timeline_zoom / 1.4).max(TEXT_AUDIO_TIMELINE_MIN_ZOOM);
        }
        },
    );
}

fn timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
) {
    let width = ui.available_width();
    let rect_size = egui::vec2(width, height);
    let (rect, _) = ui.allocate_exact_size(rect_size, egui::Sense::hover());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-timeline-panel")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let timeline_viewport_width =
                (ui.available_width() - TIMELINE_HEADER_WIDTH).max(1.0);
            let duration = workspace
                .composition
                .active
                .as_ref()
                .map_or(0, |composition| composition.duration_us())
                .max(10_000_000);
            let duration_seconds = duration as f64 / 1_000_000.0;
            let max_zoom = text_audio_timeline_max_zoom(timeline_viewport_width);
            let mut timeline_zoom = editor_ui
                .text_audio_timeline_zoom
                .unwrap_or(1.0)
                .clamp(TEXT_AUDIO_TIMELINE_MIN_ZOOM, max_zoom);
            let compact_toolbar =
                ui.available_width() < TEXT_AUDIO_TIMELINE_COMPACT_TOOLBAR_WIDTH;
            let can_zoom = workspace.composition.active.is_some();
            let playhead_us = workspace.composition.playhead_us;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("TIMELINE")
                        .small()
                        .strong()
                        .color(ACCENT()),
                );
                let can_undo = workspace.composition.can_undo();
                if super::editing_studio_rush_ui::timeline_icon_button(
                    ui,
                    "text-audio-timeline-undo",
                    "Annuler la dernière modification (Ctrl+Z)",
                    super::editing_studio_rush_ui::TimelineIcon::Undo,
                    can_undo,
                ) {
                    workspace.composition.undo();
                }
                let can_redo = workspace.composition.can_redo();
                if super::editing_studio_rush_ui::timeline_icon_button(
                    ui,
                    "text-audio-timeline-redo",
                    "Rétablir la modification annulée (Ctrl+Y ou Ctrl+Maj+Z)",
                    super::editing_studio_rush_ui::TimelineIcon::Redo,
                    can_redo,
                ) {
                    workspace.composition.redo();
                }
                ui.separator();
                #[cfg(windows)]
                if workspace.composition.compositions.len() > 1 {
                    super::editing_studio_composition_ui::composition_selector(
                        ui,
                        &mut workspace.composition,
                    );
                }

                let can_add_passage = workspace
                    .composition
                    .active
                    .as_ref()
                    .is_some_and(|c| c.text_audio.passages.len() < MAX_TEXT_AUDIO_PASSAGES);
                if ui
                    .add_enabled(can_add_passage, egui::Button::new("+ Passage"))
                    .on_hover_text("Créer un nouveau passage au niveau du curseur sur la timeline")
                    .clicked()
                {
                    add_passage_at_playhead(workspace, editor_ui);
                }

                let selected_context = if let Some(passage_id) = editor_ui.text_audio_selected_passage.as_ref() {
                    workspace
                        .composition
                        .active
                        .as_ref()
                        .and_then(|c| c.text_audio.passages.iter().find(|p| &p.passage_id == passage_id))
                        .map(|p| {
                            let snippet_length = if compact_toolbar { 18 } else { 28 };
                            let snippet = p.text.chars().take(snippet_length).collect::<String>();
                            format!("Passage · \"{snippet}\" ({:.2}–{:.2} s)", p.start_us as f64 / 1_000_000.0, p.end_us as f64 / 1_000_000.0)
                        })
                        .or_else(|| Some(format!("Passage · {passage_id}")))
                } else if let Some(clip_id) = workspace.composition.selected_clip_id.as_ref() {
                    workspace
                        .composition
                        .active
                        .as_ref()
                        .and_then(|composition| {
                            composition
                                .text_clips
                                .iter()
                                .find(|clip| &clip.clip_id == clip_id)
                                .map(|clip| {
                                    let snippet_length = if compact_toolbar { 18 } else { 28 };
                                    let snippet = clip
                                        .text
                                        .chars()
                                        .take(snippet_length)
                                        .collect::<String>();
                                    format!(
                                        "Clip texte · \"{snippet}\" ({:.2}–{:.2} s)",
                                        clip.start_us as f64 / 1_000_000.0,
                                        (clip.start_us + clip.duration_us) as f64 / 1_000_000.0
                                    )
                                })
                                .or_else(|| {
                                    composition
                                        .audio_clips
                                        .iter()
                                        .find(|clip| &clip.clip_id == clip_id)
                                        .map(|clip| {
                                            let start_us = composition
                                                .effective_audio_clip_start_us(
                                                    &clip.clip_id,
                                                    clip.start_us,
                                                );
                                            let name = composition
                                                .asset(&clip.asset_id)
                                                .map(|asset| {
                                                    let snippet_length =
                                                        if compact_toolbar { 18 } else { 28 };
                                                    asset
                                                        .name
                                                        .chars()
                                                        .take(snippet_length)
                                                        .collect::<String>()
                                                })
                                                .unwrap_or_else(|| clip.kind.label().into());
                                            format!(
                                                "Clip audio · \"{name}\" ({:.2}–{:.2} s)",
                                                start_us as f64 / 1_000_000.0,
                                                (start_us + clip.duration_us) as f64 / 1_000_000.0
                                            )
                                        })
                                })
                        })
                        .or_else(|| Some(format!("Clip · {clip_id}")))
                } else {
                    None
                };
                if let Some(context) = selected_context {
                    ui.label(egui::RichText::new(context).small().color(ACCENT()));
                    if ui.small_button("✕").on_hover_text("Désélectionner").clicked() {
                        editor_ui.text_audio_selected_passage = None;
                        workspace.composition.select_clip(None);
                    }
                    if ui
                        .small_button("🗑")
                        .on_hover_text("Supprimer le clip ou passage sélectionné (Suppr)")
                        .clicked()
                    {
                        match delete_selected_passage(workspace, editor_ui) {
                            Ok(Some(())) => {}
                            Ok(None) => {
                                delete_selected_timeline_clip(workspace);
                            }
                            Err(error) => {
                                workspace.composition.error = Some(error);
                            }
                        }
                    }
                }

                if let Some(passage) = selected_passage(workspace, editor_ui) {
                    let playhead = workspace.composition.playhead_us;
                    let can_split = playhead > passage.start_us && playhead < passage.end_us;
                    if ui
                        .add_enabled(can_split, egui::Button::new("✂ Scinder (S)"))
                        .on_hover_text("Couper le passage sélectionné en deux au curseur (raccourci clavier S)")
                        .clicked()
                    {
                        split_selected_passage(workspace, editor_ui);
                    }
                    if ui
                        .button("🗑 Supprimer")
                        .on_hover_text("Supprimer le passage sélectionné (raccourci clavier Suppr)")
                        .clicked()
                    {
                        if let Err(error) = delete_selected_passage(workspace, editor_ui) {
                            workspace.composition.error = Some(error);
                        }
                    }
                }

                if !compact_toolbar {
                    ui.separator();
                    render_text_audio_timeline_zoom_controls(
                        ui,
                        playhead_us,
                        can_zoom,
                        max_zoom,
                        &mut timeline_zoom,
                    );
                }
            });
            if compact_toolbar {
                ui.add_space(2.0);
                render_text_audio_timeline_zoom_controls(
                    ui,
                    playhead_us,
                    can_zoom,
                    max_zoom,
                    &mut timeline_zoom,
                );
            }
            editor_ui.text_audio_timeline_zoom = Some(timeline_zoom);
            let scale =
                text_audio_timeline_scale(timeline_viewport_width, duration_seconds, timeline_zoom);
            let canvas_width = scale.canvas_width;
            let dragged_text_preset = super::editing_studio_text_panel_ui::dragged_text_preset(ctx);
            let mut rows = text_audio_timeline_rows(workspace);
            if dragged_text_preset.is_some()
                && !workspace.composition.read_only()
                && workspace.composition.can_add_track()
            {
                rows.push(TimelineRow {
                    id: "new-text-track".to_owned(),
                    label: "+ Nouvelle piste texte".to_owned(),
                    source: TimelineRowSource::NewTextTrack,
                });
            }
            let canvas_viewport_width = timeline_viewport_width;
            let estimated_scrollbar_height = if canvas_width > canvas_viewport_width {
                ui.spacing().scroll.bar_width
            } else {
                0.0
            };
            let timeline_split_size = ui.available_size();
            let (timeline_split_rect, _) =
                ui.allocate_exact_size(timeline_split_size, egui::Sense::hover());
            let row_viewport_height =
                (timeline_split_rect.height() - 22.0 - estimated_scrollbar_height).max(0.0);
            let visible_row_count = rows.len().clamp(1, 6) as f32;
            let row_height = (row_viewport_height / visible_row_count).clamp(30.0, 50.0);
            let header_rect = egui::Rect::from_min_size(
                timeline_split_rect.min,
                egui::vec2(TIMELINE_HEADER_WIDTH, timeline_split_rect.height()),
            );
            let canvas_rect = egui::Rect::from_min_max(
                egui::pos2(header_rect.right(), timeline_split_rect.top()),
                timeline_split_rect.right_bottom(),
            );
            let mut header_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("text-audio-timeline-headers")
                    .max_rect(header_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            header_ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let (header_ruler_rect, _) = header_ui.allocate_exact_size(
                egui::vec2(TIMELINE_HEADER_WIDTH, 22.0),
                egui::Sense::hover(),
            );
            let header_painter = header_ui.painter_at(header_ruler_rect);
            header_painter.rect_filled(header_ruler_rect, egui::CornerRadius::ZERO, PANEL_HEADER());
            header_painter.text(
                egui::pos2(header_ruler_rect.left() + 8.0, header_ruler_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "Pistes",
                egui::FontId::proportional(11.0),
                TEXT_MUTED(),
            );
            let mut row_scroll_offset = editor_ui.text_audio_timeline_vertical_scroll;
            let header_scroll = egui::ScrollArea::vertical()
                .id_salt("text-audio-timeline-track-headers")
                .max_height(row_viewport_height)
                .vertical_scroll_offset(row_scroll_offset)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show(&mut header_ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    ui.set_min_width(TIMELINE_HEADER_WIDTH);
                    for (index, row) in rows.iter().enumerate() {
                        let (header_row_rect, response) = ui.allocate_exact_size(
                            egui::vec2(TIMELINE_HEADER_WIDTH, row_height),
                            egui::Sense::hover(),
                        );
                        let row_painter = ui.painter_at(header_row_rect);
                        let row_fill = if index % 2 == 0 { CANVAS() } else { GUTTER() };
                        row_painter.rect_filled(header_row_rect, egui::CornerRadius::ZERO, row_fill);
                        row_painter.text(
                            egui::pos2(header_row_rect.left() + 8.0, header_row_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &row.label,
                            ui_font(ctx, TEXT_SMALL),
                            TEXT_MUTED(),
                        );
                        response.on_hover_text(&row.label);
                    }
                });
            row_scroll_offset = header_scroll.state.offset.y;
            let mut canvas_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("text-audio-timeline-canvas")
                    .max_rect(canvas_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let canvas_scroll = egui::ScrollArea::horizontal()
                .id_salt("text-audio-timeline-horizontal")
                .auto_shrink([false, false])
                .show(&mut canvas_ui, |ui| {
                    let _viewport_width = ui.available_width();
                    ui.set_min_width(canvas_width);
                    let (ruler_rect, ruler_response) = ui.allocate_exact_size(
                        egui::vec2(canvas_width, 22.0),
                        egui::Sense::click_and_drag(),
                    );
                    if let Some(pointer_pos) = ruler_response.hover_pos() {
                        let playhead_x = ruler_rect.left()
                            + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                                * scale.pixels_per_second) as f32;
                        let over_playhead = (pointer_pos.x - playhead_x).abs() <= 6.0;
                        ruler_response
                            .clone()
                            .on_hover_and_drag_cursor(if ruler_response.dragged() {
                                egui::CursorIcon::Grabbing
                            } else if over_playhead {
                                egui::CursorIcon::ResizeHorizontal
                            } else {
                                egui::CursorIcon::PointingHand
                            });
                    }
                    if ruler_response.clicked() || ruler_response.dragged() {
                        if let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) {
                            let seconds = ((pointer.x - ruler_rect.left()).max(0.0) as f64
                                / scale.pixels_per_second)
                                .clamp(0.0, duration_seconds);
                            set_playhead(workspace, (seconds * 1_000_000.0).round() as i64);
                        }
                    }
                    let painter = ui.painter_at(ruler_rect);
                    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, CANVAS());
                    let step = text_audio_timeline_tick_step(scale.pixels_per_second);
                    for second in (0..=(scale.ruler_end_seconds.ceil() as usize)).step_by(step) {
                        let x =
                            ruler_rect.left() + (second as f64 * scale.pixels_per_second) as f32;
                        painter.line_segment(
                            [
                                egui::pos2(x, ruler_rect.top()),
                                egui::pos2(x, ruler_rect.bottom()),
                            ],
                            egui::Stroke::new(1.0, GRID()),
                        );
                        painter.text(
                            egui::pos2(x + 4.0, ruler_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{second}s"),
                            ui_font(ctx, TEXT_SMALL),
                            TEXT_MUTED(),
                        );
                    }
                    let row_scroll = egui::ScrollArea::vertical()
                        .id_salt("text-audio-timeline-track-rows")
                        .max_height(row_viewport_height)
                        .vertical_scroll_offset(row_scroll_offset)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        ui.set_min_width(canvas_width);
                        let mut row_rects = Vec::with_capacity(rows.len());
                        for (index, row_model) in rows.iter().enumerate() {
                        let (row, _row_response) = ui.allocate_exact_size(
                            egui::vec2(canvas_width, row_height),
                            egui::Sense::hover(),
                        );
                        row_rects.push(row);
                        let row_painter = ui.painter_at(row);
                        row_painter.rect_filled(
                            row,
                            egui::CornerRadius::ZERO,
                            if index % 2 == 0 { CANVAS() } else { GUTTER() },
                        );
                        let row_locked = match &row_model.source {
                            TimelineRowSource::Track(track_id) => workspace
                                .composition
                                .active
                                .as_ref()
                                .is_some_and(|composition| composition.track_is_locked(track_id)),
                            TimelineRowSource::UnassignedClip(_)
                            | TimelineRowSource::NewTextTrack => false,
                        };
                        let mut all_row_hit_rects = Vec::new();
                        let item_data = timeline_items(workspace, row_model);
                        let item_vertical_inset = if row_height < 18.0 { 1.0 } else { 3.0 };
                        for item in item_data {
                            let is_selected_passage = item.passage_id.as_ref().is_some_and(|id| {
                                editor_ui.text_audio_selected_passage.as_deref() == Some(id.as_str())
                            });
                            let is_selected_clip = item.clip_id.as_ref().is_some_and(|id| {
                                workspace.composition.selected_clip_id.as_deref() == Some(id.as_str())
                            });
                            let is_selected = is_selected_passage || is_selected_clip;

                            let left = row.left()
                                + (item.start as f64 / 1_000_000.0 * scale.pixels_per_second)
                                    as f32;
                            let right = row.left()
                                + (item.end as f64 / 1_000_000.0 * scale.pixels_per_second) as f32;
                            let item_rect = egui::Rect::from_min_max(
                                egui::pos2(left, row.top() + item_vertical_inset),
                                egui::pos2(
                                    right.max(left + 6.0).min(row.right()),
                                    row.bottom() - item_vertical_inset,
                                ),
                            );
                            let hit_rect = egui::Rect::from_min_max(
                                egui::pos2(left, row.top()),
                                egui::pos2(
                                    right.max(left + 12.0).min(row.right()),
                                    row.bottom(),
                                ),
                            );
                            all_row_hit_rects.push(hit_rect);

                            let item_id = egui::Id::new((
                                "text-audio-timeline-item",
                                row_model.id.as_str(),
                                item.id.as_str(),
                            ));
                            let item_response = ui.interact(
                                hit_rect,
                                item_id,
                                egui::Sense::click_and_drag(),
                            );

                            let (cursor, hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
                                clip_rect: hit_rect,
                                pointer_pos: item_response.hover_pos(),
                                handle_max_width: 8.0,
                                can_trim_start: true,
                                can_trim_end: true,
                                is_locked: row_locked,
                                is_read_only: workspace.composition.read_only(),
                                context: TimelineCursorContext::Normal,
                            });
                            item_response.clone().on_hover_cursor(cursor);

                            if item_response.clicked() || item_response.secondary_clicked() {
                                if let Some(clip_id) = item.clip_id.clone() {
                                    editor_ui.text_audio_selected_passage = None;
                                    editor_ui.text_audio_selected_token = None;
                                    workspace.composition.select_clip(Some(clip_id.clone()));
                                    if workspace
                                        .composition
                                        .active
                                        .as_ref()
                                        .is_some_and(|composition| {
                                            composition
                                                .script_timeline_projection()
                                                .segments
                                                .iter()
                                                .any(|segment| segment.clip_id == clip_id)
                                        })
                                    {
                                        editor_ui.text_audio_script_focus_clip_id =
                                            Some(clip_id.clone());
                                        editor_ui.text_audio_script_last_clip_id =
                                            Some(clip_id);
                                    }
                                } else if let Some(passage_id) = item.passage_id.clone() {
                                    editor_ui.text_audio_selected_passage = Some(passage_id);
                                    editor_ui.text_audio_selected_token = item.token_id.clone();
                                    workspace.composition.select_clip(None);
                                } else {
                                    editor_ui.text_audio_selected_passage = None;
                                    editor_ui.text_audio_selected_token = None;
                                    workspace.composition.select_clip(None);
                                }
                                if item_response.clicked() {
                                    set_playhead(workspace, item.start);
                                }
                            }

                            if item.clip_id.as_deref()
                                == editor_ui.text_audio_timeline_reveal_clip_id.as_deref()
                            {
                                item_response.scroll_to_me(Some(egui::Align::Center));
                                editor_ui.text_audio_timeline_reveal_clip_id = None;
                            }

                            if item.passage_id.is_some() {
                                item_response.context_menu(|ui| {
                                    ui.label(egui::RichText::new(&item.label).strong());
                                    ui.separator();
                                    let playhead = workspace.composition.playhead_us;
                                    let can_split = playhead > item.start && playhead < item.end;
                                    if ui
                                        .add_enabled(can_split, egui::Button::new("✂ Scinder au curseur (S)"))
                                        .clicked()
                                    {
                                        editor_ui.text_audio_selected_passage = item.passage_id.clone();
                                        split_selected_passage(workspace, editor_ui);
                                        ui.close();
                                    }
                                    if ui.button("🗑 Supprimer ce passage").clicked() {
                                        editor_ui.text_audio_selected_passage = item.passage_id.clone();
                                        if let Err(error) =
                                            delete_selected_passage(workspace, editor_ui)
                                        {
                                            workspace.composition.error = Some(error);
                                        }
                                        ui.close();
                                    }
                                    if let Some(p_id) = item.passage_id.as_ref() {
                                        ui.separator();
                                        if ui.button("✓ Marquer comme Revu").clicked() {
                                            apply_edit(workspace, TextAudioEdit::SetReviewState {
                                                passage_id: p_id.clone(),
                                                state: PassageReviewState::Reviewed,
                                            });
                                            ui.close();
                                        }
                                        if ui.button("⏳ Marquer En travail").clicked() {
                                            apply_edit(workspace, TextAudioEdit::SetReviewState {
                                                passage_id: p_id.clone(),
                                                state: PassageReviewState::InProgress,
                                            });
                                            ui.close();
                                        }
                                        if ui.button("⚠ Marquer À revoir").clicked() {
                                            apply_edit(workspace, TextAudioEdit::SetReviewState {
                                                passage_id: p_id.clone(),
                                                state: PassageReviewState::NeedsReview,
                                            });
                                            ui.close();
                                        }
                                    }
                                });
                            }

                            if item_response.drag_started()
                                && !row_locked
                                && !workspace.composition.read_only()
                            {
                                let press_origin = ctx
                                    .input(|i| i.pointer.press_origin())
                                    .or_else(|| item_response.interact_pointer_pos())
                                    .unwrap_or(hit_rect.left_top());
                                let (_, zone) = resolve_clip_cursor(TimelineClipHitTest {
                                    clip_rect: hit_rect,
                                    pointer_pos: Some(press_origin),
                                    handle_max_width: 8.0,
                                    can_trim_start: true,
                                    can_trim_end: true,
                                    is_locked: row_locked,
                                    is_read_only: workspace.composition.read_only(),
                                    context: TimelineCursorContext::Normal,
                                });
                                let mode = match zone {
                                    TimelineHoverZone::TrimStart => {
                                        super::app_state::TextAudioTimelineDragMode::TrimStart
                                    }
                                    TimelineHoverZone::TrimEnd => {
                                        super::app_state::TextAudioTimelineDragMode::TrimEnd
                                    }
                                    _ => super::app_state::TextAudioTimelineDragMode::Move,
                                };
                                if let Some(clip_id) = item.clip_id.clone() {
                                    editor_ui.text_audio_selected_passage = None;
                                    editor_ui.text_audio_selected_token = None;
                                    workspace.composition.select_clip(Some(clip_id.clone()));
                                    if workspace
                                        .composition
                                        .active
                                        .as_ref()
                                        .is_some_and(|composition| {
                                            composition
                                                .script_timeline_projection()
                                                .segments
                                                .iter()
                                                .any(|segment| segment.clip_id == clip_id)
                                        })
                                    {
                                        editor_ui.text_audio_script_focus_clip_id =
                                            Some(clip_id.clone());
                                        editor_ui.text_audio_script_last_clip_id =
                                            Some(clip_id);
                                    }
                                } else if let Some(passage_id) = item.passage_id.clone() {
                                    editor_ui.text_audio_selected_passage = Some(passage_id);
                                    editor_ui.text_audio_selected_token = item.token_id.clone();
                                    workspace.composition.select_clip(None);
                                }
                                editor_ui.text_audio_timeline_drag = Some(super::app_state::TextAudioTimelineDrag {
                                    item_id: item.id.clone(),
                                    row: index,
                                    mode,
                                    clip_id: item.clip_id.clone(),
                                    passage_id: item.passage_id.clone(),
                                    initial_start_us: item.start,
                                    initial_end_us: item.end,
                                    press_origin_x: press_origin.x,
                                });
                            }

                            let fill = if is_selected {
                                item.color.lerp_to_gamma(ACCENT(), 0.25)
                            } else if item_response.hovered() {
                                item.color.lerp_to_gamma(TEXT(), 0.12)
                            } else {
                                item.color
                            };
                            row_painter.rect_filled(
                                item_rect,
                                egui::CornerRadius::same(RADIUS_CLIP),
                                fill,
                            );

                            if is_selected {
                                row_painter.rect_stroke(
                                    item_rect,
                                    egui::CornerRadius::same(RADIUS_CLIP),
                                    egui::Stroke::new(2.0, ACCENT()),
                                    egui::StrokeKind::Inside,
                                );
                                let accent_bar = egui::Rect::from_min_max(
                                    item_rect.left_top(),
                                    egui::pos2(
                                        item_rect.right(),
                                        (item_rect.top() + 3.0).min(item_rect.bottom()),
                                    ),
                                );
                                row_painter.rect_filled(
                                    accent_bar,
                                    egui::CornerRadius {
                                        nw: RADIUS_CLIP,
                                        ne: RADIUS_CLIP,
                                        sw: 0,
                                        se: 0,
                                    },
                                    ACCENT(),
                                );
                            } else if item_response.hovered() {
                                row_painter.rect_stroke(
                                    item_rect,
                                    egui::CornerRadius::same(RADIUS_CLIP),
                                    egui::Stroke::new(1.0, ACCENT().gamma_multiply(0.7)),
                                    egui::StrokeKind::Inside,
                                );
                            } else {
                                row_painter.rect_stroke(
                                    item_rect,
                                    egui::CornerRadius::same(RADIUS_CLIP),
                                    egui::Stroke::new(1.0, SEPARATOR()),
                                    egui::StrokeKind::Inside,
                                );
                            }

                            let label_color = if is_selected { ACCENT() } else { TEXT() };
                            let label_font = if is_selected {
                                bold_font(ctx, TEXT_SMALL)
                            } else {
                                ui_font(ctx, TEXT_SMALL)
                            };
                            row_painter.with_clip_rect(item_rect).text(
                                item_rect.left_center() + egui::vec2(6.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                &item.label,
                                label_font,
                                label_color,
                            );
                            if item_response.hovered() || item_response.dragged() {
                                paint_clip_trim_feedback(
                                    &row_painter,
                                    item_rect,
                                    hover_zone,
                                    ACCENT(),
                                );
                            }
                        }

                        if let Some(preset) = dragged_text_preset {
                            let role_accepts_text = match &row_model.source {
                                TimelineRowSource::Track(track_id) => workspace
                                    .composition
                                    .active
                                    .as_ref()
                                    .is_some_and(|composition| {
                                        matches!(
                                            track_content_role(composition, track_id),
                                            TrackContentRole::Text | TrackContentRole::Empty
                                        )
                                    }),
                                TimelineRowSource::NewTextTrack => workspace.composition.can_add_track(),
                                TimelineRowSource::UnassignedClip(_) => false,
                            };
                            let compatible = role_accepts_text
                                && !row_locked
                                && !workspace.composition.read_only()
                                && !workspace.composition.media_import_pending();
                            let pointer = ctx
                                .input(|i| i.pointer.hover_pos())
                                .filter(|pointer| row.contains(*pointer));
                            if let Some(pointer) = pointer {
                                ctx.set_cursor_icon(if compatible {
                                    egui::CursorIcon::PointingHand
                                } else {
                                    egui::CursorIcon::NotAllowed
                                });
                                let seconds = ((pointer.x - row.left()).max(0.0) as f64
                                    / scale.pixels_per_second)
                                    .clamp(0.0, duration_seconds);
                                let requested_start_us = (seconds * 1_000_000.0).round() as i64;
                                let ghost_right = (pointer.x
                                    + (TEXT_DROP_PREVIEW_SECONDS * scale.pixels_per_second) as f32)
                                    .min(row.right());
                                let ghost_rect = egui::Rect::from_min_max(
                                    egui::pos2(pointer.x, row.top() + 2.0),
                                    egui::pos2(ghost_right.max(pointer.x + 6.0), row.bottom() - 2.0),
                                );
                                let (ghost_fill, ghost_stroke) = if compatible {
                                    (
                                        egui::Color32::from_rgba_unmultiplied(0, 206, 209, 65),
                                        ACCENT(),
                                    )
                                } else {
                                    (
                                        egui::Color32::from_rgba_unmultiplied(235, 60, 60, 90),
                                        egui::Color32::from_rgb(240, 70, 70),
                                    )
                                };
                                row_painter.rect_filled(
                                    ghost_rect,
                                    egui::CornerRadius::same(RADIUS_CLIP),
                                    ghost_fill,
                                );
                                row_painter.rect_stroke(
                                    ghost_rect,
                                    egui::CornerRadius::same(RADIUS_CLIP),
                                    egui::Stroke::new(1.0, ghost_stroke),
                                    egui::StrokeKind::Inside,
                                );
                                if compatible
                                    && ctx
                                        .input(|i| i.pointer.button_released(egui::PointerButton::Primary))
                                {
                                    let clip_id = match &row_model.source {
                                        TimelineRowSource::Track(track_id) => workspace
                                            .composition
                                            .drop_text_preset_on_track(
                                                track_id,
                                                requested_start_us,
                                                preset,
                                            ),
                                        TimelineRowSource::NewTextTrack => workspace
                                            .composition
                                            .drop_text_preset_on_new_track(requested_start_us, preset),
                                        TimelineRowSource::UnassignedClip(_) => None,
                                    };
                                    if let Some(clip_id) = clip_id {
                                        super::editing_studio_text_panel_ui::on_text_clip_inserted(
                                            editor_ui, &clip_id,
                                        );
                                        egui::DragAndDrop::clear_payload(ctx);
                                    }
                                }
                            }
                        }

                        // Background interaction on empty track space (outside of clips)
                        if editor_ui.text_audio_timeline_drag.is_none() {
                            if let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) {
                                if row.contains(pointer)
                                    && !all_row_hit_rects.iter().any(|r| r.contains(pointer))
                                {
                                    if ctx.input(|i| i.pointer.primary_clicked()) {
                                        editor_ui.text_audio_selected_passage = None;
                                        workspace.composition.select_clip(None);
                                        let seconds = ((pointer.x - row.left()).max(0.0) as f64
                                            / scale.pixels_per_second)
                                            .clamp(0.0, duration_seconds);
                                        set_playhead(workspace, (seconds * 1_000_000.0).round() as i64);
                                    } else if ctx.input(|i| i.pointer.primary_down()) {
                                        let seconds = ((pointer.x - row.left()).max(0.0) as f64
                                            / scale.pixels_per_second)
                                            .clamp(0.0, duration_seconds);
                                        set_playhead(workspace, (seconds * 1_000_000.0).round() as i64);
                                    }
                                }
                            }
                        }

                        let x = super::editing_studio_composition_ui::align_playhead_x(
                            ctx,
                            row.left()
                                + (workspace.composition.playhead_us as f64 / 1_000_000.0
                                    * scale.pixels_per_second) as f32,
                        );
                        row_painter.line_segment(
                            [egui::pos2(x, row.top()), egui::pos2(x, row.bottom())],
                            egui::Stroke::new(1.0, PLAYHEAD()),
                        );
                    }

                    if let Some(drag) = editor_ui.text_audio_timeline_drag.clone() {
                        let pointer_down = ctx.input(|i| i.pointer.primary_down());
                        let current_pos = ctx
                            .input(|i| i.pointer.interact_pos())
                            .unwrap_or(egui::pos2(drag.press_origin_x, 0.0));
                        let delta_px = current_pos.x - drag.press_origin_x;
                        let delta_us =
                            (delta_px as f64 / scale.pixels_per_second * 1_000_000.0).round() as i64;

                        let (raw_ghost_start, raw_ghost_end) = match drag.mode {
                            super::app_state::TextAudioTimelineDragMode::Move => {
                                let duration = drag.initial_end_us - drag.initial_start_us;
                                let s = (drag.initial_start_us + delta_us).max(0);
                                (s, s + duration)
                            }
                            super::app_state::TextAudioTimelineDragMode::TrimStart => {
                                let s = (drag.initial_start_us + delta_us)
                                    .max(0)
                                    .min(drag.initial_end_us - 100_000);
                                (s, drag.initial_end_us)
                            }
                            super::app_state::TextAudioTimelineDragMode::TrimEnd => {
                                let e = (drag.initial_end_us + delta_us)
                                    .max(drag.initial_start_us + 100_000);
                                (drag.initial_start_us, e)
                            }
                        };

                        let snap_threshold_us = (TIMELINE_SNAP_THRESHOLD_PX as f64
                            / scale.pixels_per_second
                            * 1_000_000.0) as i64;
                        let row_items = rows
                            .get(drag.row)
                            .map(|row| timeline_items(workspace, row))
                            .unwrap_or_default();
                        let playhead_us = workspace.composition.playhead_us;
                        let (ghost_start_us, ghost_end_us) = if pointer_down {
                            calculate_timeline_snap(
                                raw_ghost_start,
                                raw_ghost_end,
                                &row_items,
                                playhead_us,
                                snap_threshold_us,
                                drag.mode,
                                &drag.item_id,
                            )
                        } else {
                            (raw_ghost_start, raw_ghost_end)
                        };
                        let has_collision = timeline_has_collision(
                            ghost_start_us,
                            ghost_end_us,
                            &row_items,
                            &drag.item_id,
                        );
                        let drag_row_locked = rows.get(drag.row).is_some_and(|row| {
                            match &row.source {
                                TimelineRowSource::Track(track_id) => workspace
                                    .composition
                                    .active
                                    .as_ref()
                                    .is_some_and(|composition| composition.track_is_locked(track_id)),
                                TimelineRowSource::UnassignedClip(_)
                                | TimelineRowSource::NewTextTrack => false,
                            }
                        });
                        let drag_edit_blocked =
                            drag_row_locked || workspace.composition.read_only();

                        if pointer_down {
                            let ghost_top = row_rects
                                .get(drag.row)
                                .map_or(ruler_rect.bottom() + 2.0, |row| row.top() + 2.0);
                            let ghost_left = ruler_rect.left()
                                + (ghost_start_us as f64 / 1_000_000.0 * scale.pixels_per_second)
                                    as f32;
                            let ghost_right = ruler_rect.left()
                                + (ghost_end_us as f64 / 1_000_000.0 * scale.pixels_per_second)
                                    as f32;
                            let ghost_rect = egui::Rect::from_min_max(
                                egui::pos2(ghost_left, ghost_top),
                                egui::pos2(
                                    ghost_right.max(ghost_left + 6.0),
                                    ghost_top + row_height - 4.0,
                                ),
                            );
                            let ghost_painter = ui.painter_at(ghost_rect);
                            let (ghost_fill, ghost_stroke) = if has_collision {
                                (
                                    egui::Color32::from_rgba_unmultiplied(235, 60, 60, 90),
                                    egui::Color32::from_rgb(240, 70, 70),
                                )
                            } else {
                                (
                                    egui::Color32::from_rgba_unmultiplied(0, 206, 209, 65),
                                    ACCENT(),
                                )
                            };
                            ghost_painter.rect_filled(
                                ghost_rect,
                                egui::CornerRadius::same(RADIUS_CLIP),
                                ghost_fill,
                            );
                            ghost_painter.rect_stroke(
                                ghost_rect,
                                egui::CornerRadius::same(RADIUS_CLIP),
                                egui::Stroke::new(2.0, ghost_stroke),
                                egui::StrokeKind::Inside,
                            );

                            let drag_blocked = has_collision || drag_edit_blocked;
                            if drag_blocked {
                                ctx.set_cursor_icon(egui::CursorIcon::NotAllowed);
                            } else {
                                match drag.mode {
                                    super::app_state::TextAudioTimelineDragMode::Move => {
                                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                    }
                                    super::app_state::TextAudioTimelineDragMode::TrimStart => {
                                        ctx.set_cursor_icon(egui::CursorIcon::ResizeEast);
                                    }
                                    super::app_state::TextAudioTimelineDragMode::TrimEnd => {
                                        ctx.set_cursor_icon(egui::CursorIcon::ResizeWest);
                                    }
                                }
                            }
                            if let Some(pointer_pos) = ctx.input(|input| input.pointer.interact_pos()) {
                                let delta_us = match drag.mode {
                                    super::app_state::TextAudioTimelineDragMode::Move
                                    | super::app_state::TextAudioTimelineDragMode::TrimStart => {
                                        ghost_start_us - drag.initial_start_us
                                    }
                                    super::app_state::TextAudioTimelineDragMode::TrimEnd => {
                                        ghost_end_us - drag.initial_end_us
                                    }
                                };
                                paint_drag_delta_badge(
                                    &ui.painter(),
                                    pointer_pos,
                                    delta_us as f64 / 1_000_000.0,
                                    drag_blocked,
                                );
                            }
                            set_playhead(workspace, ghost_start_us);
                            ctx.request_repaint();
                        } else if drag_edit_blocked {
                            editor_ui.text_audio_timeline_drag = None;
                            ctx.request_repaint();
                        } else {
                            let (final_start_us, final_end_us) = if has_collision {
                                timeline_clamp_to_nearest_edge(
                                    ghost_start_us,
                                    ghost_end_us,
                                    &row_items,
                                    &drag.item_id,
                                )
                                .unwrap_or((drag.initial_start_us, drag.initial_end_us))
                            } else {
                                (ghost_start_us, ghost_end_us)
                            };
                            let final_duration_us = (final_end_us - final_start_us).max(100_000);

                            if let Some(clip_id) = drag.clip_id.as_ref() {
                                match drag.mode {
                                    super::app_state::TextAudioTimelineDragMode::Move => {
                                        workspace.composition.apply_edit(
                                            crate::editing_studio::TimelineEdit::Move {
                                                clip_id: clip_id.clone(),
                                                start_us: final_start_us,
                                            },
                                        );
                                    }
                                    super::app_state::TextAudioTimelineDragMode::TrimStart => {
                                        workspace.composition.apply_edit(
                                            crate::editing_studio::TimelineEdit::SetBounds {
                                                clip_id: clip_id.clone(),
                                                start_us: final_start_us,
                                                source_in_us: 0,
                                                duration_us: final_duration_us,
                                            },
                                        );
                                    }
                                    super::app_state::TextAudioTimelineDragMode::TrimEnd => {
                                        workspace.composition.apply_edit(
                                            crate::editing_studio::TimelineEdit::Trim {
                                                clip_id: clip_id.clone(),
                                                source_in_us: 0,
                                                duration_us: final_duration_us,
                                            },
                                        );
                                    }
                                }
                            }

                            if let Some(passage_id) = drag.passage_id.as_ref() {
                                if let Some(composition) = workspace.composition.active.as_mut() {
                                    if let Some(passage) = composition
                                        .text_audio
                                        .passages
                                        .iter_mut()
                                        .find(|p| &p.passage_id == passage_id)
                                    {
                                        passage.start_us = final_start_us;
                                        passage.end_us = final_end_us;
                                        let count = passage.tokens.len().max(1);
                                        let token_dur = final_duration_us / count as i64;
                                        for (idx, token) in passage.tokens.iter_mut().enumerate() {
                                            token.start_us =
                                                final_start_us + idx as i64 * token_dur;
                                            token.end_us = if idx + 1 == count {
                                                final_end_us
                                            } else {
                                                token.start_us + token_dur
                                            };
                                        }
                                    }
                                    workspace.composition.dirty = true;
                                }
                            }

                            set_playhead(workspace, final_start_us);
                            editor_ui.text_audio_timeline_drag = None;
                            ctx.request_repaint();
                        }
                    }
                    });
                    if let Some(pointer_pos) = ruler_response.hover_pos() {
                        let playhead_x = ruler_rect.left()
                            + (workspace.composition.playhead_us.max(0) as f64
                                / 1_000_000.0
                                * scale.pixels_per_second as f64) as f32;
                        let over_playhead =
                            (pointer_pos.x - playhead_x).abs() <= 6.0;
                        if !over_playhead {
                            let time_seconds = ((pointer_pos.x - ruler_rect.left()).max(0.0)
                                as f64
                                / scale.pixels_per_second)
                                .clamp(0.0, duration_seconds);
                            paint_ruler_scrub_indicator(
                                ui,
                                &ui.painter(),
                                ruler_rect,
                                ui.clip_rect(),
                                pointer_pos,
                                time_seconds,
                            );
                        }
                    }
                    row_scroll.state.offset.y
                });
            editor_ui.text_audio_timeline_vertical_scroll = canvas_scroll.inner;
        });
}

struct TimelineItem {
    id: String,
    label: String,
    start: i64,
    end: i64,
    color: egui::Color32,
    passage_id: Option<String>,
    token_id: Option<String>,
    clip_id: Option<String>,
}

#[derive(Clone, Debug)]
enum TimelineRowSource {
    Track(String),
    UnassignedClip(String),
    /// Ligne virtuelle proposée pendant un glisser-déposer de texte.
    NewTextTrack,
}

#[derive(Clone, Debug)]
struct TimelineRow {
    id: String,
    label: String,
    source: TimelineRowSource,
}

impl TimelineRowSource {
    fn includes_clip(&self, track_id: &str, clip_id: &str) -> bool {
        match self {
            Self::Track(source_track_id) => track_id == source_track_id,
            Self::UnassignedClip(source_clip_id) => clip_id == source_clip_id,
            Self::NewTextTrack => false,
        }
    }
}

fn text_audio_timeline_rows(workspace: &StudioWorkspace) -> Vec<TimelineRow> {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    let active_track_ids = composition
        .text_clips
        .iter()
        .map(|clip| clip.track_id.as_str())
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| clip.track_id.as_str()),
        )
        .collect::<std::collections::HashSet<_>>();
    let mut emitted_track_ids = std::collections::HashSet::new();

    for track in &composition.tracks {
        if active_track_ids.contains(track.track_id.as_str()) {
            emitted_track_ids.insert(track.track_id.as_str());
            rows.push(TimelineRow {
                id: format!("track:{}", track.track_id),
                label: track.name.clone(),
                source: TimelineRowSource::Track(track.track_id.clone()),
            });
        }
    }

    for (track_id, clip_id) in composition
        .text_clips
        .iter()
        .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str()))
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| (clip.track_id.as_str(), clip.clip_id.as_str())),
        )
    {
        if composition
            .tracks
            .iter()
            .any(|track| track.track_id.as_str() == track_id)
        {
            continue;
        }
        if track_id.is_empty() {
            rows.push(TimelineRow {
                id: format!("unassigned:{clip_id}"),
                label: format!("Piste non attribuée · {clip_id}"),
                source: TimelineRowSource::UnassignedClip(clip_id.to_owned()),
            });
        } else if emitted_track_ids.insert(track_id) {
            rows.push(TimelineRow {
                id: format!("missing-track:{track_id}"),
                label: format!("Piste source manquante · {track_id}"),
                source: TimelineRowSource::Track(track_id.to_owned()),
            });
        }
    }

    rows
}

fn timeline_items(workspace: &StudioWorkspace, row: &TimelineRow) -> Vec<TimelineItem> {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    match &row.source {
        TimelineRowSource::Track(_)
        | TimelineRowSource::UnassignedClip(_)
        | TimelineRowSource::NewTextTrack => {
            for clip in &composition.text_clips {
                if !row.source.includes_clip(&clip.track_id, &clip.clip_id) {
                    continue;
                }
                items.push(TimelineItem {
                    id: clip.clip_id.clone(),
                    label: clip.text.chars().take(28).collect(),
                    start: clip.start_us,
                    end: clip.start_us + clip.duration_us,
                    color: CLIP_VIDEO_BODY(),
                    passage_id: composition
                        .text_audio
                        .passages
                        .iter()
                        .find(|passage| {
                            passage.linked_clip_ids.contains(&clip.clip_id)
                                || passage.source_clip_ids.contains(&clip.clip_id)
                        })
                        .map(|passage| passage.passage_id.clone()),
                    token_id: None,
                    clip_id: Some(clip.clip_id.clone()),
                });
            }
            for clip in &composition.audio_clips {
                if !row.source.includes_clip(&clip.track_id, &clip.clip_id) {
                    continue;
                }
                let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                let treatment = composition
                    .text_audio
                    .audio
                    .iter()
                    .find(|treatment| treatment.clip_id == clip.clip_id);
                items.push(TimelineItem {
                    id: clip.clip_id.clone(),
                    label: composition
                        .asset(&clip.asset_id)
                        .map(|asset| asset.name.chars().take(22).collect())
                        .unwrap_or_else(|| clip.kind.label().into()),
                    start,
                    end: start + clip.duration_us,
                    color: PARTITION_VOICE_BODY(),
                    passage_id: treatment
                        .and_then(|treatment| treatment.anchor.as_ref())
                        .and_then(|anchor| anchor.passage_id.clone()),
                    token_id: treatment
                        .and_then(|treatment| treatment.anchor.as_ref())
                        .and_then(|anchor| anchor.token_id.clone()),
                    clip_id: Some(clip.clip_id.clone()),
                });
            }
        }
    }
    items.sort_by(|left, right| (left.start, &left.id).cmp(&(right.start, &right.id)));
    items
}

fn script_timeline_target_at_character(
    composition: &crate::editing_studio::Composition,
    projection: &ScriptTimelineProjection,
    script: &str,
    character_index: usize,
) -> Option<(String, i64)> {
    let (word_start, _, _) = script_word_at_character(script, character_index)?;
    let segment = projection
        .segments
        .iter()
        .find(|segment| word_start >= segment.char_start && word_start < segment.char_end)?;
    let local_word_start = word_start.saturating_sub(segment.char_start);
    let preceding_text = segment
        .text
        .chars()
        .take(local_word_start)
        .collect::<String>();
    let word_index = preceding_text
        .split_whitespace()
        .map(normalize_script_word)
        .filter(|word| !word.is_empty())
        .count();
    let segment_words = segment
        .text
        .split_whitespace()
        .map(normalize_script_word)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();

    let mut imported_tokens = composition
        .text_audio
        .passages
        .iter()
        .filter(|passage| {
            !passage.source_outdated
                && !passage.timeline_outdated
                && (passage.source_clip_ids.contains(&segment.clip_id)
                    || passage.linked_clip_ids.contains(&segment.clip_id))
        })
        .flat_map(|passage| passage.tokens.iter())
        .filter(|token| {
            token.timing_source == TimingSource::Imported
                && token.start_us >= segment.start_us
                && token.start_us < segment.end_us
        })
        .map(|token| (token.start_us, normalize_script_word(&token.text)))
        .filter(|(_, word)| !word.is_empty())
        .collect::<Vec<_>>();
    imported_tokens.sort_by_key(|(start_us, _)| *start_us);
    let aligned_word_offset = if segment_words.is_empty() {
        None
    } else {
        imported_tokens
            .windows(segment_words.len())
            .position(|tokens| {
                tokens
                    .iter()
                    .map(|(_, word)| word.as_str())
                    .eq(segment_words.iter().map(String::as_str))
            })
    };
    let time_us = aligned_word_offset
        .and_then(|offset| imported_tokens.get(offset.saturating_add(word_index)))
        .map(|(start_us, _)| *start_us)
        .unwrap_or(segment.start_us);

    Some((segment.clip_id.clone(), time_us))
}

fn script_word_at_character(
    script: &str,
    character_index: usize,
) -> Option<(usize, usize, String)> {
    let chars = script.chars().collect::<Vec<_>>();
    if chars.is_empty() {
        return None;
    }
    let mut index = character_index.min(chars.len() - 1);
    if !is_script_word_character(chars[index]) {
        if index > 0 && is_script_word_character(chars[index - 1]) {
            index -= 1;
        } else {
            return None;
        }
    }

    let mut start = index;
    while start > 0 && is_script_word_character(chars[start - 1]) {
        start -= 1;
    }
    let mut end = index + 1;
    while end < chars.len() && is_script_word_character(chars[end]) {
        end += 1;
    }
    Some((start, end, chars[start..end].iter().collect()))
}

fn is_script_word_character(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '\'' | '’' | '-')
}

fn normalize_script_word(word: &str) -> String {
    word.chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn apply_edit(workspace: &mut StudioWorkspace, operation: TextAudioEdit) {
    apply_edits(workspace, vec![operation]);
}

pub(super) fn apply_edits(workspace: &mut StudioWorkspace, operations: Vec<TextAudioEdit>) {
    if workspace.composition.proposal_preview_read_only {
        workspace.composition.reject_proposal_preview_edit();
        return;
    }
    let Some(mut candidate) = workspace.composition.active.clone() else {
        return;
    };
    let result = candidate.apply_text_audio_edits(&operations).map(|_| ());
    match result {
        Ok(()) => {
            let key =
                match operations.first() {
                    None => return,
                    Some(operation) => match operation {
                        TextAudioEdit::SetScript { .. } => "text-audio-script",
                        TextAudioEdit::SetVoiceoverScript { .. } => "text-audio-voiceover-script",
                        TextAudioEdit::SetScriptTimelineSync { .. } => "text-audio-script-sync",
                        TextAudioEdit::ReconcileScriptLive { .. } => "text-audio-reconcile-script",
                        TextAudioEdit::SetPassageSourceTrack { .. } => "text-audio-source-track",
                        TextAudioEdit::GenerateClipsFromManualScript { .. } => {
                            "text-audio-generate-clips"
                        }
                        TextAudioEdit::ClearTextTrack { .. } => "text-audio-clear-track",
                        TextAudioEdit::SetCreativeDirection { .. } => "text-audio-direction",
                        TextAudioEdit::UpsertPassage { .. }
                        | TextAudioEdit::SetReviewState { .. } => "text-audio-passage",
                        TextAudioEdit::SetTreatment { .. }
                        | TextAudioEdit::RemoveTreatment { .. } => "text-audio-treatment",
                        TextAudioEdit::SetDecoration { .. }
                        | TextAudioEdit::RemoveDecoration { .. } => "text-audio-decoration",
                        TextAudioEdit::SetAnimation { .. }
                        | TextAudioEdit::SetAnimations { .. }
                        | TextAudioEdit::RemoveAnimation { .. } => "text-audio-animation",
                        TextAudioEdit::SetAudioTreatment { .. }
                        | TextAudioEdit::RemoveAudioTreatment { .. } => "text-audio-audio",
                        TextAudioEdit::SetAudioBusGain { .. } => "text-audio-mixer",
                        TextAudioEdit::AddTextClip { .. }
                        | TextAudioEdit::UpdateTextClip { .. }
                        | TextAudioEdit::RemoveTextClip { .. } => "text-audio-clip",
                        TextAudioEdit::ApplyMotionTemplate { .. } => "text-audio-motion-template",
                        TextAudioEdit::AddMotionElement { .. }
                        | TextAudioEdit::UpdateMotionElement { .. }
                        | TextAudioEdit::RemoveMotionElement { .. } => "text-audio-motion",
                        TextAudioEdit::AddReview { .. }
                        | TextAudioEdit::ResolveIssue { .. }
                        | TextAudioEdit::DeletePassage { .. } => "text-audio-review",
                    },
                };
            if matches!(
                operations.first(),
                Some(
                    TextAudioEdit::ApplyMotionTemplate { .. }
                        | TextAudioEdit::SetPassageSourceTrack { .. }
                        | TextAudioEdit::GenerateClipsFromManualScript { .. }
                        | TextAudioEdit::ClearTextTrack { .. }
                )
            ) {
                workspace.composition.snapshot_undo();
            } else {
                workspace.composition.snapshot_undo_coalesced(key);
            }
            workspace.composition.active = Some(candidate);
            workspace.composition.mark_changed();
        }
        Err(error) => workspace.composition.error = Some(error),
    }
}

fn retime_passage(passage: &mut TextPassage, start_us: i64, end_us: i64) {
    let previous_start = passage.start_us;
    let previous_span = (passage.end_us - previous_start).max(1) as f64;
    let next_span = (end_us - start_us).max(1) as f64;
    for token in &mut passage.tokens {
        let start = (token.start_us - previous_start) as f64 / previous_span;
        let end = (token.end_us - previous_start) as f64 / previous_span;
        token.start_us = start_us + (start * next_span).round() as i64;
        token.end_us = start_us + (end * next_span).round() as i64;
        token.start_us = token.start_us.clamp(start_us, end_us - 1);
        token.end_us = token.end_us.clamp(token.start_us + 1, end_us);
        token.timing_source = TimingSource::Imported;
    }
    passage.start_us = start_us;
    passage.end_us = end_us;
    passage.timing_source = TimingSource::Imported;
}

pub(super) fn selected_passage(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
) -> Option<TextPassage> {
    let composition = workspace.composition.active.as_ref()?;
    editor_ui
        .text_audio_selected_passage
        .as_ref()
        .and_then(|id| {
            composition
                .text_audio
                .passages
                .iter()
                .find(|passage| &passage.passage_id == id)
        })
        .cloned()
}

fn passage_matches_selected_clip(workspace: &StudioWorkspace, passage: &TextPassage) -> bool {
    workspace
        .composition
        .selected_clip_id
        .as_deref()
        .is_none_or(|selected_clip_id| {
            passage
                .linked_clip_ids
                .iter()
                .chain(&passage.source_clip_ids)
                .any(|clip_id| clip_id == selected_clip_id)
        })
}

fn reconcile_selected_passage(workspace: &StudioWorkspace, editor_ui: &mut EditingStudioUiState) {
    let Some(passage_id) = editor_ui.text_audio_selected_passage.as_deref() else {
        return;
    };
    let selection_is_current = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .text_audio
                .passages
                .iter()
                .find(|passage| passage.passage_id == passage_id)
        })
        .is_some_and(|passage| passage_matches_selected_clip(workspace, passage));
    if !selection_is_current {
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
    }
}

fn select_passage(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    passage: &TextPassage,
) {
    editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
    editor_ui.text_audio_selected_token = None;
    editor_ui.text_audio_selected_group = None;
    select_linked_clip(workspace, passage);
    set_playhead(workspace, passage.start_us);
}

fn select_linked_clip(workspace: &mut StudioWorkspace, passage: &TextPassage) {
    let clip_id = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            passage
                .linked_clip_ids
                .iter()
                .chain(passage.source_clip_ids.iter())
                .find(|clip_id| composition.clip_exists(clip_id))
                .cloned()
        });
    workspace.composition.select_clip(clip_id);
}

fn split_selected_passage(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> bool {
    let playhead = workspace.composition.playhead_us;
    let Some(passage_id) = editor_ui.text_audio_selected_passage.clone() else {
        return false;
    };
    let Some(active) = workspace.composition.active.as_ref() else {
        return false;
    };
    let Some(passage) = active
        .text_audio
        .passages
        .iter()
        .find(|p| p.passage_id == passage_id)
        .cloned()
    else {
        return false;
    };
    if playhead <= passage.start_us || playhead >= passage.end_us {
        return false;
    }

    workspace.composition.snapshot_undo();

    let Some(composition) = workspace.composition.active.as_mut() else {
        return false;
    };
    let Some(index) = composition
        .text_audio
        .passages
        .iter()
        .position(|p| p.passage_id == passage_id)
    else {
        return false;
    };

    let linked_clips = passage.linked_clip_ids.clone();
    let mut first_linked_clips = Vec::new();
    let mut second_linked_clips = Vec::new();

    for clip_id in linked_clips {
        let clip_range = composition
            .text_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
            .map(|c| (c.start_us, c.duration_us));
        if let Some((start, duration)) = clip_range {
            let end = start + duration;
            if playhead > start && playhead < end {
                if let Ok(Some(new_clip_id)) =
                    composition.apply_timeline_edit(&crate::editing_studio::TimelineEdit::Split {
                        clip_id: clip_id.clone(),
                        at_us: playhead,
                    })
                {
                    first_linked_clips.push(clip_id);
                    second_linked_clips.push(new_clip_id);
                } else {
                    first_linked_clips.push(clip_id);
                }
            } else if end <= playhead {
                first_linked_clips.push(clip_id);
            } else {
                second_linked_clips.push(clip_id);
            }
        }
    }

    let mut first = passage.clone();
    first.end_us = playhead;
    if !first_linked_clips.is_empty() {
        first.linked_clip_ids = first_linked_clips.clone();
        first.source_clip_ids = first_linked_clips;
    }

    let second_id = format!("passage-{}", uuid::Uuid::new_v4());
    let mut second = passage.clone();
    second.passage_id = second_id.clone();
    second.start_us = playhead;
    if !second_linked_clips.is_empty() {
        second.linked_clip_ids = second_linked_clips.clone();
        second.source_clip_ids = second_linked_clips;
    }

    if !passage.tokens.is_empty() {
        let (tokens_1, tokens_2): (Vec<_>, Vec<_>) = passage
            .tokens
            .into_iter()
            .partition(|t| t.start_us < playhead);
        first.tokens = tokens_1;
        second.tokens = tokens_2;
        if !first.tokens.is_empty() {
            first.text = first
                .tokens
                .iter()
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
        }
        if !second.tokens.is_empty() {
            second.text = second
                .tokens
                .iter()
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
        }
    } else {
        let total_dur = (passage.end_us - passage.start_us).max(1);
        let ratio = (playhead - passage.start_us) as f64 / total_dur as f64;
        let words = passage.text.split_whitespace().collect::<Vec<_>>();
        if words.len() > 1 {
            let split_at =
                ((words.len() as f64 * ratio).round() as usize).clamp(1, words.len() - 1);
            first.text = words[..split_at].join(" ");
            second.text = words[split_at..].join(" ");
        }
    }

    composition.text_audio.passages[index] = first;
    composition.text_audio.passages.insert(index + 1, second);
    workspace.composition.dirty = true;
    workspace.composition.mark_changed();

    editor_ui.text_audio_selected_passage = Some(second_id);
    true
}

fn delete_selected_passage(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> Result<Option<()>, String> {
    let Some(passage_id) = editor_ui.text_audio_selected_passage.clone() else {
        return Ok(None);
    };
    let Some(mut updated) = workspace.composition.active.clone() else {
        return Err("Aucun montage actif pour supprimer ce passage.".into());
    };
    let Some(index) = updated
        .text_audio
        .passages
        .iter()
        .position(|p| p.passage_id == passage_id)
    else {
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        return Ok(None);
    };
    if !passage_matches_selected_clip(workspace, &updated.text_audio.passages[index]) {
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        return Ok(None);
    }
    if workspace.composition.read_only() {
        return Err("Le montage est en lecture seule; le passage n’a pas été supprimé.".into());
    }

    let passage = updated.text_audio.passages.remove(index);
    for clip_id in &passage.linked_clip_ids {
        if let Err(error) =
            updated.apply_timeline_edit(&crate::editing_studio::TimelineEdit::Delete {
                clip_id: clip_id.clone(),
                ripple: false,
            })
        {
            return Err(format!(
                "Le passage n’a pas été supprimé car un clip lié n’a pas pu l’être : {error}"
            ));
        }
    }

    workspace.composition.snapshot_undo();
    workspace.composition.active = Some(updated);
    workspace.composition.dirty = true;
    workspace.composition.mark_changed();
    editor_ui.text_audio_selected_passage = None;
    editor_ui.text_audio_selected_token = None;
    workspace.composition.select_clip(None);
    Ok(Some(()))
}

fn delete_selected_timeline_clip(workspace: &mut StudioWorkspace) -> bool {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return false;
    };
    let deleted = workspace
        .composition
        .apply_edit(crate::editing_studio::TimelineEdit::Delete {
            clip_id,
            ripple: false,
        });
    if deleted {
        workspace.composition.select_clip(None);
    }
    deleted
}

fn add_passage_at_playhead(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> bool {
    let playhead = workspace.composition.playhead_us.max(0);
    let (passages_len, duration, script) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            return false;
        };
        (
            composition.text_audio.passages.len(),
            composition.duration_us(),
            composition.text_audio.script.clone(),
        )
    };
    if passages_len >= MAX_TEXT_AUDIO_PASSAGES {
        return false;
    }
    let end_us = if duration > 0 {
        playhead.saturating_add(4_000_000).min(duration)
    } else {
        playhead.saturating_add(4_000_000)
    };
    if end_us <= playhead {
        return false;
    }

    workspace.composition.snapshot_undo();

    let Some(composition) = workspace.composition.active.as_mut() else {
        return false;
    };

    let script = script.trim();
    let text = if script.is_empty() {
        "Nouveau passage".to_string()
    } else {
        script.chars().take(40).collect::<String>()
    };
    let passage_id = format!("passage-{}", uuid::Uuid::new_v4());
    let passage = TextPassage {
        passage_id: passage_id.clone(),
        text,
        script_start_char: None,
        script_end_char: None,
        start_us: playhead,
        end_us,
        timing_source: TimingSource::Estimated,
        intent: String::new(),
        accents: Vec::new(),
        placement_notes: String::new(),
        review_state: PassageReviewState::InProgress,
        linked_clip_ids: Vec::new(),
        source_clip_ids: Vec::new(),
        tokens: Vec::new(),
        source_outdated: false,
        timeline_outdated: false,
        timeline_changed_clip_ids: Vec::new(),
    };
    composition.text_audio.passages.push(passage);
    composition
        .text_audio
        .passages
        .sort_by_key(|p| (p.start_us, p.passage_id.clone()));
    workspace.composition.dirty = true;
    workspace.composition.mark_changed();
    editor_ui.text_audio_selected_passage = Some(passage_id);
    true
}

pub(super) fn set_playhead(workspace: &mut StudioWorkspace, time_us: i64) {
    let comp_duration = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |c| c.duration_us());
    if comp_duration > 0 {
        workspace.composition.set_playhead_us(time_us);
    } else {
        workspace.composition.playhead_us = time_us.max(0);
    }
    workspace.current_time_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let _ = workspace
        .player
        .command("seek", Some(workspace.current_time_seconds));
}

pub(super) fn seconds(time_us: i64) -> f64 {
    time_us as f64 / 1_000_000.0
}
fn timing_label(source: TimingSource) -> &'static str {
    match source {
        TimingSource::Imported => "importé",
        TimingSource::Estimated => "estimé",
    }
}
