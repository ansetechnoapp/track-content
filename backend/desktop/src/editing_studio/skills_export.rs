//! Export des skills du Studio au format `agentskills.io` : six routeurs courts, chargés en
//! permanence par les agents, et une fiche complète par skill, lue seulement au besoin.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::skill_catalog::{SkillCatalogsState, SkillSection, all_skill_sections, load_skill_catalogs};
use super::skills_edit::{base_skills_for_section, load_soft_deleted};
use super::text_motion_templates::MotionSkillItem;

/// Marque les fichiers générés ici, seuls que la purge a le droit de supprimer.
const MANAGED_MARKER: &str = "source: track-content-desktop";
const REFERENCES_DIR: &str = "references";
const WHEN_CELL_CHARS: usize = 60;

struct SkillRouter {
    dir_name: &'static str,
    title: &'static str,
    description: &'static str,
    /// Accueille les skills de cette section qu'aucun routeur ne nomme.
    default_for: Option<SkillSection>,
    skill_ids: &'static [&'static str],
}

const ROUTERS: [SkillRouter; 6] = [
    SkillRouter {
        dir_name: "tc-domain-pipeline-and-audit",
        title: "Pipeline & audit",
        description: "Du script à la vidéo, dialogue à deux voix, visionnage Cloud, audit rétention et bilan de skill.",
        default_for: None,
        skill_ids: &[
            "script_to_video_pipeline",
            "duo_dialogue_script",
            "cloud_vision_inspiration_audit",
            "ypp_retention_anti_slop_audit",
            "skill_postmortem_evolution",
        ],
    },
    SkillRouter {
        dir_name: "tc-domain-live-scene-and-motion",
        title: "LiveScene & motion",
        description: "Scènes LiveScene, grammaire motion 30 fps, titres animés, mondes 2.5D, transitions et étalonnage.",
        default_for: Some(SkillSection::TextMotion),
        skill_ids: &[
            "visual_production_director",
            "motion_craft_grammar",
            "webgl2_transitions_luts_grade",
            "frame_design_parallax_studio",
            "stage_director_25d_worlds",
            "split_screen_title",
            "framed_card",
            "kinetic_word_2d",
            "sequenced_list",
        ],
    },
    SkillRouter {
        dir_name: "tc-domain-timeline-editing",
        title: "Montage timeline",
        description: "Couper, zoomer, insérer du B-roll, enchaîner, ralentir et masquer un sujet.",
        default_for: Some(SkillSection::VideoMontage),
        skill_ids: &[
            "jump_cut_silence",
            "punch_in_zoom",
            "broll_insert",
            "match_cut_transition",
            "speed_ramp_freeze",
            "split_screen_ab",
            "subject_mask_behind_reframe",
            "studio_catalog_subprojects_intellisearch",
            "organic_affiliate_sponsor_slot",
        ],
    },
    SkillRouter {
        dir_name: "tc-domain-voice-and-audio",
        title: "Voix & audio",
        description: "Voix Gemini, balises expressives, ducking, loudness, SFX, silences, légendes.",
        default_for: Some(SkillSection::Audio),
        skill_ids: &[
            "human_voice_direction",
            "gemini_tts_voice",
            "audio_expressive_tags",
            "audio_ducking_auto",
            "audio_normalization_lufs",
            "audio_sfx_placement",
            "audio_silence_cleaner",
            "auto_captions_transcript_edit",
        ],
    },
    SkillRouter {
        dir_name: "tc-domain-media-research",
        title: "Recherche de médias",
        description: "Trouver vidéos, archives, musées, icônes, transcriptions et sources vérifiées.",
        default_for: Some(SkillSection::VisualResearch),
        skill_ids: &[
            "web_media_research_router",
            "search_stock_video_public",
            "search_wikimedia_archives",
            "search_internet_archive",
            "search_open_museums_science",
            "search_svg_vectors_icons",
            "search_youtube_transcripts_clips",
            "search_web_factcheck_press",
            "ai_video_hero_and_broll_pool",
        ],
    },
    SkillRouter {
        dir_name: "tc-domain-packaging-and-niche",
        title: "Packaging & niche",
        description: "Miniatures avec détourage du sujet et lancement d'une chaîne de niche.",
        default_for: Some(SkillSection::WorkflowDelivery),
        skill_ids: &["thumbnail_studio_subject_cutout", "niche_bootstrap_factory"],
    },
];

fn router_for(section: SkillSection, skill_id: &str) -> &'static SkillRouter {
    ROUTERS
        .iter()
        .find(|router| router.skill_ids.contains(&skill_id))
        .or_else(|| {
            ROUTERS
                .iter()
                .find(|router| router.default_for == Some(section))
        })
        .unwrap_or(&ROUTERS[0])
}

/// Chemin de la fiche complète d'un skill, depuis la racine du dépôt.
pub fn skill_reference_path(section: SkillSection, skill_id: &str) -> String {
    format!(
        ".agents/skills/{}/{REFERENCES_DIR}/{}",
        router_for(section, skill_id).dir_name,
        reference_file_name(skill_id)
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillsSyncReport {
    pub out_dir: String,
    pub dry_run: bool,
    /// Skills actifs exportés.
    pub total_exported: usize,
    pub router_count: usize,
    pub reference_files: usize,
    /// Fichiers écrits, routeurs et fiches confondus.
    pub written: usize,
    pub unchanged: usize,
    pub removed_stale: usize,
    pub skill_dirs: Vec<String>,
}

pub fn sync_agent_standard_skills(
    dry_run: bool,
    section_filter: Option<SkillSection>,
    out_dir: Option<&Path>,
) -> Result<SkillsSyncReport, String> {
    let catalogs = load_skill_catalogs()?;
    let mut soft_deleted = BTreeMap::new();
    for (section, _) in all_skill_sections() {
        soft_deleted.insert(section, load_soft_deleted(section)?);
    }
    let target_dir = match out_dir {
        Some(path) => path.to_path_buf(),
        None => default_skills_out_dir()?,
    };
    sync_agent_standard_from_catalogs(&catalogs, &soft_deleted, dry_run, section_filter, &target_dir)
}

fn default_skills_out_dir() -> Result<PathBuf, String> {
    let project_dir = crate::project_root::discover_canonical_project_root()?;
    let root = project_dir
        .parent()
        .ok_or_else(|| "Impossible de résoudre la racine du dépôt.".to_owned())?;
    Ok(root.join(".agents").join("skills"))
}

pub fn sync_agent_standard_from_catalogs(
    catalogs: &SkillCatalogsState,
    soft_deleted: &BTreeMap<SkillSection, BTreeSet<String>>,
    dry_run: bool,
    section_filter: Option<SkillSection>,
    out_dir: &Path,
) -> Result<SkillsSyncReport, String> {
    // Un routeur mélange plusieurs sections : son sommaire est toujours bâti sur tout le catalogue,
    // même quand seules les fiches d'une section sont demandées.
    let mut routed: BTreeMap<&'static str, Vec<(SkillSection, &'static str, MotionSkillItem)>> =
        BTreeMap::new();
    for (section, section_key) in all_skill_sections() {
        let deleted = soft_deleted.get(&section);
        for skill in catalogs.merge(section, base_skills_for_section(section)) {
            if deleted.is_some_and(|set| set.contains(&skill.id)) {
                continue;
            }
            routed
                .entry(router_for(section, &skill.id).dir_name)
                .or_default()
                .push((section, section_key, skill));
        }
    }

    let mut report = SkillsSyncReport {
        out_dir: out_dir.display().to_string(),
        dry_run,
        total_exported: 0,
        router_count: 0,
        reference_files: 0,
        written: 0,
        unchanged: 0,
        removed_stale: 0,
        skill_dirs: Vec::new(),
    };
    let mut expected_references = BTreeSet::new();
    for router in &ROUTERS {
        let Some(skills) = routed.get_mut(router.dir_name) else {
            continue;
        };
        let wanted = |section: SkillSection| section_filter.is_none_or(|filter| filter == section);
        if !skills.iter().any(|(section, _, _)| wanted(*section)) {
            continue;
        }
        // L'ordre éditorial du routeur, puis les skills ajoutés par l'utilisateur.
        skills.sort_by_key(|(_, _, skill)| {
            let rank = router.skill_ids.iter().position(|id| *id == skill.id);
            (rank.unwrap_or(usize::MAX), skill.id.clone())
        });
        let router_dir = out_dir.join(router.dir_name);
        sync_file(
            &router_dir.join("SKILL.md"),
            &render_router_md(router, skills),
            &mut report,
        )?;
        report.router_count += 1;
        report.skill_dirs.push(router.dir_name.to_owned());
        for (section, section_key, skill) in skills.iter() {
            if !wanted(*section) {
                continue;
            }
            let path = router_dir
                .join(REFERENCES_DIR)
                .join(reference_file_name(&skill.id));
            sync_file(&path, &render_reference_md(section_key, skill), &mut report)?;
            expected_references.insert(path);
            report.reference_files += 1;
            report.total_exported += 1;
        }
    }

    if section_filter.is_none() {
        prune_stale(out_dir, &expected_references, &mut report)?;
    }
    Ok(report)
}

/// Écrit un fichier seulement si son contenu change.
fn sync_file(path: &Path, content: &str, report: &mut SkillsSyncReport) -> Result<(), String> {
    if std::fs::read_to_string(path).is_ok_and(|existing| existing == content) {
        report.unchanged += 1;
        return Ok(());
    }
    if !report.dry_run {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                format!(
                    "Impossible de créer le dossier `{}` : {error}",
                    parent.display()
                )
            })?;
        }
        std::fs::write(path, content)
            .map_err(|error| format!("Impossible d'écrire `{}` : {error}", path.display()))?;
    }
    report.written += 1;
    Ok(())
}

fn is_managed(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.contains(MANAGED_MARKER))
}

/// Retire les anciens dossiers `tc-*` et les fiches de skills disparus. Un dossier ou un fichier
/// sans la marque de l'export appartient à quelqu'un d'autre : il n'est jamais touché.
fn prune_stale(
    out_dir: &Path,
    expected_references: &BTreeSet<PathBuf>,
    report: &mut SkillsSyncReport,
) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(out_dir) else {
        return Ok(());
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !path.is_dir() || !name.starts_with("tc-") || !is_managed(&path.join("SKILL.md")) {
            continue;
        }
        if !report.skill_dirs.iter().any(|dir| dir == name) {
            if !report.dry_run {
                std::fs::remove_dir_all(&path).map_err(|error| {
                    format!(
                        "Impossible de supprimer le skill obsolète `{}` : {error}",
                        path.display()
                    )
                })?;
            }
            report.removed_stale += 1;
            continue;
        }
        let Ok(references) = std::fs::read_dir(path.join(REFERENCES_DIR)) else {
            continue;
        };
        for reference in references.flatten().map(|entry| entry.path()) {
            if expected_references.contains(&reference) || !is_managed(&reference) {
                continue;
            }
            if !report.dry_run {
                std::fs::remove_file(&reference).map_err(|error| {
                    format!(
                        "Impossible de supprimer la fiche obsolète `{}` : {error}",
                        reference.display()
                    )
                })?;
            }
            report.removed_stale += 1;
        }
    }
    Ok(())
}

fn reference_file_name(skill_id: &str) -> String {
    let name: String = skill_id
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .collect();
    format!("{}.md", if name.is_empty() { "skill" } else { &name })
}

/// Une cellule de tableau Markdown tient sur une ligne et ne contient pas de séparateur.
fn table_cell(value: &str, max_chars: usize) -> String {
    let flat = value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "/");
    if flat.chars().count() <= max_chars {
        return flat;
    }
    let cut: String = flat.chars().take(max_chars).collect();
    format!("{}…", cut.trim_end())
}

fn render_router_md(
    router: &SkillRouter,
    skills: &[(SkillSection, &'static str, MotionSkillItem)],
) -> String {
    let mut md = format!(
        "---\nname: {}\ndescription: \"{}\"\nmetadata:\n  {MANAGED_MARKER}\n---\n\n\
         # {}\n\n\
         Lire uniquement la fiche du skill utile.\n\n\
         | Skill ID | Quand utiliser | Commande CLI | Fiche |\n|---|---|---|---|\n",
        router.dir_name, router.description, router.title
    );
    for (_, _, skill) in skills {
        let command = table_cell(&skill.entry_command, usize::MAX);
        md.push_str(&format!(
            "| `{}` | {} | {} | [fiche]({REFERENCES_DIR}/{}) |\n",
            skill.id,
            table_cell(&skill.use_when_fr, WHEN_CELL_CHARS),
            if command.is_empty() {
                "—".to_owned()
            } else {
                format!("`{command}`")
            },
            reference_file_name(&skill.id)
        ));
    }
    md
}

fn render_reference_md(section_key: &str, skill: &MotionSkillItem) -> String {
    let mut md = format!(
        "<!-- {MANAGED_MARKER} · section: {section_key} · skill_id: {} -->\n\n\
         # {}\n\n\
         {}\n\n\
         ## Intention\n\n\
         {}\n\n\
         ## Quand utiliser\n\n\
         {}\n",
        skill.id,
        skill.name_fr.trim(),
        skill.summary_fr.trim(),
        skill.intent_fr.trim(),
        skill.use_when_fr.trim(),
    );

    if !skill.not_when_fr.trim().is_empty() {
        md.push_str("\n## Quand ne pas utiliser\n\n");
        md.push_str(skill.not_when_fr.trim());
        md.push('\n');
    }

    md.push_str("\n## Commande CLI\n\n```text\n");
    if !skill.entry_command.trim().is_empty() {
        md.push_str("track-content-desktop --compact ");
        md.push_str(skill.entry_command.trim());
        md.push('\n');
    }
    md.push_str(&format!(
        "track-content-desktop --compact editing-studio skills show {section_key} {}\n```\n",
        skill.id
    ));

    md.push_str("\n## Consigne agent\n\n");
    md.push_str(skill.prompt_template_fr.trim());
    md.push('\n');

    if !skill.markdown_guide.trim().is_empty() {
        md.push_str("\n## Procédure détaillée\n\n");
        md.push_str(skill.markdown_guide.trim());
        md.push('\n');
    }

    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        std::env::temp_dir().join(format!("tc_skills_export_{label}_{nanos}"))
    }

    #[test]
    fn dry_run_reports_all_skills_in_six_routers_without_writing_files() {
        let out_dir = temp_test_dir("dry_run");
        let report = sync_agent_standard_from_catalogs(
            &SkillCatalogsState::default(),
            &BTreeMap::new(),
            true,
            None,
            &out_dir,
        )
        .unwrap();

        assert!(report.dry_run);
        assert_eq!(report.total_exported, 42);
        assert_eq!(report.router_count, 6);
        assert_eq!(report.reference_files, report.total_exported);
        assert_eq!(report.written, 48);
        assert_eq!(report.unchanged, 0);
        assert!(!out_dir.exists());
    }

    #[test]
    fn sync_writes_compact_routers_with_full_references_and_is_idempotent() {
        let out_dir = temp_test_dir("idempotent");
        let catalogs = SkillCatalogsState::default();
        let sync = || {
            sync_agent_standard_from_catalogs(&catalogs, &BTreeMap::new(), false, None, &out_dir)
                .unwrap()
        };
        let first = sync();
        assert_eq!((first.written, first.unchanged), (48, 0));

        let mut linked = 0;
        for router in &ROUTERS {
            let dir = out_dir.join(router.dir_name);
            let md = std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
            let frontmatter = md[4..].split("\n---\n").next().unwrap();
            assert!(frontmatter.len() < 240, "{}: {}", router.dir_name, frontmatter.len());
            assert!(frontmatter.contains(&format!("name: {}", router.dir_name)));
            assert!(frontmatter.contains(MANAGED_MARKER));
            assert!(md.len() < 2_600, "{}: {} o", router.dir_name, md.len());
            for skill_id in router.skill_ids {
                assert!(md.contains(&format!("`{skill_id}`")), "{skill_id} absent");
                assert!(dir.join("references").join(format!("{skill_id}.md")).is_file());
                linked += 1;
            }
        }
        assert_eq!(linked, 42, "chaque skill du catalogue est rangé explicitement");

        let card = std::fs::read_to_string(
            out_dir.join("tc-domain-pipeline-and-audit/references/ypp_retention_anti_slop_audit.md"),
        )
        .unwrap();
        for heading in [
            "## Intention",
            "## Quand utiliser",
            "## Commande CLI",
            "## Consigne agent",
            "## Procédure détaillée",
        ] {
            assert!(card.contains(heading), "{heading} absent");
        }

        let second = sync();
        assert_eq!((second.written, second.unchanged), (0, 48));

        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn unlisted_skills_follow_their_section_and_none_is_lost() {
        assert_eq!(
            skill_reference_path(SkillSection::Audio, "mon_skill_voix"),
            ".agents/skills/tc-domain-voice-and-audio/references/mon_skill_voix.md"
        );
        for (section, _) in all_skill_sections() {
            assert!(ROUTERS.iter().any(|router| router.default_for == Some(section)));
        }
    }

    #[test]
    fn sync_prunes_stale_tc_dirs_but_preserves_foreign_user_skills() {
        let out_dir = temp_test_dir("prune");
        let stale_dir = out_dir.join("tc-obsolete");
        let foreign_dir = out_dir.join("mon-skill-perso");
        std::fs::create_dir_all(&stale_dir).unwrap();
        std::fs::create_dir_all(&foreign_dir).unwrap();
        std::fs::write(
            stale_dir.join("SKILL.md"),
            "---\nname: tc-obsolete\nmetadata:\n  source: track-content-desktop\n---\n",
        )
        .unwrap();
        std::fs::write(
            foreign_dir.join("SKILL.md"),
            "---\nname: mon-skill-perso\n---\n",
        )
        .unwrap();

        let catalogs = SkillCatalogsState::default();
        let soft_deleted = BTreeMap::new();
        let report = sync_agent_standard_from_catalogs(
            &catalogs,
            &soft_deleted,
            false,
            None,
            &out_dir,
        )
        .unwrap();

        assert_eq!(report.removed_stale, 1);
        let router = out_dir.join("tc-domain-voice-and-audio/references");
        std::fs::write(router.join("ancien.md"), format!("<!-- {MANAGED_MARKER} -->")).unwrap();
        std::fs::write(router.join("notes.md"), "Notes personnelles").unwrap();
        let report = sync_agent_standard_from_catalogs(
            &catalogs,
            &soft_deleted,
            false,
            None,
            &out_dir,
        )
        .unwrap();
        assert_eq!(report.removed_stale, 1);
        assert!(!router.join("ancien.md").exists());
        assert!(router.join("notes.md").exists());
        assert!(!stale_dir.exists());
        assert!(foreign_dir.join("SKILL.md").exists());

        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn sync_section_filter_exports_only_requested_section() {
        let out_dir = temp_test_dir("section_filter");
        let catalogs = SkillCatalogsState::default();
        let soft_deleted = BTreeMap::new();

        let report = sync_agent_standard_from_catalogs(
            &catalogs,
            &soft_deleted,
            false,
            Some(SkillSection::WorkflowDelivery),
            &out_dir,
        )
        .unwrap();

        assert_eq!(report.total_exported, 6);
        assert_eq!(report.reference_files, 6);
        let packaging = out_dir.join("tc-domain-packaging-and-niche");
        assert!(packaging.join("references/thumbnail_studio_subject_cutout.md").exists());
        // Le sommaire reste complet, même pour un export partiel.
        let audit = std::fs::read_to_string(
            out_dir.join("tc-domain-pipeline-and-audit").join("SKILL.md"),
        )
        .unwrap();
        assert!(audit.contains("`duo_dialogue_script`"));
        assert!(audit.contains("`cloud_vision_inspiration_audit`"));

        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
