//! File access for registered results; never overwrite the source or a destination.
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub fn local_path(storage_ref: &str) -> Result<std::path::PathBuf, String> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .ok_or("LOCALAPPDATA est absent.")?
        .join("TrackContent")
        .join("Desktop");
    validate_path(&root, storage_ref)
}

pub fn validate_path(root: &Path, storage_ref: &str) -> Result<std::path::PathBuf, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let candidate = Path::new(storage_ref);
    if !candidate.is_absolute() {
        return Err("La référence d’artefact n’est pas un chemin absolu.".into());
    }
    let path = candidate.canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(
            "L’artefact doit être un fichier existant dans les données Desktop de Track Content."
                .into(),
        );
    }
    Ok(path)
}

fn check_hash(actual: String, expected: &str) -> Result<(), String> {
    if expected.len() != 64
        || !expected.bytes().all(|b| b.is_ascii_hexdigit())
        || !actual.eq_ignore_ascii_case(expected)
    {
        return Err("L’empreinte du fichier ne correspond pas au résultat enregistré.".into());
    }
    Ok(())
}

#[cfg(test)]
pub fn verify(path: &Path, expected: &str) -> Result<(), String> {
    verify_controlled(path, expected, || Ok(()))
}

pub fn verify_controlled(
    path: &Path,
    expected: &str,
    mut checkpoint: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        checkpoint()?;
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    check_hash(format!("{:x}", hash.finalize()), expected)
}

pub fn text(path: &Path, expected: &str) -> Result<String, String> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Le texte dépasse la limite de consultation de 4 Mio.".into());
    }
    check_hash(format!("{:x}", Sha256::digest(&bytes)), expected)?;
    String::from_utf8(bytes).map_err(|e| format!("Le résultat n’est pas un texte UTF-8 : {e}"))
}

pub fn export(source: &Path, expected: &str, destination: &Path) -> Result<(), String> {
    export_controlled(source, expected, destination, || Ok(()))
}

pub fn export_controlled(
    source: &Path,
    expected: &str,
    destination: &Path,
    mut checkpoint: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    checkpoint()?;
    if !destination.is_absolute() {
        return Err("La destination doit être un chemin absolu.".into());
    }
    let mut input = File::open(source).map_err(|e| e.to_string())?;
    // Only clean up after create_new succeeds: a collision must never delete user data.
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|e| format!("Impossible de créer la copie sans écrasement : {e}"))?;
    let result = (|| {
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            checkpoint()?;
            let count = input.read(&mut buffer).map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
            output
                .write_all(&buffer[..count])
                .map_err(|e| e.to_string())?;
        }
        check_hash(format!("{:x}", hash.finalize()), expected)?;
        checkpoint()?;
        output.sync_all().map_err(|e| e.to_string())
    })();
    drop(output);
    if let Err(reason) = &result {
        if let Err(cleanup) = std::fs::remove_file(destination) {
            return Err(format!(
                "{reason} Copie incomplète à retirer : {} ({cleanup}).",
                destination.display()
            ));
        }
    }
    result
}

pub fn image(
    storage_ref: &str,
    expected_sha256: &str,
) -> Result<(PathBuf, egui::ColorImage), String> {
    const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
    let path = local_path(storage_ref)?;
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Impossible de lire l’image Desktop : {error}"))?;
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio; ouvre le fichier depuis son dossier Desktop.".to_owned());
    }
    let file = std::fs::File::open(&path)
        .map_err(|error| format!("Impossible d’ouvrir l’image Desktop : {error}"))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_IMAGE_BYTES) as usize);
    file.take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de charger l’image Desktop : {error}"))?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio.".to_owned());
    }
    check_hash(format!("{:x}", Sha256::digest(&bytes)), expected_sha256)?;
    Ok((path, decode_image_bytes(&bytes)?))
}

pub fn decode_image_bytes(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
    const MAX_IMAGE_PIXELS: u64 = 24_000_000;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio.".to_owned());
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Type d’image impossible à détecter : {error}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("Dimensions d’image illisibles : {error}"))?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MAX_IMAGE_PIXELS {
        return Err("L’image dépasse la limite d’aperçu de 24 mégapixels.".to_owned());
    }
    let decoded = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Type d’image impossible à détecter : {error}"))?
        .decode()
        .map_err(|error| {
            format!("Format d’image non pris en charge par l’aperçu natif : {error}")
        })?;
    let rgba = decoded.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_removes_partial_export_and_preserves_existing_files() {
        let root = std::env::temp_dir().join(format!("artifact-cancel-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.bin");
        let destination = root.join("copy.bin");
        let bytes = vec![17; 200_000];
        std::fs::write(&source, &bytes).unwrap();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let mut checkpoints = 0;
        let error = export_controlled(&source, &hash, &destination, || {
            checkpoints += 1;
            if checkpoints == 3 {
                Err("cancel".into())
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(error, "cancel");
        assert!(!destination.exists());
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        std::fs::write(&destination, b"preserve").unwrap();
        assert!(export_controlled(&source, &hash, &destination, || Err("cancel".into())).is_err());
        assert_eq!(std::fs::read(&destination).unwrap(), b"preserve");
        assert_eq!(
            verify_controlled(&source, &hash, || Err("cancel".into())).unwrap_err(),
            "cancel"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn export_preserves_collisions_and_removes_only_its_own_invalid_copy() {
        let root = std::env::temp_dir().join(format!("artifact-access-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.txt");
        let dest = root.join("copy.txt");
        std::fs::write(&source, "résultat").unwrap();
        let hash = format!("{:x}", Sha256::digest("résultat".as_bytes()));
        export(&source, &hash, &dest).unwrap();
        assert_eq!(text(&dest, &hash).unwrap(), "résultat");
        assert!(export(&source, &hash, &dest).is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), "résultat".as_bytes());
        assert!(export(&source, &hash, &source).is_err());
        std::fs::remove_file(&dest).unwrap();
        assert!(export(&source, &"0".repeat(64), &dest).is_err());
        assert!(!dest.exists());
        verify(&source, &hash).unwrap();
        assert!(verify(&source, "").is_err());
        std::fs::write(&source, vec![b'x'; 4 * 1024 * 1024 + 1]).unwrap();
        assert!(text(&source, &hash).unwrap_err().contains("4 Mio"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
