use super::{
    TrackContentApp,
    app_state::{AudioTtsStatus, EditingStudioUiState, EditingStudioView, VoiceoverCandidateDraft},
    editing_studio_ui::gemini_voiceover_bridge::{
        GeminiVoiceoverAction as Action, GeminiVoiceoverPurpose as Purpose,
        GeminiVoiceoverStatus as Status,
    },
};
use crate::agent_runtime::contract::{StudioAudioTtsOperation, StudioTtsPurpose};
use eframe::egui;

pub(super) fn apply(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
    project_id: &str,
    operation: &StudioAudioTtsOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let editor = &mut app.workspaces.editing_studio_ui;
    match operation {
        StudioAudioTtsOperation::Open {
            text,
            purpose,
            voice,
            language,
            profile,
        }
        | StudioAudioTtsOperation::Generate {
            text,
            purpose,
            voice,
            language,
            profile,
        } => {
            if matches!(editor.audio_tts_status, AudioTtsStatus::Preflight | AudioTtsStatus::Generating)
                || editor.audio_tts_duo.active
                || super::editing_studio_audio_ui::gemini_voiceover_is_busy(editor)
            {
                return Err("Une synthèse vocale est déjà en cours.".into());
            }
            configure_request(editor, project_id, text, purpose, voice, language, profile);
            super::editing_studio_audio_ui::open_tts_generation_modal(ctx, editor);
            editor.audio_voice_generator.provider =
                super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::EdgeTts;
            editor.audio_tts_candidate_mode = false;
            if matches!(operation, StudioAudioTtsOperation::Generate { .. }) {
                let purpose = match purpose {
                    StudioTtsPurpose::Audition => "audition",
                    StudioTtsPurpose::Narration => "narration",
                };
                super::editing_studio_audio_ui::start_edge_tts_generation(
                    &app.workspaces.editing_studio,
                    editor,
                    purpose,
                    false,
                );
            }
        }
        StudioAudioTtsOperation::Approve {} => {
            if editor.audio_tts_project_id != project_id
                || editor.audio_tts_status != AudioTtsStatus::Ready
                || editor.audio_tts_result_path.is_none()
                || editor.audio_tts_result_request_id.is_none()
                || !editor.audio_tts_result_matches_request()
                || !editor.audio_tts_can_be_approved()
            {
                return Err(
                    "Aucun résultat TTS du projet demandé n’est prêt à être validé.".into(),
                );
            }
            editor.audio_tts_approve_requested = true;
        }
        StudioAudioTtsOperation::Insert {} => {
            if editor.audio_tts_project_id != project_id
                || editor.audio_tts_status != AudioTtsStatus::Ready
                || editor.audio_tts_purpose != "narration"
                || editor.audio_tts_result_purpose != "narration"
                || !editor.audio_tts_result_approved
                || editor.audio_tts_result_path.is_none()
                || editor.audio_tts_result_request_id.is_none()
                || !editor.audio_tts_result_matches_request()
                || editor.audio_tts_result_text.as_deref() != Some(editor.audio_tts_text.as_str())
            {
                return Err(
                    "Aucune narration TTS validée du projet demandé n’est prête à être insérée."
                        .into(),
                );
            }
            editor.audio_tts_insert_requested = true;
        }
        StudioAudioTtsOperation::Close {} => {
            super::editing_studio_audio_ui::close_audio_voice_generator(editor);
            return Ok(());
        }
        StudioAudioTtsOperation::OpenGemini {
            text,
            voice,
            style,
            model,
            max_chars_per_chunk,
        } => {
            ensure_voice_engine_free(editor)?;
            let composition_id = active_composition_id(
                &app.workspaces.editing_studio.composition,
                project_id,
            )?;
            configure_gemini_request(
                editor,
                project_id,
                &composition_id,
                text,
                voice,
                style,
                model,
                max_chars_per_chunk,
            );
            super::editing_studio_audio_ui::open_audio_voice_generator(
                ctx,
                editor,
                super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::Gemini,
            );
        }
        StudioAudioTtsOperation::GenerateGemini {
            text,
            purpose,
            voice,
            style,
            model,
            max_chars_per_chunk,
            ..
        } => {
            ensure_voice_engine_free(editor)?;
            let composition_id = active_composition_id(
                &app.workspaces.editing_studio.composition,
                project_id,
            )?;
            configure_gemini_request(
                editor,
                project_id,
                &composition_id,
                text,
                voice,
                style,
                model,
                max_chars_per_chunk,
            );
            editor.gemini_voiceover.action = Some(match purpose {
                StudioTtsPurpose::Audition => Action::GenerateTest,
                StudioTtsPurpose::Narration => Action::GenerateNarration,
            });
            super::editing_studio_audio_ui::open_audio_voice_generator(
                ctx,
                editor,
                super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::Gemini,
            );
        }
        StudioAudioTtsOperation::ApproveGemini { purpose } => {
            let composition_id = active_composition_id(
                &app.workspaces.editing_studio.composition,
                project_id,
            )?;
            ensure_gemini_context(editor, project_id, &composition_id)?;
            let (state, panel) = (
                &mut editor.gemini_voiceover,
                &mut editor.gemini_voiceover_ui,
            );
            match purpose {
                StudioTtsPurpose::Audition => {
                    super::editing_studio_audio_ui::approve_test_result(state, panel)?
                }
                StudioTtsPurpose::Narration => {
                    super::editing_studio_audio_ui::approve_narration_result(state, panel)?
                }
            }
        }
        StudioAudioTtsOperation::InsertGemini {} => {
            let composition_id = active_composition_id(
                &app.workspaces.editing_studio.composition,
                project_id,
            )?;
            ensure_gemini_context(editor, project_id, &composition_id)?;
            let ready = {
                let state = &editor.gemini_voiceover;
                editor.gemini_voiceover_ui.narration_is_approved()
                    && state.approved_result_purpose == Some(Purpose::Narration)
                    && state.status == Status::ReadyToInsert
                    && !state.result_signature.is_empty()
                    && state.approved_result_signature == state.result_signature
            };
            if ready {
                editor.gemini_voiceover.action = Some(Action::Insert);
            } else {
                return Err(
                    "Aucune narration Gemini validée n’est prête à être insérée.".into(),
                );
            }
        }
        StudioAudioTtsOperation::ResetGemini {} => {
            if !editor.gemini_voiceover.project_id.is_empty()
                && editor.gemini_voiceover.project_id != project_id
            {
                return Err("Une session Gemini d’un autre projet est active.".into());
            }
            editor.gemini_voiceover.action = Some(Action::Reset);
        }
        StudioAudioTtsOperation::RegenerateCandidate {
            clip_id,
            text,
            edge_rate,
        } => {
            let clip = app
                .workspaces
                .editing_studio
                .composition
                .active
                .as_ref()
                .filter(|composition| composition.project_id == project_id)
                .and_then(|composition| {
                    composition
                        .audio_clips
                        .iter()
                        .find(|clip| clip.clip_id == *clip_id && is_candidate_voiceover(clip))
                })
                .cloned()
                .ok_or("Le clip ciblé n’est pas une prise candidate de ce projet.")?;
            let Some(metadata) = clip.voiceover_generation.clone() else {
                return Err("Cette prise candidate n’a pas de métadonnées de génération.".into());
            };
            if text.is_some() || edge_rate.is_some() {
                let draft = editor
                    .voiceover_candidate_drafts
                    .entry(clip.clip_id.clone())
                    .or_insert_with(|| VoiceoverCandidateDraft {
                        generation_id: metadata.generation_id.clone(),
                        source_text: metadata.source_text.clone(),
                        edge_rate: 0,
                    });
                if draft.generation_id != metadata.generation_id {
                    *draft = VoiceoverCandidateDraft {
                        generation_id: metadata.generation_id.clone(),
                        source_text: metadata.source_text.clone(),
                        edge_rate: 0,
                    };
                }
                if let Some(text) = text {
                    draft.source_text = text.clone();
                }
                if let Some(edge_rate) = edge_rate {
                    draft.edge_rate = *edge_rate;
                }
            }
            super::editing_studio_audio_ui::start_voiceover_regeneration(
                &app.workspaces.editing_studio,
                editor,
                clip_id,
                ctx,
            );
            if editor
                .audio_tts_error
                .as_deref()
                .is_some_and(|error| error.contains("déjà en cours"))
            {
                return Err("Une synthèse vocale est déjà en cours.".into());
            }
        }
        StudioAudioTtsOperation::RefreshProjectResults {} => {
            super::editing_studio_audio_ui::refresh_project_audio_results(
                ctx, editor, project_id,
            );
            return Ok(());
        }
        StudioAudioTtsOperation::ReviewProjectResult {
            request_id,
            composition_id,
            review_status,
        } => {
            if !app
                .workspaces
                .editing_studio
                .composition
                .compositions
                .iter()
                .any(|composition| {
                    composition.project_id == project_id
                        && composition.composition_id == *composition_id
                })
            {
                return Err(format!(
                    "Composition inconnue dans ce projet : {composition_id}."
                ));
            }
            if editor.project_audio_results.loaded_project_id != project_id {
                return Err(
                    "Liste des rendus audio du projet non chargée; lance refresh_project_results d’abord."
                        .into(),
                );
            }
            let target_result = editor
                .project_audio_results
                .results
                .iter()
                .find(|result| result.request_id == *request_id && result.project_id == project_id)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "Rendu audio introuvable pour ce projet : {request_id}."
                    )
                })?;
            crate::editing_studio::record_project_audio_decision(
                &target_result,
                project_id,
                composition_id,
                review_status,
            )?;
            let _ = super::editing_studio_audio_ui::update_project_audio_result_review(
                editor,
                request_id,
                review_status,
                composition_id,
            );
            if let Some(current) = editor
                .audio_tts_project_result
                .as_mut()
                .filter(|current| current.request_id == *request_id)
            {
                current.review_status = Some(review_status.clone());
                current.review_composition_id = Some(composition_id.clone());
                editor.audio_tts_result_approved = review_status == "approved";
            }
            return Ok(());
        }
    }
    super::editing_studio_editor_ui::select_studio_view(editor, EditingStudioView::AudioWorkshop);
    app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::EditingStudio));
    Ok(())
}

fn ensure_gemini_context(
    editor: &EditingStudioUiState,
    project_id: &str,
    composition_id: &str,
) -> Result<(), String> {
    if super::editing_studio_audio_ui::gemini_voiceover_is_busy(editor) {
        return Err("Une synthèse vocale Gemini est encore en cours.".into());
    }
    let state = &editor.gemini_voiceover;
    if state.project_id != project_id || state.composition_id != composition_id {
        return Err(
            "Le résultat Gemini actif ne correspond plus à ce projet ou à cette composition."
                .into(),
        );
    }
    Ok(())
}

fn is_candidate_voiceover(clip: &crate::editing_studio::AudioClip) -> bool {
    clip.kind == crate::editing_studio::AudioClipKind::Voiceover
        && clip
            .voiceover_generation
            .as_ref()
            .is_some_and(|metadata| {
                metadata.status == crate::editing_studio::VoiceoverCandidateStatus::Candidate
            })
}

fn ensure_voice_engine_free(editor: &EditingStudioUiState) -> Result<(), String> {
    if matches!(
        editor.audio_tts_status,
        AudioTtsStatus::Preflight | AudioTtsStatus::Generating
    ) || editor.audio_tts_duo.active
        || super::editing_studio_audio_ui::gemini_voiceover_is_busy(editor)
    {
        return Err("Une synthèse vocale est déjà en cours.".into());
    }
    Ok(())
}

fn active_composition_id(
    composition: &crate::editing_studio::CompositionEditorState,
    project_id: &str,
) -> Result<String, String> {
    composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == project_id)
        .map(|composition| composition.composition_id.clone())
        .ok_or_else(|| "Ouvre une composition du projet avant de générer la voix Gemini.".into())
}

#[allow(clippy::too_many_arguments)]
fn configure_gemini_request(
    editor: &mut EditingStudioUiState,
    project_id: &str,
    composition_id: &str,
    text: &str,
    voice: &str,
    style: &str,
    model: &str,
    max_chars_per_chunk: &Option<usize>,
) {
    let state = &mut editor.gemini_voiceover;
    let text_changed = state.text != text;
    if text_changed {
        state.approved_result_signature.clear();
        state.approved_result_purpose = None;
        editor.gemini_voiceover_ui.clear_approvals();
    }
    state.text = text.to_owned();
    state.voice = voice.to_owned();
    state.style = style.to_owned();
    if !model.trim().is_empty() {
        state.model = model.to_owned();
    }
    if let Some(max_chars) = max_chars_per_chunk {
        state.max_chars_per_chunk = *max_chars;
    }
    state.authorization = "demande-explicite".into();
    state.project_id = project_id.to_owned();
    state.composition_id = composition_id.to_owned();
    state.error = None;
    state.notice = None;
}

fn configure_request(
    editor: &mut EditingStudioUiState,
    project_id: &str,
    text: &str,
    purpose: &StudioTtsPurpose,
    voice: &str,
    language: &str,
    profile: &str,
) {
    let changed = editor.audio_tts_project_id != project_id
        || editor.audio_tts_text != text
        || editor.audio_tts_voice != voice
        || editor.audio_tts_language != language
        || editor.audio_tts_profile != profile
        || editor.audio_tts_purpose != purpose_name(purpose);
    if changed
        && (editor.audio_tts_result_path.is_some()
            || editor.audio_tts_status == AudioTtsStatus::Ready)
    {
        super::editing_studio_audio_ui::invalidate_tts_result(editor, true);
    }
    editor.audio_tts_project_id = project_id.to_owned();
    editor.audio_tts_composition_id.clear();
    editor.audio_tts_approve_requested = false;
    editor.audio_tts_insert_requested = false;
    editor.audio_tts_text = text.to_owned();
    editor.audio_tts_test_excerpt = match purpose {
        StudioTtsPurpose::Audition => Some(text.to_owned()),
        StudioTtsPurpose::Narration => None,
    };
    editor.audio_tts_purpose = purpose_name(purpose).to_owned();
    editor.audio_tts_voice = voice.to_owned();
    editor.audio_tts_language = language.to_owned();
    editor.audio_tts_profile = profile.to_owned();
    editor.audio_tts_settings = super::voice_tts_profile_settings(profile);
    editor.audio_tts_duo.enabled = false;
    editor.audio_tts_candidate_replace_clip_id = None;
    editor.audio_tts_project_result = None;
    editor.audio_tts_error = None;
    editor.audio_tts_notice = None;
}

fn purpose_name(purpose: &StudioTtsPurpose) -> &'static str {
    match purpose {
        StudioTtsPurpose::Audition => "audition",
        StudioTtsPurpose::Narration => "narration",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_clip(kind: crate::editing_studio::AudioClipKind, candidate: bool) -> crate::editing_studio::AudioClip {
        crate::editing_studio::AudioClip {
            clip_id: "clip-voice".into(),
            asset_id: "asset-voice".into(),
            track_id: "track-voice".into(),
            kind,
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Bonjour".into(),
            voiceover_generation: candidate.then(|| {
                crate::editing_studio::VoiceoverGenerationMetadata {
                    status: crate::editing_studio::VoiceoverCandidateStatus::Candidate,
                    provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
                    source_text: "Bonjour".into(),
                    voice: "denise".into(),
                    language: "fr".into(),
                    take: 1,
                    generation_id: "generation-1".into(),
                    settings: serde_json::json!({}),
                }
            }),
        }
    }

    #[test]
    fn only_voiceover_candidate_clips_can_be_regenerated() {
        use crate::editing_studio::AudioClipKind;

        assert!(is_candidate_voiceover(&audio_clip(AudioClipKind::Voiceover, true)));
        assert!(!is_candidate_voiceover(&audio_clip(AudioClipKind::Voiceover, false)));
        assert!(!is_candidate_voiceover(&audio_clip(AudioClipKind::Music, true)));
        assert!(!is_candidate_voiceover(&audio_clip(AudioClipKind::Effect, false)));
    }

    #[test]
    fn voice_engine_refuses_an_active_edge_or_gemini_generation() {
        let mut editor = EditingStudioUiState::default();
        ensure_voice_engine_free(&editor).unwrap();

        editor.audio_tts_status = AudioTtsStatus::Generating;
        assert!(ensure_voice_engine_free(&editor).is_err());

        let mut editor = EditingStudioUiState::default();
        editor.gemini_voiceover.status = Status::Generating;
        assert!(ensure_voice_engine_free(&editor).is_err());
    }

    #[test]
    fn gemini_request_records_explicit_authorization_and_resets_approvals() {
        let mut editor = EditingStudioUiState::default();
        editor.gemini_voiceover.text = "Ancien texte".into();
        editor.gemini_voiceover.approved_result_signature = "ancienne-signature".into();
        editor.gemini_voiceover.approved_result_purpose = Some(Purpose::Test);

        configure_gemini_request(
            &mut editor,
            "project-a",
            "composition-a",
            "Bonjour",
            "voix-a",
            "style doux",
            "modele-a",
            &Some(900),
        );

        let state = &editor.gemini_voiceover;
        assert_eq!(state.authorization, "demande-explicite");
        assert_eq!(state.project_id, "project-a");
        assert_eq!(state.composition_id, "composition-a");
        assert_eq!(state.text, "Bonjour");
        assert_eq!(state.voice, "voix-a");
        assert_eq!(state.style, "style doux");
        assert_eq!(state.model, "modele-a");
        assert_eq!(state.max_chars_per_chunk, 900);
        assert_eq!(state.approved_result_purpose, None);
        assert!(state.approved_result_signature.is_empty());
        assert!(!editor.gemini_voiceover_ui.narration_is_approved());
    }

    #[test]
    fn configure_request_clears_duo_and_candidate_replace_state() {
        let mut editor = EditingStudioUiState::default();
        editor.audio_tts_duo.enabled = true;
        editor.audio_tts_candidate_replace_clip_id = Some("old-candidate".into());
        configure_request(
            &mut editor,
            "project-a",
            "Bonjour",
            &StudioTtsPurpose::Narration,
            "female",
            "fr",
            "natural",
        );
        assert!(!editor.audio_tts_duo.enabled);
        assert_eq!(editor.audio_tts_candidate_replace_clip_id, None);
        assert_eq!(editor.audio_tts_purpose, "narration");
    }

    #[test]
    fn gemini_context_requires_matching_project_composition_and_idle_engine() {
        let mut editor = EditingStudioUiState::default();
        editor.gemini_voiceover.project_id = "project-a".into();
        editor.gemini_voiceover.composition_id = "comp-1".into();

        ensure_gemini_context(&editor, "project-a", "comp-1").unwrap();
        assert!(ensure_gemini_context(&editor, "project-b", "comp-1").is_err());
        assert!(ensure_gemini_context(&editor, "project-a", "comp-2").is_err());

        editor.gemini_voiceover.status = Status::Generating;
        assert!(ensure_gemini_context(&editor, "project-a", "comp-1").is_err());
    }
}
