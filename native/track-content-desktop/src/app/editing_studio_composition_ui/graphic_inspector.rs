use super::{StudioWorkspace, egui};

pub(super) fn show(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let editor = &mut workspace.composition;
    let Some(clip_id) = editor.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    let Some(clip) = composition
        .graphic_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return;
    };
    let editable = !editor.read_only()
        && !composition
            .tracks
            .iter()
            .any(|track| track.track_id == clip.track_id && track.locked);
    let (mut x, mut y) = (clip.x_percent, clip.y_percent);
    ui.strong(&clip.label);
    ui.add_space(8.0);
    let mut changed = false;
    ui.add_enabled_ui(editable, |ui| {
        egui::Grid::new("studio-graphic-placement")
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Position X");
                changed |= ui.add(position_control(&mut x)).changed();
                ui.end_row();
                ui.label("Position Y");
                changed |= ui.add(position_control(&mut y)).changed();
                ui.end_row();
            });
    });
    if changed {
        editor.update_graphic_clip_position(&clip_id, x, y);
    }
}

fn position_control(value: &mut f32) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .range(0.0..=100.0)
        .speed(0.2)
        .fixed_decimals(1)
        .suffix(" %")
}
