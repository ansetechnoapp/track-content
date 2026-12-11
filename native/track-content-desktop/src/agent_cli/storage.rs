use crate::storage::{Database, maintenance::CompactStorageOptions};

pub(super) fn stats() -> Result<(), String> {
    let database = Database::open()?;
    super::print_json(&database.storage_stats()?)
}

pub(super) fn compact(args: &[String]) -> Result<(), String> {
    let mut options = CompactStorageOptions::default();
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--apply" => options.apply = true,
            "--vacuum" => options.vacuum = true,
            "--prune-browser-storage" => options.prune_browser_storage = true,
            "--keep-revisions" | "--keep-events" | "--keep-operations" | "--retention-days" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or_else(|| format!("{flag} exige une valeur entière."))?;
                let value = raw
                    .parse::<u64>()
                    .map_err(|_| format!("Valeur invalide pour {flag} : {raw}"))?;
                let minimum = match flag {
                    "--keep-events" => 50,
                    "--keep-operations" => 10,
                    _ => 1,
                };
                if value < minimum {
                    return Err(format!("{flag} doit être supérieur ou égal à {minimum}."));
                }
                match flag {
                    "--keep-revisions" => {
                        options.keep_revisions = usize::try_from(value)
                            .map_err(|_| format!("Valeur trop grande pour {flag} : {raw}"))?
                    }
                    "--keep-events" => {
                        options.keep_events_per_project = usize::try_from(value)
                            .map_err(|_| format!("Valeur trop grande pour {flag} : {raw}"))?
                    }
                    "--keep-operations" => {
                        options.keep_operations_per_project = usize::try_from(value)
                            .map_err(|_| format!("Valeur trop grande pour {flag} : {raw}"))?
                    }
                    _ => options.retention_days = value,
                }
            }
            _ => return Err(format!("Drapeau storage compact inconnu : {flag}")),
        }
        index += 1;
    }
    if options.vacuum && !options.apply {
        return Err("--vacuum exige --apply.".to_owned());
    }
    let mut database = Database::open()?;
    super::print_json(&database.compact_storage(options)?)
}
