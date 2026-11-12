use super::super::{
    app_state::EditingStudioUiState,
    editing_studio_ui::gemini_voiceover_bridge::GeminiVoiceoverStatus, egui,
};
use crate::editing_studio::Workspace as StudioWorkspace;

const OPENED_FRAME_ID: &str = "audio-voice-generator-opened-frame";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AudioVoiceGeneratorProvider {
    #[default]
    EdgeTts,
    Gemini,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AudioVoiceGeneratorState {
    pub(in crate::app) open: bool,
    pub(in crate::app) provider: AudioVoiceGeneratorProvider,
}

pub(super) fn open(
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    provider: AudioVoiceGeneratorProvider,
) {
    if provider == AudioVoiceGeneratorProvider::EdgeTts
        && editor_ui.audio_tts_variants.is_empty()
        && editor_ui.audio_tts_settings.is_empty()
    {
        editor_ui.audio_tts_profile = "natural".to_owned();
        editor_ui.audio_tts_settings = super::super::voice_tts_profile_settings("natural");
    }

    editor_ui.audio_voice_generator.open = true;
    editor_ui.audio_voice_generator.provider = provider;
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::new(OPENED_FRAME_ID), true);
    });
}

pub(super) fn close(editor_ui: &mut EditingStudioUiState) {
    editor_ui.audio_voice_generator.open = false;
    super::tts_generation::close_tts_audio_preview(editor_ui, false);
    editor_ui.gemini_voiceover_ui.suspend_preview();
}

pub(super) fn take_opened_this_frame(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| {
        data.remove_temp::<bool>(egui::Id::new(OPENED_FRAME_ID))
            .unwrap_or(false)
    })
}

pub(super) fn render(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    studio_bounds: egui::Rect,
) {
    super::tts_generation::render_tts_generation_modal(ctx, workspace, editor_ui, studio_bounds);
}

pub(super) fn provider_is_busy(
    provider: AudioVoiceGeneratorProvider,
    editor: &EditingStudioUiState,
) -> bool {
    match provider {
        AudioVoiceGeneratorProvider::EdgeTts => matches!(
            editor.audio_tts_status,
            super::super::app_state::AudioTtsStatus::Preflight
                | super::super::app_state::AudioTtsStatus::Generating
        ),
        AudioVoiceGeneratorProvider::Gemini => matches!(
            editor.gemini_voiceover.status,
            GeminiVoiceoverStatus::Planning
                | GeminiVoiceoverStatus::DryRun
                | GeminiVoiceoverStatus::Generating
                | GeminiVoiceoverStatus::Importing
        ),
    }
}

pub(super) fn provider_is_ready(
    provider: AudioVoiceGeneratorProvider,
    editor: &EditingStudioUiState,
) -> bool {
    match provider {
        AudioVoiceGeneratorProvider::EdgeTts => {
            editor.audio_tts_status == super::super::app_state::AudioTtsStatus::Ready
        }
        AudioVoiceGeneratorProvider::Gemini => {
            editor.gemini_voiceover.status == GeminiVoiceoverStatus::ReadyToInsert
        }
    }
}
