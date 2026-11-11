use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;

use super::app_state::{EditingStudioUiState, SkillEditorDraft, SkillManagerModal};
use super::editing_studio_theme::*;
use crate::editing_studio::{
    MotionSkillItem, SkillCatalogsState, SkillSection, load_skill_catalogs, save_skill_catalogs,
};

pub(super) fn ensure_skill_catalogs_loaded(editor_ui: &mut EditingStudioUiState) {
    if editor_ui.skill_catalogs_loaded {
        return;
    }

    match load_skill_catalogs() {
        Ok(state) => editor_ui.skill_catalogs = state,
        Err(error) => editor_ui.skill_catalogs_load_error = Some(error),
    }
    editor_ui.skill_catalogs_loaded = true;
}

pub(super) fn retry_skill_catalogs_load(editor_ui: &mut EditingStudioUiState) {
    editor_ui.skill_catalogs_loaded = false;
    editor_ui.skill_catalogs_load_error = None;
    ensure_skill_catalogs_loaded(editor_ui);
}

pub(super) fn open_skill_create(editor_ui: &mut EditingStudioUiState, section: SkillSection) {
    if editor_ui.skill_catalogs_load_error.is_some() {
        return;
    }
    editor_ui.skill_manager_modal = Some(SkillManagerModal::Edit {
        section,
        original_id: None,
        draft: SkillEditorDraft::default(),
        error: None,
    });
}

pub(super) fn open_skill_edit(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    skill: &MotionSkillItem,
) {
    if editor_ui.skill_catalogs_load_error.is_some() {
        return;
    }
    editor_ui.skill_manager_modal = Some(SkillManagerModal::Edit {
        section,
        original_id: Some(skill.id.clone()),
        draft: SkillEditorDraft::from(skill),
        error: None,
    });
}

pub(super) fn open_skill_delete(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    skill: &MotionSkillItem,
) {
    editor_ui.skill_manager_modal = Some(SkillManagerModal::Delete {
        section,
        skill_id: skill.id.clone(),
        skill_name: skill.name_fr.clone(),
        error: None,
    });
}

pub(super) fn persist_soft_delete_set(
    section: SkillSection,
    deleted: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    let value = serde_json::to_value(deleted)
        .map_err(|error| format!("Impossible d'enregistrer la corbeille des skills : {error}"))?;
    crate::storage::Database::open()?.set_setting_value(section.soft_deleted_setting_key(), &value)
}

pub(super) fn render_skill_soft_delete_error(
    ui: &mut egui::Ui,
    editor_ui: &EditingStudioUiState,
    section: SkillSection,
) {
    if let Some((error_section, message)) = &editor_ui.skill_soft_delete_error
        && *error_section == section
    {
        ui.colored_label(
            egui::Color32::LIGHT_RED,
            format!("La modification de la corbeille n'a pas été enregistrée : {message}"),
        );
    }
}

pub(super) fn render_skill_manager_modal(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    base: &[MotionSkillItem],
) {
    let Some(modal) = editor_ui.skill_manager_modal.take() else {
        return;
    };

    match modal {
        SkillManagerModal::Edit {
            section: modal_section,
            original_id,
            mut draft,
            mut error,
        } if modal_section == section => {
            let mut close = false;
            let mut save = false;
            show_modal_frame(ui, ctx, "editing-studio-skill-edit-modal", false, |ui| {
                ui.heading(if original_id.is_some() {
                    "Modifier le skill"
                } else {
                    "Créer un skill"
                });
                ui.label(egui::RichText::new(section.label()).small().color(ACCENT));
                ui.small("Nom, catégorie, résumé, intention, usage et consigne sont obligatoires.");
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .id_salt("editing-studio-skill-edit-scroll")
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 66.0).max(180.0))
                    .show(ui, |ui| {
                        edit_field(ui, "Nom", &mut draft.name_fr, 1);
                        edit_field(ui, "Catégorie", &mut draft.category_fr, 1);
                        edit_field(ui, "Résumé", &mut draft.summary_fr, 3);
                        edit_field(ui, "Intention", &mut draft.intent_fr, 3);
                        edit_field(ui, "Quand l'utiliser", &mut draft.use_when_fr, 3);
                        edit_field(
                            ui,
                            "Consigne pour l'agent",
                            &mut draft.prompt_template_fr,
                            5,
                        );
                        edit_field(ui, "Guide Markdown", &mut draft.markdown_guide, 8);
                    });

                if let Some(message) = &error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::LIGHT_RED, message);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Annuler").clicked() {
                        close = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(draft_is_valid(&draft), egui::Button::new("Enregistrer"))
                            .clicked()
                        {
                            save = true;
                        }
                    });
                });
            });

            if save {
                match save_draft(editor_ui, section, original_id.as_deref(), &draft, base) {
                    Ok(name) => {
                        editor_ui.skill_soft_delete_error = None;
                        set_notice(editor_ui, section, format!("Skill « {name} » enregistré."));
                        close = true;
                    }
                    Err(message) => error = Some(message),
                }
            }
            if !close {
                editor_ui.skill_manager_modal = Some(SkillManagerModal::Edit {
                    section: modal_section,
                    original_id,
                    draft,
                    error,
                });
            }
        }
        SkillManagerModal::Delete {
            section: modal_section,
            skill_id,
            skill_name,
            mut error,
        } if modal_section == section => {
            let mut close = false;
            let mut soft_delete = false;
            let mut hard_delete = false;
            let can_hard_delete = editor_ui.skill_catalogs_load_error.is_none();
            show_modal_frame(ui, ctx, "editing-studio-skill-delete-modal", true, |ui| {
                ui.heading("Supprimer ce skill ?");
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&skill_name).strong().color(TEXT));
                ui.add_space(6.0);
                ui.label("Tu peux le retirer de la liste et le restaurer plus tard, ou le supprimer définitivement de ce profil local.");
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Section :").strong());
                    ui.label(section.label());
                });
                if let Some(message) = &error {
                    ui.add_space(6.0);
                    ui.colored_label(egui::Color32::LIGHT_RED, message);
                }
                if !can_hard_delete {
                    ui.add_space(4.0);
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        "Le catalogue local n'a pas pu être chargé; annule puis réessaie.",
                    );
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Annuler").clicked() {
                        close = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                can_hard_delete,
                                egui::Button::new(
                                    egui::RichText::new("Supprimer définitivement")
                                        .color(egui::Color32::LIGHT_RED),
                                ),
                            )
                            .clicked()
                        {
                            hard_delete = true;
                        }
                        if ui.button("Retirer de la liste").clicked() {
                            soft_delete = true;
                        }
                    });
                });
            });

            if soft_delete {
                let mut deleted = soft_deleted(editor_ui, section).clone();
                deleted.insert(skill_id.clone());
                match persist_soft_delete_set(section, &deleted) {
                    Ok(()) => {
                        set_soft_deleted(editor_ui, section, deleted);
                        set_last_deleted(editor_ui, section, Some(skill_id.clone()));
                        editor_ui.skill_soft_delete_error = None;
                        clear_skill_transient_state(editor_ui, section, &skill_id);
                        set_notice(
                            editor_ui,
                            section,
                            format!(
                                "Skill « {skill_name} » retiré de la liste. Tu peux le restaurer."
                            ),
                        );
                        close = true;
                    }
                    Err(message) => error = Some(message),
                }
            } else if hard_delete {
                let mut updated = editor_ui.skill_catalogs.clone();
                updated.permanently_delete(section, base, &skill_id);
                match save_skill_catalogs(&updated) {
                    Ok(()) => {
                        editor_ui.skill_catalogs = updated;
                        editor_ui.skill_soft_delete_error = None;
                        clear_skill_transient_state(editor_ui, section, &skill_id);
                        set_notice(
                            editor_ui,
                            section,
                            format!(
                                "Skill « {skill_name} » supprimé définitivement du profil local."
                            ),
                        );
                        close = true;
                    }
                    Err(message) => error = Some(message),
                }
            }

            if !close {
                editor_ui.skill_manager_modal = Some(SkillManagerModal::Delete {
                    section: modal_section,
                    skill_id,
                    skill_name,
                    error,
                });
            }
        }
        other => editor_ui.skill_manager_modal = Some(other),
    }
}

fn edit_field(ui: &mut egui::Ui, label: &str, value: &mut String, rows: usize) {
    ui.label(egui::RichText::new(label).strong().color(TEXT));
    let width = ui.available_width();
    if rows == 1 {
        ui.add(egui::TextEdit::singleline(value).desired_width(width));
    } else {
        ui.add(
            egui::TextEdit::multiline(value)
                .desired_rows(rows)
                .desired_width(width),
        );
    }
    ui.add_space(5.0);
}

fn draft_is_valid(draft: &SkillEditorDraft) -> bool {
    [
        &draft.name_fr,
        &draft.category_fr,
        &draft.summary_fr,
        &draft.intent_fr,
        &draft.use_when_fr,
        &draft.prompt_template_fr,
    ]
    .iter()
    .all(|value| !value.trim().is_empty())
}

fn save_draft(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    original_id: Option<&str>,
    draft: &SkillEditorDraft,
    base: &[MotionSkillItem],
) -> Result<String, String> {
    if let Some(error) = &editor_ui.skill_catalogs_load_error {
        return Err(format!(
            "Le catalogue local n'a pas pu être chargé : {error}"
        ));
    }

    let id = original_id
        .map(str::to_owned)
        .unwrap_or_else(|| new_skill_id(&draft.name_fr, &editor_ui.skill_catalogs, base));
    let skill = MotionSkillItem {
        id: id.clone(),
        name_fr: draft.name_fr.trim().to_owned(),
        category_fr: draft.category_fr.trim().to_owned(),
        summary_fr: draft.summary_fr.trim().to_owned(),
        intent_fr: draft.intent_fr.trim().to_owned(),
        use_when_fr: draft.use_when_fr.trim().to_owned(),
        prompt_template_fr: draft.prompt_template_fr.trim().to_owned(),
        markdown_guide: draft.markdown_guide.trim().to_owned(),
        json_filename: if draft.json_filename.is_empty() {
            format!("{id}.json")
        } else {
            draft.json_filename.clone()
        },
        md_filename: if draft.md_filename.is_empty() {
            format!("{id}.md")
        } else {
            draft.md_filename.clone()
        },
        is_user_managed: true,
    };

    let mut updated = editor_ui.skill_catalogs.clone();
    updated.upsert(section, base, skill);
    save_skill_catalogs(&updated)?;
    editor_ui.skill_catalogs = updated;
    Ok(draft.name_fr.trim().to_owned())
}

fn new_skill_id(name: &str, state: &SkillCatalogsState, base: &[MotionSkillItem]) -> String {
    let slug = name
        .chars()
        .filter_map(|character| {
            if character.is_ascii_alphanumeric() {
                Some(character.to_ascii_lowercase())
            } else if character.is_whitespace() || character == '-' || character == '_' {
                Some('_')
            } else {
                None
            }
        })
        .collect::<String>()
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let slug: String = slug.chars().take(48).collect();
    let slug = if slug.is_empty() { "skill" } else { &slug };
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut id = format!("custom_{slug}_{timestamp:x}");
    let occupied = |candidate: &str| {
        base.iter().any(|skill| skill.id == candidate)
            || [
                SkillSection::TextMotion,
                SkillSection::VideoMontage,
                SkillSection::Audio,
            ]
            .iter()
            .any(|section| {
                let data = state.section(*section);
                data.custom.contains_key(candidate)
                    || data.overrides.contains_key(candidate)
                    || data.permanently_deleted.contains(candidate)
            })
    };
    let mut suffix = 1_u32;
    while occupied(&id) {
        id = format!("custom_{slug}_{timestamp:x}_{suffix}");
        suffix += 1;
    }
    id
}

fn soft_deleted(
    editor_ui: &EditingStudioUiState,
    section: SkillSection,
) -> &std::collections::BTreeSet<String> {
    match section {
        SkillSection::TextMotion => &editor_ui.text_motion_skills_deleted,
        SkillSection::VideoMontage => &editor_ui.video_montage_skills_deleted,
        SkillSection::Audio => &editor_ui.audio_skills_deleted,
    }
}

pub(super) fn set_soft_deleted(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    deleted: std::collections::BTreeSet<String>,
) {
    match section {
        SkillSection::TextMotion => editor_ui.text_motion_skills_deleted = deleted,
        SkillSection::VideoMontage => editor_ui.video_montage_skills_deleted = deleted,
        SkillSection::Audio => editor_ui.audio_skills_deleted = deleted,
    }
}

pub(super) fn set_last_deleted(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    id: Option<String>,
) {
    match section {
        SkillSection::TextMotion => editor_ui.text_motion_skill_last_deleted = id,
        SkillSection::VideoMontage => editor_ui.video_montage_skill_last_deleted = id,
        SkillSection::Audio => editor_ui.audio_skill_last_deleted = id,
    }
}

pub(super) fn set_notice(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    message: String,
) {
    match section {
        SkillSection::TextMotion => editor_ui.text_motion_skill_copied_notice = Some(message),
        SkillSection::VideoMontage => editor_ui.video_montage_skill_copied_notice = Some(message),
        SkillSection::Audio => editor_ui.audio_skill_copied_notice = Some(message),
    }
}

fn clear_skill_transient_state(
    editor_ui: &mut EditingStudioUiState,
    section: SkillSection,
    id: &str,
) {
    match section {
        SkillSection::TextMotion => {
            editor_ui.text_motion_skill_expanded.remove(id);
            if editor_ui.text_motion_skill_guide_open.as_deref() == Some(id) {
                editor_ui.text_motion_skill_guide_open = None;
            }
        }
        SkillSection::VideoMontage => {
            editor_ui.video_montage_skill_expanded.remove(id);
            if editor_ui.video_montage_skill_guide_open.as_deref() == Some(id) {
                editor_ui.video_montage_skill_guide_open = None;
            }
        }
        SkillSection::Audio => {
            editor_ui.audio_skill_expanded.remove(id);
            if editor_ui.audio_skill_guide_open.as_deref() == Some(id) {
                editor_ui.audio_skill_guide_open = None;
            }
        }
    }
}

fn show_modal_frame(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id_name: &'static str,
    full_screen: bool,
    content: impl FnOnce(&mut egui::Ui),
) {
    let screen = ctx.content_rect();
    let clip = ui.clip_rect();
    let bounds = if full_screen {
        screen
    } else if clip.is_positive() && clip.width() > 100.0 && clip.height() > 100.0 {
        clip.intersect(screen)
    } else {
        screen
    };
    let id = egui::Id::new(id_name);
    let _backdrop_response =
        super::editing_studio_editor_ui::studio_backdrop(ctx, id.with("backdrop"), bounds);

    let max_width = (bounds.width() * 0.76)
        .clamp(360.0, 760.0)
        .min(bounds.width() - 20.0);
    let max_height = (bounds.height() * 0.88)
        .clamp(320.0, 820.0)
        .min(bounds.height() - 20.0);
    let position = egui::pos2(
        bounds.left() + (bounds.width() - max_width) * 0.5,
        bounds.top() + (bounds.height() - max_height) * 0.5,
    );

    egui::Area::new(id.with("window"))
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .constrain(false)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            super::editing_studio_editor_ui::apply_studio_theme(ui);
            ui.set_width(max_width);
            ui.set_max_width(max_width);
            ui.set_height(max_height);
            ui.set_max_height(max_height);
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, ACCENT))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(180),
                })
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, content);
        });
}
