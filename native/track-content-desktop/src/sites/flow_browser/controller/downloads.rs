//! Download receipts, bounded ZIP import and recovery for the dedicated browser.
use super::super::media_import;
use super::{Download, Event, Worker, valid_guid};
use serde_json::{Value, json};
use std::fs;
use std::sync::atomic::AtomicBool;

impl Worker {
    pub(super) fn event(&mut self, event: Value, stop: &AtomicBool) -> Result<(), String> {
        let params = &event["params"];
        match event["method"].as_str() {
            Some("Browser.downloadWillBegin") => {
                let project: Option<media_import::Project> = serde_json::from_value(
                    event["_trackContentProject"].clone(),
                )
                .map_err(|_| "Le début du téléchargement ne contient pas de projet vérifié.")?;
                let page = event["_trackContentPage"]
                    .as_str()
                    .map(media_import::clean_url)
                    .unwrap_or_default();
                let guid = params["guid"]
                    .as_str()
                    .filter(|guid| valid_guid(guid))
                    .ok_or("Identifiant de téléchargement Chrome invalide.")?;
                let record = Download {
                    canceled: false,
                    project,
                    name: params["suggestedFilename"]
                        .as_str()
                        .unwrap_or("Média Web")
                        .to_owned(),
                    page,
                };
                let marker = self.downloads_dir.join(format!("{guid}.json"));
                if marker.exists() {
                    // A repeated event must never overwrite its frozen target.
                    return self.recover_downloads(stop, false);
                }
                let needs_destination = record.project.is_none();
                self.downloads.insert(guid.to_owned(), record.clone());
                if let Err(receipt_error) = write_download_receipt(&marker, &record) {
                    let cancellation = self
                        .client
                        .call("Browser.cancelDownload", json!({"guid":guid}));
                    if cancellation.is_err() {
                        let _ = self.events.send(Event::DownloadRetryAvailable);
                        return Err(format!(
                            "Reçu du téléchargement impossible ({receipt_error}); annulation non confirmée, le transfert reste suivi en mémoire et sera repris."
                        ));
                    }
                    self.downloads.remove(guid);
                    return Err(format!(
                        "Reçu du téléchargement impossible ({receipt_error}); le transfert a été annulé."
                    ));
                }
                if needs_destination {
                    let _ = self.events.send(Event::DestinationNeeded);
                }
            }
            Some("Browser.downloadProgress") => {
                let guid = params["guid"]
                    .as_str()
                    .filter(|guid| valid_guid(guid))
                    .ok_or("Identifiant de téléchargement invalide.")?;
                if params["state"] == "completed" {
                    self.complete_download(guid, stop)?;
                } else if params["state"] == "canceled" {
                    let marker = self.downloads_dir.join(format!("{guid}.json"));
                    if let Some(record) = self.downloads.get_mut(guid) {
                        record.canceled = true;
                        if let Err(error) = write_download_receipt(&marker, record) {
                            let _ = self.events.send(Event::DownloadRetryAvailable);
                            return Err(format!(
                                "Annulation reçue, mais son reçu n’a pas pu être mis à jour : {error}. Le fichier temporaire est conservé."
                            ));
                        }
                    }
                    self.downloads.remove(guid);
                    if let Err(error) = fs::remove_file(self.downloads_dir.join(guid))
                        && error.kind() != std::io::ErrorKind::NotFound
                    {
                        let _ = self.events.send(Event::DownloadRetryAvailable);
                        return Err(format!(
                            "Téléchargement annulé; nettoyage du fichier temporaire à reprendre : {error}"
                        ));
                    }
                    return Err(
                        "Le téléchargement du site a été annulé; son reçu reste conservé."
                            .to_owned(),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn recover_downloads(
        &mut self,
        stop: &AtomicBool,
        explicit_destination: bool,
    ) -> Result<(), String> {
        let entries = match fs::read_dir(&self.downloads_dir) {
            Ok(entries) => entries,
            Err(error) => {
                let _ = self.events.send(Event::DownloadRetryAvailable);
                return Err(error.to_string());
            }
        };
        let mut failures = Vec::new();
        let mut newly_durable = Vec::new();
        // If the initial durable write failed but cancellation also failed,
        // keep the in-memory record recoverable and retry its receipt write.
        let in_memory = self
            .downloads
            .iter()
            .map(|(guid, record)| (guid.clone(), record.clone()))
            .collect::<Vec<_>>();
        for (guid, record) in in_memory {
            let marker = self.downloads_dir.join(format!("{guid}.json"));
            if record.canceled {
                if let Err(error) = write_download_receipt(&marker, &record) {
                    failures.push(format!(
                        "{guid}: reçu d’annulation toujours indisponible : {error}"
                    ));
                    continue;
                }
                if let Err(error) = fs::remove_file(self.downloads_dir.join(&guid))
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    failures.push(format!("{guid}: fichier annulé non nettoyé : {error}"));
                    continue;
                }
                if let Err(error) = fs::remove_file(&marker)
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    failures.push(format!("{guid}: reçu annulé non nettoyé : {error}"));
                    continue;
                }
                self.downloads.remove(&guid);
            } else if !marker.exists() {
                match write_download_receipt(&marker, &record) {
                    Ok(()) => newly_durable.push(guid),
                    Err(error) => {
                        failures.push(format!("{guid}: reçu toujours indisponible : {error}"));
                    }
                }
            }
        }
        for guid in newly_durable {
            if self.downloads_dir.join(&guid).is_file()
                && let Err(error) = self.complete_download(&guid, stop)
            {
                failures.push(format!("{guid}: {error}"));
            }
        }
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    failures.push(error.to_string());
                    continue;
                }
            };
            let path = entry.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let Some(guid) = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|guid| valid_guid(guid))
            else {
                continue;
            };
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    failures.push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 32768 {
                failures.push(format!("Reçu invalide : {}", path.display()));
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    failures.push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            let mut record: Download = match serde_json::from_slice(&bytes) {
                Ok(record) => record,
                Err(_) => {
                    failures.push(format!(
                        "Reçu de téléchargement conservé mais illisible : {}",
                        path.display()
                    ));
                    continue;
                }
            };
            if record.canceled {
                if let Err(error) = fs::remove_file(self.downloads_dir.join(guid))
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    failures.push(format!(
                        "{}: fichier annulé non nettoyé : {error}",
                        path.display()
                    ));
                    continue;
                }
                if let Err(error) = fs::remove_file(&path)
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    failures.push(format!(
                        "{}: reçu annulé non nettoyé : {error}",
                        path.display()
                    ));
                }
                continue;
            }
            // Restoring a project context never selects a destination. Only an
            // explicit project-picker action may bind an unbound receipt.
            if let Err(error) = bind_download_destination(
                &path,
                &mut record,
                self.project.as_ref(),
                explicit_destination,
            ) {
                failures.push(format!("{}: {error}", path.display()));
                continue;
            }
            self.downloads.insert(guid.to_owned(), record);
            if self.downloads_dir.join(guid).is_file() {
                if let Err(error) = self.complete_download(guid, stop) {
                    failures.push(format!("{guid}: {error}"));
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            let _ = self.events.send(Event::DownloadRetryAvailable);
            Err(format!(
                "{} téléchargement(s) conservé(s) pour reprise; premier problème : {}",
                failures.len(),
                failures[0]
            ))
        }
    }

    fn complete_download(&mut self, guid: &str, stop: &AtomicBool) -> Result<(), String> {
        let Some(record) = self.downloads.get(guid) else {
            return Ok(());
        };
        if record.canceled {
            return Ok(());
        }
        let marker = self.downloads_dir.join(format!("{guid}.json"));
        if !marker.exists() {
            if let Err(error) = write_download_receipt(&marker, record) {
                let _ = self.events.send(Event::DownloadRetryAvailable);
                return Err(format!("Reçu de téléchargement non sauvegardé : {error}"));
            }
        }
        if record.project.is_none() {
            let _ = self.events.send(Event::DestinationNeeded);
            return Ok(());
        }
        let name = record.name.clone();
        let project = record
            .project
            .clone()
            .ok_or("Choisir un projet pour ce téléchargement.")?;
        let page = record.page.clone();
        let path = self.downloads_dir.join(guid);
        let context = self.event_context();
        let _ = self.events.send(Event::Busy {
            context: context.clone(),
            busy: true,
        });
        let result = (|| {
            let mut batch = media_import::Batch::new_download(project, &page, guid)?;
            if !batch.has_receipt() {
                batch.import_download(&path, &name, stop)?;
            }
            batch.commit()
        })();
        let _ = self.events.send(Event::Busy {
            context: context.clone(),
            busy: false,
        });
        let mut report = match result {
            Ok(report) => report,
            Err(error) => {
                let _ = self.events.send(Event::DownloadRetryAvailable);
                return Err(error);
            }
        };
        if let Err(error) = fs::remove_file(path) {
            report
                .cleanup_warnings
                .push(format!("Nettoyage du téléchargement échoué : {error}"));
        }
        if let Err(error) = fs::remove_file(self.downloads_dir.join(format!("{guid}.json"))) {
            report.cleanup_warnings.push(format!(
                "Nettoyage du reçu de téléchargement échoué : {error}"
            ));
        }
        if !report.cleanup_warnings.is_empty()
            && let Err(error) = media_import::persist_report(&report)
        {
            report.cleanup_warnings.push(format!(
                "L’avertissement de nettoyage n’a pas pu être relu et archivé : {error}"
            ));
        }
        let _ = self.events.send(Event::Imported { context, report });
        self.downloads.remove(guid);
        Ok(())
    }
}

fn bind_download_destination(
    marker: &std::path::Path,
    record: &mut Download,
    project: Option<&media_import::Project>,
    explicit_destination: bool,
) -> Result<(), String> {
    if !explicit_destination || record.project.is_some() || record.canceled {
        return Ok(());
    }
    let Some(project) = project else {
        return Ok(());
    };
    let mut bound = Download {
        canceled: false,
        project: Some(project.clone()),
        name: record.name.clone(),
        page: record.page.clone(),
    };
    write_download_receipt(marker, &bound)?;
    record.project = bound.project.take();
    Ok(())
}

fn write_download_receipt(path: &std::path::Path, record: &Download) -> Result<(), String> {
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = (|| {
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| format!("Reçu du téléchargement impossible : {error}"))?;
        serde_json::to_writer(&file, record).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        media_import::replace_file(&temporary, path).map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_is_frozen_before_transfer_completion_and_cancellation_is_durable() {
        let directory =
            std::env::temp_dir().join(format!("track-download-choice-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        let marker = directory.join("pending.json");
        let mut record = Download {
            canceled: false,
            project: None,
            name: "video.mp4".into(),
            page: "https://example.test/".into(),
        };
        write_download_receipt(&marker, &record).unwrap();
        let first = media_import::Project {
            project_id: "first".into(),
            title: "Premier".into(),
            revision: None,
            draft_id: None,
        };
        let second = media_import::Project {
            project_id: "second".into(),
            title: "Second".into(),
            revision: None,
            draft_id: None,
        };
        bind_download_destination(&marker, &mut record, Some(&first), false).unwrap();
        let restored: Download = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
        assert!(
            restored.project.is_none(),
            "restaurer un projet ne choisit pas la destination"
        );
        bind_download_destination(&marker, &mut record, Some(&first), true).unwrap();
        bind_download_destination(&marker, &mut record, Some(&second), true).unwrap();
        let saved: Download = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
        assert_eq!(saved.project.unwrap().project_id, "first");
        assert!(
            !directory.join("pending").exists(),
            "le choix est durable avant la fin du transfert"
        );
        record.canceled = true;
        write_download_receipt(&marker, &record).unwrap();
        let canceled: Download = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
        assert!(canceled.canceled);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn download_receipts_are_atomic_and_keep_the_previous_destination_until_replaced() {
        let directory =
            std::env::temp_dir().join(format!("track-download-receipt-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        let marker = directory.join("download.json");
        let record = Download {
            canceled: false,
            project: None,
            name: "image.png".into(),
            page: "https://example.test/".into(),
        };
        // An interrupted temporary write is never read as a final receipt.
        let interrupted = directory.join("interrupted.tmp");
        fs::write(&interrupted, b"{\"project\":").unwrap();
        assert!(!marker.exists());
        write_download_receipt(&marker, &record).unwrap();
        let saved: Download = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
        assert!(saved.project.is_none());
        let bound = Download {
            project: Some(media_import::Project {
                project_id: "chosen-project".into(),
                title: "Choisi".into(),
                revision: None,
                draft_id: None,
            }),
            ..record
        };
        write_download_receipt(&marker, &bound).unwrap();
        let saved: Download = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
        assert_eq!(saved.project.unwrap().project_id, "chosen-project");
        fs::remove_dir_all(directory).unwrap();
    }
}
