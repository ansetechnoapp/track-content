//! Download receipts, bounded ZIP import and recovery for the dedicated browser.
use super::super::media_import;
use super::{Download, Event, Worker, valid_guid};
use serde_json::Value;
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
                let Some(project) = project else {
                    return Ok(());
                };
                let guid = params["guid"]
                    .as_str()
                    .filter(|guid| valid_guid(guid))
                    .ok_or("Identifiant de téléchargement Chrome invalide.")?;
                let record = Download {
                    project,
                    name: params["suggestedFilename"]
                        .as_str()
                        .unwrap_or("Média Web")
                        .to_owned(),
                    page: media_import::clean_url(&self.page),
                };
                let marker = self.downloads_dir.join(format!("{guid}.json"));
                let file = fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(marker)
                    .map_err(|error| format!("Reçu du téléchargement impossible : {error}"))?;
                serde_json::to_writer(&file, &record).map_err(|error| error.to_string())?;
                file.sync_all().map_err(|error| error.to_string())?;
                self.downloads.insert(guid.to_owned(), record);
            }
            Some("Browser.downloadProgress") => {
                let guid = params["guid"]
                    .as_str()
                    .filter(|guid| valid_guid(guid))
                    .ok_or("Identifiant de téléchargement invalide.")?;
                if params["state"] == "completed" {
                    self.complete_download(guid, stop)?;
                } else if params["state"] == "canceled" {
                    self.downloads.remove(guid);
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

    pub(super) fn recover_downloads(&mut self, stop: &AtomicBool) -> Result<(), String> {
        let entries = fs::read_dir(&self.downloads_dir).map_err(|error| error.to_string())?;
        for entry in entries.take(1000) {
            let entry = entry.map_err(|error| error.to_string())?;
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
            let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 32768 {
                continue;
            }
            let record: Download =
                serde_json::from_slice(&fs::read(&path).map_err(|error| error.to_string())?)
                    .map_err(|_| "Reçu de téléchargement conservé mais illisible.")?;
            self.downloads.insert(guid.to_owned(), record);
            if self.downloads_dir.join(guid).is_file() {
                self.complete_download(guid, stop)?;
            }
        }
        Ok(())
    }

    fn complete_download(&mut self, guid: &str, stop: &AtomicBool) -> Result<(), String> {
        let Some(record) = self.downloads.get(guid) else {
            return Ok(());
        };
        let mut batch =
            media_import::Batch::new_download(record.project.clone(), &record.page, guid)?;
        let path = self.downloads_dir.join(guid);
        let context = self.event_context();
        let _ = self.events.send(Event::Busy {
            context: context.clone(),
            busy: true,
        });
        let result = (|| {
            if !batch.has_receipt() {
                batch.import_download(&path, &record.name, stop)?;
            }
            batch.commit()
        })();
        let _ = self.events.send(Event::Busy {
            context: context.clone(),
            busy: false,
        });
        let mut report = result?;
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
