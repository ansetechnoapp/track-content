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

fn timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
) {
    use super::editing_studio_timeline_chassis::{
        UnifiedToolbarConfig, UnifiedToolbarEvent, draw_panel_shell, draw_unified_toolbar,
        paint_unified_playhead, paint_unified_ruler_ticks,
    };

    let width = ui.available_width();
    let rect_size = egui::vec2(width, height);
    let (rect, _) = ui.allocate_exact_size(rect_size, egui::Sense::hover());
    let compact = width < UNIFIED_HEADER_COMPACT_BREAKPOINT;
    let content_rect = draw_panel_shell(ui, ctx, workspace, rect, compact, true);
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-timeline-panel")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    panel_ui.spacing_mut().item_spacing.y = 4.0;

    let ui = &mut panel_ui;
    let header_width =
        unified_header_width(content_rect.width()).min((content_rect.width() * 0.45).max(0.0));
    let timeline_viewport_width = (ui.available_width() - header_width).max(1.0);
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
    let can_zoom = workspace.composition.active.is_some();
    let playhead_us = workspace.composition.playhead_us;
    let compact_toolbar = ui.available_width() < 1_120.0;

    let selected_passage_info = selected_passage(workspace, editor_ui).map(|passage| {
        (
            passage.start_us,
            passage.end_us,
        )
    });
    let selected_context = if let Some(passage_id) = editor_ui.text_audio_selected_passage.as_ref() {
        workspace
            .composition
            .active
            .as_ref()
            .and_then(|c| c.text_audio.passages.iter().find(|p| &p.passage_id == passage_id))
            .map(|p| {
                let snippet_length = if compact_toolbar { 16 } else { 24 };
                let snippet = p.text.chars().take(snippet_length).collect::<String>();
                format!(
                    "Passage · \"{snippet}\" ({:.2}–{:.2} s)",
                    p.start_us as f64 / 1_000_000.0,
                    p.end_us as f64 / 1_000_000.0
                )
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
                        let snippet_length = if compact_toolbar { 16 } else { 24 };
                        let snippet = clip.text.chars().take(snippet_length).collect::<String>();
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
                                    .effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                                let name = composition
                                    .asset(&clip.asset_id)
                                    .map(|asset| {
                                        let snippet_length =
                                            if compact_toolbar { 16 } else { 24 };
                                        asset.name.chars().take(snippet_length).collect::<String>()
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

    let can_split_passage = selected_passage_info
        .is_some_and(|(start, end)| playhead_us > start && playhead_us < end);
    let can_split = can_split_passage || workspace.composition.can_split_selected();
    let can_delete =
        editor_ui.text_audio_selected_passage.is_some() || workspace.composition.can_delete_selected();
    let link_pending = workspace.composition.link_pending();
    let linked_selection = workspace.composition.selected_clip_is_linked();
    let snap_enabled = workspace.composition.snap_enabled();
    let ffmpeg_executable = super::TrackContentApp::ffmpeg_executable();
    let recording = workspace.composition.recording_active();
    let microphone_enabled = workspace.composition.can_toggle_voiceover_recording()
        && (recording || ffmpeg_executable.as_ref().is_ok());
    let toolbar_config = UnifiedToolbarConfig {
        id_prefix: "text-audio-timeline",
        show_add_chronology: true,
        pointer_active: !link_pending,
        pointer_tooltip: if link_pending {
            "Revenir à Sélection et annuler la liaison en attente"
        } else {
            "Outil Sélection actif"
        },
        can_undo: workspace.composition.can_undo(),
        can_redo: workspace.composition.can_redo(),
        can_split,
        split_tooltip: if selected_passage_info.is_some() {
            "Couper le passage sélectionné en deux au curseur (S)"
        } else {
            "Couper au curseur (Ctrl+B)"
        },
        can_delete_side: workspace.composition.can_delete_selected_side(),
        delete_left_tooltip: "Supprimer à gauche du curseur sans déplacer les autres clips",
        delete_right_tooltip: "Supprimer à droite du curseur sans déplacer les autres clips",
        can_delete,
        delete_tooltip: "Supprimer le clip ou passage sélectionné (Suppr)",
        can_add_marker: workspace.composition.can_add_timeline_marker(),
        can_ripple_delete: workspace.composition.can_delete_selected(),
        snap_enabled,
        snap_tooltip: if snap_enabled {
            "Auto Snapping activé · alignement aux bords des clips et au curseur"
        } else {
            "Activer Auto Snapping · alignement aux bords des clips et au curseur"
        },
        main_track_magnet_available: workspace.composition.active.is_some(),
        main_track_magnet_enabled: workspace.composition.main_track_magnet_enabled(),
        main_track_magnet_tooltip: if workspace.composition.main_track_magnet_enabled() {
            "Aimant du montage principal activé"
        } else {
            "Activer l’aimant du montage principal"
        },
        link_enabled: workspace.composition.can_toggle_link_selected(),
        link_active: link_pending || linked_selection,
        link_tooltip: if link_pending {
            "Annuler la sélection du second clip"
        } else if linked_selection {
            "Délier le clip sélectionné"
        } else {
            "Sélectionner un clip puis choisir un second clip à lier"
        },
        mic_enabled: microphone_enabled,
        mic_capturing: workspace.composition.recording_is_capturing(),
        mic_tooltip: if recording {
            "Arrêter l’enregistrement et ajouter la voix off au curseur de départ"
        } else {
            "Enregistrer une voix off depuis le curseur de lecture"
        },
        zoom_enabled: can_zoom,
        zoom_value: timeline_zoom,
        zoom_min: TEXT_AUDIO_TIMELINE_MIN_ZOOM,
        zoom_max: max_zoom,
        can_fit: can_zoom && timeline_zoom != 1.0,
        fit_tooltip: "Ajuster toute la durée à l’écran",
        zoom_tooltip: format!("Zoom timeline · {:.1}×", timeline_zoom),
    };

    let mut clear_selection = false;
    let toolbar_events = draw_unified_toolbar(
        ui,
        workspace,
        editor_ui,
        &toolbar_config,
        |ui, _workspace, _editor_ui| {
            if let Some(context) = &selected_context {
                ui.separator();
                ui.label(egui::RichText::new(context).small().color(ACCENT()));
                if ui.small_button("✕").on_hover_text("Désélectionner").clicked() {
                    clear_selection = true;
                }
            }
        },
        |_, _, _| {},
    );
    if clear_selection {
        editor_ui.text_audio_selected_passage = None;
        workspace.composition.select_clip(None);
    }
    for event in toolbar_events {
        match event {
            UnifiedToolbarEvent::Pointer => {
                workspace.composition.cancel_pending_link();
            }
            UnifiedToolbarEvent::Undo => {
                workspace.composition.undo();
            }
            UnifiedToolbarEvent::Redo => {
                workspace.composition.redo();
            }
            UnifiedToolbarEvent::Split => {
                if can_split_passage {
                    split_selected_passage(workspace, editor_ui);
                } else {
                    workspace.composition.split_selected();
                }
            }
            UnifiedToolbarEvent::DeleteLeft => {
                workspace.composition.delete_left_of_playhead();
            }
            UnifiedToolbarEvent::DeleteRight => {
                workspace.composition.delete_right_of_playhead();
            }
            UnifiedToolbarEvent::Delete => match delete_selected_passage(workspace, editor_ui) {
                Ok(Some(())) => {}
                Ok(None) => {
                    delete_selected_timeline_clip(workspace);
                }
                Err(error) => {
                    workspace.composition.error = Some(error);
                }
            },
            UnifiedToolbarEvent::AddMarker => {
                workspace.composition.add_timeline_marker();
            }
            UnifiedToolbarEvent::RippleDelete => {
                workspace.composition.remove_selected_with_ripple(true);
            }
            UnifiedToolbarEvent::ToggleSnap => {
                let _ = workspace.composition.toggle_snap();
            }
            UnifiedToolbarEvent::ToggleMainTrackMagnet => {
                let _ = workspace.composition.toggle_main_track_magnet();
            }
            UnifiedToolbarEvent::ToggleLink => {
                workspace.composition.toggle_link_selected();
            }
            UnifiedToolbarEvent::ToggleMic => {
                workspace
                    .composition
                    .toggle_voiceover_recording(ffmpeg_executable.clone(), ctx);
            }
            UnifiedToolbarEvent::ZoomOut => {
                timeline_zoom = (timeline_zoom / 1.4).max(TEXT_AUDIO_TIMELINE_MIN_ZOOM);
            }
            UnifiedToolbarEvent::ZoomIn => {
                timeline_zoom = (timeline_zoom * 1.4).min(max_zoom);
            }
            UnifiedToolbarEvent::ZoomSet(value) => {
                timeline_zoom = value.clamp(TEXT_AUDIO_TIMELINE_MIN_ZOOM, max_zoom);
            }
            UnifiedToolbarEvent::Fit => {
                timeline_zoom = 1.0;
            }
        }
    }

    editor_ui.text_audio_timeline_zoom = Some(timeline_zoom);
    let scale =
        text_audio_timeline_scale(timeline_viewport_width, duration_seconds, timeline_zoom);
    let canvas_width = scale.canvas_width;
    let dragged_text_preset = super::editing_studio_text_panel_ui::dragged_text_preset(ctx);
    let mut rows = text_audio_timeline_rows(workspace);
    if rows.is_empty() && dragged_text_preset.is_none() && workspace.composition.active.is_some() {
        rows.push(TimelineRow {
            id: "empty-text-audio-placeholder".to_owned(),
            label: "Texte & Audio (vide)".to_owned(),
            source: TimelineRowSource::EmptyPlaceholder,
        });
    }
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
        (timeline_split_rect.height() - RULER_HEIGHT - estimated_scrollbar_height).max(0.0);
    let visible_row_count = rows.len().clamp(1, 6) as f32;
    let row_height = (row_viewport_height / visible_row_count).clamp(30.0, 50.0);
    let header_rect = egui::Rect::from_min_size(
        timeline_split_rect.min,
        egui::vec2(header_width, timeline_split_rect.height()),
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
        egui::vec2(header_width, RULER_HEIGHT),
        egui::Sense::hover(),
    );
    let header_painter = header_ui.painter_at(header_ruler_rect);
    header_painter.rect_filled(header_ruler_rect, egui::CornerRadius::ZERO, CANVAS());
    header_painter.line_segment(
        [header_ruler_rect.right_top(), header_ruler_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    header_painter.line_segment(
        [header_ruler_rect.left_bottom(), header_ruler_rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
    );
    let mut row_scroll_offset = editor_ui.text_audio_timeline_vertical_scroll;
    let active_tracks_snapshot = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.tracks.clone())
        .unwrap_or_default();
    let selected_track_id_snapshot = workspace.composition.selected_track_id.clone();
    let header_scroll = egui::ScrollArea::vertical()
        .id_salt("text-audio-timeline-track-headers")
        .max_height(row_viewport_height)
        .vertical_scroll_offset(row_scroll_offset)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false])
        .show(&mut header_ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.set_min_width(header_width);
            for row in &rows {
                let (header_row_rect, _) = ui.allocate_exact_size(
                    egui::vec2(header_width, row_height),
                    egui::Sense::hover(),
                );
                let track_match = match &row.source {
                    TimelineRowSource::Track(track_id) => active_tracks_snapshot
                        .iter()
                        .find(|track| track.track_id == *track_id)
                        .cloned(),
                    TimelineRowSource::UnassignedClip(_)
                    | TimelineRowSource::NewTextTrack
                    | TimelineRowSource::EmptyPlaceholder => None,
                };
                let is_selected = track_match.as_ref().is_some_and(|track| {
                    selected_track_id_snapshot.as_deref() == Some(track.track_id.as_str())
                });
                let row_painter = ui.painter_at(header_row_rect);
                row_painter.rect_filled(
                    header_row_rect,
                    egui::CornerRadius::ZERO,
                    if is_selected { ROW_SELECTED() } else { CANVAS() },
                );
                row_painter.line_segment(
                    [header_row_rect.left_bottom(), header_row_rect.right_bottom()],
                    egui::Stroke::new(1.0, GRID()),
                );
                row_painter.line_segment(
                    [header_row_rect.right_top(), header_row_rect.right_bottom()],
                    egui::Stroke::new(1.0, SEPARATOR()),
                );
                if let Some(track) = track_match {
                    let label_rect = egui::Rect::from_min_max(
                        egui::pos2(header_row_rect.left() + 104.0, header_row_rect.top()),
                        egui::pos2(
                            (header_row_rect.right() - 4.0).max(header_row_rect.left() + 104.0),
                            header_row_rect.bottom(),
                        ),
                    );
                    row_painter.with_clip_rect(label_rect).text(
                        egui::pos2(header_row_rect.left() + 104.0, header_row_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &row.label,
                        ui_font(ctx, TEXT_SMALL),
                        if track.visible { TEXT() } else { TEXT_MUTED() },
                    );
                    let track_resp = ui.interact(
                        label_rect,
                        egui::Id::new(("text-audio-track-select", track.track_id.as_str())),
                        egui::Sense::click(),
                    );
                    if track_resp.clicked() {
                        workspace.composition.select_track(&track.track_id);
                    }
                    let track_resp = track_resp.on_hover_text(&row.label);
                    super::editing_studio_composition_ui::track_controls::interact(
                        ui,
                        ctx,
                        workspace,
                        &track,
                        header_row_rect.left(),
                        header_row_rect.top(),
                        row_height,
                        false,
                        false,
                        &row.label,
                        Some(&track_resp),
                    );
                } else {
                    row_painter.text(
                        egui::pos2(header_row_rect.left() + 12.0, header_row_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &row.label,
                        ui_font(ctx, TEXT_SMALL),
                        TEXT_MUTED(),
                    );
                }
            }
        });
    row_scroll_offset = header_scroll.state.offset.y;
    let mut canvas_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-timeline-canvas")
            .max_rect(canvas_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let canvas_scroll = egui::ScrollArea::horizontal()
        .id_salt("text-audio-timeline-horizontal")
        .auto_shrink([false, false])
        .show(&mut canvas_ui, |ui| {
            let _viewport_width = ui.available_width();
            ui.set_min_width(canvas_width);
            let (ruler_rect, ruler_response) = ui.allocate_exact_size(
                egui::vec2(canvas_width, RULER_HEIGHT),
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
            if (ruler_response.clicked() || ruler_response.dragged())
                && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) {
                    let seconds = ((pointer.x - ruler_rect.left()).max(0.0) as f64
                        / scale.pixels_per_second)
                        .clamp(0.0, duration_seconds);
                    set_playhead(workspace, (seconds * 1_000_000.0).round() as i64);
                }
            paint_unified_ruler_ticks(
                ui,
                ctx,
                ruler_rect,
                Some(ruler_rect.bottom() + row_viewport_height),
                ruler_rect.left(),
                scale.pixels_per_second,
                0.0,
                scale.ruler_end_seconds,
                fps,
            );
            let ruler_playhead_x = super::editing_studio_composition_ui::align_playhead_x(
                ctx,
                ruler_rect.left()
                    + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                        * scale.pixels_per_second) as f32,
            );
            paint_unified_playhead(
                &ui.painter_at(ruler_rect),
                ruler_rect,
                ruler_rect.bottom(),
                ruler_playhead_x,
            );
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
                let row_selected = match &row_model.source {
                    TimelineRowSource::Track(track_id) => {
                        selected_track_id_snapshot.as_deref() == Some(track_id.as_str())
                    }
                    _ => false,
                };
                row_painter.rect_filled(
                    row,
                    egui::CornerRadius::ZERO,
                    if row_selected { ROW_SELECTED() } else { CANVAS() },
                );
                row_painter.line_segment(
                    [row.left_bottom(), row.right_bottom()],
                    egui::Stroke::new(1.0, GRID()),
                );
                        let row_locked = match &row_model.source {
                            TimelineRowSource::Track(track_id) => workspace
                                .composition
                                .active
                                .as_ref()
                                .is_some_and(|composition| composition.track_is_locked(track_id)),
                            TimelineRowSource::UnassignedClip(_)
                            | TimelineRowSource::NewTextTrack
                            | TimelineRowSource::EmptyPlaceholder => false,
                        };
                        let mut all_row_hit_rects = Vec::new();
                        if matches!(row_model.source, TimelineRowSource::EmptyPlaceholder) {
                            row_painter.text(
                                egui::pos2(row.left() + 14.0, row.center().y),
                                egui::Align2::LEFT_CENTER,
                                "Aucun clip texte ni audio sur cette chronologie",
                                ui_font(ctx, TEXT_SMALL),
                                TEXT_MUTED(),
                            );
                        }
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
                                    item.head_color,
                                );
                            } else {
                                row_painter.rect_stroke(
                                    item_rect,
                                    egui::CornerRadius::same(RADIUS_CLIP),
                                    egui::Stroke::new(1.0, SEPARATOR()),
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
                                    item.head_color,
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
                                TimelineRowSource::UnassignedClip(_)
                                | TimelineRowSource::EmptyPlaceholder => false,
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
                                        TimelineRowSource::UnassignedClip(_)
                                        | TimelineRowSource::EmptyPlaceholder => None,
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
                        if editor_ui.text_audio_timeline_drag.is_none()
                            && let Some(pointer) = ctx.input(|i| i.pointer.interact_pos())
                                && row.contains(pointer)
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

                        let x = super::editing_studio_composition_ui::align_playhead_x(
                            ctx,
                            row.left()
                                + (workspace.composition.playhead_us as f64 / 1_000_000.0
                                    * scale.pixels_per_second) as f32,
                        );
                        row_painter.line_segment(
                            [egui::pos2(x, row.top()), egui::pos2(x, row.bottom())],
                            egui::Stroke::new(1.2, PLAYHEAD_HANDLE()),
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
                                | TimelineRowSource::NewTextTrack
                                | TimelineRowSource::EmptyPlaceholder => false,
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
                                    ui.painter(),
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

                            if let Some(passage_id) = drag.passage_id.as_ref()
                                && let Some(composition) = workspace.composition.active.as_mut() {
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
                                ui.painter(),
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
}

struct TimelineItem {
    id: String,
    label: String,
    start: i64,
    end: i64,
    color: egui::Color32,
    head_color: egui::Color32,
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
    /// Ligne passive affichée lorsqu'une chronologie active ne contient ni texte ni audio.
    EmptyPlaceholder,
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
            Self::NewTextTrack | Self::EmptyPlaceholder => false,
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
        | TimelineRowSource::NewTextTrack
        | TimelineRowSource::EmptyPlaceholder => {
            for clip in &composition.text_clips {
                if !row.source.includes_clip(&clip.track_id, &clip.clip_id) {
                    continue;
                }
                items.push(TimelineItem {
                    id: clip.clip_id.clone(),
                    label: clip.text.chars().take(28).collect(),
                    start: clip.start_us,
                    end: clip.start_us + clip.duration_us,
                    color: CLIP_TEXT_BODY(),
                    head_color: CLIP_TEXT_HEAD(),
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
                    color: CLIP_AUDIO_BODY(),
                    head_color: CLIP_AUDIO_HEAD(),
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
                        | TextAudioEdit::RemoveTreatment { .. }
                        | TextAudioEdit::RemoveAnimation { .. }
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
    let Some((start_us, end_us)) = workspace.composition.active.as_ref().and_then(|active| {
        active
            .text_audio
            .passages
            .iter()
            .find(|passage| passage.passage_id == passage_id)
            .map(|passage| (passage.start_us, passage.end_us))
    }) else {
        return false;
    };
    if playhead <= start_us || playhead >= end_us {
        return false;
    }

    workspace.composition.snapshot_undo();

    let Some(composition) = workspace.composition.active.as_mut() else {
        return false;
    };
    let Ok(second_id) = crate::editing_studio::split_passage_in_composition(
        composition,
        &passage_id,
        playhead,
    ) else {
        return false;
    };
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
    let Some(updated) = workspace.composition.active.clone() else {
        return Err("Aucun montage actif pour supprimer ce passage.".into());
    };
    let Some(passage) = updated
        .text_audio
        .passages
        .iter()
        .find(|passage| passage.passage_id == passage_id)
    else {
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        return Ok(None);
    };
    if !passage_matches_selected_clip(workspace, passage) {
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        return Ok(None);
    }
    if workspace.composition.read_only() {
        return Err("Le montage est en lecture seule; le passage n’a pas été supprimé.".into());
    }

    let mut active = updated;
    crate::editing_studio::delete_passage_in_composition(&mut active, &passage_id)?;

    workspace.composition.snapshot_undo();
    workspace.composition.active = Some(active);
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
