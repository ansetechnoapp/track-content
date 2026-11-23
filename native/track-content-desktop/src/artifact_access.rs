//! File access for registered results; never overwrite the source or a destination.
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_PREVIEW_BYTES: u64 = 20 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 24_000_000;
const MAX_SVG_PREVIEW_WIDTH: usize = 600;
const MAX_SVG_PREVIEW_HEIGHT: usize = 520;

fn ensure_preview_bytes_within_limit(size: u64) -> Result<(), String> {
    if size > MAX_PREVIEW_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio; ouvre le fichier depuis son dossier Desktop.".to_owned());
    }
    Ok(())
}

pub fn local_path(storage_ref: &str) -> Result<std::path::PathBuf, String> {
    let root = crate::desktop_data::local_root_os()
        .map(std::path::PathBuf::from)
        .ok_or("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).")?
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
    let path = local_path(storage_ref)?;
    let image = decode_registered_image(&path, expected_sha256)?;
    Ok((path, image))
}

fn decode_registered_image(path: &Path, expected_sha256: &str) -> Result<egui::ColorImage, String> {
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Impossible de lire l’image Desktop : {error}"))?;
    ensure_preview_bytes_within_limit(metadata.len())?;
    let file = std::fs::File::open(&path)
        .map_err(|error| format!("Impossible d’ouvrir l’image Desktop : {error}"))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_PREVIEW_BYTES) as usize);
    file.take(MAX_PREVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de charger l’image Desktop : {error}"))?;
    ensure_preview_bytes_within_limit(bytes.len() as u64)?;
    check_hash(format!("{:x}", Sha256::digest(&bytes)), expected_sha256)?;
    let image = if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
    {
        decode_svg_bytes(&bytes)?
    } else {
        decode_image_bytes(&bytes)?
    };
    Ok(image)
}

pub fn decode_image_bytes(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    ensure_preview_bytes_within_limit(bytes.len() as u64)?;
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

pub fn decode_svg_bytes(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    ensure_preview_bytes_within_limit(bytes.len() as u64)?;
    let options = svg_preview_options();
    let image = egui_extras::image::load_svg_bytes_with_size(
        bytes,
        egui::SizeHint::Size {
            width: MAX_SVG_PREVIEW_WIDTH as u32,
            height: MAX_SVG_PREVIEW_HEIGHT as u32,
            maintain_aspect_ratio: true,
        },
        &options,
    )
    .map_err(|error| format!("SVG invalide ou impossible à prévisualiser : {error:?}"))?;
    let [width, height] = image.size;
    if width == 0 || height == 0 || width > MAX_SVG_PREVIEW_WIDTH || height > MAX_SVG_PREVIEW_HEIGHT
    {
        return Err("Les dimensions de l’aperçu SVG dépassent la limite de 600×520 pixels.".into());
    }
    Ok(image)
}

fn svg_preview_options() -> resvg::usvg::Options<'static> {
    let mut options = resvg::usvg::Options::default();
    // A Desktop artifact is not allowed to make the SVG renderer read arbitrary
    // local files. Keep embedded data URLs, but never resolve an href as a path.
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestTempDir(PathBuf);

    impl TestTempDir {
        fn new(prefix: &str) -> Self {
            let path = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn svg_preview_preserves_aspect_ratio_and_stays_within_bounds() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="600" viewBox="0 0 1200 600"><rect width="1200" height="600" fill="#3b82f6"/></svg>"##;
        let preview = decode_svg_bytes(svg).unwrap();
        let [width, height] = preview.size;
        assert!(width > 0 && height > 0);
        assert!(width <= MAX_SVG_PREVIEW_WIDTH);
        assert!(height <= MAX_SVG_PREVIEW_HEIGHT);
        assert!((width as f64 / height as f64 - 2.0).abs() < 0.01);
    }

    #[test]
    fn svg_preview_rejects_malformed_markup() {
        assert!(decode_svg_bytes(b"<svg><path").is_err());
    }

    #[test]
    fn svg_preview_options_reject_external_file_references() {
        let options = svg_preview_options();
        assert!(
            (options.image_href_resolver.resolve_string)(r"C:\Windows\win.ini", &options).is_none()
        );
    }

    #[test]
    fn svg_preview_does_not_read_external_image_files() {
        let temp = TestTempDir::new("track-content-svg-preview");
        let desktop_root = temp.path().join("desktop");
        std::fs::create_dir(&desktop_root).unwrap();
        let external_image = temp.path().join("private.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]))
            .save(&external_image)
            .unwrap();
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><image href="{}" width="4" height="4"/></svg>"#,
            external_image.display()
        );
        let artifact = desktop_root.join("preview.svg");
        std::fs::write(&artifact, svg.as_bytes()).unwrap();
        let validated = validate_path(&desktop_root, artifact.to_str().unwrap()).unwrap();
        let sha256 = format!("{:x}", Sha256::digest(svg.as_bytes()));
        let preview = decode_registered_image(&validated, &sha256).unwrap();
        assert!(preview.pixels.iter().all(|pixel| pixel.a() == 0));
    }

    #[test]
    fn preview_byte_limit_accepts_boundary_and_rejects_larger_inputs() {
        assert!(ensure_preview_bytes_within_limit(MAX_PREVIEW_BYTES).is_ok());
        assert!(
            ensure_preview_bytes_within_limit(MAX_PREVIEW_BYTES + 1)
                .unwrap_err()
                .contains("20 Mio")
        );
        assert!(decode_svg_bytes(&vec![b' '; MAX_PREVIEW_BYTES as usize + 1]).is_err());
    }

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
