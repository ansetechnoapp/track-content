use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::skill_catalog::{SkillCatalogsState, SkillSection, all_skill_sections, load_skill_catalogs};
use super::skills_edit::{base_skills_for_section, load_soft_deleted};
use super::text_motion_templates::MotionSkillItem;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SkillsSyncReport {
    pub out_dir: String,
    pub dry_run: bool,
    pub total_exported: usize,
    pub written: usize,
    pub unchanged: usize,
    pub removed_stale: usize,
    pub skill_dirs: Vec<String>,
}

pub(crate) fn sync_agent_standard_skills(
    dry_run: bool,
    section_filter: Option<SkillSection>,
    out_dir: Option<&Path>,
) -> Result<SkillsSyncReport, String> {
    let catalogs = load_skill_catalogs()?;
    let mut soft_deleted = BTreeMap::new();
    for (section, _) in all_skill_sections() {
        if section_filter.is_none() || section_filter == Some(section) {
            soft_deleted.insert(section, load_soft_deleted(section)?);
        }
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

pub(crate) fn sync_agent_standard_from_catalogs(
    catalogs: &SkillCatalogsState,
    soft_deleted: &BTreeMap<SkillSection, BTreeSet<String>>,
    dry_run: bool,
    section_filter: Option<SkillSection>,
    out_dir: &Path,
) -> Result<SkillsSyncReport, String> {
    let mut expected_dirs = BTreeSet::new();
    let mut skill_dirs = Vec::new();
    let mut total_exported = 0usize;
    let mut written = 0usize;
    let mut unchanged = 0usize;

    if !dry_run {
        std::fs::create_dir_all(out_dir).map_err(|error| {
            format!(
                "Impossible de créer le dossier de sortie `{}` : {error}",
                out_dir.display()
            )
        })?;
    }

    for (section, section_key) in all_skill_sections() {
        if let Some(filter) = section_filter
            && filter != section
        {
            continue;
        }
        let deleted = soft_deleted.get(&section);
        let merged = catalogs.merge(section, base_skills_for_section(section));
        for skill in merged {
            if deleted.is_some_and(|set| set.contains(&skill.id)) {
                continue;
            }
            let dir_name = agent_skill_dir_name(&skill.id);
            let content = render_agent_skill_md(section_key, &dir_name, &skill);
            let skill_dir = out_dir.join(&dir_name);
            let skill_file = skill_dir.join("SKILL.md");

            let is_unchanged = std::fs::read_to_string(&skill_file)
                .map(|existing| existing == content)
                .unwrap_or(false);

            if is_unchanged {
                unchanged += 1;
            } else {
                if !dry_run {
                    std::fs::create_dir_all(&skill_dir).map_err(|error| {
                        format!(
                            "Impossible de créer le dossier `{}` : {error}",
                            skill_dir.display()
                        )
                    })?;
                    std::fs::write(&skill_file, content.as_bytes()).map_err(|error| {
                        format!(
                            "Impossible d'écrire `{}` : {error}",
                            skill_file.display()
                        )
                    })?;
                }
                written += 1;
            }

            expected_dirs.insert(dir_name.clone());
            skill_dirs.push(dir_name);
            total_exported += 1;
        }
    }

    let mut removed_stale = 0usize;
    if section_filter.is_none()
        && let Ok(entries) = std::fs::read_dir(out_dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name.starts_with("tc-") || expected_dirs.contains(name) {
                continue;
            }
            let skill_md = path.join("SKILL.md");
            let is_managed = std::fs::read_to_string(&skill_md)
                .map(|text| text.contains("source: track-content-desktop"))
                .unwrap_or(false);
            if !is_managed {
                continue;
            }
            if !dry_run {
                std::fs::remove_dir_all(&path).map_err(|error| {
                    format!(
                        "Impossible de supprimer le skill obsolète `{}` : {error}",
                        path.display()
                    )
                })?;
            }
            removed_stale += 1;
        }
    }

    Ok(SkillsSyncReport {
        out_dir: out_dir.display().to_string(),
        dry_run,
        total_exported,
        written,
        unchanged,
        removed_stale,
        skill_dirs,
    })
}

fn agent_skill_dir_name(id: &str) -> String {
    let kebab: String = id
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c == '_' { '-' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let trimmed = kebab.trim_matches('-');
    if trimmed.is_empty() {
        "tc-skill".to_owned()
    } else {
        format!("tc-{trimmed}")
    }
}

fn yaml_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
        .trim()
        .to_owned()
}

fn compact_description(summary_fr: &str, use_when_fr: &str) -> String {
    let combined = format!("{} Utiliser quand : {}", summary_fr.trim(), use_when_fr.trim());
    let cleaned = yaml_escape(&combined);
    let mut out = String::new();
    for ch in cleaned.chars().take(317) {
        out.push(ch);
    }
    if cleaned.chars().count() > 317 {
        out.push_str("...");
    }
    out
}

fn render_agent_skill_md(section_key: &str, dir_name: &str, skill: &MotionSkillItem) -> String {
    let desc = compact_description(&skill.summary_fr, &skill.use_when_fr);
    let entry_cmd = yaml_escape(&skill.entry_command);
    let mut md = format!(
        "---\n\
         name: {dir_name}\n\
         description: \"{desc}\"\n\
         metadata:\n\
           source: track-content-desktop\n\
           section: {section_key}\n\
           skill_id: {}\n\
           entry_command: \"{entry_cmd}\"\n\
         ---\n\n\
         # {}\n\n\
         ## Intention\n\n\
         {}\n\n\
         ## Quand l'utiliser\n\n\
         {}\n",
        skill.id,
        skill.name_fr.trim(),
        skill.intent_fr.trim(),
        skill.use_when_fr.trim(),
    );

    if !skill.not_when_fr.trim().is_empty() {
        md.push_str("\n## Quand ne pas l'utiliser\n\n");
        md.push_str(skill.not_when_fr.trim());
        md.push('\n');
    }

    md.push_str("\n## Commande CLI d'entrée\n\n```text\n");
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
    fn dry_run_reports_all_34_skills_without_writing_files() {
        let out_dir = temp_test_dir("dry_run");
        let catalogs = SkillCatalogsState::default();
        let soft_deleted = BTreeMap::new();

        let report = sync_agent_standard_from_catalogs(
            &catalogs,
            &soft_deleted,
            true,
            None,
            &out_dir,
        )
        .unwrap();

        assert!(report.dry_run);
        assert_eq!(report.total_exported, 35);
        assert_eq!(report.written, 35);
        assert_eq!(report.unchanged, 0);
        assert!(!out_dir.exists());
    }

    #[test]
    fn sync_writes_valid_agentskills_frontmatter_and_is_idempotent() {
        let out_dir = temp_test_dir("idempotent");
        let catalogs = SkillCatalogsState::default();
        let soft_deleted = BTreeMap::new();

        let first = sync_agent_standard_from_catalogs(
            &catalogs,
            &soft_deleted,
            false,
            None,
            &out_dir,
        )
        .unwrap();
        assert_eq!(first.total_exported, 35);
        assert_eq!(first.written, 35);
        assert_eq!(first.unchanged, 0);

        let sample_md = std::fs::read_to_string(
            out_dir.join("tc-ypp-retention-anti-slop-audit").join("SKILL.md"),
        )
        .unwrap();
        assert!(sample_md.contains("name: tc-ypp-retention-anti-slop-audit"));
        assert!(sample_md.contains("description: \""));
        assert!(sample_md.contains("source: track-content-desktop"));
        assert!(sample_md.contains("## Intention"));
        assert!(sample_md.contains("## Quand l'utiliser"));
        assert!(sample_md.contains("## Commande CLI d'entrée"));

        let second = sync_agent_standard_from_catalogs(
            &catalogs,
            &soft_deleted,
            false,
            None,
            &out_dir,
        )
        .unwrap();
        assert_eq!(second.total_exported, 35);
        assert_eq!(second.written, 0);
        assert_eq!(second.unchanged, 35);

        let _ = std::fs::remove_dir_all(&out_dir);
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

        assert_eq!(report.total_exported, 4);
        assert_eq!(report.written, 4);
        assert!(out_dir.join("tc-thumbnail-studio-subject-cutout").join("SKILL.md").exists());

        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
