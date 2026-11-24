use std::collections::BTreeMap;

use super::super::{app_state::EditingStudioUiState, editing_studio_theme::*, egui};

const VOICE_SETTINGS: [(&str, &str, i32, i32, &str); 6] = [
    ("rate", "Cadence", -30, 30, "%"),
    ("pitch", "Tonalité", -40, 40, "Hz"),
    ("volume", "Volume", -20, 20, "%"),
    ("bass", "Graves", -6, 6, "dB"),
    ("presence", "Présence", -6, 6, "dB"),
    ("brilliance", "Brillance", -6, 6, "dB"),
];

pub(super) fn render_voice_settings(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> bool {
    let normalized = effective_settings(editor_ui);
    if normalized != editor_ui.audio_tts_settings {
        editor_ui.audio_tts_settings = normalized;
    }

    let mut changed = false;
    egui::CollapsingHeader::new(
        egui::RichText::new("Réglages vocaux")
            .small()
            .color(TEXT_MUTED()),
    )
    .id_salt("audio-tts-vocal-settings")
    .default_open(false)
    .show(ui, |ui| {
        ui.add_space(4.0);
        ui.columns(2, |columns| {
            for (index, (key, label, min, max, unit)) in VOICE_SETTINGS.into_iter().enumerate() {
                let value = editor_ui
                    .audio_tts_settings
                    .entry(key.to_owned())
                    .or_default();
                let setting_label = format!("{label} · {value} {unit}");
                columns[index % 2].horizontal(|ui| {
                    ui.label(egui::RichText::new(setting_label).small().color(TEXT_MUTED()));
                    changed |= ui
                        .add_enabled(!busy, egui::DragValue::new(value).range(min..=max).speed(1))
                        .changed();
                });
            }
        });
    });
    changed
}

pub(super) fn effective_settings(editor_ui: &EditingStudioUiState) -> BTreeMap<String, i32> {
    VOICE_SETTINGS
        .into_iter()
        .map(|(key, _, _, _, _)| {
            (
                key.to_owned(),
                editor_ui
                    .audio_tts_settings
                    .get(key)
                    .copied()
                    .unwrap_or_default(),
            )
        })
        .collect()
}
