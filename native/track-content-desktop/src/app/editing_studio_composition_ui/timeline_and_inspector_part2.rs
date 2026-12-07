fn preview_status_message<'a>(
    media_loading: bool,
    player_error: Option<&'a str>,
    motion_cache_status: Option<&'a str>,
) -> Option<(&'static str, &'a str, bool)> {
    if let Some(error) = player_error {
        let label = if error.to_ascii_lowercase().contains("audio") {
            "⚠ Erreur audio"
        } else {
            "⚠ Erreur"
        };
        return Some((label, error, true));
    }
    if media_loading {
        return Some(("Préparation…", "Préparation des médias en cours.", false));
    }
    motion_cache_status.map(|status| {
        let unavailable = status.contains("indisponible");
        (
            if unavailable {
                "⚠ Cache motion"
            } else {
                "Cache motion"
            },
            status,
            unavailable,
        )
    })
}

fn preview_status_overlay(
    ui: &mut egui::Ui,
    video_rect: egui::Rect,
    label: &str,
    message: &str,
    is_error: bool,
) {
    let font = ui_font(ui.ctx(), TEXT_SMALL);
    let text_color = if is_error { ERROR() } else { TEXT_MUTED() };
    let text_size = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_color)
        .size();
    let size = egui::vec2(
        (text_size.x + 14.0).min((video_rect.width() - 8.0).max(0.0)),
        (text_size.y + 8.0).min((video_rect.height() - 8.0).max(0.0)),
    );
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let rect = egui::Rect::from_min_size(video_rect.min + egui::vec2(4.0, 4.0), size);
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(5),
        egui::Color32::from_black_alpha(210),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        text_color,
    );
    ui.interact(
        rect,
        egui::Id::new("studio-preview-status-overlay"),
        egui::Sense::hover(),
    )
    .on_hover_text(message);
}

fn preview_header_actions(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    include_selection: bool,
    include_preview_toggle: bool,
) {
    ui.spacing_mut().item_spacing.x = 8.0;
    if include_selection && editor_ui.view == EditingStudioView::Rhythm {
        composition_selection_share_controls(ui, workspace, editor_ui, project_title);
    }
    composition_share_mode_controls(ui, ctx, workspace, editor_ui, project_title);
    if include_preview_toggle {
        let expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);
        let (icon, label) = if expanded {
            (
                crate::shell_icons::Icon::PreviewCollapse,
                "Réduire l’aperçu du montage",
            )
        } else {
            (
                crate::shell_icons::Icon::PreviewExpand,
                "Agrandir l’aperçu du montage",
            )
        };
        if crate::shell_icons::action_icon_button(
            ui,
            icon,
            true,
            label,
            label,
            egui::vec2(32.0, 28.0),
        )
        .clicked()
        {
            super::editing_studio_rush_ui::set_preview_expanded(ctx, workspace, !expanded);
        }
    }
}

fn composition_share_mode_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let composition_state = &workspace.composition;
    let player = &mut workspace.player;
    let enabled = !composition_state.project_id.is_empty() && composition_state.active.is_some();
    let availability_composition = composition_state;
    let availability_key_composition = composition_state;
    let standard_composition = composition_state;
    let continuation_composition = composition_state;
    share_mode_icon_button(
        ui,
        ctx,
        &mut editor_ui.context_share,
        enabled,
        move || {
            let mut hasher = DefaultHasher::new();
            availability_key_composition
                .timeline_share_selection()
                .targets()
                .hash(&mut hasher);
            let composition = availability_key_composition.active.as_ref();
            ContinuationAvailabilityKey {
                project_id: availability_key_composition.project_id.clone(),
                composition_id: composition
                    .map(|composition| composition.composition_id.clone())
                    .unwrap_or_default(),
                composition_revision: composition.map_or(0, |composition| composition.revision),
                edit_revision: availability_key_composition.edit_revision(),
                dirty: availability_key_composition.dirty,
                saving: availability_key_composition.saving,
                selection_fingerprint: hasher.finish(),
            }
        },
        move || {
            let snapshot = availability_composition
                .timeline_share_selection()
                .snapshot();
            continue_cuts_availability(
                snapshot.as_ref(),
                availability_composition.active.as_ref(),
                availability_composition.edit_revision(),
                availability_composition.dirty || availability_composition.saving,
            )
        },
        move || {
            let composition = standard_composition.active.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de partager cet instant.".to_owned()
            })?;
            let frame_capture = player.capture_composition_frame_png(
                composition,
                standard_composition.edit_revision(),
                standard_composition.playhead_us,
            )?;
            composition_instant_payload(
                project_title,
                composition,
                standard_composition.edit_revision(),
                standard_composition.dirty,
                standard_composition.playhead_us,
                frame_capture,
            )
        },
        move || {
            let composition = continuation_composition.active.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de continuer les découpes.".to_owned()
            })?;
            let snapshot = continuation_composition
                .timeline_share_selection()
                .snapshot();
            continue_cuts_payload(
                project_title,
                snapshot.as_ref(),
                composition,
                continuation_composition.edit_revision(),
                continuation_composition.dirty || continuation_composition.saving,
                continuation_composition.playhead_us,
            )
        },
    );
}

fn composition_selection_share_controls(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let composition = workspace.composition.active.clone();
    let selection = workspace.composition.timeline_share_selection();
    let selection_enabled = selection.enabled();
    let snapshot = selection.snapshot();
    let target_count = snapshot
        .as_ref()
        .map_or(0, |snapshot| snapshot.targets.len());
    let share_label = composition_selection_share_label(selection_enabled, target_count);
    let edit_revision = workspace.composition.edit_revision();
    let dirty = workspace.composition.dirty;
    let playhead_us = workspace.composition.playhead_us;
    let fallback_clip_id = workspace.composition.selected_clip_id.clone();
    let has_selection = snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.targets.is_empty())
        || composition.as_ref().is_some_and(|composition| {
            fallback_clip_id
                .as_deref()
                .is_some_and(|clip_id| composition.clip_exists(clip_id))
        });
    let enabled =
        !workspace.composition.project_id.is_empty() && composition.is_some() && has_selection;
    share_button(
        ui,
        &mut editor_ui.context_share,
        ShareSurface::CompositionSelection,
        enabled,
        &share_label,
        move || {
            let composition = composition.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de partager la sélection.".to_owned()
            })?;
            selection_payload(
                project_title,
                snapshot.as_ref(),
                composition,
                edit_revision,
                dirty,
                playhead_us,
                fallback_clip_id.as_deref(),
            )
        },
    );
}

fn composition_selection_share_label(selection_enabled: bool, target_count: usize) -> String {
    let pending_target_count = if selection_enabled { 0 } else { target_count };
    if pending_target_count > 0 {
        format!("Partager cette sélection · {pending_target_count}")
    } else {
        "Partager cette sélection".to_owned()
    }
}

pub(super) fn transport_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    control_width: f32,
    show_panel_menu: bool,
    compact_controls: bool,
    panel_menu_size: egui::Vec2,
) -> egui::Rect {
    let duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.duration_us());
    let duration_seconds = duration_us as f64 / 1_000_000.0;
    let duration_label = format_timestamp(duration_seconds);
    let button_size = if compact_controls {
        egui::vec2(26.0, 28.0)
    } else {
        egui::vec2(36.0, 28.0)
    };
    let fullscreen_size = preview_fullscreen_button_size(compact_controls);
    let item_spacing = transport_control_gap(compact_controls);
    let complete_time_label = format!("{duration_label} / {duration_label}");
    let complete_time_label_width = ui
        .painter()
        .layout_no_wrap(
            complete_time_label.clone(),
            ui.style().text_styles[&egui::TextStyle::Small].clone(),
            TEXT(),
        )
        .size()
        .x;
    let frame_step_width = if compact_controls {
        0.0
    } else {
        button_size.x * 0.7
    };
    let center_controls_width = button_size.x * 2.0
        + frame_step_width * 2.0
        + item_spacing * if compact_controls { 1.0 } else { 3.0 };
    let play_center_offset = if compact_controls {
        button_size.x * 0.5
    } else {
        frame_step_width + item_spacing + button_size.x * 0.5
    };
    let right_buttons_width = fullscreen_size.x
        + if show_panel_menu {
            panel_menu_size.x
        } else {
            0.0
        }
        + item_spacing * if show_panel_menu { 3.0 } else { 2.0 };
    let show_total_duration = !compact_controls
        || control_width
            >= complete_time_label_width
                + 12.0
                + center_controls_width
                + right_buttons_width
                + 48.0
                + item_spacing * 2.0;
    let reserved_time_label = if show_total_duration {
        complete_time_label
    } else {
        duration_label.clone()
    };
    let time_label_width = ui
        .painter()
        .layout_no_wrap(
            reserved_time_label,
            ui.style().text_styles[&egui::TextStyle::Small].clone(),
            TEXT(),
        )
        .size()
        .x
        + 12.0;
    let center_start =
        (control_width * 0.5 - play_center_offset).max(time_label_width + item_spacing);
    let seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let transport_response = ui.allocate_ui_with_layout(
        egui::vec2(control_width, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(control_width);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                egui::vec2(time_label_width, 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |label_ui| {
                    label_ui.spacing_mut().item_spacing.x = 0.0;
                    if show_total_duration {
                        label_ui.label(
                            egui::RichText::new(format!("{} / ", format_timestamp(seconds)))
                                .small()
                                .color(ACCENT()),
                        );
                        label_ui.label(egui::RichText::new(&duration_label).small().color(TEXT()));
                    } else {
                        label_ui.label(
                            egui::RichText::new(format_timestamp(seconds))
                                .small()
                                .color(ACCENT()),
                        );
                    }
                },
            );
            ui.add_space((center_start - time_label_width).max(0.0));
            ui.allocate_ui_with_layout(
                egui::vec2(center_controls_width, 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |controls| {
                    controls.spacing_mut().item_spacing.x = item_spacing;
                    let frame_dur = workspace
                        .composition
                        .active
                        .as_ref()
                        .map_or(1.0 / 30.0, |c| {
                            if c.fps_den > 0 {
                                c.fps_den as f64 / c.fps_num.max(1) as f64
                            } else {
                                1.0 / 30.0
                            }
                        });
                    if !compact_controls {
                        let prev_resp = controls
                            .add_sized(
                                egui::vec2(button_size.x * 0.7, button_size.y),
                                egui::Button::new("⏮"),
                            )
                            .on_hover_text("Image précédente");
                        if prev_resp.clicked() {
                            let new_time = (workspace.composition.playhead_us as f64 / 1_000_000.0
                                - frame_dur)
                                .max(0.0);
                            workspace
                                .composition
                                .set_playhead_us((new_time * 1_000_000.0).round() as i64);
                            workspace.current_time_seconds = new_time;
                            let _ = workspace.player.command("seek", Some(new_time));
                        }
                    }
                    let play_label = if workspace.is_playing {
                        "Mettre en pause"
                    } else {
                        "Lire"
                    };
                    let play_response = controls
                        .add_sized(
                            button_size,
                            egui::Button::new(if workspace.is_playing { "⏸" } else { "▶" }),
                        )
                        .on_hover_text(play_label);
                    play_response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, play_label)
                    });
                    if play_response.clicked() {
                        workspace.is_playing = !workspace.is_playing;
                    }
                    if !compact_controls {
                        let next_resp = controls
                            .add_sized(
                                egui::vec2(button_size.x * 0.7, button_size.y),
                                egui::Button::new("⏭"),
                            )
                            .on_hover_text("Image suivante");
                        if next_resp.clicked() {
                            let new_time = (workspace.composition.playhead_us as f64 / 1_000_000.0
                                + frame_dur)
                                .min(duration_seconds);
                            workspace
                                .composition
                                .set_playhead_us((new_time * 1_000_000.0).round() as i64);
                            workspace.current_time_seconds = new_time;
                            let _ = workspace.player.command("seek", Some(new_time));
                        }
                    }
                    let stop_response = controls
                        .add_sized(button_size, egui::Button::new("⏹"))
                        .on_hover_text("Arrêter et revenir au début");
                    stop_response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            "Arrêter et revenir au début",
                        )
                    });
                    if stop_response.clicked() {
                        let _ = workspace.player.command("stop", None);
                        workspace.is_playing = false;
                        workspace.composition.set_playhead_us(0);
                        workspace.current_time_seconds = 0.0;
                    }
                },
            );
        },
    );
    if workspace.is_playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    
    transport_response.response.rect
}

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    composition_layers: bool,
) {
    let selected = workspace.composition.selected_clip_id.clone();
    let clip_kind = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected.as_deref().and_then(|selected| {
                if composition.template_instances.iter().any(|instance| {
                    instance.category == "quiz"
                        && instance
                            .member_clip_ids
                            .iter()
                            .any(|member| member == selected)
                }) {
                    Some(InspectorKind::TemplateQuiz)
                } else if composition.template_instances.iter().any(|instance| {
                    instance.category != "quiz"
                        && instance
                            .member_clip_ids
                            .iter()
                            .any(|member| member == selected)
                        && (instance.is_collapsed
                            || !composition
                                .text_clips
                                .iter()
                                .any(|clip| clip.clip_id == selected))
                }) {
                    Some(InspectorKind::TemplateMotion)
                } else if composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Text)
                } else if composition
                    .graphic_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Graphic)
                } else if composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Audio)
                } else if composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Video)
                } else if composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Image)
                } else if composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Quiz)
                } else if composition
                    .image_sequencers
                    .iter()
                    .any(|instance| instance.instance_id == selected)
                {
                    Some(InspectorKind::Sequencer)
                } else {
                    None
                }
            })
        });
    let share_composition = workspace.composition.active.clone();
    let share_snapshot = workspace.composition.timeline_share_selection().snapshot();
    let share_edit_revision = workspace.composition.edit_revision();
    let share_dirty = workspace.composition.dirty;
    let share_playhead_us = workspace.composition.playhead_us;
    let share_label = composition_selection_share_label(
        workspace.composition.timeline_share_selection().enabled(),
        share_snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.targets.len()),
    );
    let fallback_clip_id = selected.clone();
    let has_selection = share_snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.targets.is_empty())
        || share_composition.as_ref().is_some_and(|composition| {
            fallback_clip_id
                .as_deref()
                .is_some_and(|clip_id| composition.clip_exists(clip_id))
        });
    let share_enabled = !workspace.composition.project_id.is_empty()
        && share_composition.is_some()
        && has_selection;
    let is_empty_selection =
        selected.is_none() && workspace.composition.selected_clip_ids.is_empty();
    panel_with_margin(ui, 0, |ui| {
        // ── En-tête : onglet flush "Détails" si aucun clip sélectionné, ou titre/actions ──
        let header_width = ui.available_width();
        // La barre d'onglets doit réserver sa hauteur réelle : peindre via
        // `painter()` sans allouer de widget laisse le curseur vertical en
        // place et le contenu défilant mord sur le soulignement cyan.
        let (header_rect, _) =
            ui.allocate_exact_size(egui::vec2(header_width, 36.0), egui::Sense::hover());
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(header_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |header| {
                let rect = header.max_rect();
                header
                    .painter()
                    .rect_filled(rect, egui::CornerRadius::ZERO, PANEL_HEADER());
                header.painter().line_segment(
                    [rect.left_bottom(), rect.right_bottom()],
                    egui::Stroke::new(1.0, SEPARATOR()),
                );
                if is_empty_selection {
                    let tab_label = "Détails";
                    let galley = header.painter().layout_no_wrap(
                        tab_label.to_owned(),
                        ui_font(header.ctx(), TEXT_SMALL + 1.0),
                        TEXT(),
                    );
                    let tab_x = rect.left() + 14.0;
                    let tab_y = rect.center().y - galley.size().y * 0.5;
                    header
                        .painter()
                        .galley(egui::pos2(tab_x, tab_y), galley.clone(), TEXT());
                    header.painter().line_segment(
                        [
                            egui::pos2(tab_x, rect.bottom() - 1.0),
                            egui::pos2(tab_x + galley.size().x, rect.bottom() - 1.0),
                        ],
                        egui::Stroke::new(2.0, ACCENT()),
                    );
                } else {
                    let domain_tabs: &[&str] = match clip_kind {
                        Some(InspectorKind::Video) => &["Vidéo", "Audio", "Vitesse", "Animation"],
                        Some(InspectorKind::Audio) => &["Audio", "Vitesse"],
                        Some(InspectorKind::Text) => &["Texte", "Animation"],
                        Some(InspectorKind::Graphic) => &["Graphisme"],
                        Some(InspectorKind::Image) => &["Image", "Animation"],
                        Some(InspectorKind::TemplateMotion) => &["Gabarit", "Animation"],
                        Some(InspectorKind::Quiz | InspectorKind::TemplateQuiz) => {
                            &["Quiz", "Animation"]
                        }
                        _ => &["Inspecteur"],
                    };
                    let tab_id = egui::Id::new("studio-inspector-domain-tab");
                    let mut current_tab = header.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
                    if current_tab >= domain_tabs.len() {
                        current_tab = 0;
                    }
                    let mut tab_x = rect.left() + 14.0;
                    for (idx, tab_label) in domain_tabs.iter().enumerate() {
                        let is_active = idx == current_tab;
                        let galley = header.painter().layout_no_wrap(
                            (*tab_label).to_owned(),
                            ui_font(header.ctx(), TEXT_SMALL + 1.0),
                            if is_active { TEXT() } else { TEXT_MUTED() },
                        );
                        let tab_rect = egui::Rect::from_min_size(
                            egui::pos2(tab_x, rect.top()),
                            egui::vec2(galley.size().x, rect.height()),
                        );
                        let interact_resp = header.interact(
                            tab_rect.expand2(egui::vec2(6.0, 0.0)),
                            tab_id.with(idx),
                            egui::Sense::click(),
                        );
                        let label_color = if is_active {
                            TEXT()
                        } else if interact_resp.hovered() {
                            TEXT_ICON()
                        } else {
                            TEXT_MUTED()
                        };
                        header.painter().galley(
                            egui::pos2(tab_x, rect.center().y - galley.size().y * 0.5),
                            galley.clone(),
                            label_color,
                        );
                        if is_active {
                            header.painter().line_segment(
                                [
                                    egui::pos2(tab_x, rect.bottom() - 1.0),
                                    egui::pos2(tab_x + galley.size().x, rect.bottom() - 1.0),
                                ],
                                egui::Stroke::new(2.0, ACCENT()),
                            );
                        }
                        if interact_resp.clicked() {
                            header.data_mut(|d| d.insert_temp(tab_id, idx));
                        }
                        tab_x += galley.size().x + 20.0;
                    }
                }
                if editor_ui.view == EditingStudioView::Rhythm {
                    header.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        share_button(
                            ui,
                            &mut editor_ui.context_share,
                            ShareSurface::CompositionSelection,
                            share_enabled,
                            &share_label,
                            move || {
                                let composition = share_composition.as_ref().ok_or_else(|| {
                                    "Aucun montage actif ne permet de partager la sélection."
                                        .to_owned()
                                })?;
                                selection_payload(
                                    project_title,
                                    share_snapshot.as_ref(),
                                    composition,
                                    share_edit_revision,
                                    share_dirty,
                                    share_playhead_us,
                                    fallback_clip_id.as_deref(),
                                )
                            },
                        );
                    });
                }
            },
        );
        ui.add_space(6.0);
        // ── Feedback compact sous le header ─────────────────────────────────
        editor_ui
            .context_share
            .card_feedback_ui(ui, ctx, &ShareSurface::CompositionSelection);
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("studio-composition-inspector")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 0))
                    .show(ui, |ui| {
                let mut text_inspector_shown = false;
                let candidate_clip = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        selected.as_deref().and_then(|clip_id| {
                            composition.audio_clips.iter().find(|clip| {
                                clip.clip_id == clip_id
                                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                                        metadata.status
                                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                                    })
                            })
                        })
                    })
                    .cloned();
                if !editor_ui.broll_assembly.active
                    && let Some(candidate_clip) = candidate_clip.as_ref()
                {
                    super::editing_studio_audio_ui::voiceover_candidate_actions(
                        ui,
                        workspace,
                        editor_ui,
                        candidate_clip,
                    );
                }
                if !editor_ui.broll_assembly.active
                    && editor_ui.view == EditingStudioView::MontageVideo
                    && matches!(clip_kind, Some(InspectorKind::Video | InspectorKind::Image))
                {
                    composition_clip_effects_inspector(ui, workspace);
                }
                if !editor_ui.broll_assembly.active
                    && editor_ui.view == EditingStudioView::MontageVideo
                {
                    composition_clip_variations_inspector(ui, workspace);
                }
                if editor_ui.broll_assembly.active
                    && editor_ui.view == EditingStudioView::Rhythm
                {
                    super::editing_studio_broll_ui::draw_inspector_panel(
                        ui,
                        &workspace.composition,
                        &mut editor_ui.broll_assembly,
                    );
                } else if editor_ui.video_ab_assembly.active
                    && editor_ui.view == EditingStudioView::Rhythm
                {
                    super::editing_studio_ab_ui::draw_inspector_panel(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                    );
                } else {
                    let show_pause_panel = matches!(
                        editor_ui.view,
                        EditingStudioView::Timeline | EditingStudioView::MontageVideo
                    );
                    if show_pause_panel
                        && matches!(
                            clip_kind,
                            Some(InspectorKind::Audio | InspectorKind::Video)
                        )
                    {
                        super::editing_studio_pause_ui::pause_review_panel(ui, workspace);
                    }
                    if workspace.composition.selected_clip_ids.len() > 1
                        && !matches!(
                            clip_kind,
                            Some(InspectorKind::TemplateQuiz | InspectorKind::TemplateMotion)
                        )
                    {
                        let selected_ids: Vec<String> = workspace
                            .composition
                            .selected_clip_ids
                            .iter()
                            .cloned()
                            .collect();
                        let all_text =
                            workspace
                                .composition
                                .active
                                .as_ref()
                                .is_some_and(|composition| {
                                    selected_ids.iter().all(|id| {
                                        composition.text_clips.iter().any(|c| &c.clip_id == id)
                                    })
                                });
                        if all_text {
                            let active_domain_tab = ui
                                .data(|d| {
                                    d.get_temp::<usize>(egui::Id::new(
                                        "studio-inspector-domain-tab",
                                    ))
                                })
                                .unwrap_or(0);
                            text_inspector::show_multi(
                                ui,
                                workspace,
                                &selected_ids,
                                active_domain_tab,
                            );
                            text_inspector_shown = true;
                        } else {
                            edit_selected_multi_summary(ui, workspace, &selected_ids);
                        }
                        super::editing_studio_recap_ui::recap_selection_button(
                            ui,
                            &workspace.composition,
                            &mut editor_ui.recap,
                            selected_ids.len(),
                        );
                    } else {
                        match clip_kind {
                            Some(InspectorKind::Text) => {
                                let active_domain_tab = ui
                                    .data(|d| {
                                        d.get_temp::<usize>(egui::Id::new(
                                            "studio-inspector-domain-tab",
                                        ))
                                    })
                                    .unwrap_or(0);
                                text_inspector::show_single(
                                    ui,
                                    ctx,
                                    workspace,
                                    active_domain_tab,
                                );
                                text_inspector_shown = true;
                            }
                            Some(InspectorKind::Audio) => edit_selected_audio(ui, ctx, workspace),
                            Some(InspectorKind::Video) => {
                                if let Some(clip_id) = selected.as_deref() {
                                    super::editing_studio_recap_ui::recap_recipe_inspector(
                                        ui,
                                        &workspace.composition,
                                        &mut editor_ui.recap,
                                        clip_id,
                                    );
                                }
                                let active_domain_tab = ui.data(|d| d.get_temp::<usize>(egui::Id::new("studio-inspector-domain-tab"))).unwrap_or(0);
                                super::editing_studio_rush_ui::video_inspector(
                                    ui,
                                    workspace,
                                    !composition_layers
                                        && editor_ui.view == EditingStudioView::MontageVideo,
                                    show_pause_panel,
                                    active_domain_tab,
                                )
                            }
                            Some(InspectorKind::Image) => edit_selected_image(ui, ctx, workspace),
                            Some(InspectorKind::Graphic) => graphic_inspector::show(ui, workspace),
                            Some(InspectorKind::Quiz) => {
                                super::editing_studio_quiz_ui::quiz_clip_inspector(ui, workspace)
                            }
                            Some(InspectorKind::Sequencer) => {
                                super::editing_studio_sequencer_ui::sequencer_inspector(ui, workspace)
                            }
                            Some(InspectorKind::TemplateQuiz | InspectorKind::TemplateMotion) => {
                                let show_native_layer = super::editing_studio_template_ui::
                                    motion_template_inspector(ui, ctx, workspace, editor_ui);
                                if show_native_layer {
                                    let native_kind = selected.as_deref().and_then(|selected| {
                                        workspace.composition.active.as_ref().and_then(
                                            |composition| {
                                                if composition
                                                    .text_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Text)
                                                } else if composition.graphic_clips.iter().any(|clip| clip.clip_id == selected) {
                                                    Some(InspectorKind::Graphic)
                                                } else if composition
                                                    .image_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Image)
                                                } else if composition
                                                    .audio_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Audio)
                                                } else if composition
                                                    .video_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Video)
                                                } else {
                                                    None
                                                }
                                            },
                                        )
                                    });
                                    ui.add_space(8.0);
                                    ui.separator();
                                    match native_kind {
                                        Some(InspectorKind::Text) => {
                                            let active_domain_tab = ui
                                                .data(|d| {
                                                    d.get_temp::<usize>(egui::Id::new(
                                                        "studio-inspector-domain-tab",
                                                    ))
                                                })
                                                .unwrap_or(0);
                                            text_inspector::show_single(
                                                ui,
                                                ctx,
                                                workspace,
                                                active_domain_tab,
                                            );
                                            text_inspector_shown = true;
                                        }
                                        Some(InspectorKind::Image) => {
                                            edit_selected_image(ui, ctx, workspace)
                                        }
                                        Some(InspectorKind::Graphic) => graphic_inspector::show(ui, workspace),
                                        Some(InspectorKind::Audio) => {
                                            edit_selected_audio(ui, ctx, workspace)
                                        }
                                        Some(InspectorKind::Video) => {
                                            if let Some(clip_id) = selected.as_deref() {
                                                super::editing_studio_recap_ui::recap_recipe_inspector(
                                                    ui,
                                                    &workspace.composition,
                                                    &mut editor_ui.recap,
                                                    clip_id,
                                                );
                                            }
                                            let active_domain_tab = ui.data(|d| d.get_temp::<usize>(egui::Id::new("studio-inspector-domain-tab"))).unwrap_or(0);
                                            super::editing_studio_rush_ui::video_inspector(
                                                ui,
                                                workspace,
                                                false,
                                                false,
                                                active_domain_tab,
                                            )
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            None => {
                                flat_ui::project_details(
                                    ui,
                                    &mut workspace.composition,
                                    project_title,
                                );
                            }
                        }
                    }
                }
                if composition_layers && !text_inspector_shown {
                    if let Some(clip_id) = selected.as_deref() {
                        let pruned =
                            workspace
                                .composition
                                .active
                                .as_mut()
                                .is_some_and(|composition| {
                                    let before = composition.keyframes.clone();
                                    prune_keyframes_for_clip(composition, clip_id);
                                    composition.keyframes != before
                                });
                        if pruned {
                            workspace.composition.mark_changed();
                        }
                    }
                    animation::inspector_controls(ui, ctx, workspace);
                }
                });
            });
    });
}

fn read_os_file_drop_input(
    ctx: &egui::Context,
) -> (Option<egui::Pos2>, bool, Vec<std::path::PathBuf>) {
    ctx.input(|input| {
        (
            input
                .pointer
                .interact_pos()
                .or_else(|| input.pointer.hover_pos()),
            !input.raw.hovered_files.is_empty(),
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect::<Vec<_>>(),
        )
    })
}

fn paint_media_drop_overlay(ui: &mut egui::Ui, drop_zone_rect: egui::Rect) {
    if !drop_zone_rect.is_positive() {
        return;
    }
    let painter = ui.painter_at(drop_zone_rect);
    painter.rect_filled(
        drop_zone_rect,
        egui::CornerRadius::same(8),
        alpha(STATUS_ACCENT_BG(), 130),
    );
    painter.rect_stroke(
        drop_zone_rect.shrink(1.0),
        egui::CornerRadius::same(8),
        egui::Stroke::new(2.0, ACCENT_HOVER()),
        egui::StrokeKind::Inside,
    );
    let label = "Relâcher pour importer dans les sources";
    let galley = painter.layout_no_wrap(label.to_owned(), bold_font(ui.ctx(), TEXT_SMALL), TEXT());
    let pill_size = galley.size() + egui::vec2(20.0, 12.0);
    let pill_rect = egui::Rect::from_center_size(drop_zone_rect.center(), pill_size);
    painter.rect_filled(pill_rect, egui::CornerRadius::same(6), PANEL_RAISED());
    painter.rect_stroke(
        pill_rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, ACCENT()),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill_rect.center() - galley.size() * 0.5, galley, TEXT());
}

fn empty_media_import_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    drop_hovered: bool,
) {
    let size = egui::vec2(ui.available_width().max(1.0), 224.0);
    let can_import = !editor.read_only()
        && !editor.loading
        && !editor.load_failed
        && editor.active.is_some()
        && !editor.media_import_pending();
    let sense = if can_import {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(8), PANEL_RAISED());
    painter.rect_stroke(
        rect.shrink(0.5),
        egui::CornerRadius::same(8),
        egui::Stroke::new(
            if drop_hovered { 2.0 } else { 1.0 },
            if drop_hovered {
                ACCENT_HOVER()
            } else {
                SEPARATOR()
            },
        ),
        egui::StrokeKind::Inside,
    );
    let center_x = rect.center().x;
    let plus_center = egui::pos2(center_x, rect.top() + 49.0);
    painter.circle_filled(plus_center, 18.0, STATUS_ACCENT_BG());
    painter.circle_stroke(plus_center, 18.0, egui::Stroke::new(1.0, ACCENT()));
    painter.line_segment(
        [
            plus_center - egui::vec2(6.0, 0.0),
            plus_center + egui::vec2(6.0, 0.0),
        ],
        egui::Stroke::new(2.0, ACCENT()),
    );
    painter.line_segment(
        [
            plus_center - egui::vec2(0.0, 6.0),
            plus_center + egui::vec2(0.0, 6.0),
        ],
        egui::Stroke::new(2.0, ACCENT()),
    );
    let primary = painter.layout_no_wrap(
        "+ Importer".to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL + 1.0),
        if can_import { TEXT() } else { TEXT_MUTED() },
    );
    painter.galley(
        egui::pos2(center_x - primary.size().x * 0.5, rect.top() + 86.0),
        primary,
        if can_import { TEXT() } else { TEXT_MUTED() },
    );
    let support = painter.layout_no_wrap(
        "Prend en charge : vidéos, audios, photos".to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL),
        TEXT_MUTED(),
    );
    painter.galley(
        egui::pos2(center_x - support.size().x * 0.5, rect.top() + 119.0),
        support.clone(),
        TEXT_MUTED(),
    );
    let drop_label = if drop_hovered {
        "Relâcher pour importer"
    } else {
        "ou glisser-déposer des fichiers ici"
    };
    let drop_galley = painter.layout_no_wrap(
        drop_label.to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL - 0.5),
        if drop_hovered { ACCENT() } else { TEXT_MUTED() },
    );
    painter.galley(
        egui::pos2(center_x - drop_galley.size().x * 0.5, rect.top() + 143.0),
        drop_galley.clone(),
        if drop_hovered { ACCENT() } else { TEXT_MUTED() },
    );
    if can_import && response.clicked() {
        editor.request_media_import(ctx);
    }
    response.on_hover_text(
        "Clique pour choisir des médias ou glisse-dépose des fichiers pris en charge.",
    );
}

fn media_import_drop_hovered(can_import: bool, hovered_files: bool, pointer_in_card: bool) -> bool {
    can_import && hovered_files && pointer_in_card
}

#[cfg(test)]
mod media_import_drop_feedback_tests {
    use super::media_import_drop_hovered;

    #[test]
    fn blocked_import_never_shows_the_release_to_import_feedback() {
        assert!(!media_import_drop_hovered(false, true, true));
        assert!(!media_import_drop_hovered(true, true, false));
        assert!(media_import_drop_hovered(true, true, true));
    }
}

fn composition_import_menu(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    reference_layout: bool,
    opentoonz_action_requested: &mut Option<String>,
) {
    let can_import_media = !editor.read_only()
        && !editor.loading
        && !editor.load_failed
        && editor.active.is_some()
        && !editor.media_import_pending();
    let menu_contents = |ui: &mut egui::Ui| {
        let import_response = ui
            .add_enabled(can_import_media, egui::Button::new("Importer des médias…"))
            .on_hover_text("Sélectionner des vidéos, images ou fichiers audio.")
            .on_disabled_hover_text(
                "Attends qu’un montage modifiable soit prêt pour importer un média.",
            );
        if import_response.clicked() {
            editor.request_media_import(ctx);
            ui.close();
        }
        ui.separator();
        ui.menu_button("Animation OpenToonz ▸", |ui| {
            let can_prepare = !editor.read_only()
                && !editor.loading
                && !editor.load_failed
                && !editor.media_import_pending()
                && !editor.project_id.trim().is_empty();
            if ui
                .add_enabled(can_prepare, egui::Button::new("Précontrôler la scène…"))
                .on_hover_text(
                    "Ouvre Scripts agents sur le précontrôle de la scène OpenToonz active.",
                )
                .on_disabled_hover_text("Attends la fin des imports et vérifications en cours.")
                .clicked()
            {
                *opentoonz_action_requested = Some("opentoonz.preflight".to_owned());
                ui.close();
            }
            if ui
                .add_enabled(
                    can_prepare,
                    egui::Button::new("Rendre la scène (VP9 alpha)…"),
                )
                .on_hover_text(
                    "Lance depuis Scripts agents le rendu contrôlé du WebM avec canal alpha.",
                )
                .on_disabled_hover_text("Attends la fin des imports et vérifications en cours.")
                .clicked()
            {
                *opentoonz_action_requested = Some("opentoonz.render".to_owned());
                ui.close();
            }
            let can_import = can_prepare && editor.active.is_some();
            if ui
                .add_enabled(can_import, egui::Button::new("Importer le rendu WebM…"))
                .on_hover_text("Ajoute le WebM produit sur une nouvelle piste au-dessus du décor.")
                .on_disabled_hover_text(if editor.active.is_none() {
                    "Ouvre ou crée d’abord un montage dans le projet actif."
                } else {
                    "Attends la fin des imports et vérifications en cours."
                })
                .clicked()
            {
                editor.request_opentoonz_animation_import(ctx);
                ui.close();
            }
        });
    };
    if reference_layout {
        let response = egui::containers::menu::MenuButton::from_button(
            egui::Button::new("+ Importer").min_size(egui::vec2(109.0, 30.0)),
        )
        .ui(ui, menu_contents)
        .0;
        let center = egui::pos2(response.rect.right() - 13.0, response.rect.center().y);
        let painter = ui.painter();
        let stroke = egui::Stroke::new(1.2, TEXT_MUTED());
        painter.line_segment([center + egui::vec2(-3.0, -1.0), center], stroke);
        painter.line_segment([center, center + egui::vec2(3.0, -1.0)], stroke);
    } else {
        ui.menu_button("＋ Importer", menu_contents);
    }
}

#[derive(Clone, Copy)]
enum InspectorKind {
    Text,
    Graphic,
    Audio,
    Video,
    Image,
    Quiz,
    TemplateQuiz,
    TemplateMotion,
    Sequencer,
}

fn edit_selected_multi_summary(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    selected_ids: &[String],
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let mut text_count = 0;
    let mut graphic_count = 0;
    let mut video_count = 0;
    let mut image_count = 0;
    let mut audio_count = 0;
    for id in selected_ids {
        if composition.text_clips.iter().any(|c| &c.clip_id == id) {
            text_count += 1;
        } else if composition.graphic_clips.iter().any(|c| &c.clip_id == id) {
            graphic_count += 1;
        } else if composition.video_clips.iter().any(|c| &c.clip_id == id) {
            video_count += 1;
        } else if composition.image_clips.iter().any(|c| &c.clip_id == id) {
            image_count += 1;
        } else if composition.audio_clips.iter().any(|c| &c.clip_id == id) {
            audio_count += 1;
        }
    }
    ui.label(
        egui::RichText::new(format!(
            "SÉLECTION MULTIPLE ({} ÉLÉMENTS)",
            selected_ids.len()
        ))
        .small()
        .strong(),
    );
    ui.add_space(8.0);
    ui.label("Éléments inclus :");
    if text_count > 0 {
        ui.label(format!("• {text_count} clip(s) texte"));
    }
    if graphic_count > 0 {
        ui.label(format!("• {graphic_count} composant(s) graphique(s)"));
    }
    if video_count > 0 {
        ui.label(format!("• {video_count} clip(s) vidéo"));
    }
    if image_count > 0 {
        ui.label(format!("• {image_count} clip(s) image"));
    }
    if audio_count > 0 {
        ui.label(format!("• {audio_count} clip(s) audio"));
    }
    ui.add_space(12.0);
    let delete_btn = egui::Button::new(
        egui::RichText::new(format!(
            "Supprimer les {} éléments sélectionnés",
            selected_ids.len()
        ))
        .color(ERROR()),
    );
    if ui.add(delete_btn).clicked() {
        workspace.composition.remove_selected();
    }
}

fn edit_selected_image(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let track_locked = composition.track_is_locked(&clip.track_id);
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(egui::RichText::new("IMAGE FIXE").small().strong());
    inspector_visual_framing_selector(ui, workspace);
    ui.add_space(8.0);
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(TEXT_MUTED()));
        ui.small(format!("{} × {} px", asset.width, asset.height));
        workspace
            .composition
            .request_image_preview(&asset.asset_id, &asset.path, ctx);
        if let Some(texture) = workspace.composition.video_preview_texture(&asset.asset_id) {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x.max(1.0)).min(180.0 / size.y.max(1.0));
            ui.add(egui::Image::new((texture.id(), size * scale)));
        }
    }
    ui.add_space(8.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        changed |= time_field(ui, "Position", &mut clip.start_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        if changed {
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(1),
            );
            clip.duration_us = clip.duration_us.clamp(
                1,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.start_us),
            );
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("image:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .image_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    } else {
        ui.add_space(8.0);
        let delete_btn = egui::Button::new(
            egui::RichText::new("🗑 Supprimer le clip").color(egui::Color32::from_rgb(235, 87, 87)),
        );
        if ui
            .add(delete_btn)
            .on_hover_text("Supprimer ce clip de la timeline (Suppr)")
            .clicked()
        {
            workspace.composition.remove_selected();
        }
    }
}

fn edit_selected_audio(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let track_locked = composition.track_is_locked(&clip.track_id);
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(
        egui::RichText::new(clip.kind.label().to_uppercase())
            .small()
            .strong(),
    );
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(TEXT_MUTED()));
        if let Some(path) = &asset.waveform_path {
            if let Some(texture) = workspace.composition.waveform_texture(&asset.asset_id) {
                ui.add(egui::Image::new((
                    texture.id(),
                    egui::vec2(ui.available_width(), 64.0),
                )));
            } else {
                workspace
                    .composition
                    .request_waveform_preview(&asset.asset_id, path, ctx);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Calcul de la forme d’onde…");
                });
            }
        }
    }
    ui.add_space(6.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Rôle");
            for (kind, label) in [
                (AudioClipKind::Voiceover, "Voix off"),
                (AudioClipKind::Music, "Musique"),
                (AudioClipKind::Effect, "Effet sonore"),
            ] {
                if ui.selectable_label(clip.kind == kind, label).clicked() && clip.kind != kind {
                    clip.kind = kind;
                    changed = true;
                }
            }
        });
        changed |= time_field(ui, "Position", &mut clip.start_us);
        changed |= time_field(ui, "Début source", &mut clip.source_in_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        ui.horizontal(|ui| {
            ui.label("Volume");
            changed |= ui
                .add(egui::Slider::new(&mut clip.gain, 0.0..=4.0).show_value(true))
                .changed();
        });
        changed |= time_field(ui, "Fondu d’entrée", &mut clip.fade_in_us);
        changed |= time_field(ui, "Fondu de sortie", &mut clip.fade_out_us);
        ui.add_space(8.0);
        ui.label("Texte de narration associé");
        changed |= ui
            .add(
                egui::TextEdit::multiline(&mut clip.narration_text)
                    .desired_rows(3)
                    .hint_text("Texte prononcé dans ce segment…"),
            )
            .changed();
        if changed {
            if let Some(asset) = &asset {
                clip.source_in_us = clip
                    .source_in_us
                    .clamp(0, asset.duration_us.saturating_sub(1));
                clip.duration_us = clip
                    .duration_us
                    .clamp(1, asset.duration_us.saturating_sub(clip.source_in_us));
            }
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.duration_us),
            );
            clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
            clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("audio:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .audio_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    } else {
        ui.add_space(8.0);
        let delete_btn = egui::Button::new(
            egui::RichText::new("🗑 Supprimer le clip").color(egui::Color32::from_rgb(235, 87, 87)),
        );
        if ui
            .add(delete_btn)
            .on_hover_text("Supprimer ce clip de la timeline (Suppr)")
            .clicked()
        {
            workspace.composition.remove_selected();
        }
    }
}

fn time_field(ui: &mut egui::Ui, label: &str, value_us: &mut i64) -> bool {
    let mut seconds = *value_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        ui.label(label);
        let changed = ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .range(if label == "Durée" { 0.001 } else { 0.0 }..=21_600.0)
                    .speed(0.05)
                    .suffix(" s"),
            )
            .changed();
        if changed {
            *value_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
        }
        changed
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn timeline_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    _content_rect: egui::Rect,
    panel_rect: egui::Rect,
    timeline_height: f32,
    minimum_height: f32,
    maximum_height: f32,
) {
    let divider_y = panel_rect.top();
    let hit_rect = egui::Rect::from_min_max(
        egui::pos2(panel_rect.left(), divider_y - 4.0),
        egui::pos2(panel_rect.right(), divider_y + 4.0),
    );
    let response = ui
        .interact(
            hit_rect,
            ui.id().with("studio-timeline-resize-handle"),
            egui::Sense::drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            "Redimensionner la hauteur de la timeline",
        )
    });
    let response = response.on_hover_text(
        "Glisser toute la séparation vers le haut agrandit la timeline; vers le bas, la réduit.",
    );

    let drag_height = response.dragged().then(|| {
        let delta_y = ctx.input(|input| input.pointer.delta().y);
        (timeline_height - delta_y).clamp(minimum_height, maximum_height)
    });
    if let Some(height) = drag_height
        && (height - timeline_height).abs() > f32::EPSILON {
            workspace.timeline_height_override = Some(height);
            ctx.request_repaint();
        }

    let active = response.hovered() || response.dragged();
    let grip_color = if active { ACCENT() } else { GRID() };
    let painter = ui.painter();
    // The timeline panel's top border is the full-width divider; only the
    // subtle center grip is painted over it.
    for offset in [-1.0, 1.0] {
        painter.line_segment(
            [
                egui::pos2(
                    panel_rect.center().x - TIMELINE_RESIZE_GRIP_WIDTH * 0.5,
                    panel_rect.top() + offset,
                ),
                egui::pos2(
                    panel_rect.center().x + TIMELINE_RESIZE_GRIP_WIDTH * 0.5,
                    panel_rect.top() + offset,
                ),
            ],
            egui::Stroke::new(1.0, grip_color),
        );
    }
}

const TIMELINE_NAVIGATION_TOP_GAP: f32 = 3.0;

fn timeline_navigation_reserved_height(
    workspace: &StudioWorkspace,
    max_duration_seconds: f64,
    item_spacing_y: f32,
) -> (bool, f32) {
    let show_navigation =
        super::editing_studio_rush_ui::navigation_visible(workspace, max_duration_seconds);
    let reserved = if show_navigation {
        item_spacing_y
            + TIMELINE_NAVIGATION_TOP_GAP
            + super::editing_studio_rush_ui::TIMELINE_NAVIGATION_HEIGHT
    } else {
        0.0
    };
    (show_navigation, reserved)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
    expanded: bool,
    compact: bool,
    show_chronology_tabs: bool,
    project_title: &str,
) -> Option<egui::Rect> {
    let (share_context, duration_us, track_layout) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            return None;
        };
        (
            crate::editing_studio::TimelineShareContext {
                project_id: workspace.composition.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                edit_revision: workspace.composition.edit_revision(),
                fps_num: composition.fps_num,
                fps_den: composition.fps_den,
            },
            composition.duration_us(),
            timeline_track_layout(composition),
        )
    };
    let max_duration_seconds = (duration_us as f64 / 1_000_000.0).max(10.0);
    super::editing_studio_rush_ui::normalize_view(workspace, max_duration_seconds);
    let actual_height = ui.available_height().max(height);
    let (panel_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), actual_height),
        egui::Sense::hover(),
    );
    let content_rect = super::editing_studio_timeline_chassis::draw_panel_shell(
        ui,
        ctx,
        workspace,
        panel_rect,
        compact,
        show_chronology_tabs,
    );
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-timeline-panel")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    let panel_top = panel_ui.cursor().min.y;
    super::editing_studio_rush_ui::toolbar(
        &mut panel_ui,
        ctx,
        workspace,
        editor_ui,
        max_duration_seconds,
        true,
        super::TrackContentApp::ffmpeg_executable(),
        expanded,
    );
    if !expanded && editor_ui.view == EditingStudioView::Rhythm {
        super::editing_studio_ab_ui::draw_timeline_controls(
            &mut panel_ui,
            ctx,
            workspace,
            editor_ui,
        );
    }
    if editor_ui.broll_assembly.active && editor_ui.view == EditingStudioView::Rhythm {
        super::editing_studio_broll_ui::draw_timeline_controls(
            &mut panel_ui,
            ctx,
            &mut workspace.composition,
            &mut editor_ui.broll_assembly,
        );
    }
    let share_targets = workspace
        .composition
        .timeline_share_selection()
        .targets()
        .to_vec();
    let clip_details = workspace
        .composition
        .active
        .as_ref()
        .map_or_else(Default::default, |composition| {
            share_selection::target_clip_details(composition, &share_targets)
        });
    share_selection::selection_bar(
        &mut panel_ui,
        &mut workspace.composition,
        &track_layout,
        share_context,
        &clip_details,
    );
    work_area::draw_hud(&mut panel_ui, ctx, workspace, &track_layout, project_title);
    let _controls_height = panel_ui.cursor().min.y - panel_top;
    let ruler_height = RULER_HEIGHT;
    let (ruler_slot_rect, ruler_response) = panel_ui.allocate_exact_size(
        egui::vec2(panel_ui.available_width(), ruler_height),
        egui::Sense::click_and_drag(),
    );
    let can_create_track = track_layout.len() < crate::editing_studio::MAX_COMPOSITION_TRACKS;
    let create_track_drop_allowed = can_create_track
        && !workspace.composition.timeline_share_selection().enabled()
        && !editor_ui.video_ab_assembly.active
        && !editor_ui.broll_assembly.active
        && !workspace.composition.read_only();
    let sequence_clip_drag_active = egui::DragAndDrop::payload::<SequenceClipDragPayload>(ctx)
        .is_some()
        && !workspace.composition.timeline_share_selection().enabled()
        && !editor_ui.video_ab_assembly.active
        && !editor_ui.broll_assembly.active
        && !workspace.composition.read_only();
    let timeline_sequence_clip_drag_active = timeline_narrative_clip_drag_active(
        ctx,
        workspace,
        workspace.composition.timeline_share_selection().enabled(),
        editor_ui.video_ab_assembly.active || editor_ui.broll_assembly.active,
    );
    let create_track_drop_active = create_track_drop_allowed
        && (egui::DragAndDrop::payload::<String>(ctx).is_some_and(|asset_id| {
            workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| composition.asset(asset_id.as_str()))
                .is_some()
        }) || workspace.composition.timeline_drag_can_create_track()
            || egui::DragAndDrop::payload::<super::editing_studio_quiz_ui::QuizTemplateDragPayload>(
                ctx,
            )
            .is_some()
            || egui::DragAndDrop::payload::<
                super::editing_studio_template_ui::MotionTemplateDragPayload,
            >(ctx)
            .is_some()
            || egui::DragAndDrop::payload::<
                super::editing_studio_text_panel_ui::TextInsertDragPayload,
            >(ctx)
            .is_some()
            || sequence_clip_drag_active || timeline_sequence_clip_drag_active);
    let (show_navigation, reserved_footer_height) = timeline_navigation_reserved_height(
        workspace,
        max_duration_seconds,
        panel_ui.spacing().item_spacing.y,
    );
    let rows_available_height = panel_ui.available_height();
    let rows_viewport_height = (rows_available_height - reserved_footer_height).max(22.0);
    let row_count = track_layout.len() + usize::from(create_track_drop_active);
    // Preserve the measured CapCut row scale in wide timelines; compact views
    // share the available height and scroll when the lanes no longer fit.
    let row_height =
        (rows_viewport_height / row_count.max(1) as f32).clamp(22.0, TIMELINE_ROW_MAX_HEIGHT);
    let rows_content_height = row_height * row_count as f32;
    let tracks_scrollable = rows_content_height > rows_viewport_height + 1.0;
    let scroll_output = egui::ScrollArea::vertical()
        .id_salt("studio-timeline-track-rows")
        .max_height(rows_viewport_height)
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(&mut panel_ui, |rows_ui| {
            let (rect, background_response) = rows_ui.allocate_exact_size(
                egui::vec2(rows_ui.available_width(), rows_content_height),
                egui::Sense::click_and_drag(),
            );
            paint_timeline(
                rows_ui,
                ctx,
                workspace,
                editor_ui,
                rect,
                &background_response,
                max_duration_seconds,
                0.0,
                row_height,
                &track_layout,
                create_track_drop_active,
                tracks_scrollable,
                expanded,
                project_title,
            );
            if create_track_drop_active
                && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
                && rows_ui.clip_rect().contains(position)
                && position.x
                    >= timeline_time_scale(rect, workspace, max_duration_seconds).timeline_left
                && position.y >= rows_ui.clip_rect().bottom() - 30.0
            {
                let row_top = rect.top() + row_height * track_layout.len() as f32;
                let new_track_row = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), row_top),
                    egui::pos2(rect.right(), row_top + row_height),
                );
                rows_ui.scroll_to_rect(new_track_row, Some(egui::Align::BOTTOM));
                ctx.request_repaint();
            }
        });
    #[cfg(test)]
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("studio-timeline-test-rows-viewport-rect"),
            scroll_output.inner_rect,
        );
    });
    let ruler_rect = egui::Rect::from_min_max(
        ruler_slot_rect.left_top(),
        egui::pos2(scroll_output.inner_rect.right(), ruler_slot_rect.bottom()),
    );
    paint_timeline_ruler(
        ui,
        ctx,
        workspace,
        ruler_rect,
        &ruler_response,
        max_duration_seconds,
    );
    timeline_motion_status_indicator(ui, ruler_rect, workspace.player.motion_cache_status());
    if show_navigation {
        panel_ui.add_space(TIMELINE_NAVIGATION_TOP_GAP);
        super::editing_studio_rush_ui::navigation(&mut panel_ui, workspace, max_duration_seconds);
    }
    Some(panel_rect)
}


include!("timeline_and_inspector_part2b.rs");
