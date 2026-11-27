//! Terminal interface backed by the same scanner and purge engine as Desktop.

use std::collections::HashMap;

use super::{
    ArtifactCreativeRole, ArtifactLifecycleStatus, Composition, ProjectArtifactRoots, StudioStore,
    delete_artifact_direct, project_title_from_info, scan_project_code_artifacts,
};

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty()
        || args
            .first()
            .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{}", help_text());
        return Ok(());
    }
    let command = args[0].as_str();
    let options = parse_options(&args[1..])?;
    let project_id = required_option(&options, "--project-id")?.to_owned();
    match command {
        "list" => list_artifacts(&project_id, &options),
        "classify" => classify_artifact(&project_id, &options),
        "purge" => purge_artifacts(&project_id, &options),
        _ => Err(format!(
            "Sous-commande inconnue : {command}\n\n{}",
            help_text()
        )),
    }
}

fn list_artifacts(
    project_id: &str,
    options: &HashMap<String, Option<String>>,
) -> Result<(), String> {
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    let canonical_id = &roots.project_id;
    let project_title = project_title_from_info(&roots);
    let (compositions, timeline_verified, warning) = load_compositions(canonical_id);
    let mut snapshot = scan_project_code_artifacts(
        canonical_id,
        &project_title,
        &compositions,
        timeline_verified,
        false,
    )?;
    if let Some(warning) = warning {
        snapshot.warnings.push(warning);
    }
    if let Some(filter) = options.get("--filter").and_then(Option::as_deref) {
        match filter {
            "temp" => snapshot.artifacts.retain(|artifact| artifact.purgeable),
            "code" => snapshot.artifacts.retain(|artifact| artifact.is_code),
            "orphan" => snapshot.artifacts.retain(|artifact| {
                matches!(artifact.status, ArtifactLifecycleStatus::OrphanUnreferenced)
            }),
            _ => return Err("--filter attend temp, code ou orphan.".to_owned()),
        }
    }
    if has_flag(options, "--json") {
        let json = serde_json::to_string_pretty(&snapshot)
            .map_err(|error| format!("Encodage JSON impossible : {error}"))?;
        println!("{json}");
    } else {
        print_snapshot(&snapshot);
    }
    Ok(())
}

fn classify_artifact(
    project_id: &str,
    options: &HashMap<String, Option<String>>,
) -> Result<(), String> {
    let relative_path = required_option(options, "--path")?;
    let role_value = required_option(options, "--role")?;
    let role = ArtifactCreativeRole::parse_cli(role_value)
        .ok_or_else(|| "--role attend a-roll, b-roll, typography, audio-narration, utility, reusable ou discarded.".to_owned())?;
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    let canonical_id = &roots.project_id;
    let title = project_title_from_info(&roots);
    let (compositions, timeline_verified, _) = load_compositions(canonical_id);
    super::classify_project_artifact(
        canonical_id,
        relative_path,
        role,
        "agent_cli",
        &compositions,
        timeline_verified,
        &title,
    )?;
    println!("Rôle {} enregistré pour {}.", role.label(), relative_path);
    Ok(())
}

fn purge_artifacts(
    project_id: &str,
    options: &HashMap<String, Option<String>>,
) -> Result<(), String> {
    let dry_run = has_flag(options, "--dry-run");
    let target = options.get("--target").and_then(Option::as_deref);
    let all_temp = has_flag(options, "--all-temp");
    if target.is_some() == all_temp {
        return Err("Spécifiez exactement un --target <path> ou --all-temp.".to_owned());
    }
    let roots = ProjectArtifactRoots::for_project_id(project_id)?;
    let canonical_id = &roots.project_id;
    let (compositions, timeline_verified, warning) = load_compositions(canonical_id);
    if !timeline_verified {
        return Err(
            warning.unwrap_or_else(|| "La timeline n’est pas vérifiée; purge bloquée.".to_owned())
        );
    }
    let title = project_title_from_info(&roots);
    if let Some(target) = target {
        let outcome = delete_artifact_direct(
            canonical_id,
            target,
            &title,
            &compositions,
            timeline_verified,
            false,
            "agent_cli",
            None,
            dry_run,
        )?;
        print_outcome(&outcome);
        return Ok(());
    }

    let snapshot = scan_project_code_artifacts(
        canonical_id,
        &title,
        &compositions,
        timeline_verified,
        false,
    )?;
    if !snapshot.render_state_verified || !snapshot.render_lock_files.is_empty() {
        return Err(
            "Un bail de rendu est actif ou son état n’est pas vérifiable; purge bloquée."
                .to_owned(),
        );
    }
    let paths = snapshot
        .artifacts
        .iter()
        .filter(|artifact| artifact.purgeable)
        .map(|artifact| artifact.relative_project_path.clone())
        .collect::<Vec<_>>();
    if paths.is_empty() {
        println!("Aucun artefact temporaire purgeable pour le projet {canonical_id}.");
        return Ok(());
    }
    let mut total_bytes = 0u64;
    for path in &paths {
        let outcome = delete_artifact_direct(
            canonical_id,
            path,
            &title,
            &compositions,
            timeline_verified,
            false,
            "agent_cli",
            None,
            dry_run,
        )?;
        total_bytes = total_bytes.saturating_add(outcome.bytes_freed);
        print_outcome(&outcome);
    }
    println!(
        "{} artefact(s) · {} {}.",
        paths.len(),
        format_bytes(total_bytes),
        if dry_run { "à libérer" } else { "libérés" }
    );
    Ok(())
}

fn load_compositions(project_id: &str) -> (Vec<Composition>, bool, Option<String>) {
    match StudioStore::open().and_then(|store| store.list_compositions(project_id)) {
        Ok(compositions) => (compositions, true, None),
        Err(error) => (
            Vec::new(),
            false,
            Some(format!("Chronologies Desktop non vérifiées : {error}")),
        ),
    }
}

fn parse_options(args: &[String]) -> Result<HashMap<String, Option<String>>, String> {
    let flags = ["--json", "--dry-run", "--all-temp"];
    let valued = ["--project-id", "--filter", "--path", "--role", "--target"];
    let mut options = HashMap::new();
    let mut index = 0;
    while index < args.len() {
        let option = args[index].as_str();
        if flags.contains(&option) {
            if options.insert(option.to_owned(), None).is_some() {
                return Err(format!("Option répétée : {option}"));
            }
            index += 1;
        } else if valued.contains(&option) {
            let value = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
                .ok_or_else(|| format!("Valeur manquante pour {option}"))?;
            if options
                .insert(option.to_owned(), Some(value.clone()))
                .is_some()
            {
                return Err(format!("Option répétée : {option}"));
            }
            index += 2;
        } else {
            return Err(format!("Option inconnue : {option}"));
        }
    }
    Ok(options)
}

fn required_option<'a>(
    options: &'a HashMap<String, Option<String>>,
    name: &str,
) -> Result<&'a str, String> {
    options
        .get(name)
        .and_then(Option::as_deref)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("Option requise : {name}"))
}

fn has_flag(options: &HashMap<String, Option<String>>, name: &str) -> bool {
    options.contains_key(name)
}

fn print_snapshot(snapshot: &super::ProjectCodeArtifactsSnapshot) {
    println!(
        "Projet {} · {} artefact(s) · {} libérables",
        snapshot.project_id,
        snapshot.artifacts.len(),
        format_bytes(snapshot.metrics.total_purgeable_bytes)
    );
    println!("Timeline vérifiée : {}", snapshot.timeline_verified);
    println!("État des baux vérifié : {}", snapshot.render_state_verified);
    for warning in &snapshot.warnings {
        println!("AVERTISSEMENT : {warning}");
    }
    println!("STATUT\tRÔLE\tTAILLE\tCHEMIN");
    for artifact in &snapshot.artifacts {
        let protected = if artifact.purgeable {
            " · purgeable"
        } else {
            ""
        };
        println!(
            "{}{}\t{}\t{}\t{}",
            artifact.status.label(),
            protected,
            artifact.creative_role.cli_value(),
            format_bytes(artifact.size_bytes),
            artifact.relative_project_path
        );
        for usage in &artifact.timeline_usages {
            println!(
                "  └ {} · {} · {}",
                usage.chronology_name,
                usage.track_name,
                format_timecode(usage.time_us)
            );
        }
    }
}

fn print_outcome(outcome: &super::ArtifactPurgeOutcome) {
    if outcome.dry_run {
        println!(
            "SIMULATION · {} · {}",
            format_bytes(outcome.bytes_freed),
            outcome.relative_path
        );
    } else {
        println!(
            "SUPPRIMÉ · {} · {}",
            format_bytes(outcome.bytes_freed),
            outcome.relative_path
        );
    }
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    let value = bytes as f64;
    if value >= KIB * KIB * KIB {
        format!("{:.2} Go", value / (KIB * KIB * KIB))
    } else if value >= KIB * KIB {
        format!("{:.1} Mo", value / (KIB * KIB))
    } else if value >= KIB {
        format!("{:.1} Kio", value / KIB)
    } else {
        format!("{bytes} o")
    }
}

fn format_timecode(time_us: i64) -> String {
    let milliseconds = (time_us.max(0) / 1_000).min(i64::MAX);
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        milliseconds / 3_600_000,
        (milliseconds / 60_000) % 60,
        (milliseconds / 1_000) % 60,
        milliseconds % 1_000
    )
}

fn help_text() -> &'static str {
    "Usage: pnpm run project:artifacts -- <list|classify|purge> --project-id <projectId> [options]\n\n  list      [--json] [--filter temp|code|orphan]\n  classify  --path <relative-path> --role a-roll|b-roll|typography|audio-narration|utility|reusable|discarded\n  purge     [--dry-run] (--target <relative-path> | --all-temp)"
}
