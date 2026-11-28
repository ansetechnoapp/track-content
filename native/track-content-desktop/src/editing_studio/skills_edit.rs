//! Shared skill-catalogue reads and mutations used by the Studio UI and the CLI.
use std::collections::BTreeSet;

use super::{
    Composition, MotionSkillItem, SkillCatalogsState, SkillSection, TextPassage,
    audio_skills_catalog, load_skill_catalogs, motion_skills_catalog, save_skill_catalogs,
    video_montage_skills_catalog, visual_research_skills_catalog,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SkillInput {
    pub name_fr: String,
    pub category_fr: String,
    pub summary_fr: String,
    pub intent_fr: String,
    pub use_when_fr: String,
    pub prompt_template_fr: String,
    pub markdown_guide: String,
}

#[derive(Clone, Debug)]
pub(crate) struct SkillSectionSnapshot {
    pub merged_skills: Vec<MotionSkillItem>,
    pub soft_deleted_ids: BTreeSet<String>,
    pub permanently_deleted_ids: BTreeSet<String>,
}

pub(crate) fn base_skills_for_section(section: SkillSection) -> Vec<MotionSkillItem> {
    match section {
        SkillSection::TextMotion => motion_skills_catalog(),
        SkillSection::VideoMontage => video_montage_skills_catalog(),
        SkillSection::Audio => audio_skills_catalog(),
        SkillSection::VisualResearch => visual_research_skills_catalog(),
    }
}

pub(crate) fn parse_section(value: &str) -> Result<SkillSection, String> {
    match value {
        "text_motion" => Ok(SkillSection::TextMotion),
        "video_montage" => Ok(SkillSection::VideoMontage),
        "audio" => Ok(SkillSection::Audio),
        "visual_research" => Ok(SkillSection::VisualResearch),
        _ => Err(
            "Section inconnue : text_motion, video_montage, audio ou visual_research.".into(),
        ),
    }
}

pub(crate) fn load_soft_deleted(section: SkillSection) -> Result<BTreeSet<String>, String> {
    let database = crate::storage::Database::open()?;
    match database.setting_value(section.soft_deleted_setting_key())? {
        Some(value) => serde_json::from_value(value)
            .map_err(|error| format!("La corbeille des skills est illisible : {error}")),
        None => Ok(BTreeSet::new()),
    }
}

pub(crate) fn save_soft_deleted(
    section: SkillSection,
    deleted: &BTreeSet<String>,
) -> Result<(), String> {
    let value = serde_json::to_value(deleted)
        .map_err(|error| format!("Impossible d'enregistrer la corbeille des skills : {error}"))?;
    crate::storage::Database::open()?.set_setting_value(section.soft_deleted_setting_key(), &value)
}

pub(crate) fn list_skills_section(section: SkillSection) -> Result<SkillSectionSnapshot, String> {
    let catalogs = load_skill_catalogs()?;
    let base = base_skills_for_section(section);
    Ok(SkillSectionSnapshot {
        merged_skills: catalogs.merge(section, base),
        soft_deleted_ids: load_soft_deleted(section)?,
        permanently_deleted_ids: catalogs.section(section).permanently_deleted.clone(),
    })
}

pub(crate) fn validate_skill_input(input: &SkillInput) -> Result<(), String> {
    for (field, value) in [
        ("name_fr", &input.name_fr),
        ("category_fr", &input.category_fr),
        ("summary_fr", &input.summary_fr),
        ("intent_fr", &input.intent_fr),
        ("use_when_fr", &input.use_when_fr),
        ("prompt_template_fr", &input.prompt_template_fr),
    ] {
        if value.trim().is_empty() {
            return Err(format!("Le champ {field} du skill est obligatoire."));
        }
        if value.chars().count() > 20_000 {
            return Err(format!(
                "Le champ {field} du skill est limité à 20 000 caractères."
            ));
        }
    }
    if input.markdown_guide.chars().count() > 60_000 {
        return Err("Le guide Markdown du skill est limité à 60 000 caractères.".into());
    }
    Ok(())
}

pub(crate) fn motion_skill_from_input(id: String, input: &SkillInput) -> MotionSkillItem {
    MotionSkillItem {
        name_fr: input.name_fr.trim().to_owned(),
        category_fr: input.category_fr.trim().to_owned(),
        summary_fr: input.summary_fr.trim().to_owned(),
        intent_fr: input.intent_fr.trim().to_owned(),
        use_when_fr: input.use_when_fr.trim().to_owned(),
        prompt_template_fr: input.prompt_template_fr.trim().to_owned(),
        markdown_guide: input.markdown_guide.trim().to_owned(),
        json_filename: format!("{id}.json"),
        md_filename: format!("{id}.md"),
        is_user_managed: true,
        id,
    }
}

pub(crate) fn new_skill_id(
    name: &str,
    catalogs: &SkillCatalogsState,
    base: &[MotionSkillItem],
) -> String {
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
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let mut id = format!("custom_{slug}_{timestamp:x}");
    let occupied = |candidate: &str| {
        base.iter().any(|skill| skill.id == candidate)
            || [
                SkillSection::TextMotion,
                SkillSection::VideoMontage,
                SkillSection::Audio,
                SkillSection::VisualResearch,
            ]
            .iter()
            .any(|section| {
                let data = catalogs.section(*section);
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

fn create_skill_in(
    catalogs: &mut SkillCatalogsState,
    section: SkillSection,
    input: &SkillInput,
) -> Result<MotionSkillItem, String> {
    validate_skill_input(input)?;
    let base = base_skills_for_section(section);
    let id = new_skill_id(&input.name_fr, catalogs, &base);
    let skill = motion_skill_from_input(id, input);
    catalogs.upsert(section, &base, skill.clone());
    Ok(skill)
}

pub(crate) fn create_skill(
    section: SkillSection,
    input: &SkillInput,
) -> Result<MotionSkillItem, String> {
    let mut catalogs = load_skill_catalogs()?;
    let skill = create_skill_in(&mut catalogs, section, input)?;
    save_skill_catalogs(&catalogs)?;
    Ok(skill)
}

fn skill_exists_in_section(catalogs: &SkillCatalogsState, section: SkillSection, id: &str) -> bool {
    let data = catalogs.section(section);
    data.custom.contains_key(id)
        || data.overrides.contains_key(id)
        || (!data.permanently_deleted.contains(id)
            && base_skills_for_section(section)
                .iter()
                .any(|skill| skill.id == id))
}

fn update_skill_in(
    catalogs: &mut SkillCatalogsState,
    section: SkillSection,
    id: &str,
    input: &SkillInput,
) -> Result<MotionSkillItem, String> {
    validate_skill_input(input)?;
    let base = base_skills_for_section(section);
    if !skill_exists_in_section(catalogs, section, id) {
        return Err(format!("Skill inconnu dans cette section : {id}."));
    }
    let skill = motion_skill_from_input(id.to_owned(), input);
    catalogs.upsert(section, &base, skill.clone());
    Ok(skill)
}

pub(crate) fn update_skill(
    section: SkillSection,
    id: &str,
    input: &SkillInput,
) -> Result<MotionSkillItem, String> {
    let mut catalogs = load_skill_catalogs()?;
    let skill = update_skill_in(&mut catalogs, section, id, input)?;
    save_skill_catalogs(&catalogs)?;
    Ok(skill)
}

fn apply_soft_deleted_in(
    catalogs: &SkillCatalogsState,
    set: &mut BTreeSet<String>,
    section: SkillSection,
    id: &str,
    deleted: bool,
) -> Result<(), String> {
    if !skill_exists_in_section(catalogs, section, id) {
        return Err(format!("Skill inconnu dans cette section : {id}."));
    }
    if deleted {
        set.insert(id.to_owned());
    } else {
        set.remove(id);
    }
    Ok(())
}

pub(crate) fn soft_delete_skill(
    section: SkillSection,
    id: &str,
    deleted: bool,
) -> Result<BTreeSet<String>, String> {
    let catalogs = load_skill_catalogs()?;
    let mut set = load_soft_deleted(section)?;
    apply_soft_deleted_in(&catalogs, &mut set, section, id, deleted)?;
    save_soft_deleted(section, &set)?;
    Ok(set)
}

fn restore_all_skills_in(set: &mut BTreeSet<String>) {
    set.clear();
}

pub(crate) fn restore_all_skills(section: SkillSection) -> Result<(), String> {
    let mut set = load_soft_deleted(section)?;
    restore_all_skills_in(&mut set);
    save_soft_deleted(section, &set)
}

fn hard_delete_skill_in(
    catalogs: &mut SkillCatalogsState,
    section: SkillSection,
    id: &str,
) -> Result<(), String> {
    if !skill_exists_in_section(catalogs, section, id) {
        return Err(format!("Skill inconnu dans cette section : {id}."));
    }
    let base = base_skills_for_section(section);
    catalogs.permanently_delete(section, &base, id);
    Ok(())
}

pub(crate) fn hard_delete_skill(section: SkillSection, id: &str) -> Result<(), String> {
    let mut catalogs = load_skill_catalogs()?;
    hard_delete_skill_in(&mut catalogs, section, id)?;
    save_skill_catalogs(&catalogs)?;
    let mut soft_deleted = load_soft_deleted(section)?;
    if soft_deleted.remove(id) {
        save_soft_deleted(section, &soft_deleted)?;
    }
    Ok(())
}

/// Contexte ciblé par une carte de skill, partagé entre l'UI Studio et le CLI.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SkillTargetContext<'a> {
    Passage(&'a TextPassage),
    VisualPassage {
        passage_id: String,
        text: String,
        meaning: String,
        intent: String,
        start_us: Option<i64>,
        end_us: Option<i64>,
        unillustrated_count: usize,
    },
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

/// Resolves one selected clip of any kind into the shared prompt target.
pub(crate) fn clip_skill_target_context<'a>(
    composition: &'a Composition,
    clip_id: &str,
) -> Option<SkillTargetContext<'a>> {
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let name = composition
            .asset(&clip.asset_id)
            .map_or_else(|| "Vidéo".to_owned(), |asset| asset.name.clone());
        return Some(SkillTargetContext::Clip {
            clip_id: clip.clip_id.clone(),
            name,
            kind: "Vidéo",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
        });
    }
    if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let name = composition
            .asset(&clip.asset_id)
            .map_or_else(|| "Image".to_owned(), |asset| asset.name.clone());
        return Some(SkillTargetContext::Clip {
            clip_id: clip.clip_id.clone(),
            name,
            kind: "Image",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
        });
    }
    if let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return Some(SkillTargetContext::Clip {
            clip_id: clip.clip_id.clone(),
            name: clip.text.clone(),
            kind: "Titre",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
        });
    }
    if let Some(clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let name = composition
            .asset(&clip.asset_id)
            .map_or_else(|| "Audio".to_owned(), |asset| asset.name.clone());
        return Some(SkillTargetContext::Clip {
            clip_id: clip.clip_id.clone(),
            name,
            kind: "Audio",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
        });
    }
    None
}

/// Sélectionne le constructeur de prompt de la section demandée.
pub(crate) fn build_skill_copy_prompt(
    section: SkillSection,
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    project_id: &str,
    playhead_us: i64,
    composition: &Composition,
) -> String {
    match section {
        SkillSection::TextMotion => {
            text_motion_skill_copy_prompt(skill, target, project_id, playhead_us, composition)
        }
        SkillSection::VideoMontage => {
            video_montage_skill_copy_prompt(skill, target, project_id, playhead_us, composition)
        }
        SkillSection::Audio => {
            audio_skill_copy_prompt(skill, target, project_id, playhead_us, composition)
        }
        SkillSection::VisualResearch => {
            visual_research_skill_copy_prompt(skill, target, project_id, playhead_us, composition)
        }
    }
}

pub(crate) fn text_motion_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    project_id: &str,
    playhead_us: i64,
    composition: &Composition,
) -> String {
    let mut prompt = match target {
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
                 2. Préserver les sous-titres et textes déjà approuvés. Examiner les clips du passage ({}) et retirer ou transformer un clip seulement si l'utilisateur a demandé son remplacement ou si un doublon du même contenu est confirmé.\n\
                 3. Produire une proposition principale éditable. Ajouter une seconde variante uniquement si l'utilisateur la demande ou si deux options apportent une comparaison utile et peu coûteuse.",
                project_id,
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
            let playhead_s = playhead_us.max(0) as f64 / 1_000_000.0;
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
                 3. Préserver les sous-titres et textes déjà approuvés. Retirer ou transformer un clip seulement si l'utilisateur a demandé son remplacement ou si un doublon du même contenu est confirmé.\n\
                 4. Produire une proposition principale éditable; ajouter une seconde variante seulement si elle est demandée ou utile à une comparaison concrète.",
                project_id,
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
    };
    append_user_managed_skill_definition(&mut prompt, skill);
    prompt
}

pub(crate) fn video_montage_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    project_id: &str,
    playhead_us: i64,
    composition: &Composition,
) -> String {
    let mut prompt = match target {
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
                 4. Produire une proposition de montage principale. Ajouter une autre proposition uniquement sur demande ou si elle apporte une comparaison utile.\n\
                 5. Contrôler le rendu à la cadence déclarée par la composition.",
                project_id,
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
                 4. Produire une proposition de montage principale. Ajouter une autre proposition uniquement sur demande ou si elle apporte une comparaison utile.\n\
                 5. Contrôler le rendu à la cadence déclarée par la composition.",
                project_id,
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
            let playhead_s = playhead_us.max(0) as f64 / 1_000_000.0;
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
                 4. Produire une proposition de montage principale. Ajouter une autre proposition uniquement sur demande ou si elle apporte une comparaison utile.\n\
                 5. Contrôler le rendu à la cadence déclarée par la composition.",
                project_id,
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
    };
    append_user_managed_skill_definition(&mut prompt, skill);
    prompt
}

pub(crate) fn audio_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    project_id: &str,
    playhead_us: i64,
    composition: &Composition,
) -> String {
    let mut prompt = match target {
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
                 3. Synchroniser avec précision le résultat audio dans les pistes de la composition et vérifier au lecteur vidéo du Studio.",
                project_id,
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
                project_id,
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
                project_id,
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
            let playhead_s = playhead_us.max(0) as f64 / 1_000_000.0;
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
                project_id,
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
    };
    prompt.push_str(
        "\n\n**Intégrité sonore** : préserver la dynamique; ne pas imposer un niveau de loudness ou de True Peak pour une modification de clip. Pour un mix complet, mesurer et suivre la cible de livraison si elle est connue.",
    );
    append_user_managed_skill_definition(&mut prompt, skill);
    prompt
}

pub(crate) fn visual_research_skill_copy_prompt(
    skill: &MotionSkillItem,
    target: &SkillTargetContext,
    project_id: &str,
    playhead_us: i64,
    composition: &Composition,
) -> String {
    let mut prompt = match target {
        SkillTargetContext::VisualPassage {
            passage_id,
            text,
            meaning,
            intent,
            start_us,
            end_us,
            unillustrated_count,
        } => {
            let timing_line = match (start_us, end_us) {
                (Some(s), Some(e)) => {
                    let s_sec = *s as f64 / 1_000_000.0;
                    let e_sec = *e as f64 / 1_000_000.0;
                    format!("{s_sec:.2} s → {e_sec:.2} s (durée : {:.2} s)", (e - s) as f64 / 1_000_000.0)
                }
                _ => "non minuté (à caler sur la voix repère)".to_owned(),
            };
            let context_notes = [
                (!meaning.trim().is_empty()).then(|| format!("Sens : {}", meaning.trim())),
                (!intent.trim().is_empty()).then(|| format!("Intention visuelle : {}", intent.trim())),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let notes_line = if context_notes.is_empty() {
                String::new()
            } else {
                format!("\n- **Repères éditoriaux** : {context_notes}")
            };
            format!(
                "### Demande de Recherche Visuelle & Media Skill\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche Studio** : `native/track-content-desktop/resources/editing-studio/visual-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/visual-skills/{}`\n\
                 - **Passage cible** : \"{}\" (id: `{}`)\n\
                 - **Minutage** : {}{}\n\
                 - **Passages restants à illustrer** : {}\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche Studio `native/track-content-desktop/resources/editing-studio/visual-skills/{}` puis charger le skill agent correspondant sous `.agents/skills/`.\n\
                 2. {}\n\
                 3. Respecter le budget zéro et la règle zéro navigateur externe (API/CLI directe ou CEF intégré `chrome_sites` uniquement).\n\
                 4. Livrer un vrai fichier local dans `medias/<folderId>/01_sources/` avec SHA-256, licence vérifiée et placement exact dans **Visuels** + **Montage vidéo** (aucune fiche `idea` ou `reference` vide).",
                project_id,
                composition.composition_id,
                composition.revision,
                skill.name_fr,
                skill.id,
                skill.category_fr,
                skill.md_filename,
                skill.json_filename,
                text,
                passage_id,
                timing_line,
                notes_line,
                unillustrated_count,
                skill.md_filename,
                skill.prompt_template_fr,
            )
        }
        _ => {
            let playhead_s = playhead_us.max(0) as f64 / 1_000_000.0;
            let total_s = composition.duration_us() as f64 / 1_000_000.0;
            format!(
                "### Demande de Recherche Visuelle & Media Skill\n\
                 - **Projet** : `{}`\n\
                 - **Composition** : `{}` (révision `{}`)\n\
                 - **Skill demandé** : {} (`{}`)\n\
                 - **Catégorie** : {}\n\
                 - **Fiche Studio** : `native/track-content-desktop/resources/editing-studio/visual-skills/{}`\n\
                 - **Fichier paramètres** : `native/track-content-desktop/resources/editing-studio/visual-skills/{}`\n\
                 - **Position curseur** : {:.2} s (durée totale : {:.2} s)\n\n\
                 **Directives pour l'agent** :\n\
                 1. Consulter la fiche Studio `native/track-content-desktop/resources/editing-studio/visual-skills/{}` puis charger le skill agent correspondant sous `.agents/skills/`.\n\
                 2. {}\n\
                 3. Respecter le budget zéro et la règle zéro navigateur externe (API/CLI directe ou CEF intégré `chrome_sites` uniquement).\n\
                 4. Livrer de vrais fichiers locaux dans `medias/<folderId>/01_sources/` avec SHA-256, licence vérifiée et placements exacts dans **Visuels** + **Montage vidéo**.",
                project_id,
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
                skill.prompt_template_fr,
            )
        }
    };
    append_user_managed_skill_definition(&mut prompt, skill);
    prompt
}

pub(crate) fn append_user_managed_skill_definition(prompt: &mut String, skill: &MotionSkillItem) {
    if !skill.is_user_managed {
        return;
    }

    for directory in ["skills", "video-skills", "audio-skills", "visual-skills"] {
        let guide_path = format!(
            "`native/track-content-desktop/resources/editing-studio/{directory}/{}`",
            skill.md_filename
        );
        let parameters_path = format!(
            "`native/track-content-desktop/resources/editing-studio/{directory}/{}`",
            skill.json_filename
        );
        *prompt = prompt.replace(&guide_path, "contenu ci-dessous");
        *prompt = prompt.replace(&parameters_path, "paramètres ci-dessous");
    }
    *prompt = prompt.replace(
        "Consulter la fiche contenu ci-dessous",
        "Consulter le contenu ci-dessous",
    );
    *prompt = prompt.replace(
        "Consulter la fiche technique contenu ci-dessous",
        "Consulter la fiche technique ci-dessous",
    );

    prompt.push_str("\n\n### Définition enregistrée dans Track Content\n");
    prompt.push_str("La définition affichée ci-dessous est la version enregistrée pour ce profil local. Utilise-la pour cette demande.\n\n");
    prompt.push_str("**Résumé**\n");
    prompt.push_str(&skill.summary_fr);
    prompt.push_str("\n\n**Quand l'utiliser**\n");
    prompt.push_str(&skill.use_when_fr);
    prompt.push_str("\n\n");
    prompt.push_str("**Intention**\n");
    prompt.push_str(&skill.intent_fr);
    prompt.push_str("\n\n**Consigne**\n");
    prompt.push_str(&skill.prompt_template_fr);
    prompt.push_str("\n\n**Guide technique**\n");
    prompt.push_str(&skill.markdown_guide);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(name: &str) -> SkillInput {
        SkillInput {
            name_fr: name.into(),
            category_fr: "Test".into(),
            summary_fr: "Résumé".into(),
            intent_fr: "Intention".into(),
            use_when_fr: "Quand".into(),
            prompt_template_fr: "Prompt".into(),
            markdown_guide: "Guide".into(),
        }
    }

    #[test]
    fn skill_input_requires_every_mandatory_field() {
        for field in 0..6 {
            let mut input = sample_input("Valid");
            match field {
                0 => input.name_fr.clear(),
                1 => input.category_fr.clear(),
                2 => input.summary_fr.clear(),
                3 => input.intent_fr.clear(),
                4 => input.use_when_fr.clear(),
                _ => input.prompt_template_fr.clear(),
            }
            assert!(validate_skill_input(&input).is_err());
        }
        validate_skill_input(&sample_input("Valid")).unwrap();
    }

    #[test]
    fn every_section_exposes_a_non_empty_base_catalog() {
        for section in [
            SkillSection::TextMotion,
            SkillSection::VideoMontage,
            SkillSection::Audio,
            SkillSection::VisualResearch,
        ] {
            assert!(!base_skills_for_section(section).is_empty());
            if section != SkillSection::Audio {
                assert_eq!(
                    parse_section(&format!("{section:?}").to_lowercase()).is_err(),
                    true
                );
            }
        }
        assert_eq!(
            parse_section("text_motion").unwrap(),
            SkillSection::TextMotion
        );
        assert_eq!(
            parse_section("video_montage").unwrap(),
            SkillSection::VideoMontage
        );
        assert_eq!(parse_section("audio").unwrap(), SkillSection::Audio);
        assert_eq!(
            parse_section("visual_research").unwrap(),
            SkillSection::VisualResearch
        );
    }

    #[test]
    fn create_update_soft_delete_restore_and_hard_delete_run_on_every_section() {
        for section in [
            SkillSection::TextMotion,
            SkillSection::VideoMontage,
            SkillSection::Audio,
            SkillSection::VisualResearch,
        ] {
            let mut catalogs = SkillCatalogsState::default();
            let created = create_skill_in(&mut catalogs, section, &sample_input("Mon skill"))
                .unwrap_or_else(|error| panic!("{section:?}: {error}"));
            assert!(catalogs.section(section).custom.contains_key(&created.id));
            assert!(
                catalogs
                    .merge(section, base_skills_for_section(section))
                    .iter()
                    .any(|skill| skill.id == created.id && skill.is_user_managed),
                "{section:?}"
            );

            let mut updated_input = sample_input("Nom mis à jour");
            updated_input.summary_fr = "Nouveau résumé".into();
            let updated = update_skill_in(&mut catalogs, section, &created.id, &updated_input)
                .unwrap_or_else(|error| panic!("{section:?}: {error}"));
            assert_eq!(updated.name_fr, "Nom mis à jour");
            assert!(
                catalogs
                    .merge(section, base_skills_for_section(section))
                    .iter()
                    .any(|skill| skill.id == created.id && skill.summary_fr == "Nouveau résumé"),
                "{section:?}"
            );

            let mut deleted = BTreeSet::new();
            apply_soft_deleted_in(&catalogs, &mut deleted, section, &created.id, true).unwrap();
            assert!(deleted.contains(&created.id));
            apply_soft_deleted_in(&catalogs, &mut deleted, section, &created.id, false).unwrap();
            assert!(!deleted.contains(&created.id));
            deleted.insert("autre-a".into());
            deleted.insert("autre-b".into());
            restore_all_skills_in(&mut deleted);
            assert!(deleted.is_empty());

            hard_delete_skill_in(&mut catalogs, section, &created.id).unwrap();
            assert!(!catalogs.section(section).custom.contains_key(&created.id));
            assert!(
                !catalogs
                    .merge(section, base_skills_for_section(section))
                    .iter()
                    .any(|skill| skill.id == created.id),
                "{section:?}"
            );
        }
    }

    #[test]
    fn update_and_deletes_reject_an_unknown_or_foreign_skill_id() {
        for section in [
            SkillSection::TextMotion,
            SkillSection::VideoMontage,
            SkillSection::Audio,
            SkillSection::VisualResearch,
        ] {
            let mut catalogs = SkillCatalogsState::default();
            let mut deleted = BTreeSet::new();
            assert!(
                update_skill_in(&mut catalogs, section, "missing-skill", &sample_input("X"))
                    .is_err()
            );
            assert!(
                apply_soft_deleted_in(&catalogs, &mut deleted, section, "missing-skill", true)
                    .is_err()
            );
            assert!(
                apply_soft_deleted_in(&catalogs, &mut deleted, section, "missing-skill", false)
                    .is_err()
            );
            assert!(hard_delete_skill_in(&mut catalogs, section, "missing-skill").is_err());
        }
    }

    #[test]
    fn generated_ids_are_unique_and_slugged() {
        let base = base_skills_for_section(SkillSection::Audio);
        let catalogs = SkillCatalogsState::default();
        let first = new_skill_id("Mon super skill !", &catalogs, &base);
        let second = new_skill_id("Mon super skill !", &catalogs, &base);
        assert!(first.starts_with("custom_mon_super_skill_"));
        assert_ne!(first, second);
    }
}
