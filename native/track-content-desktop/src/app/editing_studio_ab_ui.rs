use crate::editing_studio::{
    Composition, VideoAbAssemblyPreview, Workspace as StudioWorkspace, scale_video_time_us,
};
use eframe::egui;

use super::app_state::{EditingStudioUiState, VideoAbAssemblyUiState};

const PANEL: egui::Color32 = egui::Color32::from_rgb(28, 28, 33);
const PANEL_RAISED: egui::Color32 = egui::Color32::from_rgb(35, 35, 42);
const LINE: egui::Color32 = egui::Color32::from_rgb(58, 58, 67);
const TEXT: egui::Color32 = egui::Color32::from_rgb(226, 231, 232);
const MUTED: egui::Color32 = egui::Color32::from_rgb(158, 160, 169);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 193, 205);
const A_FILL: egui::Color32 = egui::Color32::from_rgb(25, 47, 51);
const B_ACCENT: egui::Color32 = egui::Color32::from_rgb(160, 138, 255);
const B_FILL: egui::Color32 = egui::Color32::from_rgb(43, 39, 55);
const ERROR: egui::Color32 = egui::Color32::from_rgb(246, 157, 157);
const SUCCESS: egui::Color32 = egui::Color32::from_rgb(133, 220, 170);

struct ClipSummary {
    title: String,
    details: String,
    is_video: bool,
}

pub(super) fn draw_timeline_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if synchronize_assembly_context(ctx, workspace, editor_ui).is_none()
        || !editor_ui.video_ab_assembly.active
    {
        return;
    }

    draw_active_controls(ui, ctx, workspace, &mut editor_ui.video_ab_assembly);
}

pub(super) fn draw_toolbar_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(share_mode) = synchronize_assembly_context(ctx, workspace, editor_ui) else {
        return;
    };
    let state = &mut editor_ui.video_ab_assembly;
    let active = state.active;
    let enabled = active || !share_mode;
    let response = ui
        .add_enabled(
            enabled,
            egui::Button::new(
                egui::RichText::new("Assembler A/B")
                    .strong()
                    .color(egui::Color32::from_rgb(6, 40, 43)),
            )
            .fill(ACCENT),
        )
        .on_hover_text(if active {
            "Mode Assembler A/B actif · cliquer pour quitter."
        } else if share_mode {
            "Quitte d’abord la sélection de passages."
        } else {
            "Choisir deux clips vidéo voisins dans la même séquence."
        });
    if response.clicked() {
        if active {
            state.reset();
        } else if let Some(composition_id) = workspace
            .composition
            .active
            .as_ref()
            .map(|composition| composition.composition_id.clone())
        {
            state.begin(&workspace.composition.project_id, &composition_id);
        }
        ctx.request_repaint();
    }
}

fn synchronize_assembly_context(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> Option<bool> {
    let Some(composition_id) = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.composition_id.clone())
    else {
        editor_ui.video_ab_assembly.reset();
        return None;
    };
    let project_id = workspace.composition.project_id.clone();
    editor_ui
        .video_ab_assembly
        .reset_if_context_changed(&project_id, &composition_id);

    let share_mode = workspace.composition.timeline_share_selection().enabled();
    if editor_ui.video_ab_assembly.active && share_mode {
        editor_ui.video_ab_assembly.reset();
        workspace.composition.notice =
            Some("La sélection A/B a été quittée avant d’ouvrir la sélection de passages.".into());
        ctx.request_repaint();
    }

    Some(share_mode)
}

pub(super) fn is_active(editor_ui: &EditingStudioUiState) -> bool {
    editor_ui.video_ab_assembly.active
}

pub(super) fn select_timeline_clip(
    state: &mut VideoAbAssemblyUiState,
    workspace: &mut StudioWorkspace,
    clip_id: &str,
) {
    if !state.active {
        return;
    }
    if !workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| composition.clip_exists(clip_id))
    {
        state.message = Some("Ce clip n’existe plus dans la composition.".into());
        return;
    }

    if state.clip_a_id.is_none() {
        state.clip_a_id = Some(clip_id.to_owned());
    } else if state.clip_b_id.is_none() {
        state.clip_b_id = Some(clip_id.to_owned());
    } else {
        state.message = Some(
            "Les emplacements A et B sont remplis. Retire un choix avant de sélectionner un autre clip."
                .into(),
        );
        return;
    }

    workspace.composition.select_timeline_clip(clip_id);
    state.message = None;
}

fn draw_active_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut VideoAbAssemblyUiState,
) {
    let (summary_a, summary_b, eligibility, incomplete_reason) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            state.reset();
            return;
        };
        let summary_a = state
            .clip_a_id
            .as_deref()
            .map(|clip_id| clip_summary(composition, clip_id));
        let summary_b = state
            .clip_b_id
            .as_deref()
            .map(|clip_id| clip_summary(composition, clip_id));
        let eligibility = state
            .clip_a_id
            .as_deref()
            .zip(state.clip_b_id.as_deref())
            .map(|(clip_a, clip_b)| composition.preview_video_ab_assembly(clip_a, clip_b));
        let incomplete_reason = if summary_a.as_ref().is_some_and(|summary| !summary.is_video) {
            Some("A doit être une occurrence vidéo.")
        } else if summary_b.as_ref().is_some_and(|summary| !summary.is_video) {
            Some("B doit être une occurrence vidéo.")
        } else if state.clip_a_id.is_none() || state.clip_b_id.is_none() {
            Some("Choisis A, puis le clip suivant B dans la timeline.")
        } else {
            None
        };
        (summary_a, summary_b, eligibility, incomplete_reason)
    };
    let eligible_preview = eligibility.as_ref().and_then(|result| result.as_ref().ok());
    let eligibility_error = eligibility
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .map(String::as_str);

    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, LINE))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let compact = ui.available_width() < 900.0;
            if compact {
                ui.label(
                    egui::RichText::new("ASSEMBLER A/B · 3 s")
                        .strong()
                        .size(11.0)
                        .color(ACCENT),
                );
                ui.add_space(4.0);
                let card_width = (ui.available_width() - 2.0).max(220.0);
                if draw_slot_card(ui, "A", summary_a.as_ref(), card_width) {
                    state.clip_a_id = None;
                    state.message = None;
                }
                ui.add_space(3.0);
                if draw_slot_card(ui, "B", summary_b.as_ref(), card_width) {
                    state.clip_b_id = None;
                    state.message = None;
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    draw_actions(
                        ui,
                        ctx,
                        workspace,
                        state,
                        eligible_preview,
                        eligibility_error,
                        incomplete_reason,
                    );
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("ASSEMBLER A/B")
                            .strong()
                            .size(10.0)
                            .color(ACCENT),
                    );
                    if draw_slot_card(ui, "A", summary_a.as_ref(), 330.0) {
                        state.clip_a_id = None;
                        state.message = None;
                    }
                    if draw_slot_card(ui, "B", summary_b.as_ref(), 330.0) {
                        state.clip_b_id = None;
                        state.message = None;
                    }
                    draw_actions(
                        ui,
                        ctx,
                        workspace,
                        state,
                        eligible_preview,
                        eligibility_error,
                        incomplete_reason,
                    );
                });
            }
        });
}

fn draw_slot_card(
    ui: &mut egui::Ui,
    role: &str,
    summary: Option<&ClipSummary>,
    width: f32,
) -> bool {
    let is_a = role == "A";
    let accent = if is_a { ACCENT } else { B_ACCENT };
    let fill = if is_a { A_FILL } else { B_FILL };
    let mut remove = false;
    ui.allocate_ui_with_layout(
        egui::vec2(width, 52.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, accent))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(7, 4))
                .show(ui, |ui| {
                    ui.set_width((width - 16.0).max(190.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(role).strong().color(accent));
                        if let Some(summary) = summary {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&summary.title).strong().color(TEXT),
                                )
                                .truncate(),
                            );
                            if ui
                                .small_button("×")
                                .on_hover_text(format!("Retirer {role}"))
                                .clicked()
                            {
                                remove = true;
                            }
                        } else {
                            ui.label(egui::RichText::new("Choisir dans la timeline").color(MUTED));
                        }
                    });
                    if let Some(summary) = summary {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&summary.details).size(9.5).color(MUTED),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.small("Le premier clip choisi remplit A; le second remplit B.");
                    }
                });
        },
    );
    remove
}

fn draw_actions(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut VideoAbAssemblyUiState,
    preview: Option<&VideoAbAssemblyPreview>,
    eligibility_error: Option<&str>,
    incomplete_reason: Option<&str>,
) {
    if ui
        .add_enabled(
            state.clip_a_id.is_some() && state.clip_b_id.is_some(),
            egui::Button::new("Inverser A/B"),
        )
        .on_hover_text("Échanger les rôles A et B sans déplacer la paire.")
        .clicked()
    {
        std::mem::swap(&mut state.clip_a_id, &mut state.clip_b_id);
        state.message = None;
    }

    let status = if let Some(preview) = preview {
        format!(
            "{} · {} · {} segments · {:.3} s",
            preview.sequence_name,
            preview.track_name,
            preview.segment_count,
            preview.duration_us as f64 / 1_000_000.0,
        )
    } else {
        eligibility_error
            .or(incomplete_reason)
            .unwrap_or("Cette paire ne peut pas être assemblée.")
            .to_owned()
    };
    let status = state.message.as_deref().unwrap_or(&status);
    let status_color = if preview.is_some() {
        SUCCESS
    } else if eligibility_error.is_some() || incomplete_reason.is_some() {
        ERROR
    } else {
        MUTED
    };
    ui.add(egui::Label::new(egui::RichText::new(status).size(10.0).color(status_color)).truncate());

    let create = ui
        .add_enabled(
            preview.is_some(),
            egui::Button::new("Créer l’alternance").fill(ACCENT),
        )
        .on_hover_text(
            eligibility_error
                .or(incomplete_reason)
                .unwrap_or("Remplacer la paire choisie par l’alternance A/B."),
        );
    if create.clicked()
        && let (Some(clip_a_id), Some(clip_b_id)) =
            (state.clip_a_id.as_deref(), state.clip_b_id.as_deref())
    {
        if workspace
            .composition
            .assemble_video_ab(clip_a_id, clip_b_id)
        {
            workspace.is_playing = false;
            state.reset();
            ctx.request_repaint();
        } else {
            state.message = workspace.composition.error.clone();
            ctx.request_repaint();
        }
    }

    if ui.button("Annuler").clicked() {
        state.reset();
        ctx.request_repaint();
    }
}

fn clip_summary(composition: &Composition, clip_id: &str) -> ClipSummary {
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let name = composition
            .asset(&clip.asset_id)
            .map(|asset| asset.name.clone())
            .unwrap_or_else(|| "Média vidéo absent".into());
        let rate = composition.video_playback_rate(clip_id);
        let source_duration = scale_video_time_us(clip.duration_us, rate);
        let source_out = clip.source_in_us.saturating_add(source_duration);
        return ClipSummary {
            title: format!("Vidéo · {name}"),
            details: format!(
                "source {}–{} s · timeline {}–{} s · {:.2}×",
                format_us(clip.source_in_us),
                format_us(source_out),
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us)),
                rate,
            ),
            is_video: true,
        };
    }
    if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return ClipSummary {
            title: format!(
                "Image · {}",
                composition
                    .asset(&clip.asset_id)
                    .map_or("Média absent", |asset| asset.name.as_str())
            ),
            details: format!(
                "timeline {}–{} s",
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us))
            ),
            is_video: false,
        };
    }
    if let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return ClipSummary {
            title: "Texte".into(),
            details: format!(
                "timeline {}–{} s",
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us))
            ),
            is_video: false,
        };
    }
    if let Some(clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return ClipSummary {
            title: format!(
                "Audio · {}",
                composition
                    .asset(&clip.asset_id)
                    .map_or("Média absent", |asset| asset.name.as_str())
            ),
            details: format!(
                "timeline {}–{} s",
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us))
            ),
            is_video: false,
        };
    }
    ClipSummary {
        title: "Clip absent".into(),
        details: "Ce clip a quitté la composition.".into(),
        is_video: false,
    }
}

fn format_us(time_us: i64) -> String {
    format!("{:.3}", time_us as f64 / 1_000_000.0)
}
