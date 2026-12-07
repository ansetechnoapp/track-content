pub(super) fn timeline_clip_drag_mode(
    pointer_position: Option<egui::Pos2>,
    clip_rect: egui::Rect,
    clip_start: f64,
    clip_end: f64,
    visible_start: f64,
    visible_end: f64,
) -> TimelineDragMode {
    let (_, zone) = resolve_clip_cursor(TimelineClipHitTest {
        clip_rect,
        pointer_pos: pointer_position,
        handle_max_width: 8.0,
        can_trim_start: clip_start >= visible_start,
        can_trim_end: clip_end <= visible_end,
        is_locked: false,
        is_read_only: false,
        context: TimelineCursorContext::Normal,
    });
    match zone {
        TimelineHoverZone::TrimStart => TimelineDragMode::TrimStart,
        TimelineHoverZone::TrimEnd => TimelineDragMode::TrimEnd,
        _ => TimelineDragMode::Move,
    }
}

/// Les états du clip reprennent la liste des variations, qui pilote déjà son badge et son
/// infobulle : la désactivation s'y pose devant les variations.
fn clip_state_labels(
    composition: &Composition,
    clip_id: &str,
    mut labels: Vec<&'static str>,
) -> Vec<&'static str> {
    if composition.clip_is_disabled(clip_id) {
        labels.insert(0, "Désactivé");
    }
    labels
}

pub(super) struct TimelineClip {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) kind_label: &'static str,
    pub(super) start_us: i64,
    pub(super) duration_us: i64,
    pub(super) row: usize,
    pub(super) fill: egui::Color32,
    pub(super) kind: TimelineClipKind,
    pub(super) disabled: bool,
    pub(super) effect_count: usize,
    pub(super) variation_labels: Vec<&'static str>,
    pub(super) media: Option<TimelineClipMedia>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TimelineClipKind {
    Video,
    Image,
    Text,
    Graphic,
    Audio,
    Quiz,
    Sequencer,
}

#[derive(Clone)]
pub(super) enum TimelineClipMedia {
    Video {
        asset_id: String,
        path: String,
        frame_index: u64,
    },
    Image {
        asset_id: String,
        path: String,
    },
    Audio {
        asset_id: String,
        waveform_path: Option<String>,
        is_candidate: bool,
    },
}

fn handle_shortcuts(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let (
        space,
        delete,
        undo,
        redo,
        validate_candidate,
        mark_in,
        mark_out,
        select_clip,
        clear_area,
        go_in,
        go_out,
    ) = ctx.input(|input| {
        let command = input.modifiers.command || input.modifiers.ctrl;
        (
            input.key_pressed(egui::Key::Space),
            input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
            command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
            command
                && (input.key_pressed(egui::Key::Y)
                    || (input.key_pressed(egui::Key::Z) && input.modifiers.shift)),
            input.key_pressed(egui::Key::Enter),
            !command
                && !input.modifiers.alt
                && !input.modifiers.shift
                && input.key_pressed(egui::Key::I),
            !command
                && !input.modifiers.alt
                && !input.modifiers.shift
                && input.key_pressed(egui::Key::O),
            !command
                && !input.modifiers.alt
                && !input.modifiers.shift
                && input.key_pressed(egui::Key::X),
            !command
                && ((input.modifiers.alt && input.key_pressed(egui::Key::X))
                    || (!input.modifiers.alt
                        && !input.modifiers.shift
                        && input.key_pressed(egui::Key::D))),
            !command
                && !input.modifiers.alt
                && input.modifiers.shift
                && input.key_pressed(egui::Key::I),
            !command
                && !input.modifiers.alt
                && input.modifiers.shift
                && input.key_pressed(egui::Key::O),
        )
    });
    if clear_area {
        workspace.stop_subrender_preview();
        workspace.composition.clear_work_area();
        ctx.request_repaint();
    } else if go_in || go_out {
        let target_us = workspace
            .composition
            .work_area
            .as_ref()
            .and_then(|area| if go_in { area.in_us } else { area.out_us });
        if let Some(target_us) = target_us {
            workspace.stop_subrender_preview();
            super::editing_studio_rush_ui::seek(workspace, target_us as f64 / 1_000_000.0);
        }
    } else if mark_in || mark_out || select_clip {
        let playhead_us = workspace.composition.playhead_us;
        let changed = if select_clip {
            workspace.composition.mark_work_area_clip()
        } else if mark_in {
            workspace.composition.set_work_area_in(playhead_us)
        } else {
            workspace.composition.set_work_area_out(playhead_us)
        };
        if changed {
            workspace.stop_subrender_preview();
            ctx.request_repaint();
        }
    }
    if validate_candidate {
        let candidate_id = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                let clip_id = workspace.composition.selected_clip_id.as_deref()?;
                composition.audio_clips.iter().find(|clip| {
                    clip.clip_id == clip_id
                        && clip.kind == AudioClipKind::Voiceover
                        && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                            metadata.status
                                == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                        })
                })
            })
            .map(|clip| clip.clip_id.clone());
        if let Some(candidate_id) = candidate_id {
            workspace
                .composition
                .validate_voiceover_candidate(&candidate_id);
            ctx.request_repaint();
        }
    }
    if space {
        workspace.is_playing = !workspace.is_playing;
    }
    if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::B)) {
        workspace.composition.split_selected();
    }
    if delete {
        workspace.composition.remove_selected();
    }
    if undo {
        workspace.composition.undo();
    }
    if redo {
        workspace.composition.redo();
    }
    if let Some(shortcut) = clip_context_menu::pressed_clip_shortcut(ctx) {
        shortcut.apply(&mut workspace.composition);
        ctx.request_repaint();
    }
}

fn panel_with_margin(ui: &mut egui::Ui, margin: i8, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(margin))
        .show(ui, add_contents);
}

#[cfg(test)]
mod sequence_drag_tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAsset, CompositionAssetKind, CompositionTrack, TextAlignment, TextClip,
        VideoClip,
    };

    #[test]
    fn sequence_label_ellipsis_preserves_grapheme_clusters() {
        let label = "e\u{301}👩‍💻Projet";
        let (truncated, was_truncated) = ellipsize_by_grapheme(label, 2.5, |value| {
            value
                .graphemes(true)
                .map(|grapheme| if grapheme == "…" { 0.5 } else { 1.0 })
                .sum()
        });

        assert!(was_truncated);
        assert_eq!(truncated, "e\u{301}👩‍💻…");
        assert_eq!(truncated.graphemes(true).count(), 3);
    }

    fn drag_test_composition(target_locked: bool) -> Composition {
        let mut composition = Composition::blank("project", "Séquence");
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-2".into(),
                name: "Piste 2".into(),
                locked: target_locked,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-overlay".into(),
                name: "Habillage".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.assets.push(CompositionAsset {
            asset_id: "video-asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source synthetique.mp4".into(),
            path: "source synthetique.mp4".into(),
            sha256: "0".repeat(64),
            duration_us: 20_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.video_clips.extend([
            VideoClip {
                clip_id: "clip-a".into(),
                asset_id: "video-asset".into(),
                track_id: "track-1".into(),
                start_us: 1_000_000,
                source_in_us: 0,
                duration_us: 1_000_000,
            },
            VideoClip {
                clip_id: "clip-b".into(),
                asset_id: "video-asset".into(),
                track_id: "track-1".into(),
                start_us: 2_000_000,
                source_in_us: 1_000_000,
                duration_us: 1_000_000,
            },
            VideoClip {
                clip_id: "clip-free".into(),
                asset_id: "video-asset".into(),
                track_id: "track-1".into(),
                start_us: 8_000_000,
                source_in_us: 2_000_000,
                duration_us: 1_000_000,
            },
        ]);
        composition.text_clips.push(TextClip {
            clip_id: "overlay-a".into(),
            track_id: "track-overlay".into(),
            start_us: 1_200_000,
            duration_us: 500_000,
            text: "lié".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
            .create_sequence("sequence", "Séquence narrative")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-b")
            .unwrap();
        composition.link_clips("clip-a", "overlay-a").unwrap();
        composition.validate().unwrap();
        composition
    }

    fn drag_test_workspace(target_locked: bool) -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project".into();
        workspace.composition.project_id = "project".into();
        workspace
            .composition
            .set_active(drag_test_composition(target_locked), false);
        workspace
    }

    #[test]
    fn zoomed_out_time_scale_extends_the_ruler_past_composition_end() {
        let mut workspace = drag_test_workspace(false);
        workspace.timeline_zoom = super::super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 90.0));

        let scale = timeline_time_scale(rect, &workspace, 60.0);

        assert_eq!(scale.start, 0.0);
        assert!((scale.span - 600.0).abs() < 0.001);
        assert!((scale.end - 600.0).abs() < 0.001);
        assert!(scale.end > 60.0);
    }

    fn drag_test_frame(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, egui::Rect) {
        let mut timeline_rect = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            },
            |ctx| {
                handle_sequence_clip_drag_escape(ctx, workspace, editor_ui);
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.columns(2, |columns| {
                        composition_sequence_list(
                            &mut columns[0],
                            &mut workspace.composition,
                            false,
                            !editor_ui.video_ab_assembly.active,
                        );

                        let timeline_size = columns[1].available_size();
                        let (rect, background_response) = columns[1]
                            .allocate_exact_size(timeline_size, egui::Sense::click_and_drag());
                        timeline_rect = Some(rect);
                        let track_layout = workspace
                            .composition
                            .active
                            .as_ref()
                            .map(timeline_track_layout)
                            .unwrap_or_default();
                        let create_track_drop_active = track_layout.len()
                            < crate::editing_studio::MAX_COMPOSITION_TRACKS
                            && !workspace.composition.read_only()
                            && (egui::DragAndDrop::payload::<String>(ctx).is_some_and(
                                |asset_id| {
                                    workspace
                                        .composition
                                        .active
                                        .as_ref()
                                        .and_then(|composition| {
                                            composition.asset(asset_id.as_str())
                                        })
                                        .is_some()
                                },
                            ) || workspace.composition.timeline_drag_can_create_track()
                                || egui::DragAndDrop::payload::<SequenceClipDragPayload>(ctx)
                                    .is_some()
                                || timeline_narrative_clip_drag_active(
                                    ctx,
                                    workspace,
                                    workspace.composition.timeline_share_selection().enabled(),
                                    editor_ui.video_ab_assembly.active,
                                ));
                        let duration_seconds =
                            workspace
                                .composition
                                .active
                                .as_ref()
                                .map_or(12.0, |composition| {
                                    (composition.duration_us().max(12_000_000) as f64) / 1_000_000.0
                                });
                        paint_timeline(
                            &mut columns[1],
                            ctx,
                            workspace,
                            editor_ui,
                            rect,
                            &background_response,
                            duration_seconds,
                            0.0,
                            90.0,
                            &track_layout,
                            create_track_drop_active,
                            false,
                            false,
                            "test-projet",
                        );
                    });
                });
            },
        );
        let source_rect = ctx
            .data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(("sequence-drag-test-row", "clip-a")))
            })
            .expect("la ligne de clip réelle dans Séquences est dessinée");
        (
            source_rect,
            timeline_rect.expect("la timeline de test est dessinée"),
        )
    }

    fn move_pointer_to(position: egui::Pos2) -> Vec<egui::Event> {
        vec![egui::Event::PointerMoved(position)]
    }

    fn pointer_button(position: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn escape_key() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn drag_test_duration_seconds(workspace: &StudioWorkspace) -> f64 {
        workspace
            .composition
            .active
            .as_ref()
            .map_or(12.0, |composition| {
                (composition.duration_us().max(12_000_000) as f64) / 1_000_000.0
            })
    }

    fn drag_test_position(
        workspace: &StudioWorkspace,
        timeline_rect: egui::Rect,
        time_seconds: f64,
        row: usize,
    ) -> egui::Pos2 {
        let scale = timeline_time_scale(
            timeline_rect,
            workspace,
            drag_test_duration_seconds(workspace),
        );
        egui::pos2(
            scale.timeline_left + ((time_seconds - scale.start) * scale.px_per_second) as f32,
            timeline_rect.top() + (row as f32 + 0.5) * 90.0,
        )
    }

    fn drag_test_timeline_clip_rect(ctx: &egui::Context, clip_id: &str) -> egui::Rect {
        ctx.data(|data| {
            data.get_temp::<egui::Rect>(egui::Id::new((
                "sequence-drag-test-timeline-clip",
                clip_id,
            )))
        })
        .expect("le clip réel est dessiné dans la timeline")
    }

    fn drag_test_sequence_row_rect(ctx: &egui::Context, clip_id: &str) -> egui::Rect {
        ctx.data(|data| {
            data.get_temp::<egui::Rect>(egui::Id::new(("sequence-drag-test-row", clip_id)))
        })
        .expect("la ligne réelle du clip est dessinée dans Séquences")
    }

    fn drag_start_and_move(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        source_position: egui::Pos2,
        target_position: egui::Pos2,
    ) -> bool {
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            move_pointer_to(source_position),
        );
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(source_position),
                pointer_button(source_position, true),
            ],
        );
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        // A timeline clip creates its typed payload while the clip widget is
        // being painted, after the timeline's preview pass. Let the requested
        // repaint render that preview before observing or releasing the drag.
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        ctx.data(|data| {
            data.get_temp::<bool>(egui::Id::new("sequence-drag-test-invalid-preview"))
                .unwrap_or(false)
        })
    }

    fn drag_release(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        target_position: egui::Pos2,
        escape: bool,
    ) {
        if escape {
            let _ = drag_test_frame(
                ctx,
                workspace,
                editor_ui,
                screen_rect,
                vec![egui::Event::PointerMoved(target_position), escape_key()],
            );
        }
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(target_position),
                pointer_button(target_position, false),
            ],
        );
    }

    fn drag_to_target(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        source_position: egui::Pos2,
        target_position: egui::Pos2,
        escape: bool,
    ) -> bool {
        let invalid_preview = drag_start_and_move(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            source_position,
            target_position,
        );
        drag_release(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            target_position,
            escape,
        );
        invalid_preview
    }

    #[test]
    fn timeline_drag_mode_preserves_center_move_and_edge_trim() {
        let clip_rect = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(110.0, 34.0));

        assert!(matches!(
            timeline_clip_drag_mode(Some(egui::pos2(12.0, 20.0)), clip_rect, 1.0, 3.0, 0.0, 10.0,),
            TimelineDragMode::TrimStart
        ));
        assert!(matches!(
            timeline_clip_drag_mode(Some(egui::pos2(60.0, 20.0)), clip_rect, 1.0, 3.0, 0.0, 10.0,),
            TimelineDragMode::Move
        ));
        assert!(matches!(
            timeline_clip_drag_mode(
                Some(egui::pos2(108.0, 20.0)),
                clip_rect,
                1.0,
                3.0,
                0.0,
                10.0,
            ),
            TimelineDragMode::TrimEnd
        ));
    }

    #[test]
    fn timeline_drop_rank_uses_release_pointer_not_the_grab_offset() {
        let mut composition = Composition::blank("project", "Séquence");
        composition.text_clips.extend([
            crate::editing_studio::TextClip {
                clip_id: "clip-a".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 4_000_000,
                text: "A".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
            crate::editing_studio::TextClip {
                clip_id: "clip-b".into(),
                track_id: "track-1".into(),
                start_us: 4_000_000,
                duration_us: 1_000_000,
                text: "B".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
        ]);
        composition.create_sequence("sequence", "Séquence").unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-b")
            .unwrap();

        // The clip's preserved grab point would leave its center at 2.8 s,
        // before B's center at 4.5 s. The release cursor is at 4.6 s, after B.
        let plan = sequence_drop_plan(&composition, "sequence", "clip-a", 800_000, Some(4_600_000));

        assert_eq!(plan, Some((1, None)));
    }

    #[test]
    fn media_string_payload_still_inserts_a_clip_without_moving_the_sequence() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 4.8, 1);

        // Media drags keep using their String payload; sequence clips carry a
        // typed SequenceClipDragPayload and follow a separate commit path.
        egui::DragAndDrop::set_payload(&ctx, "video-asset".to_owned());
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(target_position),
                pointer_button(target_position, false),
            ],
        );

        let composition = workspace.composition.active.as_ref().unwrap();
        assert_eq!(composition.video_clips.len(), 4);
        assert_eq!(composition.sequences[0].clip_ids, ["clip-a", "clip-b"]);
        let inserted = composition
            .video_clips
            .iter()
            .find(|clip| clip.track_id == "track-2")
            .expect("le média est inséré sur la piste visée");
        assert_eq!(inserted.asset_id, "video-asset");
        assert_eq!(inserted.start_us, 4_800_000);
    }

    #[test]
    fn media_drop_on_the_creation_row_adds_a_track_and_undo_restores_the_composition() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let before = workspace.composition.active.clone().unwrap();
        let target_position =
            drag_test_position(&workspace, timeline_rect, 4.8, before.tracks.len());
        egui::DragAndDrop::set_payload(&ctx, "video-asset".to_owned());
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(target_position),
                pointer_button(target_position, false),
            ],
        );

        let after = workspace.composition.active.as_ref().unwrap().clone();
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let new_track_id = after.tracks.last().unwrap().track_id.as_str();
        let inserted = after
            .video_clips
            .iter()
            .find(|clip| clip.track_id == new_track_id)
            .expect("le média est inséré sur la piste créée");
        assert_eq!(inserted.asset_id, "video-asset");
        assert_eq!(inserted.start_us, 4_800_000);
        assert_eq!(after.sequences, before.sequences);

        workspace.composition.undo();
        let mut restored = workspace.composition.active.as_ref().unwrap().clone();
        restored.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored, before);
    }

    #[test]
    fn existing_timeline_clip_drop_on_the_creation_row_moves_to_new_track_and_undoes() {
        let mut workspace = drag_test_workspace(false);
        let linked_title = TextClip {
            clip_id: "linked-free-title".into(),
            track_id: "track-overlay".into(),
            start_us: 8_200_000,
            duration_us: 500_000,
            text: "Titre lié".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        };
        let composition = workspace.composition.active.as_mut().unwrap();
        composition.text_clips.push(linked_title);
        composition
            .link_clips("clip-free", "linked-free-title")
            .unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        // The first paint may sync the script from the existing title clips;
        // capture undo state after that setup and immediately before dragging.
        let before = workspace.composition.active.clone().unwrap();
        let source_position = drag_test_timeline_clip_rect(&ctx, "clip-free").center();
        let target_position =
            drag_test_position(&workspace, timeline_rect, 4.8, before.tracks.len());

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let drop_probe = ctx.data(|data| {
            data.get_temp::<(bool, Option<usize>, bool, bool)>(egui::Id::new(
                "timeline-new-track-drop-probe",
            ))
        });
        assert_eq!(
            drop_probe,
            Some((true, Some(before.tracks.len()), true, true)),
            "la dernière rangée doit être reconnue comme cible avant la fin du geste"
        );
        let after = workspace.composition.active.as_ref().unwrap().clone();
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let new_track_id = after.tracks.last().unwrap().track_id.as_str();
        let moved_video = after
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "clip-free")
            .unwrap();
        assert_eq!(moved_video.track_id, new_track_id);
        assert!((moved_video.start_us - 4_300_000).abs() <= 33_334);
        let moved_title = after
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "linked-free-title")
            .unwrap();
        assert_eq!(moved_title.track_id, "track-overlay");
        assert_eq!(moved_title.start_us, moved_video.start_us + 200_000);
        assert!(workspace.composition.can_undo());

        workspace.composition.undo();
        let restored = workspace.composition.active.as_ref().unwrap();
        assert_eq!(restored.tracks, before.tracks);
        assert_eq!(
            restored.clip_timing_on_track("clip-free"),
            before.clip_timing_on_track("clip-free")
        );
        assert_eq!(
            restored.clip_timing_on_track("linked-free-title"),
            before.clip_timing_on_track("linked-free-title")
        );
        assert_eq!(restored.sequences, before.sequences);
    }

    #[test]
    fn narrative_timeline_clip_drop_on_the_creation_row_preserves_sequence_and_undoes() {
        let mut workspace = drag_test_workspace(false);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = source_rect.center();
        let target_position =
            drag_test_position(&workspace, timeline_rect, 4.8, before.tracks.len());

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let after = workspace.composition.active.as_ref().unwrap().clone();
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let new_track_id = after.tracks.last().unwrap().track_id.as_str();
        assert_eq!(
            after.sequences[0].clip_ids.len(),
            before.sequences[0].clip_ids.len()
        );
        assert!(after.sequences[0].clip_ids.contains(&"clip-a".to_owned()));
        assert_eq!(
            after.clip_timing_on_track("clip-a").unwrap().2,
            new_track_id
        );
        assert_eq!(after.clip_timing_on_track("clip-b").unwrap().2, "track-1");

        workspace.composition.undo();
        let mut restored = workspace.composition.active.as_ref().unwrap().clone();
        restored.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored, before);
    }

    #[test]
    fn sequence_list_drag_commits_to_the_released_track_and_reflows_linked_clips() {
        let mut workspace = drag_test_workspace(false);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_position = drag_test_sequence_row_rect(&ctx, "clip-a").center();
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-b", "clip-a"]);
        assert_eq!(
            moved.clip_timing_on_track("clip-a").unwrap(),
            (2_000_000, 1_000_000, "track-2")
        );
        assert_eq!(moved.clip_timing_on_track("clip-b").unwrap().0, 1_000_000);
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            2_200_000
        );
        assert_eq!(
            moved.clip_timing_on_track("clip-free").unwrap().0,
            8_000_000
        );
        let moved = moved.clone();

        workspace.composition.undo();
        let mut restored = workspace.composition.active.as_ref().unwrap().clone();
        restored.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored, before);
        workspace.composition.redo();
        let mut redone = workspace.composition.active.as_ref().unwrap().clone();
        redone.updated_at_ms = moved.updated_at_ms;
        assert_eq!(redone, moved);
        assert!(workspace.composition.can_undo());
        assert!(!workspace.composition.can_redo());
        assert!(workspace.composition.can_undo());
        assert!(!workspace.composition.can_redo());
    }

    #[test]
    fn timeline_clip_drag_commits_the_same_track_and_order_change() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_position = drag_test_timeline_clip_rect(&ctx, "clip-a").center();
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-b", "clip-a"]);
        assert_eq!(
            moved.clip_timing_on_track("clip-a").unwrap(),
            (2_000_000, 1_000_000, "track-2")
        );
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            2_200_000
        );
    }

    #[test]
    fn timeline_clip_drag_preserves_its_grab_offset_when_translating_the_sequence() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let clip_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = egui::pos2(clip_rect.left() + 12.0, clip_rect.center().y);
        let target_position = drag_test_position(&workspace, timeline_rect, 5.3, 0);
        let (_, timeline_left, _, visible_start, px_per_second, _, _) = ctx
            .data(|data| {
                data.get_temp::<(egui::Rect, f32, f32, f64, f64, f32, f32)>(egui::Id::new(
                    "sequence-drag-test-timeline-geometry",
                ))
            })
            .unwrap();
        let original_start_us = workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .clip_timing_on_track("clip-a")
            .unwrap()
            .0;
        let source_pointer_time_us = timeline_pointer_time_us(
            source_position.x,
            timeline_left,
            visible_start,
            px_per_second,
        );
        let target_pointer_time_us = timeline_pointer_time_us(
            target_position.x,
            timeline_left,
            visible_start,
            px_per_second,
        );
        let expected_start_us = original_start_us
            .saturating_add(target_pointer_time_us.saturating_sub(source_pointer_time_us));
        let composition = workspace.composition.active.as_ref().unwrap();
        let frame_tolerance_us =
            ((1_000_000.0 * composition.fps_den as f64 / composition.fps_num as f64) / 2.0).ceil()
                as i64;

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-a", "clip-b"]);
        let moved_start_us = moved.clip_timing_on_track("clip-a").unwrap().0;
        assert!((moved_start_us - expected_start_us).abs() <= frame_tolerance_us);
        assert_eq!(
            moved.clip_timing_on_track("clip-b").unwrap().0,
            moved_start_us + 1_000_000
        );
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            moved_start_us + 200_000
        );
    }

    #[test]
    fn sequence_list_drop_on_locked_track_is_atomic() {
        let mut workspace = drag_test_workspace(true);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);
        let plan = sequence_drop_plan(&before, "sequence", "clip-a", 2_300_000, None).unwrap();
        assert!(!sequence_move_preview_valid(
            &before, "sequence", "clip-a", plan.0, "track-2", plan.1,
        ));

        assert!(drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
        assert!(workspace.composition.error.is_some());

        let mut timeline_workspace = drag_test_workspace(true);
        let before_timeline = timeline_workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut timeline_workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&timeline_workspace, timeline_rect, 2.8, 1);

        assert!(drag_to_target(
            &ctx,
            &mut timeline_workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));
        assert_eq!(
            timeline_workspace.composition.active.as_ref(),
            Some(&before_timeline)
        );
        assert!(timeline_workspace.composition.error.is_some());
    }

    #[test]
    fn cancelled_outside_and_ab_mode_sequence_drags_do_not_commit() {
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));

        let mut cancelled = drag_test_workspace(false);
        let before_cancelled = cancelled.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut cancelled,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&cancelled, timeline_rect, 2.8, 1);
        drag_to_target(
            &ctx,
            &mut cancelled,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            true,
        );
        assert_eq!(
            cancelled.composition.active.as_ref(),
            Some(&before_cancelled)
        );

        let mut timeline_cancelled = drag_test_workspace(false);
        let before_timeline_cancelled = timeline_cancelled.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut timeline_cancelled,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&timeline_cancelled, timeline_rect, 2.8, 1);
        drag_to_target(
            &ctx,
            &mut timeline_cancelled,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            target_position,
            true,
        );
        assert_eq!(
            timeline_cancelled.composition.active.as_ref(),
            Some(&before_timeline_cancelled)
        );

        let mut outside = drag_test_workspace(false);
        let before_outside = outside.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let _ = drag_test_frame(&ctx, &mut outside, &mut editor_ui, screen_rect, Vec::new());
        drag_to_target(
            &ctx,
            &mut outside,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            egui::pos2(24.0, 690.0),
            false,
        );
        assert_eq!(outside.composition.active.as_ref(), Some(&before_outside));

        let mut timeline_outside = drag_test_workspace(false);
        let before_timeline_outside = timeline_outside.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let _ = drag_test_frame(
            &ctx,
            &mut timeline_outside,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        drag_to_target(
            &ctx,
            &mut timeline_outside,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            egui::pos2(24.0, 690.0),
            false,
        );
        assert_eq!(
            timeline_outside.composition.active.as_ref(),
            Some(&before_timeline_outside)
        );

        let mut ab_mode = drag_test_workspace(false);
        let before_ab = ab_mode.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.video_ab_assembly.active = true;
        let (_, timeline_rect) =
            drag_test_frame(&ctx, &mut ab_mode, &mut editor_ui, screen_rect, Vec::new());
        let target_position = drag_test_position(&ab_mode, timeline_rect, 2.8, 1);
        drag_to_target(
            &ctx,
            &mut ab_mode,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        );
        assert_eq!(ab_mode.composition.active.as_ref(), Some(&before_ab));
    }

    #[test]
    fn locked_sequence_sources_cannot_start_a_list_or_timeline_drag() {
        let mut workspace = drag_test_workspace(false);
        workspace
            .composition
            .active
            .as_mut()
            .unwrap()
            .tracks
            .iter_mut()
            .find(|track| track.track_id == "track-1")
            .unwrap()
            .locked = true;
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);
        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));
        assert_eq!(workspace.composition.active.as_ref(), Some(&before));

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));
        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
    }

    #[test]
    fn a_collision_shows_an_invalid_preview_and_leaves_the_composition_unchanged() {
        let mut workspace = drag_test_workspace(false);
        workspace
            .composition
            .active
            .as_mut()
            .unwrap()
            .video_clips
            .push(VideoClip {
                clip_id: "clip-collision".into(),
                asset_id: "video-asset".into(),
                track_id: "track-2".into(),
                start_us: 2_000_000,
                source_in_us: 3_000_000,
                duration_us: 1_000_000,
            });
        workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .validate()
            .unwrap();
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);

        assert!(drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
        assert!(workspace.composition.error.is_some());
    }

    #[test]
    fn moving_the_last_member_past_the_composition_end_is_rejected_atomically() {
        let mut workspace = drag_test_workspace(false);
        let max_duration_us = crate::editing_studio::MAX_COMPOSITION_DURATION_US;
        let composition = workspace.composition.active.as_mut().unwrap();
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "clip-a")
            .unwrap()
            .start_us = max_duration_us - 2_000_000;
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "clip-b")
            .unwrap()
            .start_us = max_duration_us - 1_000_000;
        composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "overlay-a")
            .unwrap()
            .start_us = max_duration_us - 1_800_000;
        composition.validate().unwrap();
        workspace.timeline_zoom = 64.0;
        let duration_seconds = max_duration_us as f64 / 1_000_000.0;
        workspace.timeline_start_seconds =
            duration_seconds - duration_seconds / workspace.timeline_zoom as f64;
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, duration_seconds, 1);

        assert!(drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-b").center(),
            target_position,
            false,
        ));

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
        assert!(workspace.composition.error.is_some());
    }

    #[test]
    fn a_stale_sequence_id_shows_an_invalid_preview_and_cannot_commit() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_position = drag_test_sequence_row_rect(&ctx, "clip-a").center();
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);
        drag_start_and_move(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
        );
        workspace.composition.active.as_mut().unwrap().sequences[0].sequence_id =
            "sequence-remplacee".into();
        let before_release = workspace.composition.active.clone().unwrap();
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        assert!(ctx.data(|data| {
            data.get_temp::<bool>(egui::Id::new("sequence-drag-test-invalid-preview"))
                .unwrap_or(false)
        }));

        drag_release(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            target_position,
            false,
        );

        assert_eq!(workspace.composition.active.as_ref(), Some(&before_release));
        assert!(
            workspace
                .composition
                .error
                .as_deref()
                .is_some_and(|error| { error.contains("n’existe plus") })
        );
    }

    #[test]
    fn sequence_drop_snaps_to_the_playhead_when_snapping_is_enabled() {
        let mut workspace = drag_test_workspace(false);
        assert!(workspace.composition.snap_enabled());
        workspace.composition.playhead_us = 5_000_000;
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 5.4, 1);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.clip_timing_on_track("clip-a").unwrap().0, 5_000_000);
        assert_eq!(moved.clip_timing_on_track("clip-b").unwrap().0, 6_000_000);
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            5_200_000
        );
    }

    #[test]
    fn a_single_member_sequence_can_move_to_a_new_time() {
        let mut workspace = drag_test_workspace(false);
        workspace.composition.active.as_mut().unwrap().sequences[0].clip_ids =
            vec!["clip-a".into()];
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 5.3, 0);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-a"]);
        assert_eq!(moved.clip_timing_on_track("clip-a").unwrap().0, 4_800_000);
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            5_000_000
        );
    }

    #[test]
    fn dragging_a_clip_edge_trims_it_without_reordering_the_sequence() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let clip_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = egui::pos2(clip_rect.right() - 2.0, clip_rect.center().y);
        let target_position = source_position + egui::vec2(20.0, 0.0);

        drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        );

        let trimmed = workspace.composition.active.as_ref().unwrap();
        assert_eq!(trimmed.sequences[0].clip_ids, ["clip-a", "clip-b"]);
        assert_eq!(trimmed.clip_timing_on_track("clip-a").unwrap().0, 1_000_000);
        assert!(trimmed.clip_timing_on_track("clip-a").unwrap().1 > 1_000_000);
        assert_eq!(
            trimmed.clip_timing_on_track("clip-b").unwrap().0,
            1_000_000 + trimmed.clip_timing_on_track("clip-a").unwrap().1
        );
    }

    #[test]
    fn escape_cancels_a_timeline_edge_trim() {
        let mut workspace = drag_test_workspace(false);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let clip_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = egui::pos2(clip_rect.right() - 2.0, clip_rect.center().y);
        let target_position = source_position + egui::vec2(20.0, 0.0);

        drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            true,
        );

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
    }

    #[test]
    fn composition_workspace_panel_skills_tab_renders_without_panic() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.composition_panel = EditingStudioCompositionPanel::Skills;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                composition_workspace_panel(
                    ui,
                    ctx,
                    &mut workspace,
                    &mut editor_ui,
                    false,
                    false,
                    true,
                );
            });
        });
        assert_eq!(
            editor_ui.composition_panel,
            EditingStudioCompositionPanel::Skills
        );
    }

    #[test]
    fn compact_timeline_quiz_pane_routes_to_the_visible_timeline_panel() {
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.composition_panel = EditingStudioCompositionPanel::Media;
        editor_ui.timeline_composition_panel = EditingStudioCompositionPanel::Sequences;

        set_visible_composition_panel(&mut editor_ui, true, EditingStudioCompositionPanel::Template);

        assert_eq!(
            editor_ui.timeline_composition_panel,
            EditingStudioCompositionPanel::Template
        );
        assert_eq!(
            editor_ui.composition_panel,
            EditingStudioCompositionPanel::Media
        );

        set_visible_composition_panel(
            &mut editor_ui,
            false,
            EditingStudioCompositionPanel::Effects,
        );

        assert_eq!(
            editor_ui.composition_panel,
            EditingStudioCompositionPanel::Effects
        );
        assert_eq!(
            editor_ui.timeline_composition_panel,
            EditingStudioCompositionPanel::Template
        );
    }

    #[test]
    fn timeline_navigation_reserved_height_matches_zoom_state() {
        let mut workspace = drag_test_workspace(false);
        workspace.timeline_zoom = 1.0;
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 0.0),
            (false, 0.0)
        );
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 8.0),
            (false, 0.0)
        );

        workspace.timeline_zoom = 2.0;
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 0.0),
            (true, 14.0)
        );
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 8.0),
            (true, 22.0)
        );
    }

    #[test]
    fn draw_timeline_panel_reclaims_unused_bottom_space_when_zoomed_and_unzoomed() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(false);
        let mut editor_ui = EditingStudioUiState::default();
        if let Some(composition) = workspace.composition.active.as_mut() {
            for index in 4..=12 {
                composition.tracks.push(CompositionTrack {
                    track_id: format!("track-extra-{index}"),
                    name: format!("Piste {index}"),
                    locked: false,
                    visible: true,
                    muted: false,
                });
            }
        }

        let run_panel = |workspace: &mut StudioWorkspace, editor_ui: &mut EditingStudioUiState| {
            let mut panel_rect = None;
            let mut rows_viewport_rect = None;
            for _ in 0..2 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 260.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ctx, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                panel_rect = draw_timeline_panel(
                                    ui, ctx, workspace, editor_ui, 260.0, false, false, false,
                                    "Test",
                                );
                            });
                    },
                );
                rows_viewport_rect = ctx.data(|data| {
                    data.get_temp::<egui::Rect>(egui::Id::new(
                        "studio-timeline-test-rows-viewport-rect",
                    ))
                });
            }
            (
                panel_rect.expect("timeline panel rect"),
                rows_viewport_rect.expect("timeline rows viewport rect"),
            )
        };

        workspace.timeline_zoom = 1.0;
        let (unzoomed_panel_rect, unzoomed_rows_rect) = run_panel(&mut workspace, &mut editor_ui);
        assert!(
            (unzoomed_panel_rect.bottom() - 5.0 - unzoomed_rows_rect.bottom()).abs() < 0.5,
            "unzoomed rows bottom {} should reach panel bottom minus margin {}",
            unzoomed_rows_rect.bottom(),
            unzoomed_panel_rect.bottom() - 5.0
        );

        workspace.timeline_zoom = 2.0;
        let (zoomed_panel_rect, zoomed_rows_rect) = run_panel(&mut workspace, &mut editor_ui);
        assert!(
            (zoomed_panel_rect.bottom() - 5.0 - 14.0 - zoomed_rows_rect.bottom()).abs() < 0.5,
            "zoomed rows bottom {} should sit 14pt above panel bottom minus margin {}",
            zoomed_rows_rect.bottom(),
            zoomed_panel_rect.bottom() - 5.0 - 14.0
        );
        assert!(
            ((unzoomed_rows_rect.height() - zoomed_rows_rect.height()) - 14.0).abs() < 0.5,
            "unzoomed ({}) vs zoomed ({}) height delta should be 14pt",
            unzoomed_rows_rect.height(),
            zoomed_rows_rect.height()
        );
    }

    #[test]
    fn chronology_tabs_bar_stays_inside_timeline_panel_below_upper_panes() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(false);
        let second = Composition::blank(&workspace.project_id, "Chronologie 02");
        if let Some(first) = workspace.composition.active.clone() {
            workspace.composition.compositions = vec![first, second];
        }
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.view = EditingStudioView::MontageVideo;

        let mut bar_rect = None;
        let mut panel_rect = None;
        let mut rows_rect = None;
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            composition_editor_ui(
                                ui,
                                ctx,
                                &mut workspace,
                                &mut editor_ui,
                                false,
                                "Test",
                            );
                        });
                },
            );
            bar_rect = ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(
                    "studio-timeline-test-chronology-bar-rect",
                ))
            });
            panel_rect = ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new("studio-timeline-test-panel-rect"))
            });
            rows_rect = ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(
                    "studio-timeline-test-rows-viewport-rect",
                ))
            });
        }

        let bar_rect = bar_rect.expect("chronology tabs bar rect");
        let panel_rect = panel_rect.expect("timeline panel rect");
        let rows_rect = rows_rect.expect("timeline rows rect");
        assert!(
            bar_rect.top() >= panel_rect.top() + 4.0 - 0.1,
            "chronology bar top ({}) should sit inside timeline panel top ({}) clear of resize handle",
            bar_rect.top(),
            panel_rect.top()
        );
        assert!(
            bar_rect.bottom() <= rows_rect.top(),
            "chronology bar bottom ({}) should sit above timeline track rows ({})",
            bar_rect.bottom(),
            rows_rect.top()
        );
        assert!(
            panel_rect.top() > screen_rect.height() * 0.45,
            "timeline panel ({}) should sit in the lower portion below the upper Montage panes",
            panel_rect.top()
        );
    }

    #[test]
    fn import_menu_shows_two_lines_and_remains_enabled_on_locked_track() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(true);
        if let Some(composition) = workspace.composition.active.as_mut() {
            composition.tracks[0].locked = true;
            workspace.composition.selected_track_id = Some(composition.tracks[0].track_id.clone());
        }
        let mut opentoonz_action_requested = None;
        let mut vectorize_action_requested = None;
        let mut vectorize_svg_offer = None;
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 520.0));

        let mut import_button_pos = None;
        for _ in 0..2 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            "test-import-menu-list",
                            true,
                            &mut opentoonz_action_requested,
                            &mut vectorize_action_requested,
                            &mut vectorize_svg_offer,
                        );
                    });
                },
            );
            for shape in &output.shapes {
                if let egui::epaint::Shape::Text(text) = &shape.shape
                    && text.galley.text() == "+ Importer"
                {
                    import_button_pos = Some(text.pos + egui::vec2(10.0, 5.0));
                }
            }
        }
        let import_button_pos = import_button_pos.expect("+ Importer button position");

        let mut menu_texts = Vec::new();
        let mut media_item_pos = None;
        for step in 0..3 {
            let mut events = Vec::new();
            if step == 0 {
                events.push(egui::Event::PointerMoved(import_button_pos));
                events.push(egui::Event::PointerButton {
                    pos: import_button_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                });
            } else if step == 1 {
                events.push(egui::Event::PointerButton {
                    pos: import_button_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            "test-import-menu-list",
                            true,
                            &mut opentoonz_action_requested,
                            &mut vectorize_action_requested,
                            &mut vectorize_svg_offer,
                        );
                    });
                },
            );
            if step == 2 {
                for shape in &output.shapes {
                    if let egui::epaint::Shape::Text(text) = &shape.shape {
                        let label = text.galley.text().to_owned();
                        if label == "Importer des médias…" {
                            media_item_pos = Some(text.pos + egui::vec2(10.0, 5.0));
                        }
                        menu_texts.push(label);
                    }
                }
            }
        }

        assert!(
            menu_texts.iter().any(|text| text == "Importer des médias…"),
            "menu texts should include Importer des médias…, got {menu_texts:?}"
        );
        assert!(
            menu_texts
                .iter()
                .any(|text| text == "Animation OpenToonz ▸"),
            "menu texts should include Animation OpenToonz ▸, got {menu_texts:?}"
        );
        for legacy in [
            "Image fixe…",
            "Vidéo source…",
            "Voix off…",
            "Musique…",
            "Effet sonore…",
        ] {
            assert!(
                !menu_texts.iter().any(|text| text == legacy),
                "legacy menu item {legacy} should be removed"
            );
        }

        let media_item_pos = media_item_pos.expect("Importer des médias… position");
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events: vec![
                        egui::Event::PointerMoved(media_item_pos),
                        egui::Event::PointerButton {
                            pos: media_item_pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            "test-import-menu-list",
                            true,
                            &mut opentoonz_action_requested,
                            &mut vectorize_action_requested,
                            &mut vectorize_svg_offer,
                        );
                    });
                },
            );
        }
        assert!(
            workspace.composition.media_import_pending(),
            "l’import unifié doit rester actif même quand la piste sélectionnée est verrouillée"
        );
    }

    #[test]
    fn sources_du_projet_accepts_dropped_files_when_non_empty() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(true);
        assert!(
            !workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .assets
                .is_empty()
        );
        let mut opentoonz_action_requested = None;
        let mut vectorize_action_requested = None;
        let mut vectorize_svg_offer = None;
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 520.0));
        let drop_pos = egui::pos2(190.0, 260.0);

        let hover_output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                hovered_files: vec![egui::HoveredFile {
                    path: Some(std::path::PathBuf::from("C:/fixture/photo.png")),
                    ..Default::default()
                }],
                events: vec![egui::Event::PointerMoved(drop_pos)],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    composition_assets_panel_ui(
                        ui,
                        ctx,
                        &mut workspace.composition,
                        "test-non-empty-drop-list",
                        true,
                        &mut opentoonz_action_requested,
                        &mut vectorize_action_requested,
                        &mut vectorize_svg_offer,
                    );
                });
            },
        );
        let mut saw_overlay_text = false;
        for shape in &hover_output.shapes {
            if let egui::epaint::Shape::Text(text) = &shape.shape
                && text.galley.text() == "Relâcher pour importer dans les sources"
            {
                saw_overlay_text = true;
            }
        }
        assert!(
            saw_overlay_text,
            "le survol d’un fichier sur SOURCES DU PROJET déjà rempli doit afficher l’overlay de dépôt"
        );

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                dropped_files: vec![
                    egui::DroppedFile {
                        path: Some(std::path::PathBuf::from("C:/fixture/photo.png")),
                        ..Default::default()
                    },
                    egui::DroppedFile {
                        path: Some(std::path::PathBuf::from("C:/fixture/music.mp3")),
                        ..Default::default()
                    },
                ],
                events: vec![egui::Event::PointerMoved(drop_pos)],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    composition_assets_panel_ui(
                        ui,
                        ctx,
                        &mut workspace.composition,
                        "test-non-empty-drop-list",
                        true,
                        &mut opentoonz_action_requested,
                        &mut vectorize_action_requested,
                        &mut vectorize_svg_offer,
                    );
                });
            },
        );
        assert!(
            workspace.composition.media_import_pending(),
            "le dépôt sur SOURCES DU PROJET non vide doit lancer l’import"
        );
    }

    #[test]
    fn text_inspector_header_does_not_overlap_body_and_switches_tabs() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project", "Test Inspecteur");
        composition.tracks.push(CompositionTrack {
            track_id: "track-text".into(),
            name: "Texte 1".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "clip-1".into(),
                track_id: "track-text".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Votre texte".into(),
                font_size_px: 72.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: true,
                box_style: None,
            });
        workspace.composition.active = Some(composition);
        workspace.composition.selected_clip_id = Some("clip-1".into());
        let mut editor_ui = EditingStudioUiState::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 760.0));

        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    inspector_panel(ui, ctx, &mut workspace, &mut editor_ui, "Projet", true);
                });
            },
        );

        let mut textes = Vec::new();
        fn gather(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    out.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
                }
                egui::Shape::Vec(children) => {
                    for child in children {
                        gather(child, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut textes);
        }

        let tab_text = textes
            .iter()
            .find(|(text, _)| text == "Texte")
            .expect("onglet Texte visible")
            .1;
        let anim_tab = textes
            .iter()
            .find(|(text, _)| text == "Animation")
            .expect("onglet Animation visible")
            .1;
        let basique = textes
            .iter()
            .find(|(text, _)| text == "Basique")
            .expect("sous-onglet Basique visible")
            .1;
        // L'en-tête mesure 36 pt depuis le bord du panneau : le sous-onglet
        // Basique doit démarrer nettement en dessous des onglets Texte/Animation.
        assert!(
            basique.top() > tab_text.bottom() + 12.0,
            "chevauchement détecté : basique.top()={} tab_text.bottom()={}",
            basique.top(),
            tab_text.bottom()
        );
        assert!(
            !textes.iter().any(|(text, _)| text == "ANIMATION"),
            "la section images-clés ne doit pas être dupliquée sous l'onglet Texte"
        );
        let police_label = textes
            .iter()
            .find(|(text, _)| text == "Police")
            .expect("libellé Police visible")
            .1;
        let align_label = textes
            .iter()
            .find(|(text, _)| text == "Alignement")
            .expect("libellé Alignement visible")
            .1;
        let hex_label = textes
            .iter()
            .find(|(text, _)| text == "#FFFFFF")
            .expect("valeur hex visible")
            .1;
        assert!(
            (police_label.left() - align_label.left()).abs() < 1.0,
            "les libellés doivent être alignés à gauche : Police={} Alignement={}",
            police_label.left(),
            align_label.left()
        );
        assert!(
            hex_label.left() > align_label.right(),
            "la colonne des contrôles doit démarrer après le plus long libellé : hex={} align_right={}",
            hex_label.left(),
            align_label.right()
        );

        // Cliquer sur l'onglet Animation bascule réellement vers Recettes / Images-clés.
        let mut switched = Vec::new();
        for pressed in [true, false] {
            let next = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        egui::Event::PointerMoved(anim_tab.center()),
                        egui::Event::PointerButton {
                            pos: anim_tab.center(),
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        inspector_panel(ui, ctx, &mut workspace, &mut editor_ui, "Projet", true);
                    });
                },
            );
            switched.clear();
            for clipped in &next.shapes {
                gather(&clipped.shape, &mut switched);
            }
        }
        assert!(switched.iter().any(|(text, _)| text == "Recettes"));
        assert!(switched.iter().any(|(text, _)| text == "Images-clés"));
    }
}
