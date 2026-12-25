use std::fs;
use std::path::Path;

pub(super) fn read_last_assigned(index_text: &str) -> u64 {
    for line in index_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("- Dernier identifiant attribué")
            && let Some((_, rhs)) = trimmed.split_once(':')
        {
            let digits: String = rhs.chars().filter(|ch| ch.is_ascii_digit()).collect();
            if let Ok(parsed) = digits.parse::<u64>() {
                return parsed;
            }
        }
    }
    0
}

pub(super) fn update_index_for_native_project(
    index_text: &str,
    folder_id: &str,
    project_id: &str,
    title: &str,
    iso_date: &str,
) -> Result<String, String> {
    let eol = if index_text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    let folder_num = folder_id
        .parse::<u64>()
        .map_err(|error| format!("Identifiant dossier invalide '{folder_id}': {error}"))?;
    let next_plus_1 = format!("{:08}", folder_num + 1);
    let escaped_title = title.replace('|', "\\|").replace('`', "\\`");
    let new_row = format!(
        "| [{folder_id}](./{folder_id}/Info.md) | `{escaped_title}` | Non classé | `{project_id}` | `À renseigner` | Natif Desktop (création locale Rust) |"
    );

    let mut lines: Vec<String> = index_text.lines().map(ToOwned::to_owned).collect();
    let had_trailing_newline = index_text.ends_with('\n');

    let mut in_local_table = false;
    let mut insert_at: Option<usize> = None;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("## Dossiers locaux") {
            in_local_table = true;
            continue;
        }
        if in_local_table {
            if trimmed.starts_with("## ") {
                if insert_at.is_none() {
                    insert_at = Some(idx);
                }
                break;
            }
            if trimmed.starts_with(&format!("| [{folder_id}]"))
                || trimmed.starts_with(&format!("| {folder_id} "))
            {
                return Err(format!(
                    "Le dossier '{folder_id}' est déjà présent dans Index.md."
                ));
            }
            if trimmed.starts_with('|') {
                insert_at = Some(idx + 1);
            }
        }
    }

    let insert_idx = insert_at
        .ok_or_else(|| "Section '## Dossiers locaux' introuvable dans Index.md.".to_owned())?;
    lines.insert(insert_idx, new_row);

    let mut in_type_table = false;
    let mut unclassified_updated = false;
    let mut type_table_end: Option<usize> = None;
    let folder_ref = format!("[{folder_id}](./{folder_id}/Info.md)");
    for (idx, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("## Répertoire par type") {
            in_type_table = true;
            continue;
        }
        if in_type_table {
            if trimmed.starts_with("## ") {
                type_table_end = Some(idx);
                break;
            }
            if trimmed.starts_with("| Non classés |") {
                if !trimmed.contains(&folder_ref) {
                    let base = trimmed.trim_end_matches('|').trim_end();
                    let sep = if base.ends_with('|') { " " } else { ", " };
                    *line = format!("{base}{sep}{folder_ref} |");
                }
                unclassified_updated = true;
                break;
            }
            if trimmed.starts_with('|') {
                type_table_end = Some(idx + 1);
            }
        }
    }
    if !unclassified_updated && let Some(idx) = type_table_end {
        lines.insert(idx, format!("| Non classés | type à confirmer | {folder_ref} |"));
    }

    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.starts_with("- Dernier identifiant attribué") {
            *line = format!("- Dernier identifiant attribué : `{folder_id}`");
        } else if trimmed.starts_with("- Prochain identifiant") {
            *line = format!("- Prochain identifiant : `{next_plus_1}`");
        } else if trimmed.starts_with("## État du registre — ") {
            *line = format!("## État du registre — {iso_date}");
        } else if let Some(updated) = increment_counter_row(
            line,
            "| Dossiers-projets à la racine |",
        ) {
            *line = updated;
        } else if let Some(updated) = increment_counter_row(
            line,
            "| Dossiers dont la correspondance Studio est documentée |",
        ) {
            *line = updated;
        }
    }

    let mut output = lines.join(eol);
    if had_trailing_newline {
        output.push_str(eol);
    }
    Ok(output)
}

fn increment_counter_row(line: &str, prefix: &str) -> Option<String> {
    let trimmed = line.trim();
    if !trimmed.starts_with(prefix) {
        return None;
    }
    let rest = trimmed.strip_prefix(prefix)?.trim();
    let count_str = rest.trim_end_matches('|').trim();
    let count = count_str.parse::<u64>().ok()?;
    Some(format!("{prefix} {} |", count + 1))
}

pub(super) fn write_atomic(target: &Path, content: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| format!("Chemin parent introuvable pour {}", target.display()))?;
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("Nom de fichier invalide pour {}", target.display()))?;
    let temp_path = parent.join(format!("{file_name}.{}.pending", uuid::Uuid::new_v4()));
    fs::write(&temp_path, content.as_bytes())
        .map_err(|error| format!("Écriture temporaire impossible ({}) : {error}", temp_path.display()))?;
    if let Err(error) = fs::rename(&temp_path, target) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!(
            "Remplacement atomique impossible ({}) : {error}",
            target.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_index_keeps_local_table_contiguous_and_adds_unclassified_type_entry() {
        let sample = "\
## État du registre — 2026-12-21

| Dossiers-projets à la racine | 1 |
| Dossiers dont la correspondance Studio est documentée | 1 |

## Dossiers locaux

| Dossier | Titre | Type | projectId | draftId | État |
|---|---|---|---|---|---|
| [00000020](./00000020/Info.md) | `Alpha` | Non classé | `p-20` | `À renseigner` | Natif |

## Répertoire par type

| Type de contenu | Statut | Dossiers |
|---|---|---|
| Non classés | type à confirmer | [00000020](./00000020/Info.md) |

## Compteur de dossiers

- Dernier identifiant attribué : `00000020`
- Prochain identifiant : `00000021`
";
        let updated = update_index_for_native_project(
            sample,
            "00000021",
            "p-21",
            "Beta",
            "2026-12-25",
        )
        .expect("index update should succeed");
        assert!(updated.contains("| [00000020](./00000020/Info.md) | `Alpha` | Non classé | `p-20` | `À renseigner` | Natif |\n| [00000021](./00000021/Info.md) | `Beta` | Non classé | `p-21` | `À renseigner` | Natif Desktop (création locale Rust) |\n\n## Répertoire par type"));
        assert!(updated.contains("| Non classés | type à confirmer | [00000020](./00000020/Info.md), [00000021](./00000021/Info.md) |"));
        assert!(updated.contains("| Dossiers-projets à la racine | 2 |"));
        assert!(updated.contains("- Prochain identifiant : `00000022`"));
    }
}
