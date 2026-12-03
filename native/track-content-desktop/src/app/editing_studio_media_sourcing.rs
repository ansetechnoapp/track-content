//! Sourcing de médias distants dans l'onglet MÉDIAS du Studio : la recherche API
//! Sites (Pixabay / Pexels) s'appelle depuis le montage, l'original est téléchargé
//! dans le hub projet par la file Sites déjà en place, puis posé à la tête de lecture.
//!
//! Le module n'ouvre ni ne pilote aucune tâche lui-même : `crate::sites` est lancé
//! par `Workspace::poll` à chaque frame depuis `app.rs`, y compris sur l'écran Studio.
//! Ici on soumet des requêtes et on relit leur statut, à un rythme borné pour ne pas
//! ouvrir la base SQLite à chaque frame.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::editing_studio_theme::*;
use super::egui;
use crate::editing_studio::CompositionEditorState;
use crate::sites::{self, SiteRequest};
use serde_json::{Value, json};

#[path = "editing_studio_media_sourcing/thumbnails.rs"]
mod thumbnails;

/// Relance d'un statut de tâche au plus toutes les 500 ms : chaque lecture ouvre la
/// base Sites, ce cadencement évite que vingt résultats en téléchargement coûtent
/// vingt requêtes par frame.
const POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct SourcedMedia {
    pub(super) media_id: String,
    pub(super) title: String,
    pub(super) tags: Option<String>,
    pub(super) mime_type: String,
    pub(super) duration_seconds: Option<u64>,
    pub(super) width: Option<u64>,
    pub(super) height: Option<u64>,
    pub(super) creator: Option<String>,
    pub(super) thumbnail_url: Option<String>,
    pub(super) source_url: Option<String>,
    /// Identifiant de la requête `media.download` quand l'original est en file.
    pub(super) download_request_id: Option<String>,
    pub(super) download_status: String,
    /// Chemin local hub projet renvoyé par la tâche téléchargée terminée.
    pub(super) local_path: Option<String>,
    /// « Insérer » a été pressé avant la fin du téléchargement : le média rejoindra
    /// la timeline dès que le fichier sera vérifié, sans second clic.
    pub(super) insert_when_ready: bool,
    pub(super) inserted: bool,
    pub(super) message: Option<String>,
}

#[derive(Default)]
pub(super) struct MediaSourcingState {
    /// Le projet dont proviennent les résultats affichés : les fichiers téléchargés
    /// vivent dans le hub de ce projet, un changement de projet doit donc tout vider.
    pub(super) project_id: String,
    pub(super) provider: String,
    /// `photos` ou `videos`, tels que l'API Sites les attend.
    pub(super) media_type: String,
    pub(super) query: String,
    pub(super) search_request_id: Option<String>,
    pub(super) search_status: String,
    /// Message de la tâche Sites en cours, affiché tel quel : le Studio ne réinterprète
    /// pas l'avancement d'une requête qu'il ne pilote pas.
    pub(super) search_message: String,
    pub(super) items: Vec<SourcedMedia>,
    pub(super) notice: Option<String>,
    pub(super) error: Option<String>,
    last_poll: Option<Instant>,
    /// La clé API vit dans le Gestionnaire Windows : on ne la relit pas à chaque frame.
    key_checked_for: Option<String>,
    key_saved: bool,
    thumbnails: thumbnails::ThumbnailLoader,
}

impl MediaSourcingState {
    /// Vide l'état quand le Studio change de projet : les chemins déjà téléchargés
    /// appartiennent au hub de l'autre projet et n'ont rien à faire dans ce montage.
    fn bind_project(&mut self, project_id: &str) {
        if self.project_id != project_id {
            *self = MediaSourcingState::default();
        }
        self.project_id = project_id.to_owned();
    }

    fn ensure_defaults(&mut self) {
        if self.provider.is_empty() {
            self.provider = "pixabay".to_owned();
        }
        if self.media_type.is_empty() {
            self.media_type = "videos".to_owned();
        }
    }

    fn clear_results(&mut self) {
        self.search_request_id = None;
        self.search_status.clear();
        self.search_message.clear();
        self.items.clear();
        self.error = None;
        self.notice = None;
        self.thumbnails.reset();
    }

    /// Le résultat d'une recherche appartient à la requête qui l'a réellement servi :
    /// `submit_request` peut renvoyer un job caché plus ancien, c'est celui-là qu'il
    /// faut relire, pas l'identifiant généré ici.
    fn adopt_search(&mut self, request_id: &str) {
        self.search_request_id = Some(request_id.to_owned());
        self.search_status = "queued".to_owned();
        self.search_message = "En attente du logiciel de bureau.".to_owned();
        self.items.clear();
        self.error = None;
        self.notice = None;
        self.thumbnails.reset();
    }

    fn is_search_terminal(&self) -> bool {
        matches!(
            self.search_status.as_str(),
            "completed" | "failed" | "cancelled" | "interrupted"
        )
    }
}

/// Vue dédiée à l'onglet « Banques libres » (pleine hauteur, grille 2 colonnes).
#[allow(dead_code)]
pub(super) fn media_sourcing_tab_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    project_id: &str,
    state: &mut MediaSourcingState,
) {
    media_sourcing_ui_inner(ui, ctx, editor, project_id, state, true);
}

/// Point d'entrée historique (conservé pour compatibilité).
#[allow(dead_code)]
pub(super) fn media_sourcing_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    project_id: &str,
    state: &mut MediaSourcingState,
) {
    media_sourcing_ui_inner(ui, ctx, editor, project_id, state, false);
}

fn format_stock_duration(seconds: u64) -> String {
    let mins = seconds / 60;
    let secs = seconds % 60;
    format!("{mins:02}:{secs:02}")
}

fn media_sourcing_ui_inner(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    project_id: &str,
    state: &mut MediaSourcingState,
    full_tab_mode: bool,
) {
    state.bind_project(project_id);
    state.ensure_defaults();
    state.thumbnails.poll(ctx);
    let poll_due = state
        .last_poll
        .is_none_or(|at| at.elapsed() >= POLL_INTERVAL);
    if poll_due {
        state.last_poll = Some(Instant::now());
        poll_state(state);
    }

    if !full_tab_mode {
        ui.separator();
        ui.label(
            egui::RichText::new("SOURCING MÉDIA · BANQUES LIBRES")
                .small()
                .strong()
                .color(TEXT_MUTED()),
        );
    }

    let mut search_requested = false;
    let previous_provider = state.provider.clone();
    let previous_media_type = state.media_type.clone();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.provider, "pixabay".to_owned(), "Pixabay");
        ui.selectable_value(&mut state.provider, "pexels".to_owned(), "Pexels");
        ui.add_space(8.0);
        ui.selectable_value(&mut state.media_type, "videos".to_owned(), "B-roll");
        ui.selectable_value(&mut state.media_type, "photos".to_owned(), "Images");
    });
    if previous_provider != state.provider || previous_media_type != state.media_type {
        // Une liste de résultats appartient au fournisseur et au type qui l'ont servie :
        // la garder sous un autre onglet afficherait une provenance ou un type faux.
        state.clear_results();
    }
    if state.key_checked_for.as_deref() != Some(state.provider.as_str()) {
        state.key_checked_for = Some(state.provider.clone());
        state.key_saved = sites::api_key_saved(&state.provider).unwrap_or(false);
    }
    if !state.key_saved {
        ui.small(
            "Aucune clé API pour ce fournisseur — ajoute-la dans la vue Sites pour lancer une recherche.",
        );
    }

    ui.horizontal(|ui| {
        let field_width = (ui.available_width() - 92.0).max(120.0);
        let query_response = ui.add(
            egui::TextEdit::singleline(&mut state.query)
                .hint_text("mots-clés du plan")
                .desired_width(field_width),
        );
        let search_enabled = state.key_saved
            && !state.query.trim().is_empty()
            && !project_id.trim().is_empty()
            && (state.search_request_id.is_none() || state.is_search_terminal());
        let enter_submitted = search_enabled
            && query_response.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if enter_submitted
            || ui
                .add_enabled(search_enabled, egui::Button::new("Rechercher"))
                .on_disabled_hover_text(if !state.key_saved {
                    "Clé API absente pour ce fournisseur."
                } else if !state.is_search_terminal() && state.search_request_id.is_some() {
                    "Recherche déjà en cours."
                } else {
                    "Saisis au moins un mot-clé."
                })
                .clicked()
        {
            search_requested = true;
        }
    });
    if search_requested {
        submit_search(state, project_id);
    }

    if state.search_request_id.is_some() && !state.is_search_terminal() {
        ui.small(format!(
            "Recherche Sites : {}",
            if state.search_message.trim().is_empty() {
                state.search_status.as_str()
            } else {
                state.search_message.as_str()
            }
        ));
        ctx.request_repaint_after(POLL_INTERVAL);
    }
    if let Some(error) = &state.error {
        ui.colored_label(crate::ui_theme::error(ui), error);
    }
    if let Some(notice) = &state.notice {
        ui.colored_label(crate::ui_theme::accent(ui), notice);
    }
    if !state.items.is_empty() {
        ui.small(format!(
            "{} résultat(s) — téléchargé dans le hub projet avant insertion.",
            state.items.len()
        ));
        ui.add_space(4.0);
    } else if full_tab_mode && state.search_request_id.is_none() && state.error.is_none() {
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Tape des mots-clés pour chercher sur Pixabay ou Pexels.")
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
            );
        });
    }

    let mut insert: Option<(usize, PathBuf, bool)> = None;
    let mut download_requested: Option<usize> = None;
    let mut open_source_url: Option<String> = None;
    let busy = editor.media_import_pending();
    let provider_label = state.provider.clone();

    if !state.items.is_empty() {
        let mut scroll = egui::ScrollArea::vertical().id_salt("media-sourcing-results");
        if full_tab_mode {
            scroll = scroll.auto_shrink([false, false]);
        } else {
            let max_results_height = (ui.available_height() * 0.52).clamp(180.0, 360.0);
            scroll = scroll
                .max_height(max_results_height)
                .auto_shrink([false, true]);
        }

        scroll.show(ui, |ui| {
            let width = (ui.available_width() - 6.0).max(120.0);
            ui.set_width(width);
            if full_tab_mode && width >= 270.0 {
                const GAP: f32 = 6.0;
                let cols = if width >= 460.0 { 3 } else { 2 };
                let card_w = ((width - GAP * (cols - 1) as f32) / cols as f32).floor();
                let mut idx = 0;
                while idx < state.items.len() {
                    let row_end = (idx + cols).min(state.items.len());
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for (offset, item) in state.items[idx..row_end].iter_mut().enumerate() {
                            let item_index = idx + offset;
                            if let Some(url) = item.thumbnail_url.as_deref() {
                                state.thumbnails.ensure_requested(url);
                            }
                            render_sourced_media_grid_card(
                                ui,
                                item_index,
                                item,
                                &provider_label,
                                &state.thumbnails,
                                busy,
                                card_w,
                                &mut insert,
                                &mut download_requested,
                                &mut open_source_url,
                            );
                        }
                    });
                    ui.add_space(GAP);
                    idx = row_end;
                }
            } else {
                for (index, item) in state.items.iter_mut().enumerate() {
                    if let Some(url) = item.thumbnail_url.as_deref() {
                        state.thumbnails.ensure_requested(url);
                    }
                    render_sourced_media_card(
                        ui,
                        index,
                        item,
                        &provider_label,
                        &state.thumbnails,
                        busy,
                        &mut insert,
                        &mut download_requested,
                        &mut open_source_url,
                    );
                    ui.add_space(4.0);
                }
            }
        });
        ui.add_space(4.0);
    }

    if let Some(url) = open_source_url {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }

    if let Some(index) = download_requested {
        start_download(state, index, project_id);
    }

    // Un seul clic côté utilisateur : si la reprise du fichier était demandée avant le
    // téléchargement, le média est posé dès que le hub projet le fournit.
    let pending_auto_insert = insert
        .is_none()
        .then(|| {
            state.items.iter().position(|item| {
                item.insert_when_ready && !item.inserted && item.local_path.is_some()
            })
        })
        .flatten();
    let target = insert.or_else(|| {
        let index = pending_auto_insert?;
        let item = state.items.get(index)?;
        let path = item.local_path.clone()?;
        Some((index, PathBuf::from(path), is_video(item)))
    });

    if let Some((index, path, video)) = target {
        if editor.media_import_pending() {
            // Un import est déjà en cours dans ce montage : attendre la prochaine
            // relance plutôt que de redemander une frame immédiate en boucle.
            ctx.request_repaint_after(POLL_INTERVAL);
        } else {
            let accepted = if video {
                editor.request_video_import_from_path(path, ctx)
            } else {
                editor.request_image_import_from_path(path, ctx)
            };
            if accepted {
                if let Some(item) = state.items.get_mut(index) {
                    item.inserted = true;
                    item.insert_when_ready = false;
                }
                state.error = None;
                ctx.request_repaint();
            } else if let Some(item) = state.items.get_mut(index) {
                item.insert_when_ready = false;
                item.message = Some(
                    editor
                        .error
                        .clone()
                        .unwrap_or_else(|| "Le montage n’a pas accepté ce média.".to_owned()),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_sourced_media_grid_card(
    ui: &mut egui::Ui,
    index: usize,
    item: &mut SourcedMedia,
    provider_label: &str,
    thumbnails: &thumbnails::ThumbnailLoader,
    busy: bool,
    card_w: f32,
    insert: &mut Option<(usize, PathBuf, bool)>,
    download_requested: &mut Option<usize>,
    open_source_url: &mut Option<String>,
) {
    let inner_w = (card_w - 10.0).max(80.0);
    let thumb_h = (inner_w * 9.0 / 16.0).clamp(54.0, 96.0);
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
        .inner_margin(egui::Margin::same(5))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            let (thumb_rect, thumb_response) =
                ui.allocate_exact_size(egui::vec2(inner_w, thumb_h), egui::Sense::hover());
            paint_sourced_thumbnail(ui, thumb_rect, thumb_response, item, thumbnails);

            ui.add_space(4.0);
            let label = if item.title.trim().is_empty() {
                item.media_id.as_str()
            } else {
                item.title.as_str()
            };
            let title_response = ui.add(
                egui::Label::new(egui::RichText::new(label).small().strong().color(TEXT()))
                    .truncate(),
            );
            let hover_details = match item.tags.as_deref().filter(|tags| !tags.is_empty()) {
                Some(tags) if !tags.eq_ignore_ascii_case(label) => {
                    format!("{label}\nMots-clés : {tags}")
                }
                _ => label.to_owned(),
            };
            title_response.on_hover_text(hover_details);

            let mut meta = vec![provider_label.to_owned()];
            if let (Some(width), Some(height)) = (item.width, item.height) {
                meta.push(format!("{width}×{height}"));
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(meta.join(" · "))
                        .size(TEXT_TINY)
                        .color(TEXT_MUTED()),
                )
                .truncate(),
            );

            ui.add_space(3.0);
            let downloading = matches!(
                item.download_status.as_str(),
                "queued" | "running" | "paused" | "pause_requested" | "cancel_requested"
            );
            let action_label = if item.inserted {
                "Inséré"
            } else if downloading {
                "Téléch.…"
            } else {
                "+ Insérer"
            };
            let enabled = !item.inserted && !busy && !downloading;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui
                    .add_enabled(enabled, egui::Button::new(action_label).small())
                    .on_hover_text(if item.local_path.is_some() {
                        "Insérer à la tête de lecture"
                    } else {
                        "Télécharger dans le hub projet puis insérer"
                    })
                    .clicked()
                {
                    match item.local_path.as_deref() {
                        Some(path) => *insert = Some((index, PathBuf::from(path), is_video(item))),
                        None => {
                            item.insert_when_ready = true;
                            *download_requested = Some(index);
                        }
                    }
                }
                if let Some(url) = item
                    .source_url
                    .as_deref()
                    .filter(|url| url.starts_with("https://"))
                    && ui
                        .add(egui::Button::new("↗").small())
                        .on_hover_text("Ouvrir la page source dans le navigateur")
                        .clicked()
                {
                    *open_source_url = Some(url.to_owned());
                }
            });
            if let Some(message) = &item.message {
                ui.colored_label(crate::ui_theme::error(ui), message);
            }
        });
}

fn paint_sourced_thumbnail(
    ui: &egui::Ui,
    thumb_rect: egui::Rect,
    thumb_response: egui::Response,
    item: &SourcedMedia,
    thumbnails: &thumbnails::ThumbnailLoader,
) {
    ui.painter()
        .rect_filled(thumb_rect, egui::CornerRadius::same(3), CANVAS());
    let thumb_status = item
        .thumbnail_url
        .as_deref()
        .and_then(|url| thumbnails.status_for(url));
    if let Some(texture) = item
        .thumbnail_url
        .as_deref()
        .and_then(|url| thumbnails.texture_for(url))
    {
        let size = texture.size_vec2();
        let scale =
            (thumb_rect.width() / size.x.max(1.0)).min(thumb_rect.height() / size.y.max(1.0));
        let image_rect = egui::Rect::from_center_size(thumb_rect.center(), size * scale);
        ui.painter().image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            TEXTURE_TINT(),
        );
    } else {
        let placeholder = match thumb_status {
            Some(thumbnails::ThumbnailState::Loading) => "…",
            _ if is_video(item) => "VIDÉO",
            _ => "IMAGE",
        };
        ui.painter().text(
            thumb_rect.center(),
            egui::Align2::CENTER_CENTER,
            placeholder,
            ui_font(ui.ctx(), TEXT_SMALL),
            TEXT_MUTED(),
        );
    }
    if let Some(seconds) = item.duration_seconds {
        let badge_text = format_stock_duration(seconds);
        let badge_size = egui::vec2(38.0, 15.0);
        let badge_rect = egui::Rect::from_min_size(
            thumb_rect.right_bottom() - badge_size - egui::vec2(3.0, 3.0),
            badge_size,
        );
        ui.painter().rect_filled(
            badge_rect,
            egui::CornerRadius::same(3),
            egui::Color32::from_black_alpha(190),
        );
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            badge_text,
            mono_font(ui.ctx(), TEXT_TINY),
            TEXT(),
        );
    }
    if let Some(thumbnails::ThumbnailState::Failed(error)) = thumb_status {
        thumb_response.on_hover_text(error);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_sourced_media_card(
    ui: &mut egui::Ui,
    index: usize,
    item: &mut SourcedMedia,
    provider_label: &str,
    thumbnails: &thumbnails::ThumbnailLoader,
    busy: bool,
    insert: &mut Option<(usize, PathBuf, bool)>,
    download_requested: &mut Option<usize>,
    open_source_url: &mut Option<String>,
) {
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (thumb_rect, thumb_response) =
                    ui.allocate_exact_size(egui::vec2(92.0, 52.0), egui::Sense::hover());
                paint_sourced_thumbnail(ui, thumb_rect, thumb_response, item, thumbnails);

                ui.add_space(4.0);
                ui.vertical(|ui| {
                    let label = if item.title.trim().is_empty() {
                        item.media_id.as_str()
                    } else {
                        item.title.as_str()
                    };
                    let title_response = ui.add(
                        egui::Label::new(
                            egui::RichText::new(label)
                                .small()
                                .strong()
                                .color(TEXT()),
                        )
                        .truncate(),
                    );
                    let hover_details = match item.tags.as_deref().filter(|tags| !tags.is_empty()) {
                        Some(tags) if !tags.eq_ignore_ascii_case(label) => {
                            format!("{label}\nMots-clés : {tags}")
                        }
                        _ => label.to_owned(),
                    };
                    title_response.on_hover_text(hover_details);

                    let mut meta = vec![provider_label.to_owned()];
                    if let (Some(width), Some(height)) = (item.width, item.height) {
                        meta.push(format!("{width}×{height}"));
                    } else if let Some(seconds) = item.duration_seconds {
                        meta.push(format_stock_duration(seconds));
                    }
                    if let Some(creator) =
                        item.creator.as_deref().filter(|c| !c.trim().is_empty())
                    {
                        meta.push(format!("par {creator}"));
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(meta.join(" · "))
                                .small()
                                .color(TEXT_MUTED()),
                        )
                        .truncate(),
                    );

                    let downloading = matches!(
                        item.download_status.as_str(),
                        "queued" | "running" | "paused" | "pause_requested" | "cancel_requested"
                    );
                    let action_label = if item.inserted {
                        "Inséré"
                    } else if item.local_path.is_some() {
                        "Insérer à la tête de lecture"
                    } else if downloading {
                        "Téléchargement…"
                    } else {
                        "Insérer (télécharger d'abord)"
                    };
                    let enabled = !item.inserted && !busy && !downloading;
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(enabled, egui::Button::new(action_label).small())
                            .clicked()
                        {
                            match item.local_path.as_deref() {
                                Some(path) => {
                                    *insert = Some((index, PathBuf::from(path), is_video(item)))
                                }
                                None => {
                                    item.insert_when_ready = true;
                                    *download_requested = Some(index);
                                }
                            }
                        }
                        if let Some(url) = item
                            .source_url
                            .as_deref()
                            .filter(|url| url.starts_with("https://"))
                            && ui
                                .add(egui::Button::new("Voir ↗").small())
                                .on_hover_text("Ouvrir la page source dans le navigateur")
                                .clicked()
                        {
                            *open_source_url = Some(url.to_owned());
                        }
                    });
                    if let Some(message) = &item.message {
                        ui.colored_label(crate::ui_theme::error(ui), message);
                    }
                });
            });
        });
}

fn is_video(item: &SourcedMedia) -> bool {
    item.mime_type.starts_with("video/")
}

fn submit_search(state: &mut MediaSourcingState, project_id: &str) {
    let request = SiteRequest {
        schema_version: 1,
        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
        project_id: project_id.to_owned(),
        provider: state.provider.clone(),
        action: "media.search".to_owned(),
        params: json!({
            "media_type": state.media_type,
            "query": state.query.trim(),
            "per_page": 20
        }),
    };
    match sites::submit_request(request) {
        Ok(result) => {
            let served_id = result["job"]["request_id"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if served_id.is_empty() {
                state.error =
                    Some("La réponse Sites ne contient pas d'identifiant de tâche.".into());
                return;
            }
            state.adopt_search(&served_id);
            state.notice = (result["cache_hit"] == true)
                .then(|| "Résultats récents réutilisés, sans nouvel appel API.".to_owned());
            if result["job"]["status"].as_str() == Some("completed") {
                adopt_search_outputs(state, result["job"]["outputs"].clone());
                state.search_status = "completed".to_owned();
            }
        }
        Err(error) => state.error = Some(error),
    }
}

/// Met en file l'original d'un résultat. `submit_request` est idempotent et peut
/// renvoyer une tâche déjà engagée : c'est son `request_id` qu'on relit ensuite.
fn start_download(state: &mut MediaSourcingState, index: usize, project_id: &str) {
    let (media_id, in_flight) = state
        .items
        .get(index)
        .map(|item| {
            (
                item.media_id.clone(),
                item.download_request_id.is_some()
                    && matches!(
                        item.download_status.as_str(),
                        "queued" | "running" | "paused" | "pause_requested" | "cancel_requested"
                    ),
            )
        })
        .unwrap_or_default();
    // Un échec antérieur n'empêche pas de retenter : une nouvelle requête est soumise.
    if in_flight || media_id.is_empty() {
        return;
    }
    let Some(request_id) = state.search_request_id.clone() else {
        if let Some(item) = state.items.get_mut(index) {
            item.insert_when_ready = false;
            item.message = Some("La recherche d’origine n’est plus connue.".to_owned());
        }
        return;
    };
    let request = SiteRequest {
        schema_version: 1,
        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
        project_id: project_id.to_owned(),
        provider: state.provider.clone(),
        action: "media.download".to_owned(),
        params: json!({"source_request_id": request_id, "media_id": media_id}),
    };
    match sites::submit_request(request) {
        Ok(result) => {
            if let Some(item) = state.items.get_mut(index) {
                item.download_request_id = Some(
                    result["job"]["request_id"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );
                item.download_status = result["job"]["status"]
                    .as_str()
                    .unwrap_or("queued")
                    .to_owned();
                item.message = None;
            }
        }
        Err(error) => {
            if let Some(item) = state.items.get_mut(index) {
                item.insert_when_ready = false;
                item.message = Some(error);
            }
        }
    }
}

fn poll_state(state: &mut MediaSourcingState) {
    if let Some(request_id) = state.search_request_id.clone()
        && !state.is_search_terminal()
        && let Some(job) = job_snapshot(&request_id)
    {
        state.search_status = job["status"].as_str().unwrap_or_default().to_owned();
        state.search_message = job["status_message"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if state.search_status == "completed" {
            adopt_search_outputs(state, job["outputs"].clone());
        } else if matches!(state.search_status.as_str(), "failed" | "cancelled") {
            state.error = Some(format!(
                "Recherche interrompue : {}",
                job["status_message"].as_str().unwrap_or("sans message")
            ));
        }
    }
    for item in state.items.iter_mut() {
        let Some(request_id) = item.download_request_id.clone() else {
            continue;
        };
        if matches!(
            item.download_status.as_str(),
            "completed" | "failed" | "cancelled"
        ) {
            continue;
        }
        let Some(job) = job_snapshot(&request_id) else {
            continue;
        };
        item.download_status = job["status"].as_str().unwrap_or_default().to_owned();
        match item.download_status.as_str() {
            "completed" => {
                let outputs = job["outputs"].clone();
                item.local_path = outputs["path"].as_str().map(str::to_owned);
                if item.local_path.is_none() {
                    item.message =
                        Some("Le téléchargement terminé n'indique pas de fichier local.".into());
                }
            }
            "failed" | "cancelled" => {
                item.insert_when_ready = false;
                item.message = Some(format!(
                    "Téléchargement : {}",
                    job["status_message"].as_str().unwrap_or("interrompu")
                ));
            }
            _ => {}
        }
    }
}

fn adopt_search_outputs(state: &mut MediaSourcingState, outputs: Value) {
    let Some(items) = outputs["items"].as_array().cloned() else {
        state.items.clear();
        return;
    };
    state.items = items
        .iter()
        .filter_map(|item| {
            let media_id = item["id"].as_str()?.to_owned();
            let mime_type = item["mime_type"].as_str().unwrap_or_default().to_owned();
            let thumbnail_url = item["thumbnail_url"]
                .as_str()
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .or_else(|| {
                    (!mime_type.starts_with("video/"))
                        .then(|| {
                            item["preview_url"]
                                .as_str()
                                .map(str::trim)
                                .filter(|url| {
                                    !url.is_empty() && !url.to_ascii_lowercase().ends_with(".mp4")
                                })
                        })
                        .flatten()
                })
                .map(str::to_owned);
            Some(SourcedMedia {
                media_id,
                title: item["title"].as_str().unwrap_or_default().to_owned(),
                tags: item["tags"]
                    .as_str()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .map(str::to_owned),
                mime_type,
                duration_seconds: item["duration_seconds"].as_u64(),
                width: item["width"].as_u64(),
                height: item["height"].as_u64(),
                creator: item["creator"].as_str().map(str::to_owned),
                thumbnail_url,
                source_url: item["source_url"]
                    .as_str()
                    .map(str::trim)
                    .filter(|url| !url.is_empty())
                    .map(str::to_owned),
                download_status: String::new(),
                ..Default::default()
            })
        })
        .collect();
    if state.items.is_empty() {
        state.error = Some("Aucun résultat exploitable dans la réponse de l'API.".into());
    }
}

fn job_snapshot(request_id: &str) -> Option<Value> {
    if request_id.is_empty() {
        return None;
    }
    sites::show_job(request_id)
        .ok()
        .map(|data| data["job"].clone())
}

/// État de fixture pour `--gui-snapshot` : trois résultats synthétiques aux trois
/// états rendus, sans requête en vol (`search_request_id` et `download_request_id`
/// restent `None`, donc `poll_state` ne lit aucune base) et sans réseau.
#[cfg(feature = "gui-diagnostics")]
pub(super) fn diagnostic_fixture(project_id: &str) -> MediaSourcingState {
    let item = |media_id: &str,
                title: &str,
                mime_type: &str,
                duration_seconds: Option<u64>,
                creator: &str,
                download_status: &str,
                local_path: Option<&str>| SourcedMedia {
        media_id: media_id.to_owned(),
        title: title.to_owned(),
        mime_type: mime_type.to_owned(),
        duration_seconds,
        creator: Some(creator.to_owned()),
        download_status: download_status.to_owned(),
        local_path: local_path.map(str::to_owned),
        ..Default::default()
    };
    MediaSourcingState {
        project_id: project_id.to_owned(),
        provider: "pixabay".to_owned(),
        media_type: "videos".to_owned(),
        query: "plan de travail atelier".to_owned(),
        search_status: "completed".to_owned(),
        items: vec![
            item(
                "fixture-video-1",
                "Vue d'ensemble d'un atelier de menuiserie",
                "video/mp4",
                Some(21),
                "OpenClip",
                "completed",
                Some("C:/gui-fixture/Atelier vue d'ensemble.mp4"),
            ),
            item(
                "fixture-video-2",
                "Mains qui ajustent un copeau de bois",
                "video/mp4",
                Some(8),
                "Studio Libre",
                "running",
                None,
            ),
            item(
                "fixture-video-3",
                "Plan large sur une table de coupe",
                "video/mp4",
                Some(14),
                "Banque ouverte",
                "",
                None,
            ),
        ],
        notice: Some("Résultats récents réutilisés, sans nouvel appel API.".to_owned()),
        key_checked_for: Some("pixabay".to_owned()),
        key_saved: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_outputs_become_insertable_items() {
        let mut state = MediaSourcingState::default();
        adopt_search_outputs(
            &mut state,
            json!({"items": [
                {"id": "pixabay-video-9", "title": "Vague au ralenti", "mime_type": "video/mp4",
                 "duration_seconds": 14, "creator": "Pexels"},
                {"id": "pixabay-photo-3", "title": "Atelier", "mime_type": "image/jpeg"},
                {"title": "sans identifiant"}
            ]}),
        );
        assert_eq!(
            state.items.len(),
            2,
            "un résultat sans id ne peut être téléchargé"
        );
        assert!(is_video(&state.items[0]));
        assert!(!is_video(&state.items[1]));
        assert_eq!(state.items[0].duration_seconds, Some(14));
        assert_eq!(state.items[1].creator, None);
    }

    #[test]
    fn search_outputs_extract_image_thumbnails_tags_and_source_links() {
        let mut state = MediaSourcingState::default();
        adopt_search_outputs(
            &mut state,
            json!({"items": [
                {
                    "id": "48657",
                    "title": "Man walking, city",
                    "tags": "man, walking, city",
                    "mime_type": "video/mp4",
                    "duration_seconds": 24,
                    "width": 1920,
                    "height": 1080,
                    "thumbnail_url": "https://i.vimeocdn.com/video/123_640x360.jpg",
                    "preview_url": "https://cdn.pixabay.com/video/sample.mp4",
                    "source_url": "https://pixabay.com/videos/id-48657/"
                },
                {
                    "id": "10",
                    "title": "Legacy video without thumbnail",
                    "mime_type": "video/mp4",
                    "preview_url": "https://cdn.pixabay.com/video/legacy.mp4"
                },
                {
                    "id": "11",
                    "title": "Photo fallback",
                    "mime_type": "image/jpeg",
                    "preview_url": "https://images.pexels.com/photos/11/photo.jpg"
                }
            ]}),
        );
        assert_eq!(
            state.items[0].thumbnail_url.as_deref(),
            Some("https://i.vimeocdn.com/video/123_640x360.jpg")
        );
        assert_eq!(state.items[0].tags.as_deref(), Some("man, walking, city"));
        assert_eq!(
            state.items[0].source_url.as_deref(),
            Some("https://pixabay.com/videos/id-48657/")
        );
        assert_eq!(state.items[0].width, Some(1920));
        assert_eq!(
            state.items[1].thumbnail_url, None,
            "ne pas utiliser un flux MP4 comme vignette image"
        );
        assert_eq!(
            state.items[2].thumbnail_url.as_deref(),
            Some("https://images.pexels.com/photos/11/photo.jpg")
        );
    }

    #[test]
    fn an_empty_result_set_is_reported_instead_of_showing_a_blank_panel() {
        let mut state = MediaSourcingState::default();
        adopt_search_outputs(&mut state, json!({"items": []}));
        assert!(state.items.is_empty());
        assert!(state.error.is_some());
    }

    #[test]
    fn adopting_a_search_clears_the_previous_result_list() {
        let mut state = MediaSourcingState {
            items: vec![SourcedMedia {
                media_id: "ancienne-recherche".to_owned(),
                inserted: true,
                ..Default::default()
            }],
            search_status: "completed".to_owned(),
            ..Default::default()
        };
        state.adopt_search("desktop-nouvelle-recherche");
        assert!(state.items.is_empty());
        assert_eq!(state.search_status, "queued");
        assert!(!state.is_search_terminal());
    }

    #[test]
    fn switching_project_clears_results_borrowed_from_another_hub() {
        let mut state = MediaSourcingState {
            project_id: "project-a".to_owned(),
            items: vec![SourcedMedia {
                media_id: "hub-a".to_owned(),
                local_path: Some("hub/project-a/01_sources/b-roll/x.mp4".to_owned()),
                ..Default::default()
            }],
            ..Default::default()
        };
        state.bind_project("project-a");
        assert_eq!(state.items.len(), 1, "le même projet conserve sa recherche");
        state.bind_project("project-b");
        assert!(state.items.is_empty());
        assert_eq!(state.project_id, "project-b");
    }
}
