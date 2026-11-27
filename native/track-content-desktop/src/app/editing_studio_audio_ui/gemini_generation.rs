use super::super::editing_studio_theme::*;
use super::{
    super::editing_studio_ui::gemini_voiceover_bridge::{
        GeminiVoiceoverAction as Action, GeminiVoiceoverBridgeState as BridgeState,
        GeminiVoiceoverPurpose as Purpose, GeminiVoiceoverStatus as Status,
    },
    super::{app_state::EditingStudioUiState, egui},
    gemini_preview::GeminiPreview,
};
use crate::editing_studio::Workspace as StudioWorkspace;
use std::path::PathBuf;

#[derive(Default)]
pub(in crate::app) struct GeminiPanelState {
    preview: GeminiPreview,
    preview_path: Option<PathBuf>,
    test_approved: bool,
    narration_approved: bool,
}

pub(crate) fn request_action(state: &mut BridgeState, action: Action) {
    state.action = Some(action);
}

/// The single shared approval path used by the panel and the live command.
pub(crate) fn approve_test_result(
    state: &mut BridgeState,
    panel: &mut GeminiPanelState,
) -> Result<(), String> {
    if state.status != Status::ReadyToInsert
        || state.result_purpose != Some(Purpose::Test)
        || state.result_path.is_none()
    {
        return Err("Aucun essai Gemini prêt à être validé.".into());
    }
    state.approved_result_signature = state.result_signature.clone();
    state.approved_result_purpose = Some(Purpose::Test);
    panel.test_approved = true;
    Ok(())
}

pub(crate) fn approve_narration_result(
    state: &mut BridgeState,
    panel: &mut GeminiPanelState,
) -> Result<(), String> {
    if state.status != Status::ReadyToInsert
        || state.result_purpose != Some(Purpose::Narration)
        || state.result_path.is_none()
    {
        return Err("Aucune narration Gemini prête à être validée.".into());
    }
    state.approved_result_signature = state.result_signature.clone();
    state.approved_result_purpose = Some(Purpose::Narration);
    panel.narration_approved = true;
    Ok(())
}

impl GeminiPanelState {
    pub(in crate::app) fn clear_approvals(&mut self) {
        self.test_approved = false;
        self.narration_approved = false;
    }

    pub(in crate::app) fn narration_is_approved(&self) -> bool {
        self.narration_approved
    }

    pub(in crate::app) fn test_is_approved(&self) -> bool {
        self.test_approved
    }

    pub(in crate::app) fn suspend_preview(&mut self) {
        if self.preview_path.is_some() {
            self.preview.clear();
            self.preview_path = None;
        }
    }
}

pub(super) fn prepare_for_open(workspace: &StudioWorkspace, editor: &mut EditingStudioUiState) {
    let state = &mut editor.gemini_voiceover;
    let busy = matches!(
        state.status,
        Status::Planning | Status::DryRun | Status::Generating | Status::Importing
    );
    let composition_id = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.composition_id.as_str())
        .unwrap_or("");
    if !busy
        && !state.project_id.is_empty()
        && (state.project_id != workspace.project_id || state.composition_id != composition_id)
    {
        *state = Default::default();
        editor.gemini_voiceover_ui = Default::default();
    }
}

pub(super) fn render_content(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor: &mut EditingStudioUiState,
    scroll_max_height: f32,
    other_provider_busy: bool,
    close_requested: &mut bool,
) {
    let candidate_mode = editor.audio_tts_candidate_mode && editor.audio_tts_project_result.is_none();
    let state = &mut editor.gemini_voiceover;
    let panel = &mut editor.gemini_voiceover_ui;
    if state.voice.is_empty() {
        state.voice = "Kore".into();
    }
    if state.model.is_empty() {
        state.model = "gemini-3.8-flash-tts".into();
    }
    if state.authorization.is_empty() {
        state.authorization = "demande-explicite".into();
    }
    let composition_id = workspace
        .composition
        .active
        .as_ref()
        .map(|c| c.composition_id.clone())
        .unwrap_or_default();
    if state.project_id.is_empty() && state.composition_id.is_empty() {
        state.project_id = workspace.project_id.clone();
        state.composition_id = composition_id.clone();
    }
    let context_valid = !composition_id.is_empty()
        && workspace.project_id == state.project_id
        && composition_id == state.composition_id;
    let busy = matches!(
        state.status,
        Status::Planning | Status::DryRun | Status::Generating | Status::Importing
    );
    if state.result_path != panel.preview_path {
        panel.preview.clear();
        panel.narration_approved = false;
        panel.preview_path = state.result_path.clone();
        if let Some(path) = state.result_path.clone() {
            panel.preview.load(path, ctx);
        }
    }
    panel.preview.poll(ctx);

    let mut changed = false;
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("gemini-voiceover-scroll")
        .max_height(scroll_max_height)
        .show(ui, |ui| {
                    ui.label(egui::RichText::new(if candidate_mode { "Génération directe · dépôt sur la timeline comme prise candidate" } else { "1  Essai     ›     2  Narration     ›     3  Timeline" }).color(ACCENT()));
                    if other_provider_busy {
                        ui.colored_label(
                            WARNING(),
                            "Edge TTS est en cours. Termine cette opération avant de lancer Google Gemini.",
                        );
                    }
                    ui.add_space(10.0);
                    if !context_valid { ui.colored_label(ERROR(), "Le projet ou la composition a changé. Ferme cette fenêtre et recommence."); }
                    ui.label(egui::RichText::new("Texte de narration").strong().color(TEXT()));
                    changed |= ui.add_enabled(!busy && context_valid, egui::TextEdit::multiline(&mut state.text).desired_rows(5).desired_width(f32::INFINITY).hint_text("Texte complet à faire lire…")).changed();
                    ui.small(format!("{} caractères · essai limité aux 1 500 premiers caractères", state.text.chars().count()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Voix");
                        ui.add_enabled_ui(!busy && context_valid, |ui| {
                            let before = state.voice.clone();
                            egui::ComboBox::from_id_salt("gemini-voice").selected_text(&state.voice).show_ui(ui, |ui| {
                                for voice in ["Achernar", "Achird", "Algenib", "Algieba", "Alnilam", "Aoede", "Autonoe", "Callirrhoe", "Charon", "Despina", "Enceladus", "Erinome", "Fenrir", "Gacrux", "Iapetus", "Kore", "Laomedeia", "Leda", "Orus", "Pulcherrima", "Puck", "Rasalgethi", "Sadachbia", "Sadaltager", "Schedar", "Sulafat", "Umbriel", "Vindemiatrix", "Zephyr", "Zubenelgenubi"] { ui.selectable_value(&mut state.voice, voice.to_owned(), voice); }
                            });
                            changed |= before != state.voice;
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label("Modèle");
                        ui.add_enabled_ui(!busy && context_valid, |ui| {
                            let before = state.model.clone();
                            egui::ComboBox::from_id_salt("gemini-model").selected_text(if state.model == "gemini-3.8-flash-lite-tts" { "Gemini 3.8 Flash-Lite TTS" } else { "Gemini 3.8 Flash TTS" }).show_ui(ui, |ui| {
                                ui.selectable_value(&mut state.model, "gemini-3.8-flash-tts".to_owned(), "Gemini 3.8 Flash TTS");
                                ui.selectable_value(&mut state.model, "gemini-3.8-flash-lite-tts".to_owned(), "Gemini 3.8 Flash-Lite TTS");
                            });
                            changed |= before != state.model;
                        });
                    });
                    ui.small("La langue est détectée automatiquement à partir du texte.");
                    ui.add_space(8.0);
                    ui.label("Consigne de style en anglais");
                    changed |= ui.add_enabled(!busy && context_valid, egui::TextEdit::multiline(&mut state.style).desired_rows(2).desired_width(f32::INFINITY).hint_text("calm and documentary")).changed();
                    ui.small(format!("{} / 500 caractères", state.style.chars().count()));
                    ui.small("Pas de clé à coller ici : le moteur lit la variable Windows GEMINI_API_KEY.");
                    if let Some(error) = &state.error { ui.colored_label(ERROR(), error); }
                    if let Some(notice) = &state.notice { ui.label(notice); }
                    if busy {
                        ui.horizontal(|ui| { ui.spinner(); ui.label("Opération en cours…"); });
                        ui.small("Masquer cette fenêtre ne stoppe pas la requête déjà envoyée.");
                    }
                    if state.result_path.is_some() && !changed { ui.separator(); panel.preview.show(ui); }
        });
    ui.separator();
    if changed {
        panel.test_approved = false;
        panel.narration_approved = false;
        panel.preview.clear();
        panel.preview_path = None;
        state.approved_result_signature.clear();
        state.approved_result_purpose = None;
        request_action(state, Action::Reset);
    }
    ui.colored_label(
        WARNING(),
        "Projet AI Studio en offre gratuite uniquement. Le texte est envoyé à Google; les entrées et sorties peuvent servir à améliorer ses produits et être examinées par des personnes. Générer autorise cet envoi.",
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button(if busy { "Masquer" } else { "Fermer" }).clicked() {
            *close_requested = true;
        }
        let text_valid = !state.text.trim().is_empty()
            && state.text.chars().count() <= 20_000
            && state.style.chars().count() <= 500;
        if !candidate_mode
            && ui
                .add_enabled(
                    !busy && !other_provider_busy && context_valid && text_valid && !changed,
                    egui::Button::new("Tester la voix"),
                )
                .clicked()
        {
            panel.test_approved = false;
            panel.narration_approved = false;
            request_action(state, Action::GenerateTest);
        }
        if candidate_mode
            && ui
                .add_enabled(
                    !busy && !other_provider_busy && context_valid && text_valid && !changed,
                    egui::Button::new(if editor.audio_tts_candidate_replace_clip_id.is_some() {
                        "Régénérer la prise candidate"
                    } else {
                        "Générer une prise candidate"
                    })
                    .fill(ACCENT()),
                )
                .clicked()
        {
            panel.narration_approved = false;
            request_action(state, Action::GenerateNarration);
        }
        if !candidate_mode
            && state.result_purpose == Some(Purpose::Test)
            && panel.preview.listened
            && !panel.test_approved
            && !busy
        {
            if ui.button("Valider l’essai").clicked() {
                let _ = approve_test_result(state, panel);
            }
        }
        if !candidate_mode
            && panel.test_approved
            && state.approved_result_purpose == Some(Purpose::Test)
            && !panel.narration_approved
            && ui
                .add_enabled(
                    !busy && !other_provider_busy && context_valid && text_valid && !changed,
                    egui::Button::new("Générer la narration"),
                )
                .clicked()
        {
            request_action(state, Action::GenerateNarration);
        }
        let can_approve = state.status == Status::ReadyToInsert
            && state.result_purpose == Some(Purpose::Narration)
            && panel.preview.listened
            && !busy
            && context_valid
            && !changed
            && state.result_path.is_some();
        if !candidate_mode && can_approve && !panel.narration_approved && ui.button("Valider la narration").clicked() {
            let _ = approve_narration_result(state, panel);
        }
        let can_insert = panel.narration_approved
            && state.approved_result_purpose == Some(Purpose::Narration)
            && state.status == Status::ReadyToInsert
            && context_valid
            && !changed;
        if !candidate_mode && ui
            .add_enabled(
                can_insert,
                egui::Button::new("Insérer dans la timeline").fill(if can_insert {
                    ACCENT()
                } else {
                    PANEL()
                }),
            )
            .clicked()
        {
            request_action(state, Action::Insert);
        }
    });
}
