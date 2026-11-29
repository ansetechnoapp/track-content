use std::collections::BTreeSet;

use eframe::egui;

use super::app_state::EditingStudioUiState;
use super::editing_studio_skill_manager_ui::{
    ensure_skill_catalogs_loaded, open_skill_create, open_skill_delete, open_skill_edit,
    persist_soft_delete_set, render_skill_manager_modal, render_skill_soft_delete_error,
    retry_skill_catalogs_load, set_last_deleted, set_notice, set_soft_deleted,
};
use super::editing_studio_theme::*;
use crate::editing_studio::{
    Composition, MotionSkillItem, SkillSection, Workspace as StudioWorkspace,
    audio_skills_catalog, motion_skills_catalog, video_montage_skills_catalog,
    visual_research_skills_catalog,
};

pub(crate) const TEXT_MOTION_SKILLS_DELETED_KEY: &str =
    crate::editing_studio::TEXT_MOTION_SKILLS_DELETED_KEY;
pub(crate) const VIDEO_MONTAGE_SKILLS_DELETED_KEY: &str =
    crate::editing_studio::VIDEO_MONTAGE_SKILLS_DELETED_KEY;
pub(crate) const AUDIO_SKILLS_DELETED_KEY: &str = crate::editing_studio::AUDIO_SKILLS_DELETED_KEY;
pub(crate) const VISUAL_RESEARCH_SKILLS_DELETED_KEY: &str =
    crate::editing_studio::VISUAL_RESEARCH_SKILLS_DELETED_KEY;

pub(crate) fn load_text_motion_skills_deleted() -> BTreeSet<String> {
    if let Ok(database) = crate::storage::Database::open() {
        if let Ok(Some(val)) = database.setting_value(TEXT_MOTION_SKILLS_DELETED_KEY) {
            if let Ok(set) = serde_json::from_value::<BTreeSet<String>>(val) {
                return set;
            }
        }
    }
    BTreeSet::new()
}

pub(crate) fn load_video_montage_skills_deleted() -> BTreeSet<String> {
    if let Ok(database) = crate::storage::Database::open() {
        if let Ok(Some(val)) = database.setting_value(VIDEO_MONTAGE_SKILLS_DELETED_KEY) {
            if let Ok(set) = serde_json::from_value::<BTreeSet<String>>(val) {
                return set;
            }
        }
    }
    BTreeSet::new()
}

pub(crate) fn load_audio_skills_deleted() -> BTreeSet<String> {
    if let Ok(database) = crate::storage::Database::open() {
        if let Ok(Some(val)) = database.setting_value(AUDIO_SKILLS_DELETED_KEY) {
            if let Ok(set) = serde_json::from_value::<BTreeSet<String>>(val) {
                return set;
            }
        }
    }
    BTreeSet::new()
}

pub(crate) fn load_visual_research_skills_deleted() -> BTreeSet<String> {
    if let Ok(database) = crate::storage::Database::open() {
        if let Ok(Some(val)) = database.setting_value(VISUAL_RESEARCH_SKILLS_DELETED_KEY) {
            if let Ok(set) = serde_json::from_value::<BTreeSet<String>>(val) {
                return set;
            }
        }
    }
    BTreeSet::new()
}

fn last_deleted_id(editor_ui: &EditingStudioUiState, section: SkillSection) -> Option<&str> {
    match section {
        SkillSection::TextMotion => editor_ui.text_motion_skill_last_deleted.as_deref(),
        SkillSection::VideoMontage => editor_ui.video_montage_skill_last_deleted.as_deref(),
        SkillSection::Audio => editor_ui.audio_skill_last_deleted.as_deref(),
        SkillSection::VisualResearch => editor_ui.visual_research_skill_last_deleted.as_deref(),
    }
}

fn persist_soft_deleted_update(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    deleted: BTreeSet<String>,
    success_notice: String,
) -> bool {
    if let Err(error) = persist_soft_delete_set(section, &deleted) {
        editor_ui.skill_soft_delete_error = Some((section, error));
        return false;
    }

    let last_deleted = last_deleted_id(editor_ui, section)
        .map(str::to_owned)
        .filter(|id| deleted.contains(id));
    set_soft_deleted(editor_ui, section, deleted);
    set_last_deleted(editor_ui, section, last_deleted);
    set_notice(editor_ui, section, success_notice);
    editor_ui.skill_soft_delete_error = None;
    true
}

pub(super) use crate::editing_studio::SkillTargetContext;

pub(super) fn resolve_text_audio_skill_target_context<'a>(
    workspace: &StudioWorkspace,
    selected_passage_id: Option<&str>,
    composition: &'a Composition,
) -> SkillTargetContext<'a> {
    if let Some(passage_id) = selected_passage_id {
        if let Some(passage) = composition
            .text_audio
            .passages
            .iter()
            .find(|p| p.passage_id == passage_id)
        {
            return SkillTargetContext::Passage(passage);
        }
    }
    if let Some(clip_id) = workspace.composition.selected_clip_id.as_deref() {
        if let Some(passage) = composition.text_audio.passages.iter().find(|p| {
            p.source_clip_ids.iter().any(|id| id == clip_id)
                || p.linked_clip_ids.iter().any(|id| id == clip_id)
        }) {
            return SkillTargetContext::Passage(passage);
        }
    }
    SkillTargetContext::None
}

pub(super) fn resolve_video_montage_skill_target_context<'a>(
    workspace: &StudioWorkspace,
    composition: &'a Composition,
) -> SkillTargetContext<'a> {
    if let Some(clip_id) = workspace.composition.selected_clip_id.as_deref()
        && let Some(target) =
            crate::editing_studio::clip_skill_target_context(composition, clip_id)
    {
        return target;
    }

    if workspace.composition.selected_clip_ids.len() > 1 {
        let count = workspace.composition.selected_clip_ids.len();
        let mut min_start = i64::MAX;
        let mut max_end = i64::MIN;
        for clip_id in &workspace.composition.selected_clip_ids {
            if let Some(c) = composition
                .video_clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
            {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            } else if let Some(c) = composition
                .image_clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
            {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            } else if let Some(c) = composition
                .text_clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
            {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            } else if let Some(c) = composition
                .audio_clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
            {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            }
        }
        if min_start != i64::MAX && max_end != i64::MIN {
            return SkillTargetContext::MultipleClips {
                count,
                start_us: min_start,
                end_us: max_end,
            };
        }
    }

    SkillTargetContext::None
}

pub(super) fn resolve_audio_skill_target_context<'a>(
    workspace: &StudioWorkspace,
    composition: &'a Composition,
    selected_passage_id: Option<&str>,
) -> SkillTargetContext<'a> {
    if let Some(clip_id) = workspace.composition.selected_clip_id.as_deref() {
        if let Some(clip) = composition
            .audio_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
        {
            let name = composition
                .asset(&clip.asset_id)
                .map_or_else(|| clip.kind.label().to_owned(), |a| a.name.clone());
            return SkillTargetContext::Clip {
                clip_id: clip.clip_id.clone(),
                name,
                kind: clip.kind.label(),
                start_us: clip.start_us,
                duration_us: clip.duration_us,
            };
        }
    }

    let count = workspace.composition.selected_clip_ids.len();
    if count > 1 {
        let mut min_start = i64::MAX;
        let mut max_end = i64::MIN;
        let mut audio_count = 0;
        for clip_id in &workspace.composition.selected_clip_ids {
            if let Some(c) = composition
                .audio_clips
                .iter()
                .find(|c| &c.clip_id == clip_id)
            {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
                audio_count += 1;
            }
        }
        if audio_count > 1 && min_start != i64::MAX && max_end != i64::MIN {
            return SkillTargetContext::MultipleClips {
                count: audio_count,
                start_us: min_start,
                end_us: max_end,
            };
        }
    }

    if let Some(passage_id) = selected_passage_id {
        if let Some(passage) = composition
            .text_audio
            .passages
            .iter()
            .find(|p| p.passage_id == passage_id)
        {
            return SkillTargetContext::Passage(passage);
        }
    }

    SkillTargetContext::None
}

pub(super) fn build_text_motion_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    workspace: &StudioWorkspace,
    composition: &Composition,
) -> String {
    crate::editing_studio::text_motion_skill_copy_prompt(
        skill,
        target,
        &workspace.project_id,
        workspace.composition.playhead_us,
        composition,
    )
}

pub(super) fn build_video_montage_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    workspace: &StudioWorkspace,
    composition: &Composition,
) -> String {
    crate::editing_studio::video_montage_skill_copy_prompt(
        skill,
        target,
        &workspace.project_id,
        workspace.composition.playhead_us,
        composition,
    )
}

pub(super) fn build_audio_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    workspace: &StudioWorkspace,
    composition: &Composition,
) -> String {
    crate::editing_studio::audio_skill_copy_prompt(
        skill,
        target,
        &workspace.project_id,
        workspace.composition.playhead_us,
        composition,
    )
}

pub(super) fn resolve_visual_research_skill_target_context<'a>(
    state: &super::app_state::ScriptVisualsUiState,
) -> SkillTargetContext<'a> {
    let Some(document) = state.document.as_ref() else {
        return SkillTargetContext::None;
    };
    let unillustrated_count = document
        .passages
        .iter()
        .filter(|passage| passage.start_us.is_some())
        .filter(|passage| {
            !document.placements.iter().any(|placement| {
                placement.review_state
                    != crate::editing_studio::ScriptVisualPlacementReviewState::Reserved
                    && placement.passage_ids.contains(&passage.passage_id)
            })
        })
        .count();

    let selected_passage = state
        .selected_passage_id
        .as_deref()
        .and_then(|id| document.passage(id))
        .or_else(|| {
            state.selected_placement_id.as_deref().and_then(|pid| {
                document
                    .placements
                    .iter()
                    .find(|pl| pl.placement_id == pid)
                    .and_then(|pl| pl.passage_ids.first())
                    .and_then(|id| document.passage(id))
            })
        });

    if let Some(passage) = selected_passage {
        return SkillTargetContext::VisualPassage {
            passage_id: passage.passage_id.clone(),
            text: passage.text.clone(),
            meaning: passage.meaning.clone(),
            intent: passage.intent.clone(),
            start_us: passage.start_us,
            end_us: passage.end_us,
            unillustrated_count,
        };
    }

    SkillTargetContext::None
}

pub(super) fn build_visual_research_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    workspace: &StudioWorkspace,
    composition: &Composition,
) -> String {
    crate::editing_studio::visual_research_skill_copy_prompt(
        skill,
        target,
        &workspace.project_id,
        workspace.composition.playhead_us,
        composition,
    )
}

const SKILL_TITLE_MAX_CHARS: usize = 16;

fn truncate_skill_title(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_owned();
    }
    let kept: String = name.chars().take(max_chars).collect();
    format!("{}...", kept.trim_end())
}

/// Nombre de colonnes de la grille de cartes de skills selon la largeur utile.
/// Quatre colonnes sur ordinateur et tablette, deux au minimum sur téléphone :
/// la grille ne descend jamais sous deux colonnes pour garder la liste compacte.
pub(super) fn motion_skills_columns_for_width(available_width: f32) -> usize {
    if available_width >= 480.0 { 4 } else { 2 }
}

pub(super) fn text_audio_skills_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        ui.label("Ouvre une composition pour consulter le catalogue des skills.");
        return;
    };

    if !editor_ui.text_motion_skills_loaded {
        editor_ui.text_motion_skills_deleted = load_text_motion_skills_deleted();
        editor_ui.text_motion_skills_loaded = true;
    }
    ensure_skill_catalogs_loaded(editor_ui);
    render_skill_soft_delete_error(ui, editor_ui, SkillSection::TextMotion);

    let target = resolve_text_audio_skill_target_context(
        workspace,
        editor_ui.text_audio_selected_passage.as_deref(),
        composition,
    );
    let base_skills = motion_skills_catalog();
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::TextMotion, base_skills.clone());
    let skills: Vec<_> = all_skills
        .iter()
        .filter(|s| !editor_ui.text_motion_skills_deleted.contains(&s.id))
        .cloned()
        .collect();

    let available_width = ui.available_width();
    let num_columns = motion_skills_columns_for_width(available_width);

    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(format!("SKILLS TEXTE & MOTION DESIGN · {}", skills.len()))
                .small()
                .strong()
                .color(ACCENT()),
        );
        if ui
            .add_enabled(
                editor_ui.skill_catalogs_load_error.is_none(),
                egui::Button::new("＋ Ajouter"),
            )
            .on_hover_text("Créer un skill dans ce catalogue")
            .clicked()
        {
            open_skill_create(editor_ui, SkillSection::TextMotion);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(
                egui::RichText::new(format!(
                    "{num_columns} colonne{}",
                    if num_columns > 1 { "s" } else { "" }
                ))
                .color(TEXT_MUTED()),
            );
            if !editor_ui.text_motion_skills_deleted.is_empty() {
                let deleted_count = editor_ui.text_motion_skills_deleted.len();
                let restore_btn = ui
                    .button(
                        egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                            .small()
                            .color(ACCENT()),
                    )
                    .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                if restore_btn.clicked() {
                    persist_soft_deleted_update(
                        editor_ui,
                        SkillSection::TextMotion,
                        BTreeSet::new(),
                        "Toutes les cartes supprimées ont été restaurées.".into(),
                    );
                }
                let mut restore_single_id = None;
                restore_btn.context_menu(|ui| {
                    if ui.button("Tout restaurer").clicked() {
                        if persist_soft_deleted_update(
                            editor_ui,
                            SkillSection::TextMotion,
                            BTreeSet::new(),
                            "Toutes les cartes supprimées ont été restaurées.".into(),
                        ) {
                            ui.close();
                        }
                    }
                    ui.separator();
                    for del_id in &editor_ui.text_motion_skills_deleted {
                        let name = all_skills
                            .iter()
                            .find(|s| &s.id == del_id)
                            .map_or_else(|| del_id.as_str(), |s| s.name_fr.as_str());
                        if ui.button(format!("Restaurer \"{name}\"")).clicked() {
                            restore_single_id = Some(del_id.clone());
                            ui.close();
                        }
                    }
                });
                if let Some(id) = restore_single_id {
                    let mut updated = editor_ui.text_motion_skills_deleted.clone();
                    updated.remove(&id);
                    let name = all_skills
                        .iter()
                        .find(|s| s.id == id)
                        .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                    persist_soft_deleted_update(
                        editor_ui,
                        SkillSection::TextMotion,
                        updated,
                        format!("Carte \"{name}\" restaurée."),
                    );
                }
            }
        });
    });
    if let Some(error) = editor_ui.skill_catalogs_load_error.clone() {
        ui.horizontal(|ui| {
            ui.colored_label(
                ERROR(),
                format!("Gestion des skills indisponible : {error}"),
            );
            if ui.small_button("Réessayer").clicked() {
                retry_skill_catalogs_load(editor_ui);
            }
        });
    }
    ui.small("Parcours les propositions, choisis celle qui convient, puis demande à l'agent de l'appliquer.");
    ui.add_space(6.0);

    // Active context target banner
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.small(egui::RichText::new("Cible :").strong().color(TEXT()));
                match &target {
                    SkillTargetContext::Passage(passage) => {
                        ui.small(
                            egui::RichText::new(format!(
                                "\"{}\" ({:.2}s–{:.2}s)",
                                passage.text,
                                passage.start_us as f64 / 1_000_000.0,
                                passage.end_us as f64 / 1_000_000.0
                            ))
                            .color(ACCENT()),
                        );
                    }
                    _ => {
                        ui.small(
                            egui::RichText::new(
                                "Aucun passage sélectionné (sélectionne un passage dans la timeline)",
                            )
                            .color(TEXT_MUTED()),
                        );
                    }
                }
            });
        });
    ui.add_space(8.0);

    let mut undo_delete_id = None;
    if let Some(notice) = &editor_ui.text_motion_skill_copied_notice {
        egui::Frame::new()
            .fill(ROW_SELECTED())
            .stroke(egui::Stroke::new(1.0, ACCENT()))
            .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("✓ {notice}"))
                            .small()
                            .color(ACCENT()),
                    );
                    if let Some(last_del) = &editor_ui.text_motion_skill_last_deleted {
                        if editor_ui.text_motion_skills_deleted.contains(last_del) {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .button(
                                            egui::RichText::new("Annuler").small().color(ACCENT()),
                                        )
                                        .on_hover_text("Annuler la suppression de cette carte")
                                        .clicked()
                                    {
                                        undo_delete_id = Some(last_del.clone());
                                    }
                                },
                            );
                        }
                    }
                });
            });
        ui.add_space(6.0);
    }
    if let Some(id) = undo_delete_id {
        let mut updated = editor_ui.text_motion_skills_deleted.clone();
        updated.remove(&id);
        let name = all_skills
            .iter()
            .find(|s| s.id == id)
            .map_or_else(|| id.clone(), |s| s.name_fr.clone());
        persist_soft_deleted_update(
            editor_ui,
            SkillSection::TextMotion,
            updated,
            format!("Suppression annulée, \"{name}\" est réapparue."),
        );
    }

    let gap = 8.0;
    let total_gaps = gap * (num_columns as f32 - 1.0);
    let card_width = ((available_width - total_gaps) / num_columns as f32).max(120.0);

    for chunk in skills.chunks(num_columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for skill in chunk {
                ui.vertical(|ui| {
                    ui.set_width(card_width);
                    ui.set_max_width(card_width);
                    render_text_audio_skill_card(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        composition,
                        &target,
                        skill,
                        card_width,
                    );
                });
            }
        });
        ui.add_space(gap);
    }
    render_skill_manager_modal(ui, ctx, editor_ui, SkillSection::TextMotion, &base_skills);
}

pub(super) fn video_montage_skills_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        ui.label("Ouvre une composition pour consulter le catalogue des skills de montage.");
        return;
    };

    if !editor_ui.video_montage_skills_loaded {
        editor_ui.video_montage_skills_deleted = load_video_montage_skills_deleted();
        editor_ui.video_montage_skills_loaded = true;
    }
    ensure_skill_catalogs_loaded(editor_ui);
    render_skill_soft_delete_error(ui, editor_ui, SkillSection::VideoMontage);

    let target = resolve_video_montage_skill_target_context(workspace, composition);
    let base_skills = video_montage_skills_catalog();
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::VideoMontage, base_skills.clone());
    let skills: Vec<_> = all_skills
        .iter()
        .filter(|s| !editor_ui.video_montage_skills_deleted.contains(&s.id))
        .cloned()
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("video-montage-skills-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_width = (ui.available_width() - 2.0).max(120.0);
            let num_columns = motion_skills_columns_for_width(available_width);

            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("SKILLS MONTAGE VIDÉO · {}", skills.len()))
                        .small()
                        .strong()
                        .color(ACCENT()),
                );
                if ui
                    .add_enabled(
                        editor_ui.skill_catalogs_load_error.is_none(),
                        egui::Button::new("＋ Ajouter"),
                    )
                    .on_hover_text("Créer un skill dans ce catalogue")
                    .clicked()
                {
                    open_skill_create(editor_ui, SkillSection::VideoMontage);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(
                        egui::RichText::new(format!(
                            "{num_columns} colonne{}",
                            if num_columns > 1 { "s" } else { "" }
                        ))
                        .color(TEXT_MUTED()),
                    );
                    if !editor_ui.video_montage_skills_deleted.is_empty() {
                        let deleted_count = editor_ui.video_montage_skills_deleted.len();
                        let restore_btn = ui
                            .button(
                                egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                                    .small()
                                    .color(ACCENT()),
                            )
                            .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                        if restore_btn.clicked() {
                            persist_soft_deleted_update(
                                editor_ui,
                                SkillSection::VideoMontage,
                                BTreeSet::new(),
                                "Toutes les cartes supprimées ont été restaurées.".into(),
                            );
                        }
                        let mut restore_single_id = None;
                        restore_btn.context_menu(|ui| {
                            if ui.button("Tout restaurer").clicked() {
                                if persist_soft_deleted_update(
                                    editor_ui,
                                    SkillSection::VideoMontage,
                                    BTreeSet::new(),
                                    "Toutes les cartes supprimées ont été restaurées.".into(),
                                ) {
                                    ui.close();
                                }
                            }
                            ui.separator();
                            for del_id in &editor_ui.video_montage_skills_deleted {
                                let name = all_skills
                                    .iter()
                                    .find(|s| &s.id == del_id)
                                    .map_or_else(|| del_id.as_str(), |s| s.name_fr.as_str());
                                if ui.button(format!("Restaurer \"{name}\"")).clicked() {
                                    restore_single_id = Some(del_id.clone());
                                    ui.close();
                                }
                            }
                        });
                        if let Some(id) = restore_single_id {
                            let mut updated = editor_ui.video_montage_skills_deleted.clone();
                            updated.remove(&id);
                            let name = all_skills
                                .iter()
                                .find(|s| s.id == id)
                                .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                            persist_soft_deleted_update(
                                editor_ui,
                                SkillSection::VideoMontage,
                                updated,
                                format!("Carte \"{name}\" restaurée."),
                            );
                        }
                    }
                });
            });
            if let Some(error) = editor_ui.skill_catalogs_load_error.clone() {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        ERROR(),
                        format!("Gestion des skills indisponible : {error}"),
                    );
                    if ui.small_button("Réessayer").clicked() {
                        retry_skill_catalogs_load(editor_ui);
                    }
                });
            }
            ui.small("Choisis une technique de découpage, B-roll, cadrage ou raccord, puis demande à l'agent de l'appliquer sur la sélection.");
            ui.add_space(6.0);

            // Active context target banner for video montage
            egui::Frame::new()
                .fill(PANEL_RAISED())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.small(egui::RichText::new("Cible :").strong().color(TEXT()));
                        match &target {
                            SkillTargetContext::Clip {
                                name,
                                kind,
                                start_us,
                                duration_us,
                                ..
                            } => {
                                let start_s = *start_us as f64 / 1_000_000.0;
                                let end_s = (*start_us + *duration_us) as f64 / 1_000_000.0;
                                let display_name = if name.len() > 32 {
                                    format!("{}…", &name[..30])
                                } else {
                                    name.clone()
                                };
                                ui.small(
                                    egui::RichText::new(format!(
                                        "Clip {kind} \"{display_name}\" ({start_s:.2}s–{end_s:.2}s)"
                                    ))
                                    .color(ACCENT()),
                                );
                            }
                            SkillTargetContext::MultipleClips {
                                count,
                                start_us,
                                end_us,
                            } => {
                                let start_s = *start_us as f64 / 1_000_000.0;
                                let end_s = *end_us as f64 / 1_000_000.0;
                                ui.small(
                                    egui::RichText::new(format!(
                                        "{count} clips sélectionnés ({start_s:.2}s–{end_s:.2}s)"
                                    ))
                                    .color(ACCENT()),
                                );
                            }
                            _ => {
                                let playhead_s =
                                    workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
                                ui.small(
                                    egui::RichText::new(format!(
                                        "Curseur : {playhead_s:.2}s (sélectionne un clip dans la timeline pour cibler un plan)"
                                    ))
                                    .color(TEXT_MUTED()),
                                );
                            }
                        }
                    });
                });
            ui.add_space(8.0);

            let mut categories: Vec<String> = Vec::new();
            for s in &skills {
                if !categories.contains(&s.category_fr) {
                    categories.push(s.category_fr.clone());
                }
            }
            if let Some(selected_cat) = &editor_ui.video_montage_skill_selected_category {
                if !categories.contains(selected_cat) {
                    editor_ui.video_montage_skill_selected_category = None;
                }
            }

            let selected_category_label =
                if let Some(selected_cat) = &editor_ui.video_montage_skill_selected_category {
                    let count = skills.iter().filter(|skill| &skill.category_fr == selected_cat).count();
                    let display_name = if selected_cat.contains("Sites") {
                        format!("🌐 {selected_cat}")
                    } else {
                        selected_cat.clone()
                    };
                    format!("Catégorie · {display_name} ({count})")
                } else {
                    format!("Catégorie · Toutes ({})", skills.len())
                };

            egui::ComboBox::from_id_salt("video-montage-skill-category-filter")
                .selected_text(
                    egui::RichText::new(selected_category_label)
                        .small()
                        .color(TEXT_MUTED()),
                )
                .show_ui(ui, |menu_ui| {
                    menu_ui.set_min_width(230.0);
                    let all_active = editor_ui.video_montage_skill_selected_category.is_none();
                    if menu_ui
                        .selectable_label(
                            all_active,
                            egui::RichText::new(format!("Toutes ({})", skills.len())).small(),
                        )
                        .clicked()
                    {
                        editor_ui.video_montage_skill_selected_category = None;
                        menu_ui.close();
                    }

                    for cat in &categories {
                        let count = skills.iter().filter(|skill| &skill.category_fr == cat).count();
                        let is_active = editor_ui
                            .video_montage_skill_selected_category
                            .as_deref()
                            == Some(cat.as_str());
                        let label = if cat.contains("Sites") {
                            format!("🌐 {cat} ({count})")
                        } else {
                            format!("{cat} ({count})")
                        };
                        if menu_ui
                            .selectable_label(is_active, egui::RichText::new(label).small())
                            .clicked()
                        {
                            editor_ui.video_montage_skill_selected_category =
                                if is_active { None } else { Some(cat.clone()) };
                            menu_ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("Filtrer les skills par catégorie");
            ui.add_space(6.0);

            let mut undo_delete_id = None;
            if let Some(notice) = &editor_ui.video_montage_skill_copied_notice {
                egui::Frame::new()
                    .fill(ROW_SELECTED())
                    .stroke(egui::Stroke::new(1.0, ACCENT()))
                    .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("✓ {notice}")).small().color(ACCENT()));
                            if let Some(last_del) = &editor_ui.video_montage_skill_last_deleted {
                                if editor_ui.video_montage_skills_deleted.contains(last_del) {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .button(
                                                egui::RichText::new("Annuler")
                                                    .small()
                                                    .color(ACCENT()),
                                            )
                                            .on_hover_text("Annuler la suppression de cette carte")
                                            .clicked()
                                        {
                                            undo_delete_id = Some(last_del.clone());
                                        }
                                    });
                                }
                            }
                        });
                    });
                ui.add_space(6.0);
            }
            if let Some(id) = undo_delete_id {
                let mut updated = editor_ui.video_montage_skills_deleted.clone();
                updated.remove(&id);
                let name = all_skills
                    .iter()
                    .find(|s| s.id == id)
                    .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                persist_soft_deleted_update(
                    editor_ui,
                    SkillSection::VideoMontage,
                    updated,
                    format!("Suppression annulée, \"{name}\" est réapparue."),
                );
            }

            let gap = 8.0;
            let total_gaps = gap * (num_columns as f32 - 1.0);
            let card_width = ((available_width - total_gaps) / num_columns as f32).max(120.0);

            let displayed_skills: Vec<_> = if let Some(cat) =
                &editor_ui.video_montage_skill_selected_category
            {
                skills.iter().filter(|s| &s.category_fr == cat).cloned().collect()
            } else {
                skills.clone()
            };

            if displayed_skills.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Aucun skill disponible dans cette catégorie.")
                        .small()
                        .color(TEXT_MUTED()),
                );
            } else {
                for chunk in displayed_skills.chunks(num_columns) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for skill in chunk {
                            ui.vertical(|ui| {
                                ui.set_width(card_width);
                                ui.set_max_width(card_width);
                                render_video_montage_skill_card(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    composition,
                                    &target,
                                    skill,
                                    card_width,
                                );
                            });
                        }
                    });
                    ui.add_space(gap);
                }
            }
        });
    render_skill_manager_modal(ui, ctx, editor_ui, SkillSection::VideoMontage, &base_skills);
}

pub(super) fn audio_skills_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        ui.label("Ouvre une composition pour consulter le catalogue des skills audio.");
        return;
    };

    if !editor_ui.audio_skills_loaded {
        editor_ui.audio_skills_deleted = load_audio_skills_deleted();
        editor_ui.audio_skills_loaded = true;
    }
    ensure_skill_catalogs_loaded(editor_ui);
    render_skill_soft_delete_error(ui, editor_ui, SkillSection::Audio);

    let target = resolve_audio_skill_target_context(
        workspace,
        composition,
        editor_ui.text_audio_selected_passage.as_deref(),
    );
    let base_skills = audio_skills_catalog();
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::Audio, base_skills.clone());
    let restorable_deleted_ids: Vec<String> = editor_ui
        .audio_skills_deleted
        .iter()
        .filter(|deleted_id| all_skills.iter().any(|skill| &skill.id == *deleted_id))
        .cloned()
        .collect();
    let skills: Vec<_> = all_skills
        .iter()
        .filter(|s| !editor_ui.audio_skills_deleted.contains(&s.id))
        .cloned()
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("audio-skills-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_width = (ui.available_width() - 2.0).max(120.0);
            let num_columns = motion_skills_columns_for_width(available_width);

            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("SKILLS AUDIO & VOIX · {}", skills.len()))
                        .small()
                        .strong()
                        .color(ACCENT()),
                );
                if ui
                    .add_enabled(
                        editor_ui.skill_catalogs_load_error.is_none(),
                        egui::Button::new("＋ Ajouter"),
                    )
                    .on_hover_text("Créer un skill dans ce catalogue")
                    .clicked()
                {
                    open_skill_create(editor_ui, SkillSection::Audio);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(
                        egui::RichText::new(format!(
                            "{num_columns} colonne{}",
                            if num_columns > 1 { "s" } else { "" }
                        ))
                        .color(TEXT_MUTED()),
                    );
                    if !restorable_deleted_ids.is_empty() {
                        let deleted_count = restorable_deleted_ids.len();
                        let restore_btn = ui
                            .button(
                                egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                                    .small()
                                    .color(ACCENT()),
                            )
                            .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                        if restore_btn.clicked() {
                            persist_soft_deleted_update(
                                editor_ui,
                                SkillSection::Audio,
                                BTreeSet::new(),
                                "Toutes les cartes supprimées ont été restaurées.".into(),
                            );
                        }
                        let mut restore_single_id = None;
                        restore_btn.context_menu(|ui| {
                            if ui.button("Tout restaurer").clicked() {
                                if persist_soft_deleted_update(
                                    editor_ui,
                                    SkillSection::Audio,
                                    BTreeSet::new(),
                                    "Toutes les cartes supprimées ont été restaurées.".into(),
                                ) {
                                    ui.close();
                                }
                            }
                            ui.separator();
                            for del_id in &restorable_deleted_ids {
                                let name = all_skills
                                    .iter()
                                    .find(|s| &s.id == del_id)
                                    .map_or_else(|| del_id.as_str(), |s| s.name_fr.as_str());
                                if ui.button(format!("Restaurer \"{name}\"")).clicked() {
                                    restore_single_id = Some(del_id.clone());
                                    ui.close();
                                }
                            }
                        });
                        if let Some(id) = restore_single_id {
                            let mut updated = editor_ui.audio_skills_deleted.clone();
                            updated.remove(&id);
                            let name = all_skills
                                .iter()
                                .find(|s| s.id == id)
                                .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                            persist_soft_deleted_update(
                                editor_ui,
                                SkillSection::Audio,
                                updated,
                                format!("Carte \"{name}\" restaurée."),
                            );
                        }
                    }
                });
            });
            if let Some(error) = editor_ui.skill_catalogs_load_error.clone() {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        ERROR(),
                        format!("Gestion des skills indisponible : {error}"),
                    );
                    if ui.small_button("Réessayer").clicked() {
                        retry_skill_catalogs_load(editor_ui);
                    }
                });
            }
            ui.small("Choisis une technique audio, un mixage ou un outil de voix off, puis demande à l'agent de l'appliquer sur la sélection.");
            ui.add_space(6.0);

            let mut categories: Vec<String> = Vec::new();
            for s in &skills {
                if !categories.contains(&s.category_fr) {
                    categories.push(s.category_fr.clone());
                }
            }
            if let Some(selected_cat) = &editor_ui.audio_skill_selected_category {
                if !categories.contains(selected_cat) {
                    editor_ui.audio_skill_selected_category = None;
                }
            }

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                let all_active = editor_ui.audio_skill_selected_category.is_none();
                let all_resp = ui.selectable_label(
                    all_active,
                    egui::RichText::new(format!("Tous ({})", skills.len())).small(),
                );
                if all_resp.clicked() {
                    editor_ui.audio_skill_selected_category = None;
                }

                for cat in &categories {
                    let count = skills.iter().filter(|s| &s.category_fr == cat).count();
                    let is_active = editor_ui
                        .audio_skill_selected_category
                        .as_deref()
                        == Some(cat.as_str());
                    let label = if cat.contains("Sites") {
                        format!("🌐 {cat} ({count})")
                    } else {
                        format!("{cat} ({count})")
                    };
                    let resp = ui.selectable_label(
                        is_active,
                        egui::RichText::new(label).small(),
                    );
                    if resp.clicked() {
                        if is_active {
                            editor_ui.audio_skill_selected_category = None;
                        } else {
                            editor_ui.audio_skill_selected_category = Some(cat.clone());
                        }
                    }
                }
            });
            ui.add_space(6.0);

            let mut undo_delete_id = None;
            let mut dismiss_notice = false;
            if let Some(notice) = editor_ui.audio_skill_copied_notice.clone() {
                let last_del = editor_ui.audio_skill_last_deleted.clone();
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .stroke(egui::Stroke::new(1.0, ACCENT()))
                    .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&notice).small().color(ACCENT()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✕").clicked() {
                                    dismiss_notice = true;
                                }
                                if let Some(last_del) = &last_del {
                                    ui.separator();
                                    if ui
                                        .button(
                                            egui::RichText::new("↺ Annuler la suppression")
                                                .small()
                                                .color(ACCENT()),
                                        )
                                        .on_hover_text("Annuler la suppression de cette carte")
                                        .clicked()
                                    {
                                        undo_delete_id = Some(last_del.clone());
                                    }
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
            if dismiss_notice {
                editor_ui.audio_skill_copied_notice = None;
            }
            if let Some(id) = undo_delete_id {
                let mut updated = editor_ui.audio_skills_deleted.clone();
                updated.remove(&id);
                let name = all_skills
                    .iter()
                    .find(|s| s.id == id)
                    .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                persist_soft_deleted_update(
                    editor_ui,
                    SkillSection::Audio,
                    updated,
                    format!("Suppression annulée, \"{name}\" est réapparue."),
                );
            }

            let gap = 8.0;
            let total_gaps = gap * (num_columns as f32 - 1.0);
            let card_width = ((available_width - total_gaps) / num_columns as f32).max(120.0);

            let displayed_skills: Vec<_> = if let Some(cat) =
                &editor_ui.audio_skill_selected_category
            {
                skills.iter().filter(|s| &s.category_fr == cat).cloned().collect()
            } else {
                skills.clone()
            };

            if displayed_skills.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Aucun skill disponible dans cette catégorie.")
                        .small()
                        .color(TEXT_MUTED()),
                );
            } else {
                for chunk in displayed_skills.chunks(num_columns) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for skill in chunk {
                            ui.vertical(|ui| {
                                ui.set_width(card_width);
                                ui.set_max_width(card_width);
                                render_audio_skill_card(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    composition,
                                    &target,
                                    skill,
                                    card_width,
                                );
                            });
                        }
                    });
                    ui.add_space(gap);
                }
            }
        });
            render_skill_manager_modal(ui, ctx, editor_ui, SkillSection::Audio, &base_skills);
}

pub(super) fn visual_research_skills_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    visuals_state: &super::app_state::ScriptVisualsUiState,
) {
    let fallback_composition = Composition::blank(&workspace.project_id, "visuels");
    let composition = workspace
        .composition
        .active
        .as_ref()
        .unwrap_or(&fallback_composition);

    if !editor_ui.visual_research_skills_loaded {
        editor_ui.visual_research_skills_deleted = load_visual_research_skills_deleted();
        editor_ui.visual_research_skills_loaded = true;
    }
    ensure_skill_catalogs_loaded(editor_ui);
    render_skill_soft_delete_error(ui, editor_ui, SkillSection::VisualResearch);

    let target = resolve_visual_research_skill_target_context(visuals_state);
    let base_skills = visual_research_skills_catalog();
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::VisualResearch, base_skills.clone());
    let restorable_deleted_ids: Vec<String> = editor_ui
        .visual_research_skills_deleted
        .iter()
        .filter(|deleted_id| all_skills.iter().any(|skill| &skill.id == *deleted_id))
        .cloned()
        .collect();
    let skills: Vec<_> = all_skills
        .iter()
        .filter(|s| !editor_ui.visual_research_skills_deleted.contains(&s.id))
        .cloned()
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("visual-research-skills-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_width = (ui.available_width() - 2.0).max(120.0);
            let num_columns = motion_skills_columns_for_width(available_width);

            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "SKILLS VISUELS & RECHERCHE MÉDIA · {}",
                        skills.len()
                    ))
                    .small()
                    .strong()
                    .color(ACCENT()),
                );
                if ui
                    .add_enabled(
                        editor_ui.skill_catalogs_load_error.is_none(),
                        egui::Button::new("＋ Ajouter"),
                    )
                    .on_hover_text("Créer un skill dans ce catalogue")
                    .clicked()
                {
                    open_skill_create(editor_ui, SkillSection::VisualResearch);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(
                        egui::RichText::new(format!(
                            "{num_columns} colonne{}",
                            if num_columns > 1 { "s" } else { "" }
                        ))
                        .color(TEXT_MUTED()),
                    );
                    if !restorable_deleted_ids.is_empty() {
                        let deleted_count = restorable_deleted_ids.len();
                        let restore_btn = ui
                            .button(
                                egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                                    .small()
                                    .color(ACCENT()),
                            )
                            .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                        if restore_btn.clicked() {
                            persist_soft_deleted_update(
                                editor_ui,
                                SkillSection::VisualResearch,
                                BTreeSet::new(),
                                "Toutes les cartes supprimées ont été restaurées.".into(),
                            );
                        }
                        let mut restore_single_id = None;
                        restore_btn.context_menu(|ui| {
                            if ui.button("Tout restaurer").clicked() {
                                if persist_soft_deleted_update(
                                    editor_ui,
                                    SkillSection::VisualResearch,
                                    BTreeSet::new(),
                                    "Toutes les cartes supprimées ont été restaurées.".into(),
                                ) {
                                    ui.close();
                                }
                            }
                            ui.separator();
                            for del_id in &restorable_deleted_ids {
                                let name = all_skills
                                    .iter()
                                    .find(|s| &s.id == del_id)
                                    .map_or_else(|| del_id.as_str(), |s| s.name_fr.as_str());
                                if ui.button(format!("Restaurer \"{name}\"")).clicked() {
                                    restore_single_id = Some(del_id.clone());
                                    ui.close();
                                }
                            }
                        });
                        if let Some(id) = restore_single_id {
                            let mut updated = editor_ui.visual_research_skills_deleted.clone();
                            updated.remove(&id);
                            let name = all_skills
                                .iter()
                                .find(|s| s.id == id)
                                .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                            persist_soft_deleted_update(
                                editor_ui,
                                SkillSection::VisualResearch,
                                updated,
                                format!("Carte \"{name}\" restaurée."),
                            );
                        }
                    }
                });
            });
            if let Some(error) = editor_ui.skill_catalogs_load_error.clone() {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        ERROR(),
                        format!("Gestion des skills indisponible : {error}"),
                    );
                    if ui.small_button("Réessayer").clicked() {
                        retry_skill_catalogs_load(editor_ui);
                    }
                });
            }
            ui.small("Choisis une méthode de recherche Internet ou d'archive, puis copie la consigne pour l'agent sur le passage sélectionné.");
            ui.add_space(6.0);

            egui::Frame::new()
                .fill(PANEL_RAISED())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.small(egui::RichText::new("Cible :").strong().color(TEXT()));
                        match &target {
                            SkillTargetContext::VisualPassage {
                                text,
                                start_us,
                                end_us,
                                unillustrated_count,
                                ..
                            } => {
                                let timing = match (start_us, end_us) {
                                    (Some(s), Some(e)) => format!(
                                        " ({:.2}s–{:.2}s)",
                                        *s as f64 / 1_000_000.0,
                                        *e as f64 / 1_000_000.0
                                    ),
                                    _ => " (non minuté)".to_owned(),
                                };
                                let excerpt = truncate_skill_title(text, 72);
                                ui.small(
                                    egui::RichText::new(format!(
                                        "\"{excerpt}\"{timing} · {unillustrated_count} à illustrer"
                                    ))
                                    .color(ACCENT()),
                                );
                            }
                            _ => {
                                let unillustrated_count = visuals_state
                                    .document
                                    .as_ref()
                                    .map_or(0, |doc| {
                                        doc.passages
                                            .iter()
                                            .filter(|p| p.start_us.is_some())
                                            .filter(|p| {
                                                !doc.placements.iter().any(|pl| {
                                                    pl.review_state
                                                        != crate::editing_studio::ScriptVisualPlacementReviewState::Reserved
                                                        && pl.passage_ids.contains(&p.passage_id)
                                                })
                                            })
                                            .count()
                                    });
                                ui.small(
                                    egui::RichText::new(format!(
                                        "Aucun passage sélectionné (clique un passage dans Script & Passages ou la timeline · {unillustrated_count} à illustrer)"
                                    ))
                                    .color(TEXT_MUTED()),
                                );
                            }
                        }
                    });
                });
            ui.add_space(6.0);

            let mut categories: Vec<String> = Vec::new();
            for s in &skills {
                if !categories.contains(&s.category_fr) {
                    categories.push(s.category_fr.clone());
                }
            }
            if let Some(selected_cat) = &editor_ui.visual_research_skill_selected_category {
                if !categories.contains(selected_cat) {
                    editor_ui.visual_research_skill_selected_category = None;
                }
            }

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                let all_active = editor_ui.visual_research_skill_selected_category.is_none();
                if ui
                    .selectable_label(
                        all_active,
                        egui::RichText::new(format!("Tous ({})", skills.len())).small(),
                    )
                    .clicked()
                {
                    editor_ui.visual_research_skill_selected_category = None;
                }
                for cat in &categories {
                    let count = skills.iter().filter(|s| &s.category_fr == cat).count();
                    let is_active = editor_ui
                        .visual_research_skill_selected_category
                        .as_deref()
                        == Some(cat.as_str());
                    if ui
                        .selectable_label(
                            is_active,
                            egui::RichText::new(format!("{cat} ({count})")).small(),
                        )
                        .clicked()
                    {
                        editor_ui.visual_research_skill_selected_category =
                            if is_active { None } else { Some(cat.clone()) };
                    }
                }
            });
            ui.add_space(6.0);

            let mut undo_delete_id = None;
            let mut dismiss_notice = false;
            if let Some(notice) = editor_ui.visual_research_skill_copied_notice.clone() {
                let last_del = editor_ui.visual_research_skill_last_deleted.clone();
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .stroke(egui::Stroke::new(1.0, ACCENT()))
                    .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&notice).small().color(ACCENT()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✕").clicked() {
                                    dismiss_notice = true;
                                }
                                if let Some(last_del) = &last_del {
                                    if editor_ui.visual_research_skills_deleted.contains(last_del) {
                                        ui.separator();
                                        if ui
                                            .button(
                                                egui::RichText::new("↺ Annuler la suppression")
                                                    .small()
                                                    .color(ACCENT()),
                                            )
                                            .clicked()
                                        {
                                            undo_delete_id = Some(last_del.clone());
                                        }
                                    }
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
            if dismiss_notice {
                editor_ui.visual_research_skill_copied_notice = None;
            }
            if let Some(id) = undo_delete_id {
                let mut updated = editor_ui.visual_research_skills_deleted.clone();
                updated.remove(&id);
                let name = all_skills
                    .iter()
                    .find(|s| s.id == id)
                    .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                persist_soft_deleted_update(
                    editor_ui,
                    SkillSection::VisualResearch,
                    updated,
                    format!("Suppression annulée, \"{name}\" est réapparue."),
                );
            }

            let gap = 8.0;
            let total_gaps = gap * (num_columns as f32 - 1.0);
            let card_width = ((available_width - total_gaps) / num_columns as f32).max(120.0);

            let displayed_skills: Vec<_> = if let Some(cat) =
                &editor_ui.visual_research_skill_selected_category
            {
                skills.iter().filter(|s| &s.category_fr == cat).cloned().collect()
            } else {
                skills.clone()
            };

            if displayed_skills.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Aucun skill disponible dans cette catégorie.")
                        .small()
                        .color(TEXT_MUTED()),
                );
            } else {
                for chunk in displayed_skills.chunks(num_columns) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for skill in chunk {
                            ui.vertical(|ui| {
                                ui.set_width(card_width);
                                ui.set_max_width(card_width);
                                render_visual_research_skill_card(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    composition,
                                    &target,
                                    skill,
                                    card_width,
                                );
                            });
                        }
                    });
                    ui.add_space(gap);
                }
            }
        });
    render_skill_manager_modal(
        ui,
        ctx,
        editor_ui,
        SkillSection::VisualResearch,
        &base_skills,
    );
}

pub(super) struct SkillCardLabels<'a> {
    pub copy_tip: &'a str,
    pub guide_tip: &'a str,
    pub guide_tip_open: &'a str,
    pub edit_tip: &'a str,
    pub delete_tip: &'a str,
    pub json_dir: &'a str,
    pub can_edit: bool,
}

#[derive(Default)]
pub(super) struct SkillCardActions {
    pub copy: bool,
    pub guide: bool,
    pub edit: bool,
    pub delete: bool,
}

#[derive(Clone, Copy)]
enum SkillCategoryPresentation {
    Badge,
    QuietMetadata,
}

fn render_skill_category_label(
    ui: &mut egui::Ui,
    skill: &MotionSkillItem,
    max_width: f32,
    presentation: SkillCategoryPresentation,
) {
    if matches!(presentation, SkillCategoryPresentation::QuietMetadata) {
        ui.set_max_width(max_width);
        ui.add(
            egui::Label::new(
                egui::RichText::new(&skill.category_fr)
                    .small()
                    .color(TEXT_MUTED()),
            )
            .truncate(),
        );
        return;
    }

    egui::Frame::new()
        .fill(PANEL_RAISED())
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.set_max_width((max_width - 12.0).max(28.0));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&skill.category_fr)
                        .strong()
                        .small()
                        .color(ACCENT()),
                )
                .truncate(),
            );
        });
}

fn render_skill_title(ui: &mut egui::Ui, skill: &MotionSkillItem) {
    let title = truncate_skill_title(&skill.name_fr, SKILL_TITLE_MAX_CHARS);
    let title_resp =
        ui.add(egui::Label::new(egui::RichText::new(&title).strong().color(TEXT())).truncate());
    if title != skill.name_fr {
        title_resp.on_hover_text(&skill.name_fr);
    }
}

fn render_skill_card_actions_menu(
    ui: &mut egui::Ui,
    skill: &MotionSkillItem,
    is_guide_open: bool,
    labels: &SkillCardLabels<'_>,
    actions: &mut SkillCardActions,
) {
    let menu_response = ui.push_id(("skill-card-actions", &skill.id), |ui| {
        let (response, _) = egui::containers::menu::MenuButton::from_button(
            egui::Button::new("").min_size(egui::vec2(18.0, 22.0)),
        )
        .config(egui::containers::menu::MenuConfig::new().close_behavior(
            egui::PopupCloseBehavior::CloseOnClickOutside,
        ))
        .ui(ui, |menu_ui| {
                menu_ui.set_min_width(248.0);
                menu_ui.set_max_width(340.0);
                menu_ui.label(egui::RichText::new(&skill.name_fr).strong().color(TEXT()));
                menu_ui.small(egui::RichText::new(&skill.category_fr).color(ACCENT()));
                menu_ui.separator();

                let guide_tip = if is_guide_open {
                    labels.guide_tip_open
                } else {
                    labels.guide_tip
                };
                let guide_color = if is_guide_open { ACCENT() } else { TEXT() };
                if menu_ui
                    .button(egui::RichText::new(format!("📄  {guide_tip}")).color(guide_color))
                    .clicked()
                {
                    actions.guide = true;
                    menu_ui.close();
                }

                menu_ui.push_id(("skill-card-info", &skill.id), |menu_ui| {
                    menu_ui.collapsing(
                        egui::RichText::new("ℹ  Informations").color(TEXT()),
                        |details_ui| {
                            details_ui.set_max_width(320.0);
                            details_ui.label(
                                egui::RichText::new(&skill.summary_fr)
                                    .small()
                                    .color(TEXT()),
                            );
                            details_ui.add_space(4.0);
                            details_ui.label(
                                egui::RichText::new(format!(
                                    "Quand l'utiliser : {}",
                                    skill.use_when_fr
                                ))
                                .small()
                                .color(TEXT_MUTED()),
                            );
                            details_ui.add_space(3.0);
                            if skill.is_user_managed {
                                details_ui.small(
                                    egui::RichText::new(
                                        "Définition enregistrée dans les préférences locales",
                                    )
                                    .color(TEXT_MUTED()),
                                );
                            } else {
                                details_ui.small(
                                    egui::RichText::new(format!(
                                        "Fichiers : {} · {}",
                                        skill.json_filename, skill.md_filename
                                    ))
                                    .color(TEXT_DISABLED()),
                                );
                                details_ui.small(
                                    egui::RichText::new(format!(
                                        "JSON : native/track-content-desktop/resources/editing-studio/{}/{}",
                                        labels.json_dir, skill.json_filename
                                    ))
                                    .color(TEXT_MUTED()),
                                );
                            }
                        },
                    );
                });

                let edit_label = format!("✎  {}", labels.edit_tip);
                if labels.can_edit {
                    if menu_ui.button(edit_label).clicked() {
                        actions.edit = true;
                        menu_ui.close();
                    }
                } else {
                    menu_ui
                        .add_enabled(false, egui::Button::new(edit_label))
                        .on_disabled_hover_text("Le catalogue des skills n'a pas pu être chargé.");
                }

                menu_ui.separator();
                if menu_ui
                    .button(format!("🗑  {}", labels.delete_tip))
                    .clicked()
                {
                    actions.delete = true;
                    menu_ui.close();
                }
        });
        // Dessiner les points évite le glyphe ⋮ absent de la police diagnostique native.
        let dot_color = if response.hovered() {
            ui.visuals().widgets.hovered.fg_stroke.color
        } else {
            TEXT_MUTED()
        };
        let dots_center = response.rect.center();
        for y_offset in [-4.0_f32, 0.0, 4.0] {
            ui.painter().circle_filled(
                dots_center + egui::vec2(0.0, y_offset),
                1.25,
                dot_color,
            );
        }
        response
    });
    let menu_response = menu_response.inner;
    let accessible_name = format!("Actions du skill « {} »", skill.name_fr);
    menu_response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, accessible_name.clone())
    });
    menu_response.on_hover_text(accessible_name);
}

/// Contenu commun d'une carte de skill, identique dans toutes les sections
/// (Texte & Voix, Montage vidéo, Audio & Voix) : catégorie sur sa propre ligne,
/// titre sur toute la largeur, puis actions resserrées alignées en bas.
fn render_skill_card_content(
    ui: &mut egui::Ui,
    skill: &MotionSkillItem,
    content_width: f32,
    is_guide_open: bool,
    category_presentation: SkillCategoryPresentation,
    labels: &SkillCardLabels<'_>,
) -> SkillCardActions {
    let mut actions = SkillCardActions::default();

    render_skill_category_label(ui, skill, content_width, category_presentation);
    render_skill_title(ui, skill);

    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.spacing_mut().button_padding = egui::vec2(3.0, 2.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            render_skill_card_actions_menu(ui, skill, is_guide_open, labels, &mut actions);

            let copy_response =
                ui.button(egui::RichText::new("📋").size(12.0).strong().color(TEXT()));
            copy_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, labels.copy_tip)
            });
            if copy_response.on_hover_text(labels.copy_tip).clicked() {
                actions.copy = true;
            }
        });
    });

    actions
}

pub(super) fn render_text_audio_skill_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    composition: &Composition,
    target: &SkillTargetContext,
    skill: &MotionSkillItem,
    card_width: f32,
) {
    let is_guide_open = editor_ui.text_motion_skill_guide_open.as_deref() == Some(&skill.id);
    let copy_prompt = build_text_motion_skill_copy_prompt(skill, target, workspace, composition);
    // Mêmes marges que les autres sections skills : cartes compactes et homogènes.
    let inner_margin: i8 = 6;
    let content_width = (card_width - f32::from(inner_margin) * 2.0).max(60.0);

    let SkillCardActions {
        copy: trigger_copy,
        guide: trigger_guide_toggle,
        edit: trigger_edit,
        delete: trigger_delete,
    } = egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT() } else { SEPARATOR() },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(inner_margin))
        .show(ui, |ui| {
            ui.set_width(content_width);
            ui.set_max_width(content_width);
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);

            render_skill_card_content(
                ui,
                skill,
                content_width,
                is_guide_open,
                SkillCategoryPresentation::Badge,
                &SkillCardLabels {
                    copy_tip: "Copier la consigne complète pour l'agent",
                    guide_tip: "Consulter la fiche technique (.md)",
                    guide_tip_open: "Masquer la fiche technique (.md)",
                    edit_tip: "Modifier ce skill",
                    delete_tip: "Gérer la suppression de ce skill",
                    json_dir: "skills",
                    can_edit: editor_ui.skill_catalogs_load_error.is_none(),
                },
            )
        })
        .inner;

    if trigger_copy {
        ctx.copy_text(copy_prompt);
        editor_ui.text_motion_skill_copied_notice = Some(format!(
            "Consigne pour \"{}\" copiée dans le presse-papier !",
            skill.name_fr
        ));
    }
    if trigger_guide_toggle {
        if is_guide_open {
            editor_ui.text_motion_skill_guide_open = None;
        } else {
            editor_ui
                .text_motion_skill_expanded
                .insert(skill.id.clone());
            editor_ui.text_motion_skill_guide_open = Some(skill.id.clone());
        }
    }
    if trigger_edit {
        open_skill_edit(editor_ui, SkillSection::TextMotion, skill);
    }
    if trigger_delete {
        open_skill_delete(editor_ui, SkillSection::TextMotion, skill);
    }
}

pub(super) fn render_video_montage_skill_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    composition: &Composition,
    target: &SkillTargetContext,
    skill: &MotionSkillItem,
    card_width: f32,
) {
    let is_guide_open = editor_ui.video_montage_skill_guide_open.as_deref() == Some(&skill.id);
    let copy_prompt = build_video_montage_skill_copy_prompt(skill, target, workspace, composition);
    // Mêmes marges que les autres sections skills : cartes compactes et homogènes.
    let inner_margin: i8 = 6;
    let content_width = (card_width - f32::from(inner_margin) * 2.0).max(60.0);

    let SkillCardActions {
        copy: trigger_copy,
        guide: trigger_guide_toggle,
        edit: trigger_edit,
        delete: trigger_delete,
    } = egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT() } else { SEPARATOR() },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(inner_margin))
        .show(ui, |ui| {
            ui.set_width(content_width);
            ui.set_max_width(content_width);
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);

            render_skill_card_content(
                ui,
                skill,
                content_width,
                is_guide_open,
                SkillCategoryPresentation::QuietMetadata,
                &SkillCardLabels {
                    copy_tip: "Copier la consigne complète de montage pour l'agent",
                    guide_tip: "Consulter le guide technique de montage (.md)",
                    guide_tip_open: "Masquer le guide technique de montage (.md)",
                    edit_tip: "Modifier ce skill de montage",
                    delete_tip: "Gérer la suppression de ce skill de montage",
                    json_dir: "video-skills",
                    can_edit: editor_ui.skill_catalogs_load_error.is_none(),
                },
            )
        })
        .inner;

    if trigger_copy {
        ctx.copy_text(copy_prompt);
        editor_ui.video_montage_skill_copied_notice = Some(format!(
            "Consigne de montage pour \"{}\" copiée dans le presse-papier !",
            skill.name_fr
        ));
    }
    if trigger_guide_toggle {
        if is_guide_open {
            editor_ui.video_montage_skill_guide_open = None;
        } else {
            editor_ui
                .video_montage_skill_expanded
                .insert(skill.id.clone());
            editor_ui.video_montage_skill_guide_open = Some(skill.id.clone());
        }
    }
    if trigger_edit {
        open_skill_edit(editor_ui, SkillSection::VideoMontage, skill);
    }
    if trigger_delete {
        open_skill_delete(editor_ui, SkillSection::VideoMontage, skill);
    }
}

pub(super) fn render_audio_skill_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    composition: &Composition,
    target: &SkillTargetContext,
    skill: &MotionSkillItem,
    card_width: f32,
) {
    let is_guide_open = editor_ui.audio_skill_guide_open.as_deref() == Some(&skill.id);
    let copy_prompt = build_audio_skill_copy_prompt(skill, target, workspace, composition);
    // Mêmes marges que les autres sections skills : cartes compactes et homogènes.
    let inner_margin: i8 = 6;
    let content_width = (card_width - f32::from(inner_margin) * 2.0).max(60.0);

    let SkillCardActions {
        copy: trigger_copy,
        guide: trigger_guide_toggle,
        edit: trigger_edit,
        delete: trigger_delete,
    } = egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT() } else { SEPARATOR() },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(inner_margin))
        .show(ui, |ui| {
            ui.set_width(content_width);
            ui.set_max_width(content_width);
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);

            render_skill_card_content(
                ui,
                skill,
                content_width,
                is_guide_open,
                SkillCategoryPresentation::Badge,
                &SkillCardLabels {
                    copy_tip: "Copier la consigne complète audio pour l'agent",
                    guide_tip: "Consulter le guide technique audio (.md)",
                    guide_tip_open: "Masquer le guide technique audio (.md)",
                    edit_tip: "Modifier ce skill audio",
                    delete_tip: "Gérer la suppression de ce skill audio",
                    json_dir: "audio-skills",
                    can_edit: editor_ui.skill_catalogs_load_error.is_none(),
                },
            )
        })
        .inner;

    if trigger_copy {
        ctx.copy_text(copy_prompt);
        editor_ui.audio_skill_copied_notice = Some(format!(
            "Consigne audio pour \"{}\" copiée dans le presse-papier !",
            skill.name_fr
        ));
    }
    if trigger_guide_toggle {
        if is_guide_open {
            editor_ui.audio_skill_guide_open = None;
        } else {
            editor_ui.audio_skill_expanded.insert(skill.id.clone());
            editor_ui.audio_skill_guide_open = Some(skill.id.clone());
        }
    }
    if trigger_edit {
        open_skill_edit(editor_ui, SkillSection::Audio, skill);
    }
    if trigger_delete {
        open_skill_delete(editor_ui, SkillSection::Audio, skill);
    }
}

pub(super) fn render_visual_research_skill_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    composition: &Composition,
    target: &SkillTargetContext,
    skill: &MotionSkillItem,
    card_width: f32,
) {
    let is_guide_open = editor_ui.visual_research_skill_guide_open.as_deref() == Some(&skill.id);
    let copy_prompt =
        build_visual_research_skill_copy_prompt(skill, target, workspace, composition);
    let inner_margin: i8 = 6;
    let content_width = (card_width - f32::from(inner_margin) * 2.0).max(60.0);

    let SkillCardActions {
        copy: trigger_copy,
        guide: trigger_guide_toggle,
        edit: trigger_edit,
        delete: trigger_delete,
    } = egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT() } else { SEPARATOR() },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(inner_margin))
        .show(ui, |ui| {
            ui.set_width(content_width);
            ui.set_max_width(content_width);
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);

            render_skill_card_content(
                ui,
                skill,
                content_width,
                is_guide_open,
                SkillCategoryPresentation::Badge,
                &SkillCardLabels {
                    copy_tip: "Copier la consigne complète de recherche visuelle pour l'agent",
                    guide_tip: "Consulter le guide de recherche visuelle (.md)",
                    guide_tip_open: "Masquer le guide de recherche visuelle (.md)",
                    edit_tip: "Modifier ce skill visuel",
                    delete_tip: "Gérer la suppression de ce skill visuel",
                    json_dir: "visual-skills",
                    can_edit: editor_ui.skill_catalogs_load_error.is_none(),
                },
            )
        })
        .inner;

    if trigger_copy {
        ctx.copy_text(copy_prompt);
        editor_ui.visual_research_skill_copied_notice = Some(format!(
            "Consigne de recherche pour \"{}\" copiée dans le presse-papier !",
            skill.name_fr
        ));
    }
    if trigger_guide_toggle {
        if is_guide_open {
            editor_ui.visual_research_skill_guide_open = None;
        } else {
            editor_ui
                .visual_research_skill_expanded
                .insert(skill.id.clone());
            editor_ui.visual_research_skill_guide_open = Some(skill.id.clone());
        }
    }
    if trigger_edit {
        open_skill_edit(editor_ui, SkillSection::VisualResearch, skill);
    }
    if trigger_delete {
        open_skill_delete(editor_ui, SkillSection::VisualResearch, skill);
    }
}

pub(super) fn parse_numbered_markdown_line(line: &str) -> Option<(&str, &str)> {
    let dot_index = line.find(". ")?;
    let prefix = &line[..dot_index];
    if prefix.chars().all(|c| c.is_ascii_digit()) && !prefix.is_empty() {
        Some((prefix, line[dot_index + 2..].trim()))
    } else {
        None
    }
}

pub(super) fn render_motion_skill_markdown(ui: &mut egui::Ui, markdown: &str) {
    ui.spacing_mut().item_spacing.y = 5.0;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if let Some(heading) = trimmed.strip_prefix("# ") {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(heading.trim())
                    .strong()
                    .size(15.0)
                    .color(TEXT()),
            );
        } else if let Some(heading2) = trimmed.strip_prefix("## ") {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(heading2.trim())
                    .strong()
                    .size(13.0)
                    .color(ACCENT()),
            );
        } else if let Some(heading3) = trimmed.strip_prefix("### ") {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(heading3.trim()).strong().color(TEXT()));
        } else if let Some(bullet) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new("•").strong().color(ACCENT()));
                ui.small(bullet.trim());
            });
        } else if let Some((num_str, rest)) = parse_numbered_markdown_line(trimmed) {
            ui.horizontal_top(|ui| {
                ui.label(
                    egui::RichText::new(format!("{num_str}."))
                        .strong()
                        .color(ACCENT()),
                );
                ui.small(rest);
            });
        } else {
            ui.small(trimmed);
        }
    }
}

pub(super) fn text_audio_skill_guide_modal(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(guide_skill_id) = editor_ui.text_motion_skill_guide_open.clone() else {
        return;
    };
    ensure_skill_catalogs_loaded(editor_ui);
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::TextMotion, motion_skills_catalog());
    let Some(skill) = all_skills.into_iter().find(|s| s.id == guide_skill_id) else {
        editor_ui.text_motion_skill_guide_open = None;
        return;
    };

    render_skill_guide_modal_window(
        ui,
        ctx,
        workspace,
        &skill,
        "editing-studio-text-skill-guide-modal",
        |workspace, composition| {
            let target = resolve_text_audio_skill_target_context(
                workspace,
                editor_ui.text_audio_selected_passage.as_deref(),
                composition,
            );
            build_text_motion_skill_copy_prompt(&skill, &target, workspace, composition)
        },
        &mut editor_ui.text_motion_skill_guide_open,
        &mut editor_ui.text_motion_skill_copied_notice,
    );
}

pub(super) fn video_montage_skill_guide_modal(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(guide_skill_id) = editor_ui.video_montage_skill_guide_open.clone() else {
        return;
    };
    ensure_skill_catalogs_loaded(editor_ui);
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::VideoMontage, video_montage_skills_catalog());
    let Some(skill) = all_skills.into_iter().find(|s| s.id == guide_skill_id) else {
        editor_ui.video_montage_skill_guide_open = None;
        return;
    };

    render_skill_guide_modal_window(
        ui,
        ctx,
        workspace,
        &skill,
        "editing-studio-video-skill-guide-modal",
        |workspace, composition| {
            let target = resolve_video_montage_skill_target_context(workspace, composition);
            build_video_montage_skill_copy_prompt(&skill, &target, workspace, composition)
        },
        &mut editor_ui.video_montage_skill_guide_open,
        &mut editor_ui.video_montage_skill_copied_notice,
    );
}

pub(super) fn audio_skill_guide_modal(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(guide_skill_id) = editor_ui.audio_skill_guide_open.clone() else {
        return;
    };
    ensure_skill_catalogs_loaded(editor_ui);
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::Audio, audio_skills_catalog());
    let Some(skill) = all_skills.into_iter().find(|s| s.id == guide_skill_id) else {
        editor_ui.audio_skill_guide_open = None;
        return;
    };

    render_skill_guide_modal_window(
        ui,
        ctx,
        workspace,
        &skill,
        "editing-studio-audio-skill-guide-modal",
        |workspace, composition| {
            let target = resolve_audio_skill_target_context(
                workspace,
                composition,
                editor_ui.text_audio_selected_passage.as_deref(),
            );
            build_audio_skill_copy_prompt(&skill, &target, workspace, composition)
        },
        &mut editor_ui.audio_skill_guide_open,
        &mut editor_ui.audio_skill_copied_notice,
    );
}

pub(super) fn visual_research_skill_guide_modal(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    visuals_state: &super::app_state::ScriptVisualsUiState,
) {
    let Some(guide_skill_id) = editor_ui.visual_research_skill_guide_open.clone() else {
        return;
    };
    ensure_skill_catalogs_loaded(editor_ui);
    let all_skills = editor_ui
        .skill_catalogs
        .merge(SkillSection::VisualResearch, visual_research_skills_catalog());
    let Some(skill) = all_skills.into_iter().find(|s| s.id == guide_skill_id) else {
        editor_ui.visual_research_skill_guide_open = None;
        return;
    };

    render_skill_guide_modal_window(
        ui,
        ctx,
        workspace,
        &skill,
        "editing-studio-visual-research-skill-guide-modal",
        |workspace, composition| {
            let target = resolve_visual_research_skill_target_context(visuals_state);
            build_visual_research_skill_copy_prompt(&skill, &target, workspace, composition)
        },
        &mut editor_ui.visual_research_skill_guide_open,
        &mut editor_ui.visual_research_skill_copied_notice,
    );
}

fn render_skill_guide_modal_window(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    skill: &MotionSkillItem,
    modal_id_str: &'static str,
    prompt_builder: impl FnOnce(&StudioWorkspace, &Composition) -> String,
    guide_open_state: &mut Option<String>,
    copied_notice_state: &mut Option<String>,
) {
    let screen = ctx.content_rect();
    let clip = ui.clip_rect();
    let studio_bounds = if clip.is_positive() && clip.width() > 100.0 && clip.height() > 100.0 {
        clip.intersect(screen)
    } else {
        screen
    };

    let id = egui::Id::new(modal_id_str);
    let backdrop_response =
        super::editing_studio_editor_ui::studio_backdrop(ctx, id.with("backdrop"), studio_bounds);

    let modal_max_width = (studio_bounds.width() * 0.72)
        .clamp(340.0, 740.0)
        .min(studio_bounds.width() - 20.0);
    let modal_max_height = (studio_bounds.height() * 0.85)
        .clamp(280.0, 740.0)
        .min(studio_bounds.height() - 20.0);
    let modal_left = (studio_bounds.left() + (studio_bounds.width() - modal_max_width) * 0.5)
        .max(studio_bounds.left() + 8.0);
    let modal_top = (studio_bounds.top() + (studio_bounds.height() - modal_max_height) * 0.5)
        .max(studio_bounds.top() + 8.0);
    let modal_rect = egui::Rect::from_min_size(
        egui::pos2(modal_left, modal_top),
        egui::vec2(modal_max_width, modal_max_height),
    );

    let mut close_requested = false;
    let mut copy_requested = false;

    egui::Area::new(id.with("window"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_rect.min)
        .constrain(false)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            super::editing_studio_editor_ui::apply_studio_theme(ui);
            ui.set_width(modal_max_width);
            ui.set_max_width(modal_max_width);
            ui.set_max_height(modal_max_height);

            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, ACCENT()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(180),
                })
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        egui::Frame::new()
                            .fill(PANEL_RAISED())
                            .corner_radius(egui::CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.small(
                                    egui::RichText::new(&skill.category_fr)
                                        .strong()
                                        .color(ACCENT()),
                                );
                            });

                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(&skill.name_fr)
                                .size(16.0)
                                .strong()
                                .color(TEXT()),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(egui::RichText::new("✕ Fermer").small().color(TEXT_MUTED()))
                                .clicked()
                            {
                                close_requested = true;
                            }

                            if ui
                                .button(
                                    egui::RichText::new("📋 Copier la consigne")
                                        .small()
                                        .strong()
                                        .color(ACCENT()),
                                )
                                .on_hover_text("Copier la consigne détaillée pour l'agent")
                                .clicked()
                            {
                                copy_requested = true;
                            }
                        });
                    });

                    ui.add_space(4.0);

                    egui::Frame::new()
                        .fill(PANEL_RAISED())
                        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.small(egui::RichText::new("Usage :").strong().color(TEXT()));
                                ui.small(egui::RichText::new(&skill.use_when_fr).color(TEXT_MUTED()));
                            });
                        });
                    ui.add_space(6.0);

                    let scroll_height = (modal_max_height - 130.0).max(120.0);
                    egui::ScrollArea::vertical()
                        .id_salt(id.with("scroll"))
                        .auto_shrink([false, false])
                        .max_height(scroll_height)
                        .show(ui, |ui| {
                            ui.set_width(modal_max_width - 32.0);
                            render_motion_skill_markdown(ui, &skill.markdown_guide);
                        });
                });
        });

    let escape_pressed =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));

    if copy_requested {
        let fallback_composition = workspace
            .composition
            .active
            .is_none()
            .then(|| Composition::blank(&workspace.project_id, "atelier"));
        if let Some(composition) = workspace
            .composition
            .active
            .as_ref()
            .or(fallback_composition.as_ref())
        {
            let prompt = prompt_builder(workspace, composition);
            ctx.copy_text(prompt);
            *copied_notice_state = Some(format!(
                "Consigne détaillée pour \"{}\" copiée dans le presse-papier !",
                skill.name_fr
            ));
        }
    }

    if close_requested || backdrop_response.clicked() || escape_pressed {
        *guide_open_state = None;
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_numbered_markdown_line_detects_numeric_prefixes() {
        assert_eq!(
            parse_numbered_markdown_line("1. **Entrée :** Glissement"),
            Some(("1", "**Entrée :** Glissement"))
        );
        assert_eq!(
            parse_numbered_markdown_line("12. Autre élément"),
            Some(("12", "Autre élément"))
        );
        assert_eq!(parse_numbered_markdown_line("- Liste à puces"), None);
        assert_eq!(parse_numbered_markdown_line("Texte normal."), None);
    }

    #[test]
    fn user_managed_skill_prompt_contains_the_saved_definition() {
        let mut skill = audio_skills_catalog().remove(0);
        skill.is_user_managed = true;
        skill.summary_fr = "Résumé édité".into();
        skill.use_when_fr = "Usage édité".into();
        skill.intent_fr = "Intention modifiée".into();
        skill.prompt_template_fr = "Consigne enregistrée".into();
        skill.markdown_guide = "# Guide enregistré".into();

        let mut prompt = format!(
            "Fiche : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\nParamètres : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`",
            skill.md_filename, skill.json_filename
        );
        crate::editing_studio::append_user_managed_skill_definition(&mut prompt, &skill);

        assert!(prompt.contains("Intention modifiée"));
        assert!(prompt.contains("Résumé édité"));
        assert!(prompt.contains("Usage édité"));
        assert!(prompt.contains("Consigne enregistrée"));
        assert!(prompt.contains("# Guide enregistré"));
        assert!(prompt.contains("contenu ci-dessous"));
        assert!(
            !prompt.contains("native/track-content-desktop/resources/editing-studio/audio-skills")
        );
    }

    #[test]
    fn build_video_montage_prompt_with_clip_target() {
        let skills = video_montage_skills_catalog();
        assert!(!skills.is_empty());
        let skill = &skills[0];

        let target = SkillTargetContext::Clip {
            clip_id: "clip-video-01".into(),
            name: "Plan séquence 1".into(),
            kind: "Vidéo",
            start_us: 2_000_000,
            duration_us: 4_500_000,
        };

        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj", "comp");

        let prompt =
            build_video_montage_skill_copy_prompt(skill, &target, &workspace, &composition);
        assert!(prompt.contains("Plan séquence 1"));
        assert!(prompt.contains("clip-video-01"));
        assert!(prompt.contains("Vidéo"));
        assert!(prompt.contains("2.00 s → 6.50 s"));
        assert!(prompt.contains(&skill.name_fr));
        assert!(prompt.contains(&skill.md_filename));
        assert!(prompt.contains("video-skills"));
    }

    #[test]
    fn build_video_montage_prompt_with_no_target_fallback() {
        let skills = video_montage_skills_catalog();
        let skill = &skills[0];

        let target = SkillTargetContext::None;
        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj", "comp");

        let prompt =
            build_video_montage_skill_copy_prompt(skill, &target, &workspace, &composition);
        assert!(prompt.contains("Position curseur"));
        assert!(prompt.contains(&skill.name_fr));
        assert!(prompt.contains("video-skills"));
    }

    #[test]
    fn build_video_montage_prompt_with_multiple_clips_target() {
        let skills = video_montage_skills_catalog();
        let skill = &skills[0];

        let target = SkillTargetContext::MultipleClips {
            count: 3,
            start_us: 1_000_000,
            end_us: 8_000_000,
        };
        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj", "comp");

        let prompt =
            build_video_montage_skill_copy_prompt(skill, &target, &workspace, &composition);
        assert!(prompt.contains("3 clips"));
        assert!(prompt.contains("1.00 s → 8.00 s"));
        assert!(prompt.contains("video-skills"));
    }

    #[test]
    fn text_audio_and_video_montage_catalogs_are_distinct() {
        let text_skills = motion_skills_catalog();
        let video_skills = video_montage_skills_catalog();

        assert_eq!(text_skills.len(), 5);
        assert_eq!(video_skills.len(), 6);

        let text_ids: std::collections::BTreeSet<_> = text_skills.iter().map(|s| &s.id).collect();
        let video_ids: std::collections::BTreeSet<_> = video_skills.iter().map(|s| &s.id).collect();

        // Ensure zero intersection between the two catalogs
        let common: Vec<_> = text_ids.intersection(&video_ids).collect();
        assert!(common.is_empty(), "Catalogs must not overlap: {:?}", common);
    }

    #[test]
    fn motion_skills_columns_responsive_breakpoints() {
        assert_eq!(motion_skills_columns_for_width(1200.0), 4);
        assert_eq!(motion_skills_columns_for_width(800.0), 4);
        assert_eq!(motion_skills_columns_for_width(520.0), 4);
        assert_eq!(motion_skills_columns_for_width(480.0), 4);
        assert_eq!(motion_skills_columns_for_width(479.0), 2);
        assert_eq!(motion_skills_columns_for_width(380.0), 2);
        assert_eq!(motion_skills_columns_for_width(260.0), 2);
    }

    #[test]
    fn audio_skills_catalog_and_prompt_generation() {
        let skills = audio_skills_catalog();
        assert_eq!(skills.len(), 5);
        assert!(!skills.iter().any(|s| s.id == "audio_expressive_tags"));

        let gemini = skills
            .iter()
            .find(|s| s.id == "gemini_tts_voice")
            .expect("gemini_tts_voice missing");
        assert_eq!(gemini.category_fr, "Sites & Voix");
        assert!(gemini.prompt_template_fr.contains("audio.gemini-tts"));
        assert!(gemini.prompt_template_fr.contains("--user-authorization"));
        assert!(gemini.prompt_template_fr.contains("wordCues"));

        let target = SkillTargetContext::Clip {
            clip_id: "audio-clip-01".into(),
            name: "Voix off chapitre 1".into(),
            kind: "Voix off",
            start_us: 1_000_000,
            duration_us: 3_500_000,
        };
        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj", "comp");

        let prompt = build_audio_skill_copy_prompt(gemini, &target, &workspace, &composition);
        assert!(prompt.contains("Voix off chapitre 1"));
        assert!(prompt.contains("audio-clip-01"));
        assert!(prompt.contains("audio-skills"));
        assert!(prompt.contains("1.00 s → 4.50 s"));
    }

    #[test]
    fn built_in_skill_prompts_preserve_content_and_avoid_forced_variants() {
        let target = SkillTargetContext::None;
        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj", "comp");

        for skill in motion_skills_catalog() {
            let prompt =
                build_text_motion_skill_copy_prompt(&skill, &target, &workspace, &composition);
            assert!(prompt.contains("Préserver les sous-titres"), "{}", skill.id);
            assert!(prompt.contains("proposition principale"), "{}", skill.id);
            assert!(!prompt.contains("Réaliser 2 variations"), "{}", skill.id);
        }

        for skill in video_montage_skills_catalog() {
            let prompt =
                build_video_montage_skill_copy_prompt(&skill, &target, &workspace, &composition);
            assert!(
                prompt.contains("proposition de montage principale"),
                "{}",
                skill.id
            );
            assert!(
                prompt.contains("cadence déclarée par la composition"),
                "{}",
                skill.id
            );
            assert!(!prompt.contains("60 i/s"), "{}", skill.id);
        }

        for skill in audio_skills_catalog() {
            let prompt = build_audio_skill_copy_prompt(&skill, &target, &workspace, &composition);
            assert!(prompt.contains("préserver la dynamique"), "{}", skill.id);
            assert!(
                prompt.contains("ne pas imposer un niveau de loudness ou de True Peak"),
                "{}",
                skill.id
            );
        }
    }

    #[test]
    fn visual_research_skills_catalog_and_prompt_generation() {
        let skills = visual_research_skills_catalog();
        assert_eq!(skills.len(), 9);

        let router = skills
            .iter()
            .find(|s| s.id == "web_media_research_router")
            .expect("web_media_research_router missing");
        assert_eq!(router.category_fr, "Routeur");

        let mut visuals_state = super::super::app_state::ScriptVisualsUiState::default();
        assert!(matches!(
            resolve_visual_research_skill_target_context(&visuals_state),
            SkillTargetContext::None
        ));

        let text = "La lumière traverse la vieille ville";
        let mut doc = crate::editing_studio::ScriptVisualDocument::new("proj-visuals");
        doc.passages.push(crate::editing_studio::ScriptVisualPassage {
            passage_id: "passage-01".into(),
            start_char: 0,
            end_char: text.chars().count(),
            text: text.into(),
            meaning: "Plan d'ouverture atmosphérique".into(),
            intent: "Établir le décor historique".into(),
            act_id: String::new(),
            act_label: String::new(),
            visual_role: Default::default(),
            target_medium: Default::default(),
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: crate::editing_studio::script_sha256(text),
            word_cues: Vec::new(),
            start_us: Some(1_000_000),
            end_us: Some(4_500_000),
            timing_basis: Some(crate::editing_studio::VisualTimingBasis::Manual),
            decision: crate::editing_studio::VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
        });
        visuals_state.document = Some(doc);
        visuals_state.selected_passage_id = Some("passage-01".into());

        let target = resolve_visual_research_skill_target_context(&visuals_state);
        assert!(matches!(
            target,
            SkillTargetContext::VisualPassage {
                ref passage_id,
                unillustrated_count: 1,
                ..
            } if passage_id == "passage-01"
        ));

        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj-visuals", "Montage principal");
        let prompt =
            build_visual_research_skill_copy_prompt(router, &target, &workspace, &composition);
        assert!(prompt.contains("visual-skills/web_media_research_router.md"));
        assert!(prompt.contains("La lumière traverse la vieille ville"));
        assert!(prompt.contains("1.00 s → 4.50 s"));
        assert!(prompt.contains("Passages restants à illustrer** : 1"));
    }
}
