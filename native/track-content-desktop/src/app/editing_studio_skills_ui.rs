use std::collections::BTreeSet;

use eframe::egui;

use super::app_state::EditingStudioUiState;
use super::editing_studio_theme::*;
use crate::editing_studio::{
    audio_skills_catalog, motion_skills_catalog, video_montage_skills_catalog, Composition, MotionSkillItem,
    TextPassage, Workspace as StudioWorkspace,
};

pub(crate) const TEXT_MOTION_SKILLS_DELETED_KEY: &str = "editing_studio_text_motion_skills_deleted";
pub(crate) const VIDEO_MONTAGE_SKILLS_DELETED_KEY: &str =
    "editing_studio_video_montage_skills_deleted";
pub(crate) const AUDIO_SKILLS_DELETED_KEY: &str = "editing_studio_audio_skills_deleted";

pub(crate) fn persist_text_motion_skills_deleted(deleted: &BTreeSet<String>) {
    match crate::storage::Database::open() {
        Ok(mut database) => match serde_json::to_value(deleted) {
            Ok(val) => {
                if let Err(e) = database.set_setting_value(TEXT_MOTION_SKILLS_DELETED_KEY, &val) {
                    eprintln!("Erreur lors de l'enregistrement des cartes motion supprimées : {e}");
                }
            }
            Err(e) => {
                eprintln!("Erreur de sérialisation des cartes motion supprimées : {e}");
            }
        },
        Err(e) => {
            eprintln!("Impossible d'ouvrir la base locale pour enregistrer les cartes motion supprimées : {e}");
        }
    }
}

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

pub(crate) fn persist_video_montage_skills_deleted(deleted: &BTreeSet<String>) {
    match crate::storage::Database::open() {
        Ok(mut database) => match serde_json::to_value(deleted) {
            Ok(val) => {
                if let Err(e) = database.set_setting_value(VIDEO_MONTAGE_SKILLS_DELETED_KEY, &val) {
                    eprintln!("Erreur lors de l'enregistrement des cartes montage vidéo supprimées : {e}");
                }
            }
            Err(e) => {
                eprintln!("Erreur de sérialisation des cartes montage vidéo supprimées : {e}");
            }
        },
        Err(e) => {
            eprintln!("Impossible d'ouvrir la base locale pour enregistrer les cartes montage vidéo supprimées : {e}");
        }
    }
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

pub(crate) fn persist_audio_skills_deleted(deleted: &BTreeSet<String>) {
    match crate::storage::Database::open() {
        Ok(mut database) => match serde_json::to_value(deleted) {
            Ok(val) => {
                if let Err(e) = database.set_setting_value(AUDIO_SKILLS_DELETED_KEY, &val) {
                    eprintln!("Erreur lors de l'enregistrement des cartes audio supprimées : {e}");
                }
            }
            Err(e) => {
                eprintln!("Erreur de sérialisation des cartes audio supprimées : {e}");
            }
        },
        Err(e) => {
            eprintln!("Impossible d'ouvrir la base locale pour enregistrer les cartes audio supprimées : {e}");
        }
    }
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

#[derive(Clone, Debug, PartialEq)]
pub(super) enum SkillTargetContext<'a> {
    Passage(&'a TextPassage),
    Clip {
        clip_id: String,
        name: String,
        kind: &'static str,
        start_us: i64,
        duration_us: i64,
    },
    MultipleClips {
        count: usize,
        start_us: i64,
        end_us: i64,
    },
    None,
}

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
    if let Some(clip_id) = workspace.composition.selected_clip_id.as_deref() {
        if let Some(clip) = composition
            .video_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
        {
            let name = composition
                .asset(&clip.asset_id)
                .map_or_else(|| "Vidéo".to_owned(), |a| a.name.clone());
            return SkillTargetContext::Clip {
                clip_id: clip.clip_id.clone(),
                name,
                kind: "Vidéo",
                start_us: clip.start_us,
                duration_us: clip.duration_us,
            };
        }

        if let Some(clip) = composition
            .image_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
        {
            let name = composition
                .asset(&clip.asset_id)
                .map_or_else(|| "Image".to_owned(), |a| a.name.clone());
            return SkillTargetContext::Clip {
                clip_id: clip.clip_id.clone(),
                name,
                kind: "Image",
                start_us: clip.start_us,
                duration_us: clip.duration_us,
            };
        }

        if let Some(clip) = composition
            .text_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
        {
            return SkillTargetContext::Clip {
                clip_id: clip.clip_id.clone(),
                name: clip.text.clone(),
                kind: "Titre",
                start_us: clip.start_us,
                duration_us: clip.duration_us,
            };
        }

        if let Some(clip) = composition
            .audio_clips
            .iter()
            .find(|c| c.clip_id == clip_id)
        {
            let name = composition
                .asset(&clip.asset_id)
                .map_or_else(|| "Audio".to_owned(), |a| a.name.clone());
            return SkillTargetContext::Clip {
                clip_id: clip.clip_id.clone(),
                name,
                kind: "Audio",
                start_us: clip.start_us,
                duration_us: clip.duration_us,
            };
        }
    }

    if workspace.composition.selected_clip_ids.len() > 1 {
        let count = workspace.composition.selected_clip_ids.len();
        let mut min_start = i64::MAX;
        let mut max_end = i64::MIN;
        for clip_id in &workspace.composition.selected_clip_ids {
            if let Some(c) = composition.video_clips.iter().find(|c| &c.clip_id == clip_id) {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            } else if let Some(c) = composition.image_clips.iter().find(|c| &c.clip_id == clip_id) {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            } else if let Some(c) = composition.text_clips.iter().find(|c| &c.clip_id == clip_id) {
                min_start = min_start.min(c.start_us);
                max_end = max_end.max(c.start_us + c.duration_us);
            } else if let Some(c) = composition.audio_clips.iter().find(|c| &c.clip_id == clip_id) {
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
            if let Some(c) = composition.audio_clips.iter().find(|c| &c.clip_id == clip_id) {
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
    match target {
        SkillTargetContext::Passage(passage) => {
            let start_s = passage.start_us as f64 / 1_000_000.0;
            let end_s = passage.end_us as f64 / 1_000_000.0;
            let dur_s = (passage.end_us.saturating_sub(passage.start_us)) as f64 / 1_000_000.0;
            let raw_clip_ids = passage
                .source_clip_ids
                .iter()
                .chain(passage.linked_clip_ids.iter())
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            let raw_clips_line = if raw_clip_ids.is_empty() {
                "aucun clip brut lié".to_owned()
            } else {
                raw_clip_ids
                    .iter()
                    .map(|id| format!("`{id}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            format!(
                "### Demande d'application de Skill Motion Design Typographique\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche de référence** : `native/track-content-desktop/resources/editing-studio/skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/skills/{}`\n\
                 - **Passage cible** : \"{}\" (id: `{}`)\n\
                 - **Clip(s) brut(s) du passage à remplacer** : {}\n\
                 - **Minutage du passage** : {:.2} s → {:.2} s (durée : {:.2} s)\n\n\
                 **Instructions pour l'agent** :\n\
                 1. Consulter la fiche `native/track-content-desktop/resources/editing-studio/skills/{}` pour respecter la chorégraphie et l'intention visuelle.\n\
                 2. **Règle anti-doublon obligatoire** : retirer (`remove_text_clip`) ou remplacer (`update_text_clip`) le clip texte brut d'origine du passage ({}) situé en bas d'écran (`y = 85 %`), afin que la typographie cinétique prenne le relais sans sous-titre brut redondant ni collision visuelle.\n\
                 3. Réaliser 2 variations créatives (Partition A et Partition B) dans la timeline pour ce passage.\n\
                 4. Enregistrer les propositions dans la composition afin qu'elles soient immédiatement prévisualisables via les boutons Partition A / Partition B dans la barre temporelle.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                passage.text,
                passage.passage_id,
                raw_clips_line,
                start_s,
                end_s,
                dur_s,
                skill.md_filename,
                raw_clips_line,
            )
        }
        _ => {
            let playhead_s = workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
            let total_s = composition.duration_us() as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill Motion Design Typographique\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche de référence** : `native/track-content-desktop/resources/editing-studio/skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/skills/{}`\n\
                 - **Position curseur** : {:.2} s (durée totale : {:.2} s)\n\n\
                 **Instructions pour l'agent** :\n\
                 1. Consulter la fiche `native/track-content-desktop/resources/editing-studio/skills/{}` pour la chorégraphie.\n\
                 2. Choisir le passage ou segment adéquat autour du curseur ({:.2} s) et appliquer le skill.\n\
                 3. **Règle anti-doublon obligatoire** : retirer (`remove_text_clip`) ou remplacer (`update_text_clip`) le clip texte brut d'origine lié au passage ciblé (`y = 85 %`) pour que le motion design remplace intégralement le sous-titre brut sans doublon ni collision en bas d'écran.\n\
                 4. Réaliser 2 variations (Partition A et Partition B) dans la timeline pour permettre la prévisualisation et comparaison dans le Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                playhead_s,
                total_s,
                skill.md_filename,
                playhead_s,
            )
        }
    }
}

pub(super) fn build_video_montage_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    workspace: &StudioWorkspace,
    composition: &Composition,
) -> String {
    match target {
        SkillTargetContext::Clip {
            clip_id,
            name,
            kind,
            start_us,
            duration_us,
        } => {
            let start_s = *start_us as f64 / 1_000_000.0;
            let end_s = (*start_us + *duration_us) as f64 / 1_000_000.0;
            let dur_s = *duration_us as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill de Montage Vidéo\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/video-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/video-skills/{}`\n\
                 - **Clip cible** : \"{}\" ({}, id: `{}`)\n\
                 - **Minutage du plan** : {:.2} s → {:.2} s (durée : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/video-skills/{}` pour appliquer précisément la méthode de montage.\n\
                 2. {}\n\
                 3. **Respect des pistes existantes** : préserver l'intégrité des autres pistes et ne pas modifier les éléments verrouillés.\n\
                 4. Réaliser 2 propositions de montage distinctes (Partition A et Partition B) pour permettre la comparaison immédiate dans la timeline.\n\
                 5. Contrôler le rendu et la cadence native (60 i/s) dans le lecteur du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                name,
                kind,
                clip_id,
                start_s,
                end_s,
                dur_s,
                skill.md_filename,
                skill.prompt_template_fr,
            )
        }
        SkillTargetContext::MultipleClips {
            count,
            start_us,
            end_us,
        } => {
            let start_s = *start_us as f64 / 1_000_000.0;
            let end_s = *end_us as f64 / 1_000_000.0;
            let dur_s = (*end_us - *start_us) as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill de Montage Vidéo\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/video-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/video-skills/{}`\n\
                 - **Sélection cible** : {} clips ({:.2} s → {:.2} s, durée : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/video-skills/{}` pour la méthode.\n\
                 2. {}\n\
                 3. **Respect des pistes existantes** : préserver l'intégrité des autres pistes et ne pas modifier les éléments verrouillés.\n\
                 4. Réaliser 2 propositions de montage distinctes (Partition A et Partition B) pour permettre la comparaison immédiate dans la timeline.\n\
                 5. Contrôler le rendu et la cadence native (60 i/s) dans le lecteur du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                count,
                start_s,
                end_s,
                dur_s,
                skill.md_filename,
                skill.prompt_template_fr,
            )
        }
        _ => {
            let playhead_s = workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
            let total_s = composition.duration_us() as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill de Montage Vidéo\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/video-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/video-skills/{}`\n\
                 - **Position curseur** : {:.2} s (durée totale : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/video-skills/{}` pour la méthode.\n\
                 2. Identifier les plans utiles autour du curseur ({:.2} s) et appliquer le skill.\n\
                 3. {}\n\
                 4. Réaliser 2 propositions de montage distinctes (Partition A et Partition B) pour permettre la comparaison immédiate dans la timeline.\n\
                 5. Contrôler le rendu et la cadence native (60 i/s) dans le lecteur du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                playhead_s,
                total_s,
                skill.md_filename,
                playhead_s,
                skill.prompt_template_fr,
            )
        }
    }
}

pub(super) fn build_audio_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    workspace: &StudioWorkspace,
    composition: &Composition,
) -> String {
    match target {
        SkillTargetContext::Clip {
            clip_id,
            name,
            kind,
            start_us,
            duration_us,
        } => {
            let start_s = *start_us as f64 / 1_000_000.0;
            let end_s = (*start_us + *duration_us) as f64 / 1_000_000.0;
            let dur_s = *duration_us as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill Audio & Voix\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Clip audio cible** : \"{}\" ({}, id: `{}`)\n\
                 - **Minutage** : {:.2} s → {:.2} s (durée : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/audio-skills/{}` pour la méthode audio.\n\
                 2. {}\n\
                 3. **Intégrité sonore** : préserver la dynamique et les niveaux sans saturation numérique (True Peak < -1.0 dBTP).\n\
                 4. Synchroniser avec précision le résultat audio dans les pistes de la composition et vérifier au lecteur vidéo du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                name,
                kind,
                clip_id,
                start_s,
                end_s,
                dur_s,
                skill.md_filename,
                skill.prompt_template_fr,
            )
        }
        SkillTargetContext::MultipleClips {
            count,
            start_us,
            end_us,
        } => {
            let start_s = *start_us as f64 / 1_000_000.0;
            let end_s = *end_us as f64 / 1_000_000.0;
            let dur_s = (*end_us - *start_us) as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill Audio & Voix\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Sélection cible** : {} clips audio ({:.2} s → {:.2} s, durée : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/audio-skills/{}` pour la méthode.\n\
                 2. {}\n\
                 3. **Respect des pistes audio** : préserver le mixage des pistes non concernées.\n\
                 4. Vérifier l'équilibre sonore dans le lecteur vidéo du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                count,
                start_s,
                end_s,
                dur_s,
                skill.md_filename,
                skill.prompt_template_fr,
            )
        }
        SkillTargetContext::Passage(passage) => {
            let start_s = passage.start_us as f64 / 1_000_000.0;
            let end_s = passage.end_us as f64 / 1_000_000.0;
            let dur_s = (passage.end_us.saturating_sub(passage.start_us)) as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill Audio & Voix\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Passage script cible** : \"{}\" (id: `{}`)\n\
                 - **Minutage du passage** : {:.2} s → {:.2} s (durée : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/audio-skills/{}`.\n\
                 2. {}\n\
                 3. Caler l'enregistrement ou le traitement audio exactement sur les repères temporels de ce passage.\n\
                 4. Contrôler le rendu au lecteur vidéo du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                passage.text,
                passage.passage_id,
                start_s,
                end_s,
                dur_s,
                skill.md_filename,
                skill.prompt_template_fr,
            )
        }
        _ => {
            let playhead_s = workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
            let total_s = composition.duration_us() as f64 / 1_000_000.0;
            format!(
                "### Demande d'application de Skill Audio & Voix\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche technique** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/audio-skills/{}`\n\
                 - **Position curseur** : {:.2} s (durée totale : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche technique `native/track-content-desktop/resources/editing-studio/audio-skills/{}`.\n\
                 2. Identifier les sources audio utiles autour du curseur ({:.2} s) et appliquer le skill.\n\
                 3. {}\n\
                 4. Vérifier la synchronisation et le mixage dans le lecteur du Studio.",
                workspace.project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                playhead_s,
                total_s,
                skill.md_filename,
                playhead_s,
                skill.prompt_template_fr,
            )
        }
    }
}

pub(super) fn motion_skills_columns_for_width(available_width: f32) -> usize {
    if available_width >= 760.0 {
        3
    } else if available_width >= 480.0 {
        2
    } else {
        1
    }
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

    let target = resolve_text_audio_skill_target_context(
        workspace,
        editor_ui.text_audio_selected_passage.as_deref(),
        composition,
    );
    let all_skills = motion_skills_catalog();
    let skills: Vec<_> = all_skills
        .iter()
        .filter(|s| !editor_ui.text_motion_skills_deleted.contains(&s.id))
        .cloned()
        .collect();

    let available_width = ui.available_width();
    let num_columns = motion_skills_columns_for_width(available_width);

    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("CATALOGUE DES SKILLS · {}", skills.len()))
                .small()
                .strong()
                .color(ACCENT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(
                egui::RichText::new(format!(
                    "{num_columns} colonne{}",
                    if num_columns > 1 { "s" } else { "" }
                ))
                .color(TEXT_MUTED),
            );
            if !editor_ui.text_motion_skills_deleted.is_empty() {
                let deleted_count = editor_ui.text_motion_skills_deleted.len();
                let restore_btn = ui
                    .button(
                        egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                            .small()
                            .color(ACCENT),
                    )
                    .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                if restore_btn.clicked() {
                    editor_ui.text_motion_skills_deleted.clear();
                    editor_ui.text_motion_skill_last_deleted = None;
                    persist_text_motion_skills_deleted(&editor_ui.text_motion_skills_deleted);
                    editor_ui.text_motion_skill_copied_notice =
                        Some("Toutes les cartes supprimées ont été restaurées.".into());
                }
                let mut restore_single_id = None;
                restore_btn.context_menu(|ui| {
                    if ui.button("Tout restaurer").clicked() {
                        editor_ui.text_motion_skills_deleted.clear();
                        editor_ui.text_motion_skill_last_deleted = None;
                        persist_text_motion_skills_deleted(&editor_ui.text_motion_skills_deleted);
                        editor_ui.text_motion_skill_copied_notice =
                            Some("Toutes les cartes supprimées ont été restaurées.".into());
                        ui.close();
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
                    editor_ui.text_motion_skills_deleted.remove(&id);
                    if editor_ui.text_motion_skill_last_deleted.as_deref() == Some(&id) {
                        editor_ui.text_motion_skill_last_deleted = None;
                    }
                    persist_text_motion_skills_deleted(&editor_ui.text_motion_skills_deleted);
                    let name = all_skills
                        .iter()
                        .find(|s| s.id == id)
                        .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                    editor_ui.text_motion_skill_copied_notice =
                        Some(format!("Carte \"{name}\" restaurée."));
                }
            }
        });
    });
    ui.small("Parcours les propositions, choisis celle qui convient, puis demande à l'agent de l'appliquer.");
    ui.add_space(6.0);

    // Active context target banner
    egui::Frame::new()
        .fill(PANEL_RAISED)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.small(egui::RichText::new("Cible :").strong().color(TEXT));
                match &target {
                    SkillTargetContext::Passage(passage) => {
                        ui.small(
                            egui::RichText::new(format!(
                                "\"{}\" ({:.2}s–{:.2}s)",
                                passage.text,
                                passage.start_us as f64 / 1_000_000.0,
                                passage.end_us as f64 / 1_000_000.0
                            ))
                            .color(ACCENT),
                        );
                    }
                    _ => {
                        ui.small(
                            egui::RichText::new(
                                "Aucun passage sélectionné (sélectionne un passage dans la timeline)",
                            )
                            .color(TEXT_MUTED),
                        );
                    }
                }
            });
        });
    ui.add_space(8.0);

    let mut undo_delete_id = None;
    if let Some(notice) = &editor_ui.text_motion_skill_copied_notice {
        egui::Frame::new()
            .fill(ROW_SELECTED)
            .stroke(egui::Stroke::new(1.0, ACCENT))
            .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("✓ {notice}")).small().color(ACCENT));
                    if let Some(last_del) = &editor_ui.text_motion_skill_last_deleted {
                        if editor_ui.text_motion_skills_deleted.contains(last_del) {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .button(
                                        egui::RichText::new("Annuler")
                                            .small()
                                            .color(ACCENT),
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
        editor_ui.text_motion_skills_deleted.remove(&id);
        editor_ui.text_motion_skill_last_deleted = None;
        persist_text_motion_skills_deleted(&editor_ui.text_motion_skills_deleted);
        let name = all_skills
            .iter()
            .find(|s| s.id == id)
            .map_or_else(|| id.clone(), |s| s.name_fr.clone());
        editor_ui.text_motion_skill_copied_notice =
            Some(format!("Suppression annulée, \"{name}\" est réapparue."));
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

    let target = resolve_video_montage_skill_target_context(workspace, composition);
    let all_skills = video_montage_skills_catalog();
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
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("SKILLS MONTAGE VIDÉO · {}", skills.len()))
                        .small()
                        .strong()
                        .color(ACCENT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(
                        egui::RichText::new(format!(
                            "{num_columns} colonne{}",
                            if num_columns > 1 { "s" } else { "" }
                        ))
                        .color(TEXT_MUTED),
                    );
                    if !editor_ui.video_montage_skills_deleted.is_empty() {
                        let deleted_count = editor_ui.video_montage_skills_deleted.len();
                        let restore_btn = ui
                            .button(
                                egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                                    .small()
                                    .color(ACCENT),
                            )
                            .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                        if restore_btn.clicked() {
                            editor_ui.video_montage_skills_deleted.clear();
                            editor_ui.video_montage_skill_last_deleted = None;
                            persist_video_montage_skills_deleted(&editor_ui.video_montage_skills_deleted);
                            editor_ui.video_montage_skill_copied_notice =
                                Some("Toutes les cartes supprimées ont été restaurées.".into());
                        }
                        let mut restore_single_id = None;
                        restore_btn.context_menu(|ui| {
                            if ui.button("Tout restaurer").clicked() {
                                editor_ui.video_montage_skills_deleted.clear();
                                editor_ui.video_montage_skill_last_deleted = None;
                                persist_video_montage_skills_deleted(&editor_ui.video_montage_skills_deleted);
                                editor_ui.video_montage_skill_copied_notice =
                                    Some("Toutes les cartes supprimées ont été restaurées.".into());
                                ui.close();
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
                            editor_ui.video_montage_skills_deleted.remove(&id);
                            if editor_ui.video_montage_skill_last_deleted.as_deref() == Some(&id) {
                                editor_ui.video_montage_skill_last_deleted = None;
                            }
                            persist_video_montage_skills_deleted(&editor_ui.video_montage_skills_deleted);
                            let name = all_skills
                                .iter()
                                .find(|s| s.id == id)
                                .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                            editor_ui.video_montage_skill_copied_notice =
                                Some(format!("Carte \"{name}\" restaurée."));
                        }
                    }
                });
            });
            ui.small("Choisis une technique de découpage, B-roll, cadrage ou raccord, puis demande à l'agent de l'appliquer sur la sélection.");
            ui.add_space(6.0);

            // Active context target banner for video montage
            egui::Frame::new()
                .fill(PANEL_RAISED)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.small(egui::RichText::new("Cible :").strong().color(TEXT));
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
                                    .color(ACCENT),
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
                                    .color(ACCENT),
                                );
                            }
                            _ => {
                                let playhead_s =
                                    workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
                                ui.small(
                                    egui::RichText::new(format!(
                                        "Curseur : {playhead_s:.2}s (sélectionne un clip dans la timeline pour cibler un plan)"
                                    ))
                                    .color(TEXT_MUTED),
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

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                let all_active = editor_ui.video_montage_skill_selected_category.is_none();
                let all_resp = ui.selectable_label(
                    all_active,
                    egui::RichText::new(format!("Tous ({})", skills.len())).small(),
                );
                if all_resp.clicked() {
                    editor_ui.video_montage_skill_selected_category = None;
                }

                for cat in &categories {
                    let count = skills.iter().filter(|s| &s.category_fr == cat).count();
                    let is_active = editor_ui
                        .video_montage_skill_selected_category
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
                            editor_ui.video_montage_skill_selected_category = None;
                        } else {
                            editor_ui.video_montage_skill_selected_category = Some(cat.clone());
                        }
                    }
                }
            });
            ui.add_space(6.0);

            let mut undo_delete_id = None;
            if let Some(notice) = &editor_ui.video_montage_skill_copied_notice {
                egui::Frame::new()
                    .fill(ROW_SELECTED)
                    .stroke(egui::Stroke::new(1.0, ACCENT))
                    .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("✓ {notice}")).small().color(ACCENT));
                            if let Some(last_del) = &editor_ui.video_montage_skill_last_deleted {
                                if editor_ui.video_montage_skills_deleted.contains(last_del) {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .button(
                                                egui::RichText::new("Annuler")
                                                    .small()
                                                    .color(ACCENT),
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
                editor_ui.video_montage_skills_deleted.remove(&id);
                editor_ui.video_montage_skill_last_deleted = None;
                persist_video_montage_skills_deleted(&editor_ui.video_montage_skills_deleted);
                let name = all_skills
                    .iter()
                    .find(|s| s.id == id)
                    .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                editor_ui.video_montage_skill_copied_notice =
                    Some(format!("Suppression annulée, \"{name}\" est réapparue."));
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
                        .color(TEXT_MUTED),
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

    let target = resolve_audio_skill_target_context(
        workspace,
        composition,
        editor_ui.text_audio_selected_passage.as_deref(),
    );
    let all_skills = audio_skills_catalog();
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
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("SKILLS AUDIO & VOIX · {}", skills.len()))
                        .small()
                        .strong()
                        .color(ACCENT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(
                        egui::RichText::new(format!(
                            "{num_columns} colonne{}",
                            if num_columns > 1 { "s" } else { "" }
                        ))
                        .color(TEXT_MUTED),
                    );
                    if !editor_ui.audio_skills_deleted.is_empty() {
                        let deleted_count = editor_ui.audio_skills_deleted.len();
                        let restore_btn = ui
                            .button(
                                egui::RichText::new(format!("↺ Restaurer ({deleted_count})"))
                                    .small()
                                    .color(ACCENT),
                            )
                            .on_hover_text("Restaurer toutes les cartes supprimées (clic droit pour restaurer à l’unité)");
                        if restore_btn.clicked() {
                            editor_ui.audio_skills_deleted.clear();
                            editor_ui.audio_skill_last_deleted = None;
                            persist_audio_skills_deleted(&editor_ui.audio_skills_deleted);
                            editor_ui.audio_skill_copied_notice =
                                Some("Toutes les cartes supprimées ont été restaurées.".into());
                        }
                        let mut restore_single_id = None;
                        restore_btn.context_menu(|ui| {
                            if ui.button("Tout restaurer").clicked() {
                                editor_ui.audio_skills_deleted.clear();
                                editor_ui.audio_skill_last_deleted = None;
                                persist_audio_skills_deleted(&editor_ui.audio_skills_deleted);
                                editor_ui.audio_skill_copied_notice =
                                    Some("Toutes les cartes supprimées ont été restaurées.".into());
                                ui.close();
                            }
                            ui.separator();
                            for del_id in &editor_ui.audio_skills_deleted {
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
                            editor_ui.audio_skills_deleted.remove(&id);
                            if editor_ui.audio_skill_last_deleted.as_deref() == Some(&id) {
                                editor_ui.audio_skill_last_deleted = None;
                            }
                            persist_audio_skills_deleted(&editor_ui.audio_skills_deleted);
                            let name = all_skills
                                .iter()
                                .find(|s| s.id == id)
                                .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                            editor_ui.audio_skill_copied_notice =
                                Some(format!("Carte \"{name}\" restaurée."));
                        }
                    }
                });
            });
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
                    .fill(PANEL_RAISED)
                    .stroke(egui::Stroke::new(1.0, ACCENT))
                    .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&notice).small().color(ACCENT));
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
                                                .color(ACCENT),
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
                editor_ui.audio_skills_deleted.remove(&id);
                editor_ui.audio_skill_last_deleted = None;
                persist_audio_skills_deleted(&editor_ui.audio_skills_deleted);
                let name = all_skills
                    .iter()
                    .find(|s| s.id == id)
                    .map_or_else(|| id.clone(), |s| s.name_fr.clone());
                editor_ui.audio_skill_copied_notice =
                    Some(format!("Suppression annulée, \"{name}\" est réapparue."));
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
                        .color(TEXT_MUTED),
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

    let mut trigger_copy = false;
    let mut trigger_guide_toggle = false;
    let mut trigger_delete = false;

    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT } else { SEPARATOR },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width((card_width - 16.0).max(60.0));
            ui.set_max_width((card_width - 16.0).max(60.0));
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);

            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(egui::RichText::new("🗑").size(12.0).color(TEXT_MUTED))
                        .on_hover_text("Supprimer cette carte")
                        .clicked()
                    {
                        trigger_delete = true;
                    }

                    let info_btn =
                        ui.button(egui::RichText::new("ℹ").size(12.0).strong().color(ACCENT));
                    info_btn.on_hover_ui(|ui| {
                        ui.set_max_width(340.0);
                        ui.label(egui::RichText::new(&skill.name_fr).strong().color(TEXT));
                        ui.small(egui::RichText::new(&skill.category_fr).color(ACCENT));
                        ui.separator();
                        ui.label(egui::RichText::new(&skill.summary_fr).small().color(TEXT));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!("Quand l'utiliser : {}", skill.use_when_fr))
                                .small()
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(3.0);
                        ui.small(
                            egui::RichText::new(format!(
                                "Fichiers : {} · {}",
                                skill.json_filename, skill.md_filename
                            ))
                            .color(TEXT_DISABLED),
                        );
                        ui.small(
                            egui::RichText::new(format!(
                                "JSON : native/track-content-desktop/resources/editing-studio/skills/{}",
                                skill.json_filename
                            ))
                            .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(PANEL_RAISED)
                            .corner_radius(egui::CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&skill.category_fr)
                                            .strong()
                                            .small()
                                            .color(ACCENT),
                                    )
                                    .truncate(),
                                );
                            });
                    });
                });
            });

            ui.add_space(2.0);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 32.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&skill.name_fr).strong().color(TEXT),
                        )
                        .wrap(),
                    );
                },
            );

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                let spacing = ui.spacing().item_spacing.x;
                let btn_w = ((avail - spacing) * 0.5).max(50.0);

                if ui
                    .add_sized(
                        egui::vec2(btn_w, 24.0),
                        egui::Button::new(
                            egui::RichText::new("📋 Copier")
                                .small()
                                .strong()
                                .color(TEXT),
                        ),
                    )
                    .on_hover_text("Copier la consigne complète pour l'agent")
                    .clicked()
                {
                    trigger_copy = true;
                }

                let guide_label = if is_guide_open {
                    "📄 Masquer"
                } else {
                    "📄 Guide"
                };
                let guide_color = if is_guide_open { ACCENT } else { TEXT_MUTED };
                if ui
                    .add_sized(
                        egui::vec2(btn_w, 24.0),
                        egui::Button::new(egui::RichText::new(guide_label).small().color(guide_color)),
                    )
                    .on_hover_text("Consulter la fiche technique (.md)")
                    .clicked()
                {
                    trigger_guide_toggle = true;
                }
            });
        });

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
    if trigger_delete {
        editor_ui.text_motion_skills_deleted.insert(skill.id.clone());
        editor_ui.text_motion_skill_last_deleted = Some(skill.id.clone());
        editor_ui.text_motion_skill_expanded.remove(&skill.id);
        if editor_ui.text_motion_skill_guide_open.as_deref() == Some(&skill.id) {
            editor_ui.text_motion_skill_guide_open = None;
        }
        editor_ui.text_motion_skill_copied_notice = Some(format!(
            "Carte \"{}\" supprimée de la liste.",
            skill.name_fr
        ));
        persist_text_motion_skills_deleted(&editor_ui.text_motion_skills_deleted);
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

    let mut trigger_copy = false;
    let mut trigger_guide_toggle = false;
    let mut trigger_delete = false;

    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT } else { SEPARATOR },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width((card_width - 16.0).max(60.0));
            ui.set_max_width((card_width - 16.0).max(60.0));
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);

            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(egui::RichText::new("🗑").size(12.0).color(TEXT_MUTED))
                        .on_hover_text("Supprimer cette carte de montage")
                        .clicked()
                    {
                        trigger_delete = true;
                    }

                    let info_btn =
                        ui.button(egui::RichText::new("ℹ").size(12.0).strong().color(ACCENT));
                    info_btn.on_hover_ui(|ui| {
                        ui.set_max_width(340.0);
                        ui.label(egui::RichText::new(&skill.name_fr).strong().color(TEXT));
                        ui.small(egui::RichText::new(&skill.category_fr).color(ACCENT));
                        ui.separator();
                        ui.label(egui::RichText::new(&skill.summary_fr).small().color(TEXT));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!("Quand l'utiliser : {}", skill.use_when_fr))
                                .small()
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(3.0);
                        ui.small(
                            egui::RichText::new(format!(
                                "Fichiers : {} · {}",
                                skill.json_filename, skill.md_filename
                            ))
                            .color(TEXT_DISABLED),
                        );
                        ui.small(
                            egui::RichText::new(format!(
                                "JSON : native/track-content-desktop/resources/editing-studio/video-skills/{}",
                                skill.json_filename
                            ))
                            .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(PANEL_RAISED)
                            .corner_radius(egui::CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&skill.category_fr)
                                            .strong()
                                            .small()
                                            .color(ACCENT),
                                    )
                                    .truncate(),
                                );
                            });
                    });
                });
            });

            ui.add_space(2.0);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 32.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&skill.name_fr).strong().color(TEXT),
                        )
                        .wrap(),
                    );
                },
            );

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                let spacing = ui.spacing().item_spacing.x;
                let btn_w = ((avail - spacing) * 0.5).max(50.0);

                if ui
                    .add_sized(
                        egui::vec2(btn_w, 24.0),
                        egui::Button::new(
                            egui::RichText::new("📋 Copier")
                                .small()
                                .strong()
                                .color(TEXT),
                        ),
                    )
                    .on_hover_text("Copier la consigne complète de montage pour l'agent")
                    .clicked()
                {
                    trigger_copy = true;
                }

                let guide_label = if is_guide_open {
                    "📄 Masquer"
                } else {
                    "📄 Guide"
                };
                let guide_color = if is_guide_open { ACCENT } else { TEXT_MUTED };
                if ui
                    .add_sized(
                        egui::vec2(btn_w, 24.0),
                        egui::Button::new(egui::RichText::new(guide_label).small().color(guide_color)),
                    )
                    .on_hover_text("Consulter le guide technique de montage (.md)")
                    .clicked()
                {
                    trigger_guide_toggle = true;
                }
            });
        });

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
    if trigger_delete {
        editor_ui.video_montage_skills_deleted.insert(skill.id.clone());
        editor_ui.video_montage_skill_last_deleted = Some(skill.id.clone());
        editor_ui.video_montage_skill_expanded.remove(&skill.id);
        if editor_ui.video_montage_skill_guide_open.as_deref() == Some(&skill.id) {
            editor_ui.video_montage_skill_guide_open = None;
        }
        editor_ui.video_montage_skill_copied_notice = Some(format!(
            "Carte \"{}\" supprimée de la liste.",
            skill.name_fr
        ));
        persist_video_montage_skills_deleted(&editor_ui.video_montage_skills_deleted);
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

    let mut trigger_copy = false;
    let mut trigger_guide_toggle = false;
    let mut trigger_delete = false;

    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(
            1.0,
            if is_guide_open { ACCENT } else { SEPARATOR },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width((card_width - 16.0).max(60.0));
            ui.set_max_width((card_width - 16.0).max(60.0));
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);

            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(egui::RichText::new("🗑").size(12.0).color(TEXT_MUTED))
                        .on_hover_text("Supprimer cette carte audio")
                        .clicked()
                    {
                        trigger_delete = true;
                    }

                    let info_btn =
                        ui.button(egui::RichText::new("ℹ").size(12.0).strong().color(ACCENT));
                    info_btn.on_hover_ui(|ui| {
                        ui.set_max_width(340.0);
                        ui.label(egui::RichText::new(&skill.name_fr).strong().color(TEXT));
                        ui.small(egui::RichText::new(&skill.category_fr).color(ACCENT));
                        ui.separator();
                        ui.label(egui::RichText::new(&skill.summary_fr).small().color(TEXT));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!("Quand l'utiliser : {}", skill.use_when_fr))
                                .small()
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(3.0);
                        ui.small(
                            egui::RichText::new(format!(
                                "Fichiers : {} · {}",
                                skill.json_filename, skill.md_filename
                            ))
                            .color(TEXT_DISABLED),
                        );
                        ui.small(
                            egui::RichText::new(format!(
                                "JSON : native/track-content-desktop/resources/editing-studio/audio-skills/{}",
                                skill.json_filename
                            ))
                            .color(TEXT_MUTED),
                        );
                    });

                    let guide_color = if is_guide_open { ACCENT } else { TEXT_MUTED };
                    let guide_tip = if is_guide_open {
                        "Masquer le guide technique audio (.md)"
                    } else {
                        "Consulter le guide technique audio (.md)"
                    };
                    if ui
                        .button(egui::RichText::new("📄").size(12.0).color(guide_color))
                        .on_hover_text(guide_tip)
                        .clicked()
                    {
                        trigger_guide_toggle = true;
                    }

                    if ui
                        .button(egui::RichText::new("📋").size(12.0).strong().color(TEXT))
                        .on_hover_text("Copier la consigne complète audio pour l'agent")
                        .clicked()
                    {
                        trigger_copy = true;
                    }

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(PANEL_RAISED)
                            .corner_radius(egui::CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&skill.category_fr)
                                            .strong()
                                            .small()
                                            .color(ACCENT),
                                    )
                                    .truncate(),
                                );
                            });
                    });
                });
            });

            ui.add_space(2.0);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 32.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&skill.name_fr).strong().color(TEXT),
                        )
                        .wrap(),
                    );
                },
            );

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                let spacing = ui.spacing().item_spacing.x;
                let btn_w = ((avail - spacing) * 0.5).max(50.0);

                if ui
                    .add_sized(
                        egui::vec2(btn_w, 24.0),
                        egui::Button::new(
                            egui::RichText::new("📋 Copier")
                                .small()
                                .strong()
                                .color(TEXT),
                        ),
                    )
                    .on_hover_text("Copier la consigne complète audio pour l'agent")
                    .clicked()
                {
                    trigger_copy = true;
                }

                let guide_label = if is_guide_open {
                    "📄 Masquer"
                } else {
                    "📄 Guide"
                };
                let guide_color = if is_guide_open { ACCENT } else { TEXT_MUTED };
                if ui
                    .add_sized(
                        egui::vec2(btn_w, 24.0),
                        egui::Button::new(egui::RichText::new(guide_label).small().color(guide_color)),
                    )
                    .on_hover_text("Consulter le guide technique audio (.md)")
                    .clicked()
                {
                    trigger_guide_toggle = true;
                }
            });
        });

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
            editor_ui
                .audio_skill_expanded
                .insert(skill.id.clone());
            editor_ui.audio_skill_guide_open = Some(skill.id.clone());
        }
    }
    if trigger_delete {
        editor_ui.audio_skills_deleted.insert(skill.id.clone());
        editor_ui.audio_skill_last_deleted = Some(skill.id.clone());
        editor_ui.audio_skill_expanded.remove(&skill.id);
        if editor_ui.audio_skill_guide_open.as_deref() == Some(&skill.id) {
            editor_ui.audio_skill_guide_open = None;
        }
        editor_ui.audio_skill_copied_notice = Some(format!(
            "Carte \"{}\" supprimée de la liste.",
            skill.name_fr
        ));
        persist_audio_skills_deleted(&editor_ui.audio_skills_deleted);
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
                    .color(TEXT),
            );
        } else if let Some(heading2) = trimmed.strip_prefix("## ") {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(heading2.trim())
                    .strong()
                    .size(13.0)
                    .color(ACCENT),
            );
        } else if let Some(heading3) = trimmed.strip_prefix("### ") {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(heading3.trim())
                    .strong()
                    .color(TEXT),
            );
        } else if let Some(bullet) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new("•").strong().color(ACCENT));
                ui.small(bullet.trim());
            });
        } else if let Some((num_str, rest)) = parse_numbered_markdown_line(trimmed) {
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new(format!("{num_str}.")).strong().color(ACCENT));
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
    let all_skills = motion_skills_catalog();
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
    let all_skills = video_montage_skills_catalog();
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
    let all_skills = audio_skills_catalog();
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
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        egui::Frame::new()
                            .fill(PANEL_RAISED)
                            .corner_radius(egui::CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.small(
                                    egui::RichText::new(&skill.category_fr)
                                        .strong()
                                        .color(ACCENT),
                                );
                            });

                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(&skill.name_fr)
                                .size(16.0)
                                .strong()
                                .color(TEXT),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(egui::RichText::new("✕ Fermer").small().color(TEXT_MUTED))
                                .clicked()
                            {
                                close_requested = true;
                            }

                            if ui
                                .button(
                                    egui::RichText::new("📋 Copier la consigne")
                                        .small()
                                        .strong()
                                        .color(ACCENT),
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
                        .fill(PANEL_RAISED)
                        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.small(egui::RichText::new("Usage :").strong().color(TEXT));
                                ui.small(egui::RichText::new(&skill.use_when_fr).color(TEXT_MUTED));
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
        if let Some(composition) = workspace.composition.active.as_ref() {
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

        let prompt = build_video_montage_skill_copy_prompt(skill, &target, &workspace, &composition);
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

        let prompt = build_video_montage_skill_copy_prompt(skill, &target, &workspace, &composition);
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

        let prompt = build_video_montage_skill_copy_prompt(skill, &target, &workspace, &composition);
        assert!(prompt.contains("3 clips"));
        assert!(prompt.contains("1.00 s → 8.00 s"));
        assert!(prompt.contains("video-skills"));
    }

    #[test]
    fn text_audio_and_video_montage_catalogs_are_distinct() {
        let text_skills = motion_skills_catalog();
        let video_skills = video_montage_skills_catalog();

        assert_eq!(text_skills.len(), 6);
        assert_eq!(video_skills.len(), 7);

        let text_ids: std::collections::BTreeSet<_> = text_skills.iter().map(|s| &s.id).collect();
        let video_ids: std::collections::BTreeSet<_> = video_skills.iter().map(|s| &s.id).collect();

        // Ensure zero intersection between the two catalogs
        let common: Vec<_> = text_ids.intersection(&video_ids).collect();
        assert!(common.is_empty(), "Catalogs must not overlap: {:?}", common);
    }

    #[test]
    fn motion_skills_columns_responsive_breakpoints() {
        assert_eq!(motion_skills_columns_for_width(1200.0), 3);
        assert_eq!(motion_skills_columns_for_width(800.0), 3);
        assert_eq!(motion_skills_columns_for_width(760.0), 3);
        assert_eq!(motion_skills_columns_for_width(759.0), 2);
        assert_eq!(motion_skills_columns_for_width(600.0), 2);
        assert_eq!(motion_skills_columns_for_width(480.0), 2);
        assert_eq!(motion_skills_columns_for_width(479.0), 1);
        assert_eq!(motion_skills_columns_for_width(380.0), 1);
        assert_eq!(motion_skills_columns_for_width(260.0), 1);
    }

    #[test]
    fn audio_skills_catalog_and_prompt_generation() {
        let skills = audio_skills_catalog();
        assert_eq!(skills.len(), 6);

        let vb = skills
            .iter()
            .find(|s| s.id == "voicebooking_voiceover")
            .expect("voicebooking_voiceover missing");
        assert_eq!(vb.category_fr, "Sites & Voix");

        let target = SkillTargetContext::Clip {
            clip_id: "audio-clip-01".into(),
            name: "Voix off chapitre 1".into(),
            kind: "Voix off",
            start_us: 1_000_000,
            duration_us: 3_500_000,
        };
        let workspace = StudioWorkspace::default();
        let composition = Composition::blank("proj", "comp");

        let prompt = build_audio_skill_copy_prompt(vb, &target, &workspace, &composition);
        assert!(prompt.contains("Voix off chapitre 1"));
        assert!(prompt.contains("audio-clip-01"));
        assert!(prompt.contains("audio-skills"));
        assert!(prompt.contains("1.00 s → 4.50 s"));
    }
}
