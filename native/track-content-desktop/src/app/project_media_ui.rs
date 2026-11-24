//! Read-only project media gallery projected from existing artifacts and media assets.

use super::app_state::{ProjectMediaGalleryData, ProjectMediaGalleryEntry};
use super::{ArtifactRecord, Database, OperationRecord, TrackContentApp, egui};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Read,
    path::PathBuf,
    process::Command,
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};

const GALLERY_FILE_LIMIT: u64 = 1024 * 1024 * 1024;
const GALLERY_PREVIEW_LIMIT: u64 = 32 * 1024 * 1024;
const GALLERY_PREVIEW_PIXELS: u64 = 24_000_000;

fn read_gallery_preview_limited(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if metadata.len() > GALLERY_PREVIEW_LIMIT {
        return Err("L’image dépasse la limite d’aperçu de 32 Mio.".to_owned());
    }
    let mut reader = File::open(path)
        .map_err(|error| error.to_string())?
        .take(GALLERY_PREVIEW_LIMIT.saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len().min(GALLERY_PREVIEW_LIMIT) as usize);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > GALLERY_PREVIEW_LIMIT {
        return Err("L’image dépasse la limite d’aperçu de 32 Mio.".to_owned());
    }
    Ok(bytes)
}

enum GalleryAction {
    Preview(PathBuf),
    Open(PathBuf),
    ShowFolder(PathBuf),
    Copy(String),
    Operation(String),
}

pub(super) struct GalleryActionResponse {
    project_id: String,
    operation_id: Option<String>,
    target: PathBuf,
    label: &'static str,
    result: Result<(), String>,
}

fn gallery_request_context_changed(
    current_project: &str,
    current_operation: Option<&str>,
    requested_project: &str,
    requested_operation: Option<&str>,
) -> bool {
    current_project != requested_project || current_operation != requested_operation
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GalleryLoadRequest {
    generation: u64,
    project_id: String,
    operation_id: Option<String>,
}

fn next_gallery_generation(previous: u64) -> Option<u64> {
    previous.checked_add(1)
}

fn defer_gallery_load_if_active(
    worker_active: bool,
    pending_request: &mut Option<GalleryLoadRequest>,
    requested: GalleryLoadRequest,
) -> bool {
    if worker_active {
        *pending_request = Some(requested);
        true
    } else {
        false
    }
}

fn gallery_request_is_current(
    request: &GalleryLoadRequest,
    current_generation: u64,
    pending: Option<&GalleryLoadRequest>,
    current_project: &str,
    current_operation: Option<&str>,
) -> bool {
    request.generation == current_generation
        && pending.is_none()
        && !gallery_request_context_changed(
            current_project,
            current_operation,
            &request.project_id,
            request.operation_id.as_deref(),
        )
}

fn gallery_reply_is_current(
    reply: &GalleryLoadRequest,
    active: Option<&GalleryLoadRequest>,
    pending: Option<&GalleryLoadRequest>,
    current_generation: u64,
    current_project: &str,
    current_operation: Option<&str>,
) -> bool {
    active == Some(reply)
        && gallery_request_is_current(
            reply,
            current_generation,
            pending,
            current_project,
            current_operation,
        )
}

impl TrackContentApp {
    pub(super) fn open_project_media_gallery(
        &mut self,
        project_id: &str,
        operation_id: Option<String>,
    ) {
        let context_changed = gallery_request_context_changed(
            &self.project_catalog.gallery_project_id,
            self.project_catalog.gallery_operation_id.as_deref(),
            project_id,
            operation_id.as_deref(),
        );
        self.project_catalog.gallery_project_id = project_id.to_owned();
        self.project_catalog.gallery_operation_id = operation_id;
        if context_changed {
            self.project_catalog.gallery_entries.clear();
            self.project_catalog.gallery_operations.clear();
            self.project_catalog.gallery_textures.clear();
            self.project_catalog.gallery_error = None;
            self.project_catalog.gallery_action_error = None;
            self.project_catalog.gallery_details_entry = None;
        }
        if context_changed
            || (self.project_catalog.gallery_entries.is_empty()
                && self.project_catalog.gallery_rx.is_none()
                && self.project_catalog.gallery_error.is_none())
        {
            self.start_project_media_gallery_load(project_id.to_owned());
        }
    }

    fn start_project_media_gallery_load(&mut self, project_id: String) {
        let Some(generation) = next_gallery_generation(self.project_catalog.gallery_generation)
        else {
            self.project_catalog.gallery_active_request = None;
            self.project_catalog.gallery_pending_request = None;
            self.project_catalog.gallery_error = Some(
                "Le compteur de requêtes de la galerie a atteint sa limite. Redémarre l’application pour continuer."
                    .to_owned(),
            );
            return;
        };
        self.project_catalog.gallery_generation = generation;
        let request = GalleryLoadRequest {
            generation,
            project_id,
            operation_id: self.project_catalog.gallery_operation_id.clone(),
        };
        if defer_gallery_load_if_active(
            self.project_catalog.gallery_rx.is_some(),
            &mut self.project_catalog.gallery_pending_request,
            request.clone(),
        ) {
            return;
        }
        self.project_catalog.gallery_pending_request = None;
        self.launch_project_media_gallery_load(request);
    }

    fn launch_project_media_gallery_load(&mut self, request: GalleryLoadRequest) {
        if request.project_id.trim().is_empty() {
            if gallery_request_is_current(
                &request,
                self.project_catalog.gallery_generation,
                self.project_catalog.gallery_pending_request.as_ref(),
                &self.project_catalog.gallery_project_id,
                self.project_catalog.gallery_operation_id.as_deref(),
            ) {
                self.project_catalog.gallery_error =
                    Some("Choisis un projet pour ouvrir ses médias.".to_owned());
            }
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.project_catalog.gallery_active_request = Some(request.clone());
        self.project_catalog.gallery_rx = Some(receiver);
        self.project_catalog.gallery_error = None;
        let project_id = request.project_id.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("project-media-gallery".to_owned())
            .spawn(move || {
                let _ = sender.send(load_project_media_gallery(&project_id));
            })
        {
            self.project_catalog.gallery_rx = None;
            let request_is_current = gallery_reply_is_current(
                &request,
                self.project_catalog.gallery_active_request.as_ref(),
                self.project_catalog.gallery_pending_request.as_ref(),
                self.project_catalog.gallery_generation,
                &self.project_catalog.gallery_project_id,
                self.project_catalog.gallery_operation_id.as_deref(),
            );
            self.project_catalog.gallery_active_request = None;
            if request_is_current {
                self.project_catalog.gallery_error = Some(format!(
                    "Le worker de la galerie n’a pas pu démarrer : {error}"
                ));
            }
        }
    }

    pub(super) fn poll_project_media_gallery(&mut self, ctx: &egui::Context) {
        self.poll_project_media_gallery_action(ctx);
        let Some(receiver) = self.project_catalog.gallery_rx.take() else {
            return;
        };
        let active_request = self.project_catalog.gallery_active_request.clone();
        let pending_request = self.project_catalog.gallery_pending_request.clone();
        let reply_is_current = active_request.as_ref().is_some_and(|request| {
            gallery_reply_is_current(
                request,
                active_request.as_ref(),
                pending_request.as_ref(),
                self.project_catalog.gallery_generation,
                &self.project_catalog.gallery_project_id,
                self.project_catalog.gallery_operation_id.as_deref(),
            )
        });
        match receiver.try_recv() {
            Ok(Ok(data)) => {
                if reply_is_current {
                    self.project_catalog.gallery_entries = data.entries;
                    self.project_catalog.gallery_operations = data.operations;
                    self.project_catalog.gallery_textures.clear();
                    self.project_catalog.gallery_error = None;
                }
            }
            Ok(Err(error)) => {
                if reply_is_current {
                    self.project_catalog.gallery_error = Some(error);
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                self.project_catalog.gallery_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                if reply_is_current {
                    self.project_catalog.gallery_error = Some(
                        "Le worker de la galerie s’est arrêté avant d’avoir fourni son résultat."
                            .to_owned(),
                    );
                }
            }
        }
        self.project_catalog.gallery_active_request = None;
        if let Some(request) = self.project_catalog.gallery_pending_request.take() {
            self.launch_project_media_gallery_load(request);
        }
    }

    fn poll_project_media_gallery_action(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.project_catalog.gallery_action_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(response) => {
                if !gallery_request_context_changed(
                    &self.project_catalog.gallery_project_id,
                    self.project_catalog.gallery_operation_id.as_deref(),
                    &response.project_id,
                    response.operation_id.as_deref(),
                ) {
                    if let Err(error) = response.result {
                        self.project_catalog.gallery_action_error = Some(format!(
                            "{} · {} : {error}. Tu peux réessayer depuis la carte du média.",
                            response.label,
                            response.target.display()
                        ));
                    } else {
                        self.project_catalog.gallery_action_error = None;
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                self.project_catalog.gallery_action_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                if !self.project_catalog.gallery_project_id.is_empty() {
                    self.project_catalog.gallery_action_error = Some(
                        "Le lancement du média s’est arrêté sans résultat. Tu peux réessayer depuis la carte du média."
                            .to_owned(),
                    );
                }
            }
        }
    }

    fn start_project_media_gallery_action(&mut self, action: GalleryAction, ctx: &egui::Context) {
        let (target, label, open_in_explorer) = match action {
            GalleryAction::Open(path) => (path, "Ouverture du média", true),
            GalleryAction::ShowFolder(path) => (path, "Affichage du dossier", false),
            _ => return,
        };
        if self.project_catalog.gallery_action_rx.is_some() {
            return;
        }

        let project_id = self.project_catalog.gallery_project_id.clone();
        let operation_id = self.project_catalog.gallery_operation_id.clone();
        let response_target = target.clone();
        let response_label = label;
        self.project_catalog.gallery_action_error = None;
        match super::media_viewer_ui::spawn_ui_worker(
            ctx.clone(),
            "project-media-explorer",
            move || {
                let result = std::panic::catch_unwind(|| {
                    if open_in_explorer {
                        Command::new("explorer.exe")
                            .arg(&target)
                            .spawn()
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    } else {
                        Command::new("explorer.exe")
                            .arg("/select,")
                            .arg(&target)
                            .spawn()
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    }
                })
                .unwrap_or_else(|_| Err("Le lancement dans l’explorateur a échoué.".to_owned()));
                GalleryActionResponse {
                    project_id,
                    operation_id,
                    target: response_target,
                    label: response_label,
                    result,
                }
            },
        ) {
            Ok(receiver) => self.project_catalog.gallery_action_rx = Some(receiver),
            Err(error) => {
                self.project_catalog.gallery_action_error = Some(format!(
                    "{label} : {error}. Tu peux réessayer depuis la carte du média."
                ));
            }
        }
    }

    pub(super) fn project_media_gallery_ui(&mut self, ctx: &egui::Context) {
        if self.project_catalog.gallery_project_id.is_empty() {
            return;
        }

        let content_rect = ctx.content_rect();
        let max_size = egui::vec2(
            (content_rect.width() - 32.0).max(280.0),
            (content_rect.height() - 32.0).max(220.0),
        );
        egui::Area::new(egui::Id::new("project-media-gallery-scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(content_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(content_rect.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(150),
                );
            });

        let mut gallery_open = true;
        egui::Window::new("Galerie des médias")
            .id(egui::Id::new("project-media-gallery-global"))
            .order(egui::Order::Foreground)
            .open(&mut gallery_open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size(egui::vec2(960.0, 720.0).min(max_size))
            .max_size(max_size)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("project-media-gallery-global-scroll")
                    .max_height((max_size.y - 56.0).max(120.0))
                    .show(ui, |ui| self.project_media_gallery_panel_ui(ui));
            });
        if !gallery_open {
            self.project_catalog.gallery_project_id.clear();
            self.project_catalog.gallery_operation_id = None;
            self.project_catalog.gallery_pending_request = None;
            self.project_catalog.gallery_action_error = None;
        }
    }

    fn project_media_gallery_panel_ui(&mut self, ui: &mut egui::Ui) {
        let project_id = self.project_catalog.gallery_project_id.clone();
        if project_id.is_empty() {
            return;
        }
        self.poll_project_media_gallery(ui.ctx());
        let title = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| project.title.clone())
            .or_else(|| {
                self.project_catalog
                    .registry_projects
                    .iter()
                    .find(|project| project.project_id == project_id)
                    .map(|project| project.title.clone())
            })
            .unwrap_or_else(|| "Projet conservé".to_owned());

        ui.add_space(10.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.heading("Médias du projet");
                    ui.label(egui::RichText::new(&title).strong());
                    ui.monospace(format!("projectId : {project_id}"));
                });
                if ui
                    .add_enabled(
                        self.project_catalog.gallery_rx.is_none(),
                        egui::Button::new("Actualiser la galerie"),
                    )
                    .clicked()
                {
                    self.start_project_media_gallery_load(project_id.clone());
                }
                if ui.button("Fermer la galerie").clicked() {
                    self.project_catalog.gallery_project_id.clear();
                    self.project_catalog.gallery_operation_id = None;
                    self.project_catalog.gallery_pending_request = None;
                    self.project_catalog.gallery_action_error = None;
                }
            });
            if let Some(operation_id) = &self.project_catalog.gallery_operation_id {
                ui.label(format!("Import sélectionné · {operation_id}"));
                if ui.small_button("Voir tous les médias du projet").clicked() {
                    self.project_catalog.gallery_operation_id = None;
                    self.project_catalog.gallery_action_error = None;
                    if self.project_catalog.gallery_rx.is_some() {
                        self.start_project_media_gallery_load(project_id.clone());
                    }
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.project_catalog.gallery_search)
                        .hint_text("Filtrer par nom, fichier ou projectId…")
                        .desired_width(300.0),
                );
                egui::ComboBox::from_id_salt("project-gallery-type")
                    .selected_text(&self.project_catalog.gallery_type_filter)
                    .show_ui(ui, |ui| {
                        for choice in ["Tout", "image", "video", "audio"] {
                            ui.selectable_value(
                                &mut self.project_catalog.gallery_type_filter,
                                choice.to_owned(),
                                choice,
                            );
                        }
                    });
                egui::ComboBox::from_id_salt("project-gallery-source")
                    .selected_text(&self.project_catalog.gallery_source_filter)
                    .show_ui(ui, |ui| {
                        for choice in ["Tout", "Flow", "Téléchargement", "Source externe", "Autre"]
                        {
                            ui.selectable_value(
                                &mut self.project_catalog.gallery_source_filter,
                                choice.to_owned(),
                                choice,
                            );
                        }
                    });
            });

            if self.project_catalog.gallery_active_request.is_some()
                && self.project_catalog.gallery_rx.is_some()
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Lecture du projet et vérification des fichiers dans un worker…");
                });
            }
            if let Some(error) = &self.project_catalog.gallery_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if self.project_catalog.gallery_action_rx.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Ouverture du média dans l’explorateur…");
                });
            }
            if let Some(error) = &self.project_catalog.gallery_action_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(operation_id) = &self.project_catalog.gallery_operation_id
                && let Some(operation) = self
                    .project_catalog
                    .gallery_operations
                    .iter()
                    .find(|operation| &operation.operation_id == operation_id)
            {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Opération · {}", operation.status));
                    ui.label(super::format_timestamp(operation.created_at_ms));
                    ui.monospace(&operation.operation_id);
                    if let Some(error) = &operation.error {
                        ui.colored_label(crate::ui_theme::warning(ui), error);
                    }
                });
            }
        });

        // Create each GPU texture once from pixels decoded in the bounded worker.
        for entry in &self.project_catalog.gallery_entries {
            if self
                .project_catalog
                .gallery_textures
                .contains_key(&entry.id)
            {
                continue;
            }
            if let Some(image) = &entry.thumbnail {
                let texture = ui.ctx().load_texture(
                    format!("project-media-{}", entry.id),
                    image.clone(),
                    egui::TextureOptions::LINEAR,
                );
                self.project_catalog
                    .gallery_textures
                    .insert(entry.id.clone(), texture);
            }
        }

        let operation_filter = self.project_catalog.gallery_operation_id.clone();
        let query = self.project_catalog.gallery_search.to_lowercase();
        let type_filter = self.project_catalog.gallery_type_filter.clone();
        let source_filter = self.project_catalog.gallery_source_filter.clone();
        let visible = self
            .project_catalog
            .gallery_entries
            .iter()
            .filter(|entry| {
                if !operation_filter
                    .as_ref()
                    .is_none_or(|operation_id| entry.operation_ids.contains(operation_id))
                {
                    return false;
                }
                if type_filter != "Tout" && !entry.kind.eq_ignore_ascii_case(&type_filter) {
                    return false;
                }
                if source_filter != "Tout"
                    && !match source_filter.as_str() {
                        "Flow" => entry.source.starts_with("Flow"),
                        "Téléchargement" => entry.source.starts_with("Téléchargement"),
                        "Source externe" => entry.external,
                        _ => {
                            !entry.external
                                && !entry.source.starts_with("Flow")
                                && !entry.source.starts_with("Téléchargement")
                        }
                    }
                {
                    return false;
                }
                let haystack = format!(
                    "{} {} {} {} {}",
                    entry.name, entry.path, entry.kind, entry.source, entry.id
                )
                .to_lowercase();
                query.is_empty() || haystack.contains(&query)
            })
            .collect::<Vec<_>>();
        ui.label(format!(
            "{} média(s) affiché(s) · {} dans le projet · références locales et externes regroupées sans déplacer les fichiers",
            visible.len(), self.project_catalog.gallery_entries.len()
        ));
        if visible.is_empty() && self.project_catalog.gallery_rx.is_none() {
            ui.label("Aucun média ne correspond aux filtres de ce projet.");
        }

        let mut actions = Vec::new();
        // The project context inspector overlays the right side of this screen.
        // Bound the gallery to the visible workspace instead of the wider egui
        // allocation underneath that inspector.
        let gallery_width = ui
            .available_width()
            .min((ui.clip_rect().width() - 24.0).max(180.0))
            .max(180.0);
        let columns = if gallery_width >= 560.0 { 2 } else { 1 };
        let card_width = if columns == 2 {
            (gallery_width - 12.0) / 2.0
        } else {
            gallery_width
        };
        let mut row_index = 0;
        while row_index < visible.len() {
            ui.horizontal_top(|ui| {
                for entry in visible.iter().skip(row_index).take(columns) {
                    ui.allocate_ui_with_layout(
                        egui::vec2(card_width, 1.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            Self::project_media_card(
                                ui,
                                entry,
                                &self.project_catalog.gallery_textures,
                                &mut actions,
                                card_width,
                                self.project_catalog.gallery_action_rx.is_none(),
                            )
                        },
                    );
                }
            });
            row_index += columns;
        }

        for action in actions {
            match action {
                GalleryAction::Preview(path) => {
                    self.show_project_media_in_viewer(path, ui.ctx());
                }
                GalleryAction::Open(path) => {
                    self.start_project_media_gallery_action(GalleryAction::Open(path), ui.ctx());
                }
                GalleryAction::ShowFolder(path) => {
                    self.start_project_media_gallery_action(
                        GalleryAction::ShowFolder(path),
                        ui.ctx(),
                    );
                }
                GalleryAction::Copy(path) => ui.ctx().copy_text(path),
                GalleryAction::Operation(operation_id) => {
                    self.project_catalog.gallery_operation_id = Some(operation_id);
                    self.project_catalog.gallery_action_error = None;
                    if self.project_catalog.gallery_rx.is_some() {
                        self.start_project_media_gallery_load(
                            self.project_catalog.gallery_project_id.clone(),
                        );
                    }
                }
            }
        }
    }

    fn project_media_card(
        ui: &mut egui::Ui,
        entry: &ProjectMediaGalleryEntry,
        textures: &std::collections::BTreeMap<String, egui::TextureHandle>,
        actions: &mut Vec<GalleryAction>,
        card_width: f32,
        external_action_enabled: bool,
    ) {
        ui.set_max_width(card_width);
        ui.set_width(card_width);
        ui.push_id(entry.id.as_str(), |ui| {
            crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_width(180.0);
            ui.set_max_width(600.0);
            if let Some(texture) = textures.get(&entry.id) {
                ui.add(
                    egui::Image::new((texture.id(), texture.size_vec2()))
                        .max_width((card_width - 34.0).max(140.0))
                        .max_height(190.0),
                );
            } else if entry.kind == "image" && entry.preview_supported == Some(false) {
                ui.label("L’aperçu de cette image n’est pas pris en charge; le fichier reste accessible.");
            } else {
                ui.add_space(28.0);
                ui.label(format!("{} · {}", entry.kind, entry.mime_type));
                ui.add_space(28.0);
            }
            ui.strong(&entry.name);
            ui.label(format!(
                "{} · {}",
                entry.mime_type,
                entry
                    .bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "taille indisponible".to_owned())
            ));
            if let Some((width, height)) = entry.dimensions {
                ui.small(format!("{width} × {height}"));
            }
            let date = (entry.created_at_ms > 0)
                .then(|| super::format_timestamp(entry.created_at_ms))
                .unwrap_or_else(|| "date indisponible".to_owned());
            ui.small(format!("{date} · {}", entry.source));
            let (status, verification_date) = if entry.external {
                ("Source externe · copie locale non vérifiée", None)
            } else if entry.verified {
                (
                    "Fichier présent · SHA-256 vérifiée",
                    Some(super::format_timestamp(entry.verification_time_ms)),
                )
            } else if entry.present {
                ("Fichier présent · empreinte non confirmée", None)
            } else {
                ("Fichier absent ou illisible", None)
            };
            ui.colored_label(
                if entry.verified {
                    crate::ui_theme::success(ui)
                } else if entry.present || entry.external {
                    crate::ui_theme::warning(ui)
                } else {
                    crate::ui_theme::error(ui)
                },
                status,
            );
            if let Some(verification_date) = verification_date {
                ui.small(format!("Vérifié le {verification_date}"));
            }
            if let Some(error) = &entry.verification_error {
                ui.add(egui::Label::new(error).wrap());
            }
            ui.horizontal(|ui| {
                if !entry.external && entry.present {
                    if ui.button("Aperçu").clicked() {
                        actions.push(GalleryAction::Preview(PathBuf::from(&entry.path)));
                    }
                    if ui
                        .add_enabled(external_action_enabled, egui::Button::new("Ouvrir"))
                        .clicked()
                    {
                        actions.push(GalleryAction::Open(PathBuf::from(&entry.path)));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if !entry.external
                    && entry.present
                    && ui
                        .add_enabled(
                            external_action_enabled,
                            egui::Button::new("Afficher le dossier"),
                        )
                        .clicked()
                {
                    actions.push(GalleryAction::ShowFolder(PathBuf::from(&entry.path)));
                }
                if ui.button("Copier le chemin").clicked() {
                    actions.push(GalleryAction::Copy(entry.path.clone()));
                }
            });
            if entry.sha256.is_some() || !entry.operation_ids.is_empty() {
                ui.collapsing("Détails du fichier", |ui| {
                    ui.monospace(&entry.path);
                    if let Some(sha256) = &entry.sha256 {
                    ui.monospace(format!("SHA-256 · {sha256}"));
                    }
                    if let Some(asset_id) = &entry.asset_id {
                        ui.monospace(format!("Asset · {asset_id}"));
                    }
                    for operation_id in &entry.operation_ids {
                        ui.monospace(format!("Opération · {operation_id}"));
                    }
                    if let Some(error) = &entry.verification_error {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                });
            }
            if !entry.operation_ids.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Import");
                    for operation_id in &entry.operation_ids {
                        if ui.small_button("Voir l’opération").clicked() {
                            actions.push(GalleryAction::Operation(operation_id.clone()));
                        }
                    }
                });
            }
            });
        });
    }
}

fn load_project_media_gallery(project_id: &str) -> Result<ProjectMediaGalleryData, String> {
    let database = Database::open()?;
    let operations = database
        .list_operations(project_id)?
        .into_iter()
        .filter(|operation| operation.project_id == project_id)
        .collect::<Vec<_>>();
    let artifacts = database
        .list_artifacts(project_id)?
        .into_iter()
        .filter(|artifact| artifact.project_id == project_id)
        .collect::<Vec<_>>();
    let assets = database.list_project_media_assets(project_id)?;
    let mut entries = Vec::<ProjectMediaGalleryEntry>::new();
    let mut by_path = HashMap::<String, usize>::new();
    let desktop_root = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .map(|path| path.join("TrackContent").join("Desktop"));
    let mut verification_budget = 2 * 1024 * 1024 * 1024_u64;

    for artifact in artifacts {
        let mut entry =
            verify_gallery_artifact(project_id, &artifact, &operations, &mut verification_budget);
        if let Ok(path) = crate::artifact_access::local_path(&artifact.storage_ref) {
            let key = path.to_string_lossy().to_lowercase();
            if let Some(index) = by_path.get(&key).copied() {
                let existing = &mut entries[index];
                existing.artifacts.push(artifact.clone());
                merge_operation_ids(existing, &entry.operation_ids);
                continue;
            }
            entry.path = path.to_string_lossy().into_owned();
            by_path.insert(key, entries.len());
        }
        entries.push(entry);
    }

    for (asset_id, name, kind, storage_ref) in assets {
        let external_path = PathBuf::from(&storage_ref);
        let in_desktop = desktop_root
            .as_ref()
            .is_some_and(|root| external_path.starts_with(root));
        if in_desktop && let Ok(path) = crate::artifact_access::local_path(&storage_ref) {
            let key = path.to_string_lossy().to_lowercase();
            if let Some(index) = by_path.get(&key).copied() {
                entries[index].asset_id = Some(asset_id);
                continue;
            }
        }
        let (present, path, error) = if in_desktop {
            match fs::symlink_metadata(&external_path) {
                Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => (
                    true,
                    storage_ref.clone(),
                    Some(
                        "La référence du catalogue ne contient pas d’empreinte à vérifier."
                            .to_owned(),
                    ),
                ),
                Ok(_) => (
                    false,
                    storage_ref.clone(),
                    Some("La référence ne désigne pas un fichier ordinaire.".to_owned()),
                ),
                Err(error) => (
                    false,
                    storage_ref.clone(),
                    Some(format!("Fichier de catalogue absent : {error}")),
                ),
            }
        } else {
            (false, storage_ref.clone(), None)
        };
        entries.push(ProjectMediaGalleryEntry {
            id: asset_id.clone(),
            artifacts: Vec::new(),
            asset_id: Some(asset_id),
            name,
            kind,
            mime_type: "référence de catalogue".to_owned(),
            path,
            sha256: None,
            source: if present {
                "Média de projet local".to_owned()
            } else {
                "Source externe".to_owned()
            },
            created_at_ms: 0,
            verification_time_ms: 0,
            bytes: None,
            dimensions: None,
            present,
            verified: false,
            preview_supported: None,
            verification_error: error,
            operation_ids: Vec::new(),
            external: !present,
            thumbnail: None,
        });
    }
    entries.sort_by(|left, right| {
        right
            .created_at_ms
            .cmp(&left.created_at_ms)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(ProjectMediaGalleryData {
        entries,
        operations,
    })
}

fn verify_gallery_artifact(
    project_id: &str,
    artifact: &ArtifactRecord,
    operations: &[OperationRecord],
    budget: &mut u64,
) -> ProjectMediaGalleryEntry {
    let mut entry = ProjectMediaGalleryEntry {
        id: artifact.artifact_id.clone(),
        artifacts: vec![artifact.clone()],
        asset_id: None,
        name: artifact.name.clone(),
        kind: artifact.kind.clone(),
        mime_type: artifact.mime_type.clone(),
        path: artifact.storage_ref.clone(),
        sha256: Some(artifact.sha256.clone()),
        source: match artifact.metadata["quality"].as_str() {
            Some("displayed_source") => "Flow · source affichée".to_owned(),
            Some("site_download") => "Téléchargement du site".to_owned(),
            _ => format!("Artefact · {}", artifact.tool_id),
        },
        created_at_ms: artifact.created_at_ms,
        verification_time_ms: 0,
        bytes: None,
        dimensions: None,
        present: false,
        verified: false,
        preview_supported: None,
        verification_error: None,
        operation_ids: operations
            .iter()
            .filter(|operation| operation_contains(operation, &artifact.artifact_id))
            .map(|operation| operation.operation_id.clone())
            .collect(),
        external: false,
        thumbnail: None,
    };
    if artifact.project_id != project_id {
        entry.verification_error = Some("L’artefact appartient à un autre projectId.".to_owned());
        return entry;
    }
    let path = match crate::artifact_access::local_path(&artifact.storage_ref) {
        Ok(path) => path,
        Err(error) => {
            entry.verification_error =
                Some(format!("Fichier absent ou hors stockage Desktop : {error}"));
            return entry;
        }
    };
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => metadata,
        Ok(_) => {
            entry.verification_error =
                Some("La référence ne désigne pas un fichier ordinaire.".to_owned());
            return entry;
        }
        Err(error) => {
            entry.verification_error = Some(format!("Fichier absent ou illisible : {error}"));
            return entry;
        }
    };
    entry.present = true;
    entry.bytes = Some(metadata.len());
    entry.path = path.to_string_lossy().into_owned();
    if artifact.metadata["bytes"]
        .as_u64()
        .is_some_and(|expected| expected != metadata.len())
    {
        entry.verification_error =
            Some("La taille du fichier ne correspond pas aux métadonnées enregistrées.".to_owned());
        return entry;
    }
    if metadata.len() > GALLERY_FILE_LIMIT {
        entry.verification_error =
            Some("Vérification SHA-256 suspendue : fichier supérieur à 1 Gio.".to_owned());
        return entry;
    }
    if metadata.len() > *budget {
        entry.verification_error = Some(
            "Vérification SHA-256 différée : plafond de lecture de la galerie atteint.".to_owned(),
        );
        return entry;
    }
    *budget = budget.saturating_sub(metadata.len());
    let mut file = match File::open(&path) {
        Ok(file) => file,
        Err(error) => {
            entry.verification_error = Some(format!("Ouverture du fichier échouée : {error}"));
            return entry;
        }
    };
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 256 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => digest.update(&buffer[..count]),
            Err(error) => {
                entry.verification_error =
                    Some(format!("Lecture du fichier interrompue : {error}"));
                return entry;
            }
        }
    }
    entry.verified = format!("{:x}", digest.finalize()).eq_ignore_ascii_case(&artifact.sha256);
    if !entry.verified {
        entry.verification_error = Some(
            "Empreinte SHA-256 incorrecte; le fichier n’est pas annoncé comme vérifié.".to_owned(),
        );
        return entry;
    }
    entry.verification_time_ms = current_timestamp_ms();
    if artifact.kind.eq_ignore_ascii_case("image") {
        match image::ImageReader::open(&path)
            .and_then(|reader| reader.into_dimensions().map_err(std::io::Error::other))
        {
            Ok(dimensions) => {
                entry.dimensions = Some(dimensions);
                let pixels = u64::from(dimensions.0).saturating_mul(u64::from(dimensions.1));
                if pixels <= GALLERY_PREVIEW_PIXELS && metadata.len() <= GALLERY_PREVIEW_LIMIT {
                    match read_gallery_preview_limited(&path).and_then(|bytes| {
                        image::load_from_memory(&bytes).map_err(|error| error.to_string())
                    }) {
                        Ok(decoded) => {
                            let preview = decoded.thumbnail(560, 280).to_rgba8();
                            entry.thumbnail = Some(egui::ColorImage::from_rgba_unmultiplied(
                                [preview.width() as usize, preview.height() as usize],
                                preview.as_raw(),
                            ));
                            entry.preview_supported = Some(true);
                        }
                        Err(error) => {
                            entry.preview_supported = Some(false);
                            entry.verification_error = Some(format!(
                                "Fichier vérifié; aperçu non pris en charge : {error}"
                            ));
                        }
                    }
                } else {
                    entry.preview_supported = Some(false);
                    entry.verification_error = Some("Fichier vérifié; aperçu suspendu par les limites de taille ou de résolution.".to_owned());
                }
            }
            Err(error) => {
                entry.preview_supported = Some(false);
                entry.verification_error = Some(format!(
                    "Fichier vérifié; en-tête image non décodable : {error}"
                ));
            }
        }
    }
    entry
}

fn current_timestamp_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn operation_contains(operation: &OperationRecord, artifact_id: &str) -> bool {
    operation.outputs["artifacts"]
        .as_array()
        .is_some_and(|artifacts| {
            artifacts.iter().any(|entry| {
                entry.as_str() == Some(artifact_id)
                    || entry["artifact"]["artifact_id"].as_str() == Some(artifact_id)
            })
        })
}

fn merge_operation_ids(entry: &mut ProjectMediaGalleryEntry, ids: &[String]) {
    for id in ids {
        if !entry.operation_ids.contains(id) {
            entry.operation_ids.push(id.clone());
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} octets", bytes)
    } else {
        format!("{:.1} Mio", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GalleryLoadRequest, defer_gallery_load_if_active, gallery_reply_is_current,
        gallery_request_context_changed, next_gallery_generation,
    };

    fn request(
        generation: u64,
        project_id: &str,
        operation_id: Option<&str>,
    ) -> GalleryLoadRequest {
        GalleryLoadRequest {
            generation,
            project_id: project_id.to_owned(),
            operation_id: operation_id.map(str::to_owned),
        }
    }

    #[test]
    fn overlapping_gallery_requests_keep_only_the_latest_project_queued() {
        let mut pending = Some(request(7, "project-before", None));
        let latest = request(8, "project-latest", Some("operation-latest"));
        assert!(defer_gallery_load_if_active(
            true,
            &mut pending,
            latest.clone()
        ));
        assert_eq!(pending, Some(latest.clone()));
        assert!(!defer_gallery_load_if_active(
            false,
            &mut pending,
            request(9, "project-now", None)
        ));
        assert_eq!(pending, Some(latest));
    }

    #[test]
    fn gallery_reload_tracks_project_and_import_context() {
        assert!(!gallery_request_context_changed(
            "project-a",
            Some("operation-1"),
            "project-a",
            Some("operation-1")
        ));
        assert!(gallery_request_context_changed(
            "project-a",
            Some("operation-1"),
            "project-a",
            Some("operation-2")
        ));
        assert!(gallery_request_context_changed(
            "project-a",
            None,
            "project-b",
            None
        ));
    }

    #[test]
    fn gallery_generation_rejects_the_first_a_reply_after_a_to_b_to_a() {
        let first_a = request(41, "project-a", Some("import-a"));
        let mut pending = None;
        assert!(defer_gallery_load_if_active(
            true,
            &mut pending,
            request(42, "project-b", Some("import-b"))
        ));
        assert!(defer_gallery_load_if_active(
            true,
            &mut pending,
            request(43, "project-a", Some("import-a"))
        ));
        let latest_a = pending.clone().unwrap();

        assert!(!gallery_reply_is_current(
            &first_a,
            Some(&first_a),
            Some(&latest_a),
            latest_a.generation,
            "project-a",
            Some("import-a")
        ));
        assert!(gallery_reply_is_current(
            &latest_a,
            Some(&latest_a),
            None,
            latest_a.generation,
            "project-a",
            Some("import-a")
        ));
    }

    #[test]
    fn gallery_reply_requires_exact_project_and_import_context() {
        let request = request(12, "project-a", Some("import-a"));
        assert!(!gallery_reply_is_current(
            &request,
            Some(&request),
            None,
            request.generation + 1,
            "project-a",
            Some("import-a")
        ));
        assert!(!gallery_reply_is_current(
            &request,
            Some(&request),
            None,
            request.generation,
            "project-a",
            Some("import-b")
        ));
        assert!(!gallery_reply_is_current(
            &request,
            Some(&request),
            None,
            request.generation,
            "project-b",
            Some("import-a")
        ));
        assert!(!gallery_reply_is_current(
            &request,
            None,
            None,
            request.generation,
            "project-a",
            Some("import-a")
        ));
    }

    #[test]
    fn gallery_generation_increment_is_checked_and_monotonic() {
        assert_eq!(next_gallery_generation(0), Some(1));
        assert_eq!(next_gallery_generation(41), Some(42));
        assert_eq!(next_gallery_generation(u64::MAX), None);
    }
}
