use super::*;
use crate::editing_studio::{TrackPasteTiming, TrackTransferMode, TrackTransferTarget};

#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn interact(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    track: &CompositionTrack,
    left: f32,
    top: f32,
    row_height: f32,
    share_mode: bool,
    composition_layers: bool,
    displayed_name: &str,
    track_label_response: Option<&egui::Response>,
) {
    let center_y = top + row_height * 0.5;
    let (controlled_tracks, effective_locked, effective_visible, effective_muted) =
        row_state_summary(workspace, track);
    let lock_response =
        control_response(ui, track, "track-lock", left + 34.0, center_y, share_mode);
    let (show_eye, show_speaker) = applicable_state_controls(workspace, &controlled_tracks);
    let eye_response = control_response(
        ui,
        track,
        "track-visibility",
        left + 53.0,
        center_y,
        share_mode || !show_eye,
    );
    let speaker_response = control_response(
        ui,
        track,
        "track-mute",
        left + 73.0,
        center_y,
        share_mode || !show_speaker,
    );
    let menu_response =
        control_response(ui, track, "track-menu", left + 92.0, center_y, share_mode);

    let (noun, definite, genitive) = if composition_layers {
        ("calque", "le", "du")
    } else {
        ("piste", "la", "de la")
    };
    let lock_label = if effective_locked {
        format!("Déverrouiller {definite} {noun} « {displayed_name} »")
    } else {
        format!("Verrouiller {definite} {noun} « {displayed_name} »")
    };
    let visibility_label = if effective_visible {
        format!("Masquer {definite} {noun} « {displayed_name} »")
    } else {
        format!("Afficher {definite} {noun} « {displayed_name} »")
    };
    let mute_label = if effective_muted {
        format!("Activer le son {genitive} {noun} « {displayed_name} »")
    } else {
        format!("Couper le son {genitive} {noun} « {displayed_name} »")
    };
    let menu_label = format!("Actions {genitive} {noun} « {displayed_name} »");
    for (response, label) in [
        (&lock_response, lock_label.as_str()),
        (&eye_response, visibility_label.as_str()),
        (&speaker_response, mute_label.as_str()),
        (&menu_response, menu_label.as_str()),
    ] {
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, !share_mode, label)
        });
    }
    let lock_response = lock_response.on_hover_text(if share_mode {
        "Les commandes de piste sont indisponibles pendant la sélection de passages."
    } else {
        &lock_label
    });
    let eye_response = if show_eye {
        eye_response.on_hover_text(if share_mode {
            "Les commandes de piste sont indisponibles pendant la sélection de passages."
        } else {
            &visibility_label
        })
    } else {
        eye_response
    };
    let speaker_response = if show_speaker {
        speaker_response.on_hover_text(if share_mode {
            "Les commandes de piste sont indisponibles pendant la sélection de passages."
        } else {
            &mute_label
        })
    } else {
        speaker_response
    };
    let menu_response = menu_response.on_hover_text(if share_mode {
        "Les commandes de piste sont indisponibles pendant la sélection de passages."
    } else {
        &menu_label
    });

    let popup_open = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&menu_response));
    paint_icons(
        ui.painter(),
        left,
        top,
        row_height,
        effective_locked,
        effective_visible,
        effective_muted,
        show_eye,
        show_speaker,
        if share_mode { TEXT_DISABLED() } else { TEXT_ICON() },
        popup_open || menu_response.hovered(),
    );

    if share_mode {
        return;
    }

    if lock_response.clicked() {
        workspace.composition.select_track(&track.track_id);
        let next_locked = !effective_locked;
        apply_controlled_track_states(workspace, &controlled_tracks, |item| {
            (next_locked, item.visible, item.muted)
        });
    } else if eye_response.clicked() {
        workspace.composition.select_track(&track.track_id);
        let next_visible = !effective_visible;
        apply_controlled_track_states(workspace, &controlled_tracks, |item| {
            (item.locked, next_visible, item.muted)
        });
    } else if speaker_response.clicked() {
        workspace.composition.select_track(&track.track_id);
        let next_muted = !effective_muted;
        apply_controlled_track_states(workspace, &controlled_tracks, |item| {
            (item.locked, item.visible, next_muted)
        });
    } else if menu_response.clicked() {
        workspace.composition.select_track(&track.track_id);
    }

    let Some((track_index, track_count, can_delete)) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            Some((
                composition.track_index(&track.track_id)?,
                composition.tracks.len(),
                composition.tracks.len() > 1 && !track.locked,
            ))
        })
    else {
        return;
    };
    let menu_add_track = workspace.composition.can_add_track();
    let editable = !workspace.composition.read_only();
    let has_track_clipboard = workspace.composition.has_track_clipboard();
    let clipboard_name = workspace.composition.track_clipboard_name();
    let destinations = workspace.composition.transfer_destinations();
    let can_move_away = editable && !track.locked && track_count > 1;
    let mut action = None;
    egui::Popup::menu(&menu_response)
        .align(egui::RectAlign::BOTTOM_START)
        .width(260.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(8)),
        )
        .show(|menu| {
            action = track_action_menu(
                menu,
                displayed_name,
                track_index,
                track_count,
                can_delete,
                menu_add_track,
                composition_layers,
                editable,
                track.locked,
                has_track_clipboard,
                clipboard_name.as_deref(),
                &destinations,
                can_move_away,
            );
        });
    if let Some(track_label_response) = track_label_response {
        if track_label_response.secondary_clicked() {
            workspace.composition.select_track(&track.track_id);
        }
        let _ = track_label_response.clone().context_menu(|menu| {
            if let Some(context_action) = track_action_menu(
                menu,
                displayed_name,
                track_index,
                track_count,
                can_delete,
                menu_add_track,
                composition_layers,
                editable,
                track.locked,
                has_track_clipboard,
                clipboard_name.as_deref(),
                &destinations,
                can_move_away,
            ) {
                action = Some(context_action);
            }
        });
    }

    if let Some(action) = action {
        match action {
            TrackMenuAction::Rename => {
                workspace.composition.begin_track_rename(&track.track_id);
            }
            TrackMenuAction::Move(index) => {
                workspace.composition.apply_edit(TimelineEdit::MoveTrack {
                    track_id: track.track_id.clone(),
                    index,
                });
            }
            TrackMenuAction::InsertAbove => {
                workspace
                    .composition
                    .insert_track_relative(&track.track_id, true);
            }
            TrackMenuAction::InsertBelow => {
                workspace
                    .composition
                    .insert_track_relative(&track.track_id, false);
            }
            TrackMenuAction::Copy => {
                workspace.composition.copy_track(&track.track_id);
            }
            TrackMenuAction::Duplicate => {
                workspace.composition.duplicate_track(&track.track_id);
            }
            TrackMenuAction::PasteNew => {
                workspace.composition.select_track(&track.track_id);
                workspace
                    .composition
                    .paste_track_as_new(TrackPasteTiming::PreserveOriginalTimecodes);
            }
            TrackMenuAction::PasteNewAtPlayhead => {
                workspace.composition.select_track(&track.track_id);
                workspace
                    .composition
                    .paste_track_as_new(TrackPasteTiming::AtPlayhead);
            }
            TrackMenuAction::PasteInto => {
                workspace.composition.select_track(&track.track_id);
                workspace
                    .composition
                    .paste_track_into_selected(TrackPasteTiming::PreserveOriginalTimecodes);
            }
            TrackMenuAction::Transfer(target, mode) => {
                workspace
                    .composition
                    .transfer_track(&track.track_id, target, mode);
            }
            TrackMenuAction::Delete(index) => {
                let next_track_id = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        composition
                            .tracks
                            .get(if index + 1 < composition.tracks.len() {
                                index + 1
                            } else {
                                index.saturating_sub(1)
                            })
                            .map(|track| track.track_id.clone())
                    });
                if workspace.composition.apply_edit(TimelineEdit::DeleteTrack {
                    track_id: track.track_id.clone(),
                }) {
                    workspace.composition.selected_track_id = next_track_id;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn track_action_menu(
    menu: &mut egui::Ui,
    displayed_name: &str,
    track_index: usize,
    track_count: usize,
    can_delete: bool,
    can_add_track: bool,
    composition_layers: bool,
    editable: bool,
    track_locked: bool,
    has_track_clipboard: bool,
    clipboard_name: Option<&str>,
    destinations: &[(String, String)],
    can_move_away: bool,
) -> Option<TrackMenuAction> {
    let (noun, definite, genitive) = if composition_layers {
        ("calque", "le", "du")
    } else {
        ("piste", "la", "de la")
    };
    let mut action = None;
    menu.set_min_width(260.0);
    menu.set_max_width(260.0);
    menu.spacing_mut().item_spacing.y = 4.0;
    menu.spacing_mut().interact_size.y = 28.0;
    menu.label(
        egui::RichText::new(format!("Actions {genitive} {noun} · {displayed_name}"))
            .size(TEXT_PANEL_TITLE)
            .strong()
            .color(TEXT()),
    );
    menu.separator();
    if menu
        .add(egui::Button::new(egui::RichText::new("Renommer…").color(TEXT())))
        .clicked()
    {
        action = Some(TrackMenuAction::Rename);
        menu.close();
    }
    let above = if composition_layers {
        "Ajouter un calque au-dessus"
    } else {
        "Ajouter une piste au-dessus"
    };
    if menu
        .add_enabled(
            can_add_track,
            egui::Button::new(egui::RichText::new(above).color(if can_add_track {
                TEXT()
            } else {
                TEXT_DISABLED()
            })),
        )
        .on_disabled_hover_text("La limite de pistes de ce montage est atteinte.")
        .clicked()
    {
        action = Some(TrackMenuAction::InsertAbove);
        menu.close();
    }
    let below = if composition_layers {
        "Ajouter un calque en dessous"
    } else {
        "Ajouter une piste en dessous"
    };
    if menu
        .add_enabled(
            can_add_track,
            egui::Button::new(egui::RichText::new(below).color(if can_add_track {
                TEXT()
            } else {
                TEXT_DISABLED()
            })),
        )
        .on_disabled_hover_text("La limite de pistes de ce montage est atteinte.")
        .clicked()
    {
        action = Some(TrackMenuAction::InsertBelow);
        menu.close();
    }
    let up_color = if track_index > 0 { TEXT() } else { TEXT_DISABLED() };
    if menu
        .add_enabled(
            track_index > 0,
            egui::Button::new(egui::RichText::new("Déplacer vers le haut").color(up_color)),
        )
        .on_hover_text("Remonter cette piste dans l’ordre de composition.")
        .clicked()
    {
        action = Some(TrackMenuAction::Move(track_index - 1));
        menu.close();
    }
    let down_color = if track_index + 1 < track_count {
        TEXT()
    } else {
        TEXT_DISABLED()
    };
    if menu
        .add_enabled(
            track_index + 1 < track_count,
            egui::Button::new(egui::RichText::new("Déplacer vers le bas").color(down_color)),
        )
        .on_hover_text("Descendre cette piste dans l’ordre de composition.")
        .clicked()
    {
        action = Some(TrackMenuAction::Move(track_index + 1));
        menu.close();
    }
    menu.separator();
    if menu
        .add(egui::Button::new(egui::RichText::new("Copier la piste").color(TEXT())))
        .on_hover_text("Copie tous les clips de cette piste, avec leurs réglages.")
        .clicked()
    {
        action = Some(TrackMenuAction::Copy);
        menu.close();
    }
    if menu
        .add_enabled(
            editable,
            egui::Button::new(egui::RichText::new("Dupliquer la piste").color(TEXT())),
        )
        .on_hover_text("Recopie cette piste juste en dessous, aux mêmes timecodes.")
        .clicked()
    {
        action = Some(TrackMenuAction::Duplicate);
        menu.close();
    }
    let paste_hint = clipboard_name
        .map(|name| format!("Piste copiée : « {name} »"))
        .unwrap_or_else(|| "Copie d'abord une piste.".to_owned());
    for (label, entry, needs_unlocked) in [
        ("Coller la piste copiée (nouvelle piste)", TrackMenuAction::PasteNew, false),
        (
            "Coller à la tête de lecture (nouvelle piste)",
            TrackMenuAction::PasteNewAtPlayhead,
            false,
        ),
        ("Coller dans cette piste (fusionner)", TrackMenuAction::PasteInto, true),
    ] {
        let enabled = editable && has_track_clipboard && !(needs_unlocked && track_locked);
        let color = if enabled { TEXT() } else { TEXT_DISABLED() };
        if menu
            .add_enabled(enabled, egui::Button::new(egui::RichText::new(label).color(color)))
            .on_hover_text(paste_hint.clone())
            .on_disabled_hover_text(if needs_unlocked && track_locked {
                "Déverrouille la piste pour y coller des clips.".to_owned()
            } else {
                paste_hint.clone()
            })
            .clicked()
        {
            action = Some(entry);
            menu.close();
        }
    }
    menu.menu_button("Transférer vers une chronologie…", |sub| {
        sub.set_min_width(260.0);
        for (composition_id, name) in destinations {
            sub.label(egui::RichText::new(name).strong().color(TEXT()));
            if sub
                .add_enabled(editable, egui::Button::new("Copier la piste ici"))
                .clicked()
            {
                action = Some(TrackMenuAction::Transfer(
                    TrackTransferTarget::ExistingComposition(composition_id.clone()),
                    TrackTransferMode::Copy,
                ));
                sub.close();
            }
            if sub
                .add_enabled(can_move_away, egui::Button::new("Déplacer la piste ici"))
                .on_disabled_hover_text(
                    "Impossible : piste verrouillée ou dernière piste de la chronologie.",
                )
                .clicked()
            {
                action = Some(TrackMenuAction::Transfer(
                    TrackTransferTarget::ExistingComposition(composition_id.clone()),
                    TrackTransferMode::Move,
                ));
                sub.close();
            }
            sub.separator();
        }
        sub.label(egui::RichText::new("Nouvelle chronologie").strong().color(TEXT()));
        if sub
            .add_enabled(editable, egui::Button::new("Copier vers une nouvelle chronologie"))
            .clicked()
        {
            action = Some(TrackMenuAction::Transfer(
                TrackTransferTarget::NewChronology,
                TrackTransferMode::Copy,
            ));
            sub.close();
        }
        if sub
            .add_enabled(
                can_move_away,
                egui::Button::new("Déplacer vers une nouvelle chronologie"),
            )
            .clicked()
        {
            action = Some(TrackMenuAction::Transfer(
                TrackTransferTarget::NewChronology,
                TrackTransferMode::Move,
            ));
            sub.close();
        }
    });
    menu.separator();
    let delete_color = if can_delete { ERROR() } else { TEXT_DISABLED() };
    let delete_response = menu
        .add_enabled(
            can_delete,
            egui::Button::new(
                egui::RichText::new(format!("Supprimer {definite} {noun}"))
                    .color(delete_color),
            ),
        )
        .on_hover_text(if can_delete {
            if composition_layers {
                "Supprimer ce calque et tous ses clips. Cette action peut être annulée (Ctrl+Z)."
            } else {
                "Supprimer cette piste et tous ses clips. Cette action peut être annulée (Ctrl+Z)."
            }
        } else if track_count <= 1 {
            "La composition doit garder au moins une piste."
        } else {
            "Déverrouille la piste avant de la supprimer."
        });
    if delete_response.clicked() {
        action = Some(TrackMenuAction::Delete(track_index));
        menu.close();
    }
    action
}

pub(super) fn paint_placeholder(painter: &egui::Painter, left: f32, top: f32, row_height: f32) {
    paint_icons(
        painter, left, top, row_height, false, true, false, true, true, TEXT_ICON(), false,
    );
}

pub(in crate::app) fn rename_dialog(
    ctx: &egui::Context,
    composition: &mut CompositionEditorState,
    composition_layers: bool,
) {
    let Some(track_id) = composition.track_rename_target.clone() else {
        return;
    };
    let (noun, definite) = if composition_layers {
        ("calque", "le")
    } else {
        ("piste", "la")
    };
    let Some(name) = composition.active.as_ref().and_then(|active| {
        active
            .tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .map(|track| track.name.clone())
    }) else {
        composition.cancel_track_rename();
        return;
    };
    let mut open = true;
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new(format!("Renommer {definite} {noun}"))
        .id(egui::Id::new(("studio-track-rename", track_id.as_str())))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(format!("Nouveau nom de {noun} « {name} »"));
            let response = ui.text_edit_singleline(&mut composition.track_rename_draft);
            let invalid_name = composition.track_rename_draft.trim().is_empty()
                || composition.track_rename_draft.trim().chars().count() > 80;
            if invalid_name {
                ui.colored_label(ERROR(), "Saisis un nom de 1 à 80 caractères.");
            }
            let enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!invalid_name, egui::Button::new("Valider"))
                    .clicked()
                    || (!invalid_name && enter)
                {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    cancel = true;
                }
            });
        });
    if cancel || !open {
        composition.cancel_track_rename();
    } else if submit {
        composition.finish_track_rename();
    }
}

fn row_state_summary(
    workspace: &StudioWorkspace,
    track: &CompositionTrack,
) -> (Vec<CompositionTrack>, bool, bool, bool) {
    let controlled = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            let ids = composition.timeline_row_controlled_track_ids(&track.track_id);
            composition
                .tracks
                .iter()
                .filter(|candidate| ids.iter().any(|id| id == &candidate.track_id))
                .cloned()
                .collect::<Vec<_>>()
        })
        .filter(|tracks| !tracks.is_empty())
        .unwrap_or_else(|| vec![track.clone()]);
    let locked = controlled.iter().all(|item| item.locked);
    let visible = controlled.iter().any(|item| item.visible);
    let muted = controlled.iter().all(|item| item.muted);
    (controlled, locked, visible, muted)
}

/// Œil et haut-parleur ne s'affichent que s'ils ont un sens pour le contenu de la piste :
/// piste audio seule → haut-parleur ; visuels sans son (texte, image, quiz) → œil ;
/// vidéo ou piste vide → les deux.
fn applicable_state_controls(
    workspace: &StudioWorkspace,
    controlled_tracks: &[CompositionTrack],
) -> (bool, bool) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return (true, true);
    };
    let matches_any = |track_id: &str| {
        controlled_tracks
            .iter()
            .any(|track| track.track_id == track_id)
    };
    let has_video = composition
        .video_clips
        .iter()
        .any(|c| matches_any(&c.track_id));
    let has_audio = composition
        .audio_clips
        .iter()
        .any(|c| matches_any(&c.track_id));
    let has_silent_visual = composition
        .text_clips
        .iter()
        .any(|c| matches_any(&c.track_id))
        || composition
            .graphic_clips
            .iter()
            .any(|c| matches_any(&c.track_id))
        || composition
            .image_clips
            .iter()
            .any(|c| matches_any(&c.track_id))
        || composition
            .quiz_clips
            .iter()
            .any(|c| matches_any(&c.track_id))
        || composition
            .image_sequencers
            .iter()
            .any(|c| matches_any(&c.track_id));
    if has_video || !(has_audio || has_silent_visual) {
        (true, true)
    } else {
        (has_silent_visual, has_audio)
    }
}

fn apply_controlled_track_states(
    workspace: &mut StudioWorkspace,
    controlled_tracks: &[CompositionTrack],
    next_state: impl Fn(&CompositionTrack) -> (bool, bool, bool),
) {
    let edits = controlled_tracks
        .iter()
        .filter_map(|track| {
            let (locked, visible, muted) = next_state(track);
            (track.locked != locked || track.visible != visible || track.muted != muted).then(
                || TimelineEdit::SetTrackState {
                    track_id: track.track_id.clone(),
                    locked,
                    visible,
                    muted,
                },
            )
        })
        .collect::<Vec<_>>();
    if !edits.is_empty() {
        workspace.composition.apply_edits(&edits);
    }
}

fn control_response(
    ui: &mut egui::Ui,
    track: &CompositionTrack,
    id: &'static str,
    x: f32,
    y: f32,
    disabled: bool,
) -> egui::Response {
    ui.interact(
        egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(18.0, 24.0)),
        egui::Id::new(("studio-track-action", track.track_id.as_str(), id)),
        if disabled {
            egui::Sense::hover()
        } else {
            egui::Sense::click()
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn paint_icons(
    painter: &egui::Painter,
    left: f32,
    top: f32,
    row_height: f32,
    locked: bool,
    visible: bool,
    muted: bool,
    show_eye: bool,
    show_speaker: bool,
    base_color: egui::Color32,
    menu_highlighted: bool,
) {
    let y = top + row_height * 0.5;
    let marker_stroke = egui::Stroke::new(1.1, base_color);
    for (index, width) in [13.0, 10.0, 7.0].into_iter().enumerate() {
        let y_offset = index as f32 * 4.0 - 4.0;
        painter.line_segment(
            [
                egui::pos2(left + 7.0, y + y_offset),
                egui::pos2(left + 7.0 + width, y + y_offset),
            ],
            marker_stroke,
        );
    }

    let lock_x = left + 34.0;
    let lock_color = if locked { ACCENT() } else { base_color };
    let lock_stroke = egui::Stroke::new(1.1, lock_color);
    painter.rect_stroke(
        egui::Rect::from_min_max(
            egui::pos2(lock_x - 4.0, y - 1.0),
            egui::pos2(lock_x + 4.0, y + 5.0),
        ),
        egui::CornerRadius::same(1),
        lock_stroke,
        egui::StrokeKind::Inside,
    );
    painter.add(egui::Shape::line(
        if locked {
            vec![
                egui::pos2(lock_x - 2.5, y - 1.0),
                egui::pos2(lock_x - 2.5, y - 4.0),
                egui::pos2(lock_x, y - 6.0),
                egui::pos2(lock_x + 2.5, y - 4.0),
                egui::pos2(lock_x + 2.5, y - 1.0),
            ]
        } else {
            vec![
                egui::pos2(lock_x - 2.5, y - 1.0),
                egui::pos2(lock_x - 2.5, y - 4.0),
                egui::pos2(lock_x, y - 6.0),
                egui::pos2(lock_x + 2.5, y - 4.0),
                egui::pos2(lock_x + 2.5, y - 2.5),
            ]
        },
        lock_stroke,
    ));

    if show_eye {
        let eye_x = left + 53.0;
        let eye_color = if visible { base_color } else { ACCENT() };
        let eye_stroke = egui::Stroke::new(1.1, eye_color);
        painter.add(egui::Shape::line(
            vec![
                egui::pos2(eye_x - 6.0, y),
                egui::pos2(eye_x - 3.0, y - 3.0),
                egui::pos2(eye_x, y - 4.0),
                egui::pos2(eye_x + 3.0, y - 3.0),
                egui::pos2(eye_x + 6.0, y),
                egui::pos2(eye_x + 3.0, y + 3.0),
                egui::pos2(eye_x, y + 4.0),
                egui::pos2(eye_x - 3.0, y + 3.0),
                egui::pos2(eye_x - 6.0, y),
            ],
            eye_stroke,
        ));
        painter.circle_stroke(egui::pos2(eye_x, y), 1.5, eye_stroke);
        if !visible {
            painter.line_segment(
                [
                    egui::pos2(eye_x - 6.0, y + 6.0),
                    egui::pos2(eye_x + 6.0, y - 6.0),
                ],
                eye_stroke,
            );
        }
    }

    if show_speaker {
        let speaker_x = left + 73.0;
        let speaker_color = if muted { ACCENT() } else { base_color };
        let speaker_stroke = egui::Stroke::new(1.1, speaker_color);
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(speaker_x - 5.0, y - 2.0),
                egui::pos2(speaker_x - 2.0, y - 2.0),
                egui::pos2(speaker_x + 2.0, y - 5.0),
                egui::pos2(speaker_x + 2.0, y + 5.0),
                egui::pos2(speaker_x - 2.0, y + 2.0),
                egui::pos2(speaker_x - 5.0, y + 2.0),
            ],
            speaker_color,
            egui::Stroke::NONE,
        ));
        if muted {
            painter.line_segment(
                [
                    egui::pos2(speaker_x + 4.0, y - 3.0),
                    egui::pos2(speaker_x + 9.0, y + 3.0),
                ],
                speaker_stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(speaker_x + 9.0, y - 3.0),
                    egui::pos2(speaker_x + 4.0, y + 3.0),
                ],
                speaker_stroke,
            );
        } else {
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(speaker_x + 4.0, y - 3.0),
                    egui::pos2(speaker_x + 6.0, y),
                    egui::pos2(speaker_x + 4.0, y + 3.0),
                ],
                speaker_stroke,
            ));
        }
    }

    let menu_center = egui::pos2(left + 92.0, y);
    if menu_highlighted {
        painter.rect_filled(
            egui::Rect::from_center_size(menu_center, egui::vec2(18.0, 24.0)),
            egui::CornerRadius::same(3),
            HOVER(),
        );
    }
    for offset in [-3.0, 0.0, 3.0] {
        painter.circle_filled(egui::pos2(left + 92.0, y + offset), 1.0, base_color);
    }
}

enum TrackMenuAction {
    Rename,
    Move(usize),
    InsertAbove,
    InsertBelow,
    Delete(usize),
    Copy,
    Duplicate,
    PasteNew,
    PasteNewAtPlayhead,
    PasteInto,
    Transfer(TrackTransferTarget, TrackTransferMode),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_controls(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        events: Vec<egui::Event>,
    ) {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(180.0, 80.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let Some(track) = workspace
                        .composition
                        .active
                        .as_ref()
                        .and_then(|composition| composition.tracks.first())
                        .cloned()
                    else {
                        return;
                    };
                    interact(
                        ui,
                        ctx,
                        workspace,
                        &track,
                        0.0,
                        0.0,
                        40.0,
                        false,
                        false,
                        &track.name,
                        None,
                    );
                });
            },
        );
    }

    fn click_control(ctx: &egui::Context, workspace: &mut StudioWorkspace, x: f32) {
        let position = egui::pos2(x, 20.0);
        render_controls(ctx, workspace, vec![egui::Event::PointerMoved(position)]);
        render_controls(
            ctx,
            workspace,
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        render_controls(
            ctx,
            workspace,
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }

    #[test]
    fn pointer_clicks_toggle_each_track_state_control_independently() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        workspace
            .composition
            .set_active(Composition::blank("project", "Timeline"), false);

        click_control(&ctx, &mut workspace, 34.0);
        let track = &workspace.composition.active.as_ref().unwrap().tracks[0];
        assert!(track.locked);
        assert!(track.visible);
        assert!(!track.muted);

        click_control(&ctx, &mut workspace, 53.0);
        let track = &workspace.composition.active.as_ref().unwrap().tracks[0];
        assert!(track.locked);
        assert!(!track.visible);
        assert!(!track.muted);

        click_control(&ctx, &mut workspace, 73.0);
        let track = &workspace.composition.active.as_ref().unwrap().tracks[0];
        assert!(track.locked);
        assert!(!track.visible);
        assert!(track.muted);

        click_control(&ctx, &mut workspace, 34.0);
        click_control(&ctx, &mut workspace, 53.0);
        click_control(&ctx, &mut workspace, 73.0);
        let composition = workspace.composition.active.as_ref().unwrap();
        let track = &composition.tracks[0];
        assert!(!track.locked);
        assert!(track.visible);
        assert!(!track.muted);
        assert_eq!(
            workspace.composition.selected_track_id.as_deref(),
            Some("track-1")
        );
        assert!(workspace.composition.dirty);
    }

    #[test]
    fn pointer_click_on_track_menu_opens_its_popup_and_selects_the_track() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        workspace
            .composition
            .set_active(Composition::blank("project", "Timeline"), false);
        let popup_id =
            egui::Id::new(("studio-track-action", "track-1", "track-menu")).with("popup");

        click_control(&ctx, &mut workspace, 92.0);

        assert!(egui::Popup::is_id_open(&ctx, popup_id));
        assert_eq!(
            workspace.composition.selected_track_id.as_deref(),
            Some("track-1")
        );
    }

    fn collapsed_template_workspace() -> StudioWorkspace {
        use crate::editing_studio::{
            CompositionTrack, TemplateInstanceMetadata, TextAlignment, TextClip,
        };
        use std::collections::BTreeMap;

        let mut composition = Composition::blank("project", "Collapsed template");
        composition.tracks = vec![
            CompositionTrack {
                track_id: "t-master".into(),
                name: "template/demo/V_Fond".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "t-sub1".into(),
                name: "template/demo/V_Titre".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "t-sub2".into(),
                name: "template/demo/V_Cartes".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ];
        for (clip_id, track_id, text) in [
            ("c-master", "t-master", ""),
            ("c-sub1", "t-sub1", "Titre"),
            ("c-sub2", "t-sub2", "Carte"),
        ] {
            composition.text_clips.push(TextClip {
                clip_id: clip_id.into(),
                track_id: track_id.into(),
                start_us: 0,
                duration_us: 4_000_000,
                text: text.into(),
                font_size_px: 32.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            });
        }
        let mut role_clip_ids = BTreeMap::new();
        role_clip_ids.insert("background".into(), vec!["c-master".into()]);
        role_clip_ids.insert("title".into(), vec!["c-sub1".into()]);
        role_clip_ids.insert("card".into(), vec!["c-sub2".into()]);
        let mut track_ids = BTreeMap::new();
        track_ids.insert("V_Fond".into(), "t-master".into());
        track_ids.insert("V_Titre".into(), "t-sub1".into());
        track_ids.insert("V_Cartes".into(), "t-sub2".into());
        composition.linked_clip_groups.push(vec![
            "c-master".into(),
            "c-sub1".into(),
            "c-sub2".into(),
        ]);
        composition
            .template_instances
            .push(TemplateInstanceMetadata {
                instance_id: "inst-1".into(),
                template_id: "demo".into(),
                template_version: 1,
                category: "motion".into(),
                master_clip_id: "c-master".into(),
                member_clip_ids: vec!["c-master".into(), "c-sub1".into(), "c-sub2".into()],
                role_clip_ids,
                generated_keyframe_ids: Vec::new(),
                tracks_generated_keyframes: false,
                track_ids,
                parameters: BTreeMap::new(),
                parameter_kinds: BTreeMap::new(),
                start_us: 0,
                duration_us: 4_000_000,
                is_collapsed: true,
            });
        let mut workspace = StudioWorkspace::default();
        workspace.composition.set_active(composition, false);
        workspace
    }

    #[test]
    fn collapsed_template_eye_click_toggles_all_folded_tracks_together() {
        let ctx = egui::Context::default();
        let mut workspace = collapsed_template_workspace();

        click_control(&ctx, &mut workspace, 53.0);
        let composition = workspace.composition.active.as_ref().unwrap();
        assert!(composition.tracks.iter().all(|track| !track.visible));
        assert!(!composition.timeline_row_effective_visible("t-master"));

        click_control(&ctx, &mut workspace, 53.0);
        let composition = workspace.composition.active.as_ref().unwrap();
        assert!(composition.tracks.iter().all(|track| track.visible));
        assert!(composition.timeline_row_effective_visible("t-master"));

        // If only the backdrop master track was hidden (partial visibility), clicking the eye
        // hides the remaining folded layers so nothing leaks into the player.
        workspace
            .composition
            .active
            .as_mut()
            .unwrap()
            .tracks[0]
            .visible = false;
        assert!(
            workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .timeline_row_effective_visible("t-master")
        );

        click_control(&ctx, &mut workspace, 53.0);
        let composition = workspace.composition.active.as_ref().unwrap();
        assert!(composition.tracks.iter().all(|track| !track.visible));

        workspace.composition.undo();
        let composition = workspace.composition.active.as_ref().unwrap();
        assert!(!composition.tracks[0].visible);
        assert!(composition.tracks[1].visible);
        assert!(composition.tracks[2].visible);
    }

    #[test]
    fn unfolded_or_shared_template_subtrack_keeps_independent_visibility() {
        use crate::editing_studio::{TextAlignment, TextClip};

        let ctx = egui::Context::default();
        let mut workspace = collapsed_template_workspace();
        workspace
            .composition
            .active
            .as_mut()
            .unwrap()
            .text_clips
            .push(TextClip {
                clip_id: "foreign-clip".into(),
                track_id: "t-sub2".into(),
                start_us: 4_000_000,
                duration_us: 2_000_000,
                text: "Calque libre".into(),
                font_size_px: 28.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            });

        click_control(&ctx, &mut workspace, 53.0);
        let composition = workspace.composition.active.as_ref().unwrap();
        assert!(!composition.tracks[0].visible);
        assert!(!composition.tracks[1].visible);
        assert!(
            composition.tracks[2].visible,
            "a track with a non-template clip stays visible on its own row and must not be hidden by the folded row"
        );
    }
}
