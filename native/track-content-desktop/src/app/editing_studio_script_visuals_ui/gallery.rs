use std::{collections::VecDeque, sync::mpsc, thread};

use super::egui;
use super::{ScriptVisualPreviewKey, ScriptVisualPreviewPixels, ScriptVisualsUiState, TEXT_MUTED};
use crate::editing_studio::{
    ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
    ScriptVisualRecommendationRole, VisualCandidateKind,
};
use egui::{Color32, TextureHandle};

#[path = "gallery/thumbnail_cache.rs"]
mod thumbnail_cache;

use thumbnail_cache::LruCache;

const PREVIEW_WORKERS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum GalleryFilter {
    #[default]
    All,
    Agent,
    UserSubmitted,
}

struct PreviewTask {
    key: ScriptVisualPreviewKey,
    project_id: String,
    generation: u64,
    kind: VisualCandidateKind,
}

struct PreviewReply {
    key: ScriptVisualPreviewKey,
    project_id: String,
    generation: u64,
    result: Result<ScriptVisualPreviewPixels, String>,
}

struct PreviewJob {
    key: ScriptVisualPreviewKey,
    project_id: String,
    generation: u64,
    receiver: mpsc::Receiver<PreviewReply>,
}

pub(crate) struct GalleryState {
    filter: GalleryFilter,
    search: String,
    import_url: String,
    thumbnails: LruCache<ScriptVisualPreviewKey, TextureHandle>,
    queue: VecDeque<PreviewTask>,
    jobs: Vec<PreviewJob>,
    errors: Vec<(ScriptVisualPreviewKey, u64, String)>,
}

impl Default for GalleryState {
    fn default() -> Self {
        Self {
            filter: GalleryFilter::All,
            search: String::new(),
            import_url: String::new(),
            thumbnails: LruCache::default(),
            queue: VecDeque::new(),
            jobs: Vec::new(),
            errors: Vec::new(),
        }
    }
}

impl GalleryState {
    pub(super) fn thumbnail(&mut self, key: &ScriptVisualPreviewKey) -> Option<TextureHandle> {
        self.thumbnails.get(key)
    }

    pub(super) fn queue_preview(
        &mut self,
        key: ScriptVisualPreviewKey,
        kind: VisualCandidateKind,
        project_id: &str,
        generation: u64,
    ) {
        if self.thumbnails.contains_key(&key)
            || self.queue.iter().any(|task| task.key == key)
            || self.jobs.iter().any(|job| job.key == key)
            || self.errors.iter().any(|(stored, failed_generation, _)| {
                stored == &key && *failed_generation == generation
            })
        {
            return;
        }
        self.errors.retain(|(stored, failed_generation, _)| {
            stored != &key || *failed_generation == generation
        });
        self.queue.push_back(PreviewTask {
            key,
            project_id: project_id.to_owned(),
            generation,
            kind,
        });
    }

    fn start_jobs(&mut self) {
        while self.jobs.len() < PREVIEW_WORKERS {
            let Some(task) = self.queue.pop_front() else {
                break;
            };
            let (tx, receiver) = mpsc::channel();
            let worker_key = task.key.clone();
            let worker_project_id = task.project_id.clone();
            let worker_generation = task.generation;
            let spawn = thread::Builder::new()
                .name("studio-script-visuals-gallery-thumbnail".into())
                .spawn(move || {
                    let result = super::decode_candidate_preview(&worker_key, task.kind);
                    let _ = tx.send(PreviewReply {
                        key: worker_key,
                        project_id: worker_project_id,
                        generation: worker_generation,
                        result,
                    });
                });
            if let Err(error) = spawn {
                self.errors.push((
                    task.key,
                    task.generation,
                    format!("Impossible de préparer la vignette : {error}"),
                ));
                continue;
            }
            self.jobs.push(PreviewJob {
                key: task.key,
                project_id: task.project_id,
                generation: task.generation,
                receiver,
            });
        }
    }

    fn poll_jobs(&mut self, project_id: &str, generation: u64, ctx: &egui::Context) {
        let mut remaining = Vec::with_capacity(self.jobs.len());
        for job in self.jobs.drain(..) {
            match job.receiver.try_recv() {
                Ok(reply)
                    if reply.project_id == project_id
                        && reply.generation == generation
                        && reply.key == job.key
                        && job.project_id == project_id
                        && job.generation == generation =>
                {
                    match reply.result {
                        Ok(pixels) => {
                            let rgba_bytes = pixels.rgba.len();
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [pixels.width, pixels.height],
                                &pixels.rgba,
                            );
                            let texture = ctx.load_texture(
                                format!("script-visual-gallery-{}", reply.key.candidate_id),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.thumbnails.insert(reply.key, texture, rgba_bytes);
                        }
                        Err(error) => self.errors.push((reply.key, reply.generation, error)),
                    }
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => remaining.push(job),
                Err(mpsc::TryRecvError::Disconnected) => self.errors.push((
                    job.key,
                    job.generation,
                    "La préparation de la vignette s’est arrêtée sans résultat.".into(),
                )),
            }
        }
        self.jobs = remaining;
        if !self.jobs.is_empty() || !self.queue.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn error_for(&self, key: &ScriptVisualPreviewKey, generation: u64) -> Option<&str> {
        self.errors
            .iter()
            .find(|(stored, failed_generation, _)| {
                stored == key && *failed_generation == generation
            })
            .map(|(_, _, error)| error.as_str())
    }
}

pub(super) fn render(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    project_id: &str,
    ctx: &egui::Context,
) {
    let preview_aspect_ratio = gallery_aspect_ratio(state);
    let generation = state
        .external_revision_generation
        .wrapping_add(state.candidate_import_generation);
    state.gallery.poll_jobs(project_id, generation, ctx);
    let gallery_width = ui.available_width();
    if gallery_width < 720.0 {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Galerie visuelle");
            ui.label(
                egui::RichText::new(format!("{} propositions", document.candidates.len()))
                    .small()
                    .color(TEXT_MUTED),
            );
        });
        ui.horizontal_wrapped(|ui| render_gallery_filters(ui, state, document));
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Galerie visuelle");
            ui.label(
                egui::RichText::new(format!("{} propositions", document.candidates.len()))
                    .small()
                    .color(TEXT_MUTED),
            );
            render_gallery_filters(ui, state, document);
        });
    }
    ui.add_space(6.0);

    let width = ui.available_width().max(1.0);
    let columns: usize = if width >= 790.0 {
        3
    } else if width >= 500.0 {
        2
    } else {
        1
    };
    let card_width =
        ((width - 12.0 * (columns.saturating_sub(1) as f32)) / columns as f32).max(140.0);
    let filter = state.gallery.filter;
    let query = state.gallery.search.trim().to_lowercase();
    let visible_candidates = document
        .candidates
        .iter()
        .filter(|candidate| origin_filter_matches(candidate.origin, filter))
        .filter(|candidate| {
            query.is_empty()
                || [
                    candidate.title.as_str(),
                    candidate.description.as_str(),
                    candidate.rationale.as_deref().unwrap_or_default(),
                    candidate.source_url.as_str(),
                    candidate.provider.as_str(),
                ]
                .iter()
                .any(|field| field.to_lowercase().contains(&query))
        })
        .cloned()
        .collect::<Vec<_>>();

    egui::ScrollArea::vertical()
        .id_salt("script-visuals-gallery-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("script-visuals-gallery-grid")
                .num_columns(columns)
                .spacing(egui::vec2(10.0, 10.0))
                .show(ui, |ui| {
                    render_import_tile(ui, state, document, project_id, ctx, card_width);
                    if columns == 1 {
                        ui.end_row();
                    }
                    for (index, candidate) in visible_candidates.iter().enumerate() {
                        render_card(
                            ui,
                            state,
                            document,
                            candidate,
                            project_id,
                            generation,
                            card_width,
                            preview_aspect_ratio,
                        );
                        // The import tile occupies the first grid cell too.
                        if (index + 2) % columns == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
    state.gallery.start_jobs();
}

fn render_gallery_filters(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.gallery.search)
                .desired_width(180.0)
                .hint_text("Rechercher…"),
        );
        for (filter, label) in [
            (GalleryFilter::UserSubmitted, "Mes médias"),
            (GalleryFilter::Agent, "Agent"),
            (GalleryFilter::All, "Tout"),
        ] {
            let count = document
                .candidates
                .iter()
                .filter(|candidate| origin_filter_matches(candidate.origin, filter))
                .count();
            if ui
                .selectable_label(state.gallery.filter == filter, format!("{label} {count}"))
                .clicked()
            {
                state.gallery.filter = filter;
            }
        }
    });
}

fn render_import_tile(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    project_id: &str,
    ctx: &egui::Context,
    width: f32,
) {
    let height = 182.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 6.0, Color32::from_rgb(25, 36, 45));
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, Color32::from_rgb(46, 180, 197)),
        egui::StrokeKind::Inside,
    );
    let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(10.0)));
    content_ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("＋")
                .size(24.0)
                .color(Color32::from_rgb(46, 210, 220)),
        );
        ui.label("Glisser un fichier");
        ui.label(
            egui::RichText::new("ou coller une URL")
                .small()
                .color(TEXT_MUTED),
        );
        let url_response = ui.add(
            egui::TextEdit::singleline(&mut state.gallery.import_url)
                .desired_width(width - 28.0)
                .hint_text("https://…"),
        );
        let pasted_url = if url_response.has_focus() {
            ctx.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
            })
        } else {
            None
        };
        let entered_url = ui.button("Ajouter la référence").clicked();
        if let Some(pasted) = pasted_url {
            add_provenance_candidate(state, document, &pasted);
        } else if entered_url {
            let raw = state.gallery.import_url.trim().to_owned();
            add_provenance_candidate(state, document, &raw);
        }
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("JPG · PNG · WebP · MP4 · SVG en référence")
                .small()
                .color(TEXT_MUTED),
        );
        ui.label(
            egui::RichText::new(
                "Les URL restent des références; aucun média ni page n’est téléchargé.",
            )
            .small()
            .color(TEXT_MUTED),
        );
    });

    let input = ctx.input(|input| {
        (
            input.pointer.interact_pos(),
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone()),
        )
    });
    if let (Some(pointer), Some(path)) = input
        && rect.contains(pointer)
        && state.candidate_import_rx.is_none()
    {
        super::start_candidate_import(
            project_id,
            path,
            state.selected_passage_id.iter().cloned().collect(),
            None,
            state,
            ctx,
        );
    }
}

fn add_provenance_candidate(
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    raw: &str,
) {
    if let Some(url) = validate_provenance_url(raw.trim()) {
        let candidate = ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Reference,
            title: url
                .host_str()
                .map(str::to_owned)
                .unwrap_or_else(|| "Référence web".into()),
            description: "Référence fournie par l’utilisateur. URL conservée comme provenance; aucun média n’a été acquis et aucune page n’a été extraite.".into(),
            rationale: None,
            origin: ScriptVisualOrigin::UserSubmitted,
            recommendation_role: ScriptVisualRecommendationRole::Unspecified,
            display_duration_us: None,
            query: String::new(),
            source_url: url.to_string(),
            provider: "Référence utilisateur · non prévisualisable".into(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: state.selected_passage_id.iter().cloned().collect(),
        };
        state.selected_candidate_id = Some(candidate.candidate_id.clone());
        document.candidates.push(candidate);
        state.gallery.import_url.clear();
        state.error = None;
        super::mark_dirty(state);
    } else {
        state.error = Some("Entre une URL HTTP ou HTTPS valide sans identifiants intégrés.".into());
    }
}

fn render_card(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    candidate: &ScriptVisualCandidate,
    project_id: &str,
    generation: u64,
    width: f32,
    preview_aspect_ratio: f32,
) {
    let image_height = preview_frame_height(width - 8.0, preview_aspect_ratio);
    let image_bottom = 4.0 + image_height;
    let height = image_bottom + 74.0;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click_and_drag());
    let selected = state.selected_candidate_id.as_deref() == Some(candidate.candidate_id.as_str());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        6.0,
        if selected {
            Color32::from_rgb(40, 65, 77)
        } else {
            Color32::from_rgb(35, 39, 47)
        },
    );
    painter.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected {
                Color32::from_rgb(46, 210, 220)
            } else {
                Color32::from_rgb(68, 76, 90)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let key = preview_key(candidate);
    let preview = if candidate.kind == VisualCandidateKind::Image
        || candidate.kind == VisualCandidateKind::Video
    {
        let cached = state.gallery.thumbnail(&key);
        if cached.is_none() && ui.is_rect_visible(rect) {
            state
                .gallery
                .queue_preview(key.clone(), candidate.kind, project_id, generation);
        }
        cached
    } else {
        None
    };
    let image_rect = egui::Rect::from_min_size(
        rect.min + egui::vec2(4.0, 4.0),
        egui::vec2(width - 8.0, image_height),
    );
    painter.rect_filled(image_rect, 4.0, Color32::from_rgb(26, 31, 39));
    if let Some(texture) = preview {
        let texture_size = texture.size_vec2();
        let texture_rect = fit_rect_inside(image_rect, texture_size.x, texture_size.y);
        painter.image(
            texture.id(),
            texture_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let status = if candidate.media_path.is_empty() {
            candidate.kind.label()
        } else if state.gallery.error_for(&key, generation).is_some() {
            "Vignette indisponible"
        } else {
            "Préparation de la vignette…"
        };
        painter.text(
            image_rect.center(),
            egui::Align2::CENTER_CENTER,
            status,
            egui::FontId::proportional(12.0),
            TEXT_MUTED,
        );
    }
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 11.0),
        egui::Align2::LEFT_CENTER,
        &candidate.title,
        egui::FontId::proportional(13.0),
        Color32::WHITE,
    );
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 34.0),
        egui::Align2::LEFT_CENTER,
        format!(
            "{} · {}",
            origin_label(candidate.origin),
            role_label(candidate.recommendation_role)
        ),
        egui::FontId::proportional(10.0),
        origin_color(candidate.origin),
    );
    let duration = candidate
        .display_duration_us
        .or_else(|| (candidate.media_duration_us > 0).then_some(candidate.media_duration_us));
    let duration_text = duration
        .map(|duration| format!("{:.1} s", duration as f64 / 1_000_000.0))
        .unwrap_or_else(|| "Durée inconnue".into());
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 55.0),
        egui::Align2::LEFT_CENTER,
        format!("{} · {duration_text}", candidate.provider),
        egui::FontId::proportional(9.0),
        TEXT_MUTED,
    );
    if let Some(error) = state.gallery.error_for(&key, generation) {
        response.clone().on_hover_text(error);
    }
    if candidate.kind == VisualCandidateKind::Video
        && !candidate.media_path.is_empty()
        && response.hovered()
    {
        let play_rect = egui::Rect::from_center_size(
            image_rect.center(),
            egui::vec2(110.0_f32.min(image_rect.width() - 12.0).max(72.0), 28.0),
        );
        if ui
            .put(play_rect, egui::Button::new("▶ Aperçu rapide").small())
            .clicked()
        {
            state.selected_candidate_id = Some(candidate.candidate_id.clone());
            super::candidate_video_preview::request_play(state);
        }
    }
    if response.clicked() {
        state.selected_candidate_id = Some(candidate.candidate_id.clone());
        if let Some(placement) = document
            .placements
            .iter()
            .find(|placement| placement.candidate_id == candidate.candidate_id)
        {
            state.selected_placement_id = Some(placement.placement_id.clone());
            state.timeline_playhead_us = placement.start_us;
        }
    }
    if response.drag_started() {
        state.dragging_candidate_id = Some(candidate.candidate_id.clone());
        state.selected_candidate_id = Some(candidate.candidate_id.clone());
    }
}

fn gallery_aspect_ratio(state: &ScriptVisualsUiState) -> f32 {
    let composition = state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id)
        .or_else(|| state.compositions.first());
    let Some(composition) = composition else {
        return 16.0 / 9.0;
    };
    aspect_ratio_value(
        composition.aspect_ratio,
        composition.width,
        composition.height,
    )
}

fn aspect_ratio_value(
    ratio: Option<crate::editing_studio::CompositionAspectRatio>,
    width: u32,
    height: u32,
) -> f32 {
    ratio
        .map(|ratio| match ratio {
            crate::editing_studio::CompositionAspectRatio::Landscape16x9 => 16.0 / 9.0,
            crate::editing_studio::CompositionAspectRatio::Portrait9x16 => 9.0 / 16.0,
        })
        .or_else(|| (width > 0 && height > 0).then_some(width as f32 / height as f32))
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .unwrap_or(16.0 / 9.0)
}

fn preview_frame_height(width: f32, aspect_ratio: f32) -> f32 {
    (width.max(1.0) / aspect_ratio.max(0.01)).clamp(64.0, 1_024.0)
}

fn fit_rect_inside(frame: egui::Rect, source_width: f32, source_height: f32) -> egui::Rect {
    if source_width <= 0.0 || source_height <= 0.0 {
        return frame;
    }
    let scale = (frame.width() / source_width).min(frame.height() / source_height);
    let size = egui::vec2(source_width * scale, source_height * scale);
    egui::Rect::from_center_size(frame.center(), size)
}

pub(super) fn preview_key(candidate: &ScriptVisualCandidate) -> ScriptVisualPreviewKey {
    ScriptVisualPreviewKey {
        candidate_id: candidate.candidate_id.clone(),
        media_path: candidate.media_path.clone(),
        media_sha256: candidate.media_sha256.clone(),
    }
}

fn validate_provenance_url(raw: &str) -> Option<url::Url> {
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(url)
}

fn origin_filter_matches(origin: ScriptVisualOrigin, filter: GalleryFilter) -> bool {
    match filter {
        GalleryFilter::All => true,
        GalleryFilter::Agent => origin == ScriptVisualOrigin::Agent,
        GalleryFilter::UserSubmitted => origin == ScriptVisualOrigin::UserSubmitted,
    }
}

fn origin_label(origin: ScriptVisualOrigin) -> &'static str {
    match origin {
        ScriptVisualOrigin::Agent => "Agent",
        ScriptVisualOrigin::UserSubmitted => "Mes médias",
        ScriptVisualOrigin::Unknown => "Origine inconnue",
    }
}

fn role_label(role: ScriptVisualRecommendationRole) -> &'static str {
    match role {
        ScriptVisualRecommendationRole::Recommended => "Recommandé",
        ScriptVisualRecommendationRole::Alternative => "Alternative",
        ScriptVisualRecommendationRole::Unspecified => "Non spécifié",
    }
}

fn origin_color(origin: ScriptVisualOrigin) -> Color32 {
    match origin {
        ScriptVisualOrigin::Agent => Color32::from_rgb(59, 211, 220),
        ScriptVisualOrigin::UserSubmitted => Color32::from_rgb(66, 190, 132),
        ScriptVisualOrigin::Unknown => TEXT_MUTED,
    }
}

#[cfg(test)]
mod tests {
    use super::egui;
    use super::{
        aspect_ratio_value, fit_rect_inside, preview_frame_height, validate_provenance_url,
    };
    use crate::editing_studio::CompositionAspectRatio;

    #[test]
    fn gallery_previews_follow_the_selected_composition_orientation() {
        let landscape = aspect_ratio_value(Some(CompositionAspectRatio::Landscape16x9), 1080, 1920);
        let portrait = aspect_ratio_value(Some(CompositionAspectRatio::Portrait9x16), 1920, 1080);
        assert!((preview_frame_height(320.0, landscape) - 180.0).abs() < 0.01);
        assert!((preview_frame_height(180.0, portrait) - 320.0).abs() < 0.01);
        assert_eq!(aspect_ratio_value(None, 0, 0), landscape);
    }

    #[test]
    fn gallery_thumbnail_is_contained_without_distorting_media() {
        let frame = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(320.0, 180.0));
        let contained = fit_rect_inside(frame, 90.0, 160.0);
        assert!((contained.width() - 101.25).abs() < 0.01);
        assert!((contained.height() - 180.0).abs() < 0.01);
        assert_eq!(contained.center(), frame.center());
    }

    #[test]
    fn pasted_url_is_kept_as_safe_reference_without_credentials() {
        let url = validate_provenance_url("https://media.example/video.mp4").unwrap();
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("media.example"));
        assert!(validate_provenance_url("https://user:secret@media.example/video.mp4").is_none());
        assert!(validate_provenance_url("file:///etc/passwd").is_none());
    }
}
