//! Precise source bounds and navigation for the native rush editor.
use super::egui;
use crate::editing_studio::{TimelineEdit, Workspace};

#[derive(Clone)]
struct VideoBoundsDraft {
    original: (i64, i64, i64),
    values: (i64, i64, i64),
}

fn preview_mode_id(workspace: &Workspace) -> egui::Id {
    egui::Id::new((
        "studio-expanded-preview",
        &workspace.project_id,
        workspace
            .composition
            .active
            .as_ref()
            .map(|c| &c.composition_id),
    ))
}

pub(super) fn preview_expanded(ctx: &egui::Context, workspace: &Workspace) -> bool {
    ctx.data(|data| data.get_temp::<bool>(preview_mode_id(workspace)))
        .unwrap_or(false)
}

pub(super) fn set_preview_expanded(ctx: &egui::Context, workspace: &Workspace, expanded: bool) {
    ctx.data_mut(|data| data.insert_temp(preview_mode_id(workspace), expanded));
}

pub(super) fn expanded_preview_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut Workspace,
) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Retour au montage").clicked() {
            set_preview_expanded(ctx, workspace, false);
        }
        let seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
        let (frame, duration) =
            workspace
                .composition
                .active
                .as_ref()
                .map_or((1.0 / 30.0, 0.0), |c| {
                    (
                        c.fps_den.max(1) as f64 / c.fps_num.max(1) as f64,
                        c.duration_us() as f64 / 1_000_000.0,
                    )
                });
        if ui.small_button("−1 image").clicked() {
            seek(workspace, seconds - frame);
        }
        if ui.small_button("+1 image").clicked() {
            seek(workspace, seconds + frame);
        }
        let mut entry = seconds;
        if ui
            .add(
                egui::DragValue::new(&mut entry)
                    .range(0.0..=duration)
                    .speed(frame)
                    .min_decimals(3)
                    .max_decimals(6)
                    .suffix(" s"),
            )
            .changed()
        {
            seek(workspace, entry);
        }
        if ui
            .add_enabled(
                workspace.composition.can_split_selected(),
                egui::Button::new("Couper au curseur"),
            )
            .clicked()
        {
            workspace.composition.split_selected();
        }
        if ui
            .add_enabled(
                workspace.composition.can_undo(),
                egui::Button::new("Annuler"),
            )
            .clicked()
        {
            workspace.composition.undo();
        }
    });
}

pub(super) fn video_inspector(ui: &mut egui::Ui, workspace: &mut Workspace) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(clip) = composition.video_clips.iter().find(|clip| {
        Some(clip.clip_id.as_str()) == workspace.composition.selected_clip_id.as_deref()
    }) else {
        return;
    };
    let Some(asset) = composition.asset(&clip.asset_id) else {
        return;
    };
    let clip_id = clip.clip_id.clone();
    let original = (clip.start_us, clip.source_in_us, clip.duration_us);
    let id = egui::Id::new(("studio-video-bounds", &composition.composition_id, &clip_id));
    let mut draft = ui
        .data_mut(|data| data.get_temp::<VideoBoundsDraft>(id))
        .filter(|draft| draft.original == original)
        .unwrap_or(VideoBoundsDraft {
            original,
            values: original,
        });
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.add(egui::Label::new(&asset.name).truncate())
        .on_hover_text(format!(
            "CLIP VIDÉO · {} × {} · {:.3} i/s\nSource disponible : {:.3} s\n{}",
            asset.width,
            asset.height,
            asset.fps_num as f64 / asset.fps_den.max(1) as f64,
            asset.duration_us as f64 / 1_000_000.0,
            asset.path
        ));
    seconds_field(ui, "Position timeline", &mut draft.values.0, false);
    seconds_field(ui, "Entrée source", &mut draft.values.1, false);
    seconds_field(ui, "Durée", &mut draft.values.2, true);
    let apply = ui
        .add_enabled(
            draft.values != original,
            egui::Button::new("Appliquer les bornes"),
        )
        .on_hover_text("Le fichier source reste intact. Annuler restaure le montage précédent.")
        .clicked();
    ui.data_mut(|data| data.insert_temp(id, draft.clone()));
    if apply {
        workspace.composition.apply_edit(TimelineEdit::SetBounds {
            clip_id,
            start_us: draft.values.0,
            source_in_us: draft.values.1,
            duration_us: draft.values.2,
        });
    }
}

fn seconds_field(ui: &mut egui::Ui, label: &str, time_us: &mut i64, positive: bool) {
    let mut seconds = *time_us as f64 / 1_000_000.0;
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        if ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .speed(0.001)
                    .range((if positive { 0.000001 } else { 0.0 })..=21_600.0)
                    .min_decimals(3)
                    .max_decimals(6)
                    .suffix(" s"),
            )
            .changed()
        {
            *time_us = (seconds * 1_000_000.0).round() as i64;
        }
    });
}

pub(super) fn seek(workspace: &mut Workspace, seconds: f64) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let frame =
        (seconds.max(0.0) * composition.fps_num as f64 / composition.fps_den.max(1) as f64).round();
    let time_us = (frame * 1_000_000.0 * composition.fps_den.max(1) as f64
        / composition.fps_num.max(1) as f64)
        .round() as i64;
    workspace.composition.set_playhead_us(time_us);
    workspace.current_time_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let _ = workspace
        .player
        .command("seek", Some(workspace.current_time_seconds));
}

pub(super) fn zoom(workspace: &mut Workspace, factor: f32, duration: f64, anchor: f64, ratio: f64) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |c| c.fps_num as f64 / c.fps_den.max(1) as f64);
    let min_span = (8.0 / fps).max(0.1).min(duration);
    let max_zoom = (duration / min_span).max(1.0) as f32;
    workspace.timeline_zoom = (workspace.timeline_zoom * factor).clamp(1.0, max_zoom);
    let span = duration / workspace.timeline_zoom as f64;
    workspace.timeline_start_seconds =
        (anchor - ratio.clamp(0.0, 1.0) * span).clamp(0.0, (duration - span).max(0.0));
}

pub(super) fn zoom_at_playhead(workspace: &mut Workspace, factor: f32, duration: f64) {
    let old_span = duration / workspace.timeline_zoom.max(1.0) as f64;
    let anchor = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let ratio = ((anchor - workspace.timeline_start_seconds) / old_span).clamp(0.0, 1.0);
    zoom(workspace, factor, duration, anchor, ratio);
}

pub(super) fn normalize_view(workspace: &mut Workspace, duration: f64) {
    if !workspace.timeline_zoom.is_finite() || workspace.timeline_zoom < 1.0 {
        workspace.timeline_zoom = 1.0;
    }
    let start = workspace.timeline_start_seconds;
    zoom(workspace, 1.0, duration, start, 0.0);
}

pub(super) fn navigation(ui: &mut egui::Ui, workspace: &mut Workspace, duration: f64) {
    let span = duration / workspace.timeline_zoom.max(1.0) as f64;
    let max_start = (duration - span).max(0.0);
    workspace.timeline_start_seconds = workspace.timeline_start_seconds.clamp(0.0, max_start);
    if max_start > 0.000001 {
        ui.horizontal(|ui| {
            ui.small("Défilement");
            ui.spacing_mut().slider_width = (ui.available_width() - 210.0).max(80.0);
            ui.add(
                egui::Slider::new(&mut workspace.timeline_start_seconds, 0.0..=max_start)
                    .show_value(false),
            )
            .on_hover_text("Déplacer la fenêtre visible dans le montage");
            ui.small(format!(
                "{:.3}–{:.3} s",
                workspace.timeline_start_seconds,
                workspace.timeline_start_seconds + span
            ));
        });
    }
    ui.small("Ctrl + molette : zoom · molette : défilement · Ctrl+B : couper · Suppr : supprimer");
}

pub(super) fn toolbar(ui: &mut egui::Ui, workspace: &mut Workspace, duration: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("TIMELINE");
        if ui.add_enabled(workspace.composition.can_undo(), egui::Button::new("Annuler")).clicked() {
            workspace.composition.undo();
        }
        if ui.add_enabled(workspace.composition.can_redo(), egui::Button::new("Rétablir")).clicked() {
            workspace.composition.redo();
        }
        if ui.add_enabled(workspace.composition.can_split_selected(), egui::Button::new("Couper")).clicked() {
            workspace.composition.split_selected();
        }
        if ui.add_enabled(workspace.composition.selected_clip_id.is_some(), egui::Button::new("Supprimer")).on_hover_text("Retirer la sélection en laissant sa place vide").clicked() {
            workspace.composition.remove_selected();
        }
        if ui.add_enabled(workspace.composition.selected_clip_id.is_some(), egui::Button::new("Supprimer et raccorder"))
            .on_hover_text("Retirer cet intervalle sur toutes les pistes, puis raccorder les extraits suivants").clicked() {
            workspace.composition.remove_selected_with_ripple(true);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let frame_seconds = workspace
            .composition
            .active
            .as_ref()
            .map_or(1.0 / 30.0, |c| {
                c.fps_den.max(1) as f64 / c.fps_num.max(1) as f64
            });
        let seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
        if ui.small_button("−1 image").clicked() {
            seek(workspace, seconds - frame_seconds);
        }
        if ui.small_button("+1 image").clicked() {
            seek(workspace, seconds + frame_seconds);
        }
        let mut entry = seconds;
        if ui
            .add(
                egui::DragValue::new(&mut entry)
                    .range(0.0..=duration)
                    .speed(frame_seconds)
                    .min_decimals(3)
                    .max_decimals(6)
                    .suffix(" s"),
            )
            .changed()
        {
            seek(workspace, entry);
        }
        ui.separator();
        ui.label("Zoom");
        if ui.small_button("−").clicked() {
            zoom_at_playhead(workspace, 1.0 / 1.4, duration);
        }
        if ui.small_button("+").clicked() {
            zoom_at_playhead(workspace, 1.4, duration);
        }
        let mut value = workspace.timeline_zoom;
        if ui
            .add(
                egui::DragValue::new(&mut value)
                    .range(1.0..=1_000_000.0)
                    .speed(0.2)
                    .suffix("×"),
            )
            .changed()
        {
            zoom_at_playhead(
                workspace,
                value / workspace.timeline_zoom.max(1.0),
                duration,
            );
        }
        if ui.small_button("Ajuster").clicked() {
            workspace.timeline_zoom = 1.0;
            workspace.timeline_start_seconds = 0.0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_can_reach_frames_in_a_long_rush_without_losing_anchor() {
        let mut workspace = Workspace::default();
        zoom(&mut workspace, 100_000.0, 3600.0, 1800.0, 0.5);
        let span = 3600.0 / workspace.timeline_zoom as f64;
        assert!(span < 0.3);
        assert!((workspace.timeline_start_seconds + span / 2.0 - 1800.0).abs() < 0.001);
        zoom(&mut workspace, f32::NAN, 3600.0, 1800.0, 0.5);
        assert!(workspace.timeline_zoom.is_finite());
    }
}
