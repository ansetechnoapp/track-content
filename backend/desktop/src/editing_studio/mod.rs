//! Revue durable de rendus présentés par les agents ou ajoutés localement.

pub mod ai_video_pool;
pub mod asset_vault;
pub mod auto_captions;
pub mod catalog;
mod catalog_sources;
pub mod cloud_stt;
pub mod copyright_audit;
pub mod sfx_pack;
pub mod transcript_edit;
mod animation;
mod audio_results;
mod audio_skills;
mod broll_assembler;
mod code_artifacts;
pub mod code_artifacts_cli;
mod code_artifacts_purge;
mod code_artifacts_scanner;
mod code_motion;
mod composition;
mod linked_groups;
pub mod composition_asset_sync;
#[allow(unused_imports)]
pub use composition_asset_sync::{
    AssetReplaceReport, AssetSyncItem, AssetSyncReport, replace_composition_asset_from_store,
    sync_composition_assets_from_store,
};
mod composition_bake;
pub mod proxies;
mod composition_store;
mod creative_system;
mod design;
pub mod frame_studio;
pub mod image_sequencer;
mod media;
pub mod brand_logos;
pub mod fast_preview;
pub mod motion_craft;
pub mod motion_craft_audit;
pub mod motion_craft_presets;
pub mod motion_craft_recipes;
pub mod motion_template_builder;
#[path = "../../crates/tc-studio/src/editing_studio/native_motion_scene.rs"]
pub mod native_motion_scene;
pub mod native_export;
pub mod native_playback;
pub use native_playback::{AudioMeterReadout, NativePlaybackEngine};
pub mod passage_sync;
pub use passage_sync::{derive_visual_passages, effective_passages};
pub mod peak_profile;
pub mod preview_capture;
mod preview_text;
#[allow(unused_imports)]
pub use preview_capture::{
    PreviewCaptureFrameInfo, PreviewCaptureOptions, PreviewCaptureReport,
    capture_composition_preview_from_store,
};
pub mod reference_players;
mod scene_detection;
mod script_visuals;
mod script_visuals_check;
mod script_visuals_edit;
mod script_visuals_store;
mod script_visuals_transfer;
pub mod skill_catalog;
pub mod skills_edit;
pub mod skills_export;
pub use skills_export::sync_agent_standard_skills;
pub mod intelli_search;
pub mod packaging_audit;
pub mod retention_audit;
pub mod review_live;
pub mod stage_director;
pub mod timeline_diff;
pub mod stage_puppet;
pub mod targeted_edits;
pub mod write_guard;
pub mod motion_craft_overrides;
pub mod stage_worlds;
pub mod storyboard;
pub mod voice_image;
pub mod subject_fx;
pub mod subject_mask;
pub mod auto_reframe;
mod store;
pub mod subprojects;
pub mod svg_path;
#[allow(unused_imports)]
pub use code_motion::{
    CodeMotionEngine, CodeMotionRuntimeInfo, CodeMotionSpec, code_motion_runtimes_summary,
    normalize_code_motion, validate_code_motion,
};
pub mod template_catalog_db;
mod template_macro;
mod template_manifest;
mod template_playbook;
pub mod template_reference;
mod template_timing;
pub mod text_art_presets;
mod text_audio;
mod text_audio_proposals;
pub mod text_motion_templates;
mod text_presets;
pub mod thumbnail_composer;
pub mod voice_studio;
#[cfg(test)]
pub(crate) use motion_template_builder::MOTION_CATEGORY;
pub use motion_template_builder::{build_motion_template_manifest, motion_slug};
mod timeline_edit;
mod timeline_edit_lot1;
mod timeline_edit_lot2;
mod timeline_images;
mod timeline_recap;
mod timeline_recap_render;
mod tts_catalog;
pub mod vector_rig;
pub mod video_capture;
pub mod visual_formats;
pub mod visual_fx_ir;
mod video_montage_skills;
mod visual_research_skills;
mod workflow_delivery_skills;
pub mod workspace;

pub fn audio_skills_catalog() -> Vec<MotionSkillItem> {
    audio_skills::audio_skills_catalog()
}

pub fn video_montage_skills_catalog() -> Vec<MotionSkillItem> {
    video_montage_skills::video_montage_skills_catalog()
}

pub fn visual_research_skills_catalog() -> Vec<MotionSkillItem> {
    visual_research_skills::visual_research_skills_catalog()
}

pub fn workflow_delivery_skills_catalog() -> Vec<MotionSkillItem> {
    workflow_delivery_skills::workflow_delivery_skills_catalog()
}

pub fn unpack_quiz_clip_in_composition(
    composition: &mut Composition,
    clip_id: &str,
) -> Result<(), String> {
    let mut editor = workspace::CompositionEditorState::default();
    editor.active = Some(composition.clone());
    if !editor.unpack_quiz_clip_to_layers(clip_id) {
        return Err(editor
            .error
            .unwrap_or_else(|| "Le clip Quiz n’a pas pu être éclaté.".to_owned()));
    }
    *composition = editor
        .active
        .ok_or("Le montage a disparu pendant l’éclatement du Quiz.")?;
    Ok(())
}

pub use animation::{
    AnimationProperty, CompositionKeyframe, KeyframeInterpolation, evaluate_property, frame_to_us,
    max_keyframe_frame, prune_keyframes_for_clip, us_to_frame,
};
#[allow(unused_imports)]
pub use audio_results::{
    ProjectAudioResult, ProjectAudioReviewDecision, load_project_audio_results,
    record_project_audio_decision,
};
#[allow(unused_imports)]
pub use broll_assembler::BrollPlannedClip;
#[cfg(test)]
pub use broll_assembler::{BrollPlan, BrollSource};
pub use broll_assembler::{
    BrollAssemblyReceipt, BrollPacingStrategy, BrollPlanOptions,
    BrollUnderSupply, PreparedBrollAssembly, VideoScalingMode, build_broll_plan,
    discover_broll_sources, prepare_broll_assembly,
};
pub use code_artifacts::{
    ArtifactCreativeRole, ArtifactLifecycleAction, ArtifactLifecycleEvent, ArtifactLifecycleIndex,
    ArtifactLifecycleStatus, ArtifactPurgeOutcome,
    ProjectCodeArtifactsSnapshot, ProjectStorageMetrics, ScannedProjectArtifact,
    TimelineArtifactUsage,
};
pub use code_artifacts_cli::run as run_code_artifacts_cli;
pub use code_artifacts_purge::read_lifecycle_index;
pub use code_artifacts_purge::{classify_project_artifact, delete_artifact_direct};
pub use code_artifacts_purge::{
    classify_project_artifact_at, delete_artifact_direct_at, verify_live_project_quiet,
};
pub use code_artifacts_scanner::project_title_from_info;
pub use code_artifacts_scanner::scan_project_code_artifacts;
pub use code_artifacts_scanner::{
    ProjectArtifactRoots, RenderLockState, discover_render_locks, scan_project_code_artifacts_at,
};
#[allow(unused_imports)]
pub use composition::{
    AudioClip, AudioClipKind, CanvasBackgroundMode, ClipMaskShape, ClipTransformGroup,
    ClipVisualVariation, ClipVisualVariations, Composition, CompositionAspectRatio,
    CompositionAsset, CompositionAssetKind, CompositionBlendMode, CompositionClipEffect,
    CompositionClipEffectKind, CompositionClipMask, CompositionRenderEngine, CompositionSequence,
    CompositionTrack, GraphicClip, ImageClip, MAX_COMPOSITION_DURATION_US, MAX_COMPOSITION_TRACKS,
    MediaFitMode, QuizClip, SUPPORTED_PROCEDURAL_MOTION_PATTERNS, TemplateInstanceMetadata,
    TextAlignment, TextClip, TextClipBoxStyle, TimelineMarker, VideoClip,
    VoiceoverCandidateStatus, VoiceoverGenerationMetadata, VoiceoverProvider,
    composition_canvas_size, composition_frame_rate, import_composition_asset,
    is_supported_procedural_motion_pattern, parse_color, scale_video_time_us,
    track_limit_reached_message, validate_video_playback_rate,
};
pub use composition::{
    CompositionAssetMediaMetadata, import_composition_asset_with_id_from_store,
    inspect_composition_asset_media, validate_clip_box_style,
};
#[allow(unused_imports)]
pub use composition_store::{
    COMPOSITION_PAGE_SIZE, CompositionCursor, CompositionPage, MAX_COMPOSITION_PAGE_SIZE,
    validate_composition_order,
};
#[cfg(test)]
pub use creative_system::{AccentShape, MotionAnchor, MotionElement, MotionElementStyle};
pub use creative_system::{
    CreativeCostProfile, MAX_MOTION_ELEMENTS, MotionAnchorKind,
    creative_catalog, engine_capabilities,
};
pub use design::{
    DesignAnchor, DesignBoard, DesignCommentDraft, DesignCommentKind, DesignPlanRequest,
    DesignPresentRequest, DesignRevision, DesignStore,
};
pub use media::{
    FrameIndex, FramePoint, MediaInfo, hash_file, inspect_media,
    inspect_media_cancellable, present_media, save_frame_proof,
};
pub(crate) use media::{extract_frame_png, extract_frame_png_at_us};
pub use reference_players::{
    import_reference_file, last_frame_timestamp_us, scan_reference_catalog,
};
pub use reference_players::{ReferenceMediaCandidate, ReferenceMediaOrigin};
pub use scene_detection::{SceneChangeAnalysis, detect_scene_change_times_in_range};
pub use script_visuals::script_sha256;
#[cfg(test)]
pub use script_visuals::ScriptVisualVoiceReference;
pub use script_visuals::{
    ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin, ScriptVisualPassage,
    ScriptVisualPlacement, ScriptVisualPlacementReviewState, ScriptVisualRecommendationRole,
    ScriptVisualSource, ScriptVisualWordCue,
    VisualBeatRole, VisualCandidateKind, VisualDecision, VisualTargetMedium, VisualTimingBasis,
    char_slice, refresh_voice_reference_in_document, sync_script_visual_document_with_composition,
};
#[allow(unused_imports)]
pub use script_visuals_check::{
    ScriptVisualCheckMetrics, ScriptVisualCheckReport, ScriptVisualDiagnostic,
    evaluate_script_visuals,
};
#[allow(unused_imports)]
pub use script_visuals_edit::{
    PassageBeatSplitInput, ScriptVisualEdit, apply_script_visual_edit,
    apply_script_visual_edits_for_composition,
};
pub use script_visuals_store::ScriptVisualTransferReceipt;
#[allow(unused_imports)]
pub use script_visuals_store::{
    MAX_TRANSFER_HISTORY_PAGE_SIZE, ScriptVisualTransferOperation,
    ScriptVisualTransferOperationCursor, ScriptVisualTransferOperationPage,
    ScriptVisualTransferOperationStatus, ScriptVisualTransferProvenance,
    ScriptVisualTransferReceiptCursor, ScriptVisualTransferReceiptPage, TRANSFER_HISTORY_PAGE_SIZE,
};
pub use script_visuals_transfer::{
    ScriptVisualTransferRequest,
    cancel_script_visual_transfer_operation, reconcile_script_visual_transfer_operation,
    resume_script_visual_transfer_operation, snap_script_visual_time_to_frame,
    transfer_script_visual_placement, undo_script_visual_transfer,
};
pub use script_visuals_transfer::{
    transfer_script_visual_placement_with_store, validate_script_visual_transfer_request,
};
pub use skill_catalog::{
    SkillCatalogsState, SkillSection, load_skill_catalogs,
    save_skill_catalogs,
};
pub use skills_edit::{
    SkillInput, SkillTargetContext, append_user_managed_skill_definition, audio_skill_copy_prompt,
    build_skill_copy_prompt, clip_skill_target_context, create_skill, hard_delete_skill,
    list_skills_section, motion_skill_from_input, new_skill_id, parse_section, restore_all_skills,
    save_soft_deleted, soft_delete_skill, text_motion_skill_copy_prompt, update_skill,
    validate_skill_input, video_montage_skill_copy_prompt, visual_research_skill_copy_prompt,
};
pub use store::{CommentDraft, CorrectionBatch, CorrectionResult, PresentRequest, StudioStore, Version};
#[allow(unused_imports)]
pub use template_macro::{
    apply_template, apply_template_component, apply_template_with_options,
    template_instance_summary,
};
#[allow(unused_imports)]
pub use template_manifest::{
    TemplateAudioKind, TemplateManifest, TemplateParameter, TemplateParameterKind,
    TemplateRecipeBoxStyle, TemplateRecipeClip, TemplateRecipeClipKind, TemplateRecipeKeyframe,
    TemplateRecipeStyle, TemplateRecipeTrack, TemplateRecipeTrackKind, TemplateReferenceLink,
    TemplateTimelineRecipe, TemplateTimingAnchor, all_manifests, bundled_manifests,
    custom_manifests, custom_templates_dir, find_any_manifest, find_manifest, resolve_parameters,
    save_custom_manifest, validate_manifest,
};
pub use template_manifest::{
    TemplateCatalog, find_backdrop_track_entry, is_backdrop_track_name, load_template_catalog,
};
#[allow(unused_imports)]
pub use text_audio::{
    ALL_TEXT_TRACKS_SOURCE, AudioAnchor, AudioAnchorKind, AudioBus, AudioBusGains, AudioTreatment,
    BackgroundStyle, DuckingSettings, FrameStyle, GainPoint, MAX_AUDIO_BUS_GAIN,
    MAX_TEXT_AUDIO_PASSAGES, OutlineStyle, PassageReviewState, ReviewIssue, ReviewRecord,
    ScriptTimelineItemKind, ScriptTimelineProjection, ScriptTimelineSegment, ShadowStyle,
    TEXT_AUDIO_SCHEMA_VERSION, TextAccent, TextAnimation, TextAnimationKey, TextAnimationProperty,
    TextAnimationTarget, TextAudioEdit, TextAudioStudio, TextDecoration, TextDecorationKind,
    TextPassage, TextRecipe, TextRole, TextToken, TextTreatment, TimingSource,
    DUCK_ATTACK_US, DUCK_RELEASE_US, build_recipe_animations,
    build_recipe_edits, build_track_ducking_edits, delete_passage_in_composition,
    generate_estimated_tokens_for_segment, split_passage_in_composition, split_script_into_segments,
};
#[cfg(test)]
pub use text_audio_proposals::ProposalOperation;
pub use text_audio_proposals::{
    CreativeProposal, MAX_PROPOSALS_PER_SET, MIN_PROPOSALS_PER_SET, PROPOSALS_SCHEMA_VERSION,
    ProposalPreview, ProposalPreviewStatus, ProposalSet, ProposalSetStatus,
    apply_proposal_to, ensure_revision_current, preview_window_for_passage, validate_proposal_set,
};
pub use text_motion_templates::{
    MotionSkillItem, motion_skills_catalog, text_motion_template_catalog,
    text_motion_template_catalog_json, text_motion_template_guide_markdown,
};
#[allow(unused_imports)]
pub use text_presets::{TextPresetKind, build_preset_clip_and_treatment};
pub use timeline_edit::SequenceEdit;
#[allow(unused_imports)]
pub use timeline_edit::nearest_unblocked_range_start;
#[allow(unused_imports)]
pub use timeline_edit::{
    ImageSequencerSlotEdit, TimelineEdit, TrackPasteTimingInput, VideoAbAssemblyPreview,
    VideoAbAudioMode, VideoAbOptions, VideoAbPattern, VideoAbSegmentPreview, VideoAbSource,
};
pub use timeline_images::{
    TimelineImageFilter, TimelineImageSort,
    filter_timeline_images, timeline_image_entries, track_image_summaries,
};
#[allow(unused_imports)]
pub use timeline_recap::{
    RECAP_DURATIONS_US, RECAP_MIN_SOURCES, RecapFrame, RecapPlacement, RecapRecipe, RecapScope,
    RecapShot, RecapSource, RecapSourceKind, RecapStyle, RecapWorkspace, TimelineRecapConfig,
    collect_recap_sources, extract_recap_frames, plan_recap_shots,
};
#[allow(unused_imports)]
pub use timeline_recap_render::{
    BakedRecap, PreparedOverlay, PreparedSfx, RecapCell, RecapMotionKey, RecapOverlay,
    RecapOverlayKind, RecapSfx, RecapSfxCue, RecapStoryboard, build_recap_composition,
    recap_composition_name, render_recap, storyboard_recap, synthesize_recap_sfx,
};
#[allow(unused_imports)]
pub use tts_catalog::{
    FORBIDDEN_VOICE_IDS, FORBIDDEN_VOICE_KEYS, TtsVoiceEntry, default_voice_for_language,
    is_forbidden_voice, resolve_voice_by_key_and_language, tts_voices,
};
#[cfg(test)]
#[allow(unused_imports)]
pub use tts_catalog::tts_voices_for_language;
#[allow(unused_imports)]
pub use video_capture::{VideoCaptureFrame, VideoCaptureMode};
pub use workspace::detect_voice_pause_ends;
pub use workspace::sync_composition_with_design_board;
pub use workspace::{
    CompositionEditorState, CompositionRenderStatus,
    PreparedRecapClip, RECAP_TRACK_NAME,
    TimelineShareContext, TimelineShareSnapshot, TimelineShareTarget,
    TrackPasteTiming, Workspace,
    import_recap_media, timeline_share_target_label,
};
pub use workspace::composition_editor::track_clipboard::{Destination, apply_track_payload, capture_track};
pub use workspace::{
    SilenceAnalysisParams, SilenceAnalysisReview, run_clip_silence_analysis,
    validate_clip_silence_analysis, verify_clip_silence_source,
};

pub fn import_request_cancellable(
    project_id: String,
    render_id: Option<String>,
    name: Option<String>,
    expected_previous_version_id: Option<String>,
    path: std::path::PathBuf,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<Version, String> {
    workspace::import_request_cancellable(
        project_id,
        render_id,
        name,
        expected_previous_version_id,
        path,
        cancelled,
    )
}

pub const SCHEMA_VERSION: u32 = 1;
pub const CLAIM_LEASE_MS: i64 = 15 * 60 * 1000;
