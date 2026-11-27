use std::io::{Cursor, Read};

use super::{TemplateManifest, egui};
use crate::editing_studio::TemplateReferenceLink;
use crate::editing_studio::template_catalog_db::local_board_path_for_sha256;
use crate::editing_studio::template_reference::{
    TemplateReference, TemplateReferenceIntendedUse, TemplateReferenceRightsStatus, load_reference,
};
use sha2::Digest;

type Preview = Result<egui::TextureHandle, String>;

pub(super) fn show(ui: &mut egui::Ui, manifest: &TemplateManifest) {
    egui::CollapsingHeader::new("Référence visuelle")
        .id_salt(&manifest.id)
        .default_open(manifest.board_focus.is_some() || manifest.reference.is_some())
        .show(ui, |ui| {
            show_source_reference(ui, manifest);
            if let Some(hash) = manifest.board_sha256.as_deref() {
                match preview(ui.ctx(), hash) {
                    Ok(texture) => show_board(ui, manifest, &texture),
                    Err(message) => {
                        ui.label(message);
                    }
                }
            }
            ui.add_space(6.0);
        });
}

fn show_source_reference(ui: &mut egui::Ui, manifest: &TemplateManifest) {
    ui.colored_label(super::ACCENT(), "VIDÉO SOURCE");
    let Some(link) = manifest.reference.as_ref() else {
        ui.weak("Aucune fiche de provenance reliée.");
        return;
    };
    match cached_reference(ui.ctx(), link) {
        Ok(Some(reference)) => {
            let identity = [reference.creator.as_deref(), reference.platform.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if identity.is_empty() {
                ui.weak("Créateur et plateforme non renseignés.");
            } else {
                ui.label(identity.join(" · "));
            }
            ui.label(format!("Durée · {}", timecode(reference.duration_us)));
            if let (Some(hash), Some(bytes)) = (
                reference.source_video_sha256.as_deref(),
                reference.source_video_bytes,
            ) {
                ui.label(format!(
                    "MP4 analysé · {bytes} octets · SHA-256 {}",
                    short_hash(hash)
                ));
            }
            match reference.rights_status {
                TemplateReferenceRightsStatus::Unverified => {
                    ui.weak("Droits non vérifiés · référence visuelle uniquement.");
                }
                TemplateReferenceRightsStatus::Licensed => {
                    ui.weak("Droits enregistrés comme sous licence.");
                }
                TemplateReferenceRightsStatus::PermissionGranted => {
                    ui.weak("Autorisation enregistrée.");
                }
                TemplateReferenceRightsStatus::PublicDomain => {
                    ui.weak("Source enregistrée comme appartenant au domaine public.");
                }
                TemplateReferenceRightsStatus::Restricted => {
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(69, 26, 32))
                        .inner_margin(8.0)
                        .corner_radius(4.0)
                        .show(ui, |ui| {
                            ui.colored_label(
                                egui::Color32::from_rgb(254, 202, 202),
                                "Source restreinte — ne pas copier de médias ni de marque",
                            );
                        });
                }
            }
            if reference.intended_use == TemplateReferenceIntendedUse::VisualAnalysisOnly {
                let mut has_link = false;
                ui.horizontal_wrapped(|ui| {
                    if let Some(url) = reference.discovery_page_url.as_deref() {
                        source_link(ui, "Fiche de découverte", url);
                        has_link = true;
                    }
                    if let Some(url) = reference.original_post_url.as_deref() {
                        source_link(ui, "Publication originale", url);
                        has_link = true;
                    }
                    if let Some(url) = reference.source_video_url.as_deref() {
                        source_link(ui, "Vidéo source", url);
                        has_link = true;
                    }
                });
                if reference.source_video_url.is_none() {
                    ui.weak("Le MP4 analysé n’est pas hébergé avec le template.");
                }
                if !has_link && reference.source_video_sha256.is_none() {
                    ui.weak("Aucun lien de source ni empreinte de fichier n’est enregistré.");
                }
            }
        }
        Ok(None) => {
            ui.weak(format!(
                "Fiche source manquante · {} v{}",
                link.id, link.version
            ));
        }
        Err(error) => {
            ui.weak(error);
        }
    }
    let fonts = manifest.declared_fonts();
    if !fonts.is_empty() {
        ui.weak(format!(
            "Polices déclarées : {} · droits et disponibilité à vérifier.",
            fonts.join(", ")
        ));
    }
    ui.add_space(4.0);
}

fn source_link(ui: &mut egui::Ui, label: &str, url: &str) {
    let Ok(parsed) = url::Url::parse(url) else {
        return;
    };
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return;
    }
    ui.menu_button(label, |ui| {
        if ui.button("Ouvrir").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url.to_owned()));
            ui.close();
        }
        if ui.button("Copier le lien").clicked() {
            ui.ctx().copy_text(url.to_owned());
            ui.close();
        }
    });
}

fn cached_reference(
    ctx: &egui::Context,
    link: &TemplateReferenceLink,
) -> Result<Option<TemplateReference>, String> {
    let cache_id = egui::Id::new("studio-template-source-reference")
        .with(link.id.as_str())
        .with(link.version);
    if let Some(cached) =
        ctx.data(|data| data.get_temp::<Result<Option<TemplateReference>, String>>(cache_id))
    {
        return cached;
    }
    let result = load_reference(link);
    ctx.data_mut(|data| data.insert_temp(cache_id, result.clone()));
    result
}

fn show_board(ui: &mut egui::Ui, manifest: &TemplateManifest, texture: &egui::TextureHandle) {
    ui.colored_label(super::TEXT_MUTED(), "PÊLE-MÊLE DE LA SOURCE");
    let columns = manifest
        .board_focus
        .map(|focus| u16::from(focus.columns).max(1));
    let rows = manifest
        .board_focus
        .map(|focus| u16::from(focus.rows).max(1));
    let index = manifest.board_focus.map(|focus| u16::from(focus.index));
    let focus_cell = columns
        .zip(rows)
        .zip(index)
        .and_then(|((columns, rows), index)| {
            (index < columns.saturating_mul(rows)).then_some((columns, rows, index))
        });
    let full_uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    let full_size = texture.size_vec2();

    let draw_full = |ui: &mut egui::Ui| {
        ui.add(board_image(
            texture,
            full_size,
            full_uv,
            ui.available_width().min(148.0),
        ));
    };
    let draw_focus = |ui: &mut egui::Ui| {
        if let (Some(focus), Some((columns, rows, index))) = (manifest.board_focus, focus_cell) {
            let source_time = focus
                .timecode_us
                .map(timecode)
                .unwrap_or_else(|| "Timecode non renseigné".to_owned());
            ui.label("Vignette sélectionnée");
            ui.label(format!(
                "{} sur {} · {}",
                index + 1,
                columns * rows,
                source_time
            ));
        }
    };
    let draw_storage = |ui: &mut egui::Ui| {
        if let Some(hash) = manifest.board_sha256.as_deref() {
            ui.label("SHA-256");
            ui.monospace(short_hash(hash));
            let size = local_board_path_for_sha256(hash)
                .and_then(|path| std::fs::metadata(path).ok())
                .map(|metadata| metadata.len());
            let hosts = manifest
                .board_urls
                .iter()
                .filter_map(|url| {
                    let parsed = url::Url::parse(url).ok()?;
                    (parsed.scheme() == "https")
                        .then(|| parsed.host_str().map(str::to_owned))
                        .flatten()
                })
                .collect::<Vec<_>>();
            let host_label = if hosts.is_empty() {
                "Planche locale".to_owned()
            } else {
                hosts.join(", ")
            };
            let size_label = size
                .map(|bytes| format!("{bytes} octets"))
                .unwrap_or_else(|| "taille locale indisponible".to_owned());
            ui.label(format!("{size_label} · {host_label}"));
        }
        if manifest.board_urls.is_empty() {
            ui.weak("Aucun lien de stockage en ligne enregistré.");
        } else {
            ui.horizontal_wrapped(|ui| {
                for url in &manifest.board_urls {
                    let Ok(parsed) = url::Url::parse(url) else {
                        continue;
                    };
                    if parsed.scheme() != "https" || parsed.host_str().is_none() {
                        continue;
                    }
                    if ui.button("Ouvrir la planche").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                    }
                    if ui.button("Copier le lien").clicked() {
                        ui.ctx().copy_text(url.clone());
                    }
                }
            });
        }
    };
    let draw_details = |ui: &mut egui::Ui| {
        ui.set_max_width(270.0);
        if focus_cell.is_some() {
            draw_focus(ui);
        }
        ui.add_space(6.0);
        draw_storage(ui);
    };

    ui.horizontal_top(|ui| {
        draw_full(ui);
        draw_focus_thumbnail(ui, texture, full_size, focus_cell);
    });
    ui.vertical(|ui| draw_details(ui));
}

fn draw_focus_thumbnail(
    ui: &mut egui::Ui,
    texture: &egui::TextureHandle,
    full_size: egui::Vec2,
    focus_cell: Option<(u16, u16, u16)>,
) {
    let Some((columns, rows, index)) = focus_cell else {
        return;
    };
    let cell = egui::vec2(1.0 / f32::from(columns), 1.0 / f32::from(rows));
    let start = egui::pos2(
        f32::from(index % columns) * cell.x,
        f32::from(index / columns) * cell.y,
    );
    let uv = egui::Rect::from_min_size(start, cell);
    ui.add(board_image(
        texture,
        full_size * cell,
        uv,
        ui.available_width().min(84.0),
    ));
}

fn short_hash(hash: &str) -> String {
    if hash.len() > 16 && hash.is_ascii() {
        format!("{}…{}", &hash[..8], &hash[hash.len() - 8..])
    } else {
        hash.to_owned()
    }
}

fn timecode(time_us: i64) -> String {
    let total_ms = time_us.max(0) / 1_000;
    format!(
        "{:02}:{:02}.{:03}",
        total_ms / 60_000,
        total_ms / 1_000 % 60,
        total_ms % 1_000
    )
}

fn board_image(
    texture: &egui::TextureHandle,
    pixels: egui::Vec2,
    uv: egui::Rect,
    max_width: f32,
) -> egui::Image<'static> {
    let scale = (max_width.max(1.0) / pixels.x).min(325.0 / pixels.y);
    let size = pixels * scale;
    egui::Image::new((texture.id(), size))
        .fit_to_exact_size(size)
        .uv(uv)
}

fn preview(ctx: &egui::Context, hash: &str) -> Preview {
    let id = egui::Id::new("studio-template-reference-preview");
    if let Some((_, cached)) = ctx
        .data(|data| data.get_temp::<(String, Preview)>(id))
        .filter(|(cached_hash, _)| cached_hash == hash)
    {
        return cached;
    }
    let texture = load_preview(ctx, hash);
    ctx.data_mut(|data| data.insert_temp(id, (hash.to_owned(), texture.clone())));
    texture
}

fn load_preview(ctx: &egui::Context, hash: &str) -> Preview {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("L’empreinte du pêle-mêle est invalide.".into());
    }
    let path = local_board_path_for_sha256(hash).ok_or("Pêle-mêle local indisponible.")?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("Impossible de lire le pêle-mêle. {error}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Pêle-mêle trop volumineux pour l’aperçu.".into());
    }
    let actual_hash = format!("{:x}", sha2::Sha256::digest(&bytes));
    if !actual_hash.eq_ignore_ascii_case(hash) {
        return Err("Le pêle-mêle local ne correspond pas à son empreinte.".into());
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::WebP);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let pixels = reader
        .decode()
        .map_err(|error| format!("Pêle-mêle illisible. {error}"))?
        .thumbnail(1280, 1280)
        .to_rgba8();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        pixels.as_raw(),
    );
    Ok(ctx.load_texture(
        "studio-template-reference",
        image,
        egui::TextureOptions::LINEAR,
    ))
}
