#[cfg(test)]
use crate::storage::ArtifactRecord;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;

struct Resource {
    id: &'static str,
    name: &'static str,
    mime: &'static str,
    source: ResourceSource,
}

#[derive(Clone, Copy)]
enum ResourceSource {
    Video(&'static str),
    Embedded(&'static [u8]),
}

const RESOURCES: &[Resource] = &[
    Resource {
        id: "mp4",
        name: "hyperframes-lab.mp4",
        mime: "video/mp4",
        source: ResourceSource::Video("hyperframes-lab.mp4"),
    },
    Resource {
        id: "webm",
        name: "hyperframes-lab.webm",
        mime: "video/webm",
        source: ResourceSource::Video("hyperframes-lab.webm"),
    },
    Resource {
        id: "captions",
        name: "hyperframes-lab.vtt",
        mime: "text/vtt",
        source: ResourceSource::Embedded(include_bytes!(
            "../../../public/demos/hyperframes-lab.vtt"
        )),
    },
];

fn resource_bytes(resource: &Resource) -> Result<Vec<u8>, String> {
    match resource.source {
        ResourceSource::Video(name) => crate::demo_media::read_video(name),
        ResourceSource::Embedded(bytes) => Ok(bytes.to_vec()),
    }
}

fn resource(id: &str) -> Result<&'static Resource, String> {
    RESOURCES
        .iter()
        .find(|resource| resource.id == id)
        .ok_or_else(|| "Ressource HyperFrames inconnue : mp4, webm ou captions attendu.".to_owned())
}

pub fn catalog() -> Value {
    json!({"schema_version":1,"format":"track-content-hyperframes-reference-resources-v1",
        "resources":RESOURCES.iter().map(|resource| {
            match resource_bytes(resource) {
                Ok(bytes) => json!({"id":resource.id,"name":resource.name,"mime_type":resource.mime,
                    "available":true,"size_bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(&bytes)),"error":null}),
                Err(error) => json!({"id":resource.id,"name":resource.name,"mime_type":resource.mime,
                    "available":false,"size_bytes":null,"sha256":null,"error":error}),
            }
        }).collect::<Vec<_>>()})
}

pub fn export(id: &str, root: &Path) -> Result<Value, String> {
    if !root.is_absolute() {
        return Err("Le dossier de destination doit être absolu.".into());
    }
    let resource = resource(id)?;
    let bytes = resource_bytes(resource)?;
    let output = write_immutable(root, resource.name, &bytes)?;
    Ok(
        json!({"schema_version":1,"format":"track-content-hyperframes-reference-export-v1","resource_id":resource.id,
        "path":output,"mime_type":resource.mime,"size_bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(&bytes))}),
    )
}

#[cfg(test)]
pub fn preview(project_id: &str, desktop: &Path) -> Result<ArtifactRecord, String> {
    let exported = export("mp4", &desktop.join("reference-resources/hyperframes"))?;
    Ok(ArtifactRecord {
        artifact_id: "hyperframes-reference-mp4".into(),
        project_id: project_id.to_owned(),
        tool_id: "hyperframes-reference".into(),
        kind: "video".into(),
        name: "HyperFrames · aperçu de référence".into(),
        mime_type: "video/mp4".into(),
        storage_ref: exported["path"]
            .as_str()
            .ok_or("Chemin exporté absent.")?
            .to_owned(),
        sha256: exported["sha256"]
            .as_str()
            .ok_or("Empreinte exportée absente.")?
            .to_owned(),
        prompt: None,
        metadata: json!({"duration":10,"width":1080,"height":1920,"reference_resource":true}),
        created_at_ms: 0,
        updated_at_ms: 0,
    })
}


pub(crate) fn write_immutable(
    root: &Path,
    filename: &str,
    contents: &[u8],
) -> Result<String, String> {
    std::fs::create_dir_all(root)
        .map_err(|error| format!("Impossible de créer le dossier d’export : {error}"))?;
    let preferred = root.join(filename);
    if write_new_or_match(&preferred, contents)? {
        return Ok(preferred.display().to_string());
    }

    let hash = format!("{:x}", Sha256::digest(contents));
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("resource");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    let versioned = root.join(format!("{stem}-{hash}{extension}"));
    if write_new_or_match(&versioned, contents)? {
        return Ok(versioned.display().to_string());
    }
    Err(format!(
        "Le fichier versionné existe déjà avec un contenu différent : {}",
        versioned.display()
    ))
}

fn write_new_or_match(path: &Path, contents: &[u8]) -> Result<bool, String> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => {
            if let Err(error) = file.write_all(contents).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = std::fs::remove_file(path);
                return Err(format!(
                    "Impossible d’écrire l’export {} : {error}",
                    path.display()
                ));
            }
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing = std::fs::read(path).map_err(|read_error| {
                format!(
                    "Impossible de vérifier l’export existant {} : {read_error}",
                    path.display()
                )
            })?;
            Ok(existing == contents)
        }
        Err(error) => Err(format!(
            "Impossible de créer l’export {} : {error}",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_complete_and_exports_preserve_user_files_and_reuse_verified_bytes() {
        let root = std::env::temp_dir().join(format!(
            "track-hyperframes-reference-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let preferred = root.join("hyperframes-lab.mp4");
        std::fs::write(&preferred, b"existing user file").unwrap();
        let expected_bytes = match resource_bytes(&RESOURCES[0]) {
            Ok(bytes) => bytes,
            Err(_) => {
                let entry = catalog()["resources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|entry| entry["id"] == "mp4")
                    .cloned()
                    .unwrap();
                assert_eq!(entry["available"], false);
                assert!(entry["error"].as_str().is_some());
                assert!(export("mp4", &root).is_err());
                assert!(preview("fixture-project", &root).is_err());
                assert_eq!(std::fs::read(&preferred).unwrap(), b"existing user file");
                assert!(
                    resource_bytes(resource("captions").unwrap())
                        .unwrap()
                        .starts_with(b"WEBVTT")
                );
                std::fs::remove_dir_all(root).unwrap();
                return;
            }
        };
        let first = export("mp4", &root).unwrap();
        let second = export("mp4", &root).unwrap();
        assert_eq!(first, second);
        assert_ne!(Path::new(first["path"].as_str().unwrap()), preferred);
        assert_eq!(std::fs::read(&preferred).unwrap(), b"existing user file");
        assert_eq!(
            std::fs::read(first["path"].as_str().unwrap()).unwrap(),
            expected_bytes
        );
        assert_eq!(catalog()["resources"].as_array().unwrap().len(), 3);
        assert!(export("shell", &root).is_err());
        assert!(export("mp4", Path::new("relative")).is_err());
        assert!(
            resource_bytes(resource("captions").unwrap())
                .unwrap()
                .starts_with(b"WEBVTT")
        );
        let preview = preview("fixture-project", &root).unwrap();
        assert_eq!(preview.project_id, "fixture-project");
        assert_eq!(preview.tool_id, "hyperframes-reference");
        assert_eq!(preview.mime_type, "video/mp4");
        assert_eq!(std::fs::read(&preview.storage_ref).unwrap(), expected_bytes);
        std::fs::remove_dir_all(root).unwrap();
    }
}
