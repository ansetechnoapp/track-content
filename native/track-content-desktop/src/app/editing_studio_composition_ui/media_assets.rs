//! Panneau Médias du Studio : séparation Projet / Banques libres, recherche locale,
//! tri, bascule Grille / Liste compacte, durées formatées en timecode et compteurs
//! d'utilisation sur la timeline.

use std::collections::HashMap;

use super::*;
use crate::editing_studio::CompositionAsset;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MediaPanelSubTab {
    #[default]
    Project,
    Stock,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MediaAssetFilter {
    #[default]
    All,
    Video,
    Image,
    Audio,
}

impl MediaAssetFilter {
    pub(super) fn accepts(self, kind: CompositionAssetKind) -> bool {
        match self {
            Self::All => true,
            Self::Video => kind == CompositionAssetKind::Video,
            Self::Image => kind == CompositionAssetKind::Image,
            Self::Audio => kind == CompositionAssetKind::Audio,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MediaViewMode {
    #[default]
    Auto,
    Grid,
    List,
}

impl MediaViewMode {
    pub(super) fn effective(self, filter: MediaAssetFilter) -> EffectiveMediaView {
        match self {
            Self::Grid => EffectiveMediaView::Grid,
            Self::List => EffectiveMediaView::List,
            Self::Auto => match filter {
                MediaAssetFilter::Audio => EffectiveMediaView::List,
                MediaAssetFilter::All | MediaAssetFilter::Video | MediaAssetFilter::Image => {
                    EffectiveMediaView::Grid
                }
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EffectiveMediaView {
    Grid,
    List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MediaSortOrder {
    #[default]
    Default,
    NameAsc,
    DurationDesc,
    UnusedFirst,
}

impl MediaSortOrder {
    fn label(self) -> &'static str {
        match self {
            Self::Default => "Ordre d'import",
            Self::NameAsc => "Nom (A–Z)",
            Self::DurationDesc => "Durée (décroiss.)",
            Self::UnusedFirst => "Non utilisés d'abord",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::Default => "Tri",
            Self::NameAsc => "A–Z",
            Self::DurationDesc => "Durée",
            Self::UnusedFirst => "Non util.",
        }
    }
}

/// Formate une durée en microsecondes en timecode compact (`MM:SS` ou `H:MM:SS`).
pub(super) fn format_media_duration(duration_us: i64) -> String {
    let total_secs = (duration_us.max(0) as f64 / 1_000_000.0).round() as u64;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Compte combien de fois chaque `asset_id` est posé sur la timeline (clips vidéo,
/// image, audio et slots de séquenceurs d'images).
pub(super) fn asset_usage_counts(composition: &Composition) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for clip in &composition.video_clips {
        *counts.entry(clip.asset_id.clone()).or_insert(0) += 1;
    }
    for clip in &composition.image_clips {
        *counts.entry(clip.asset_id.clone()).or_insert(0) += 1;
    }
    for clip in &composition.audio_clips {
        *counts.entry(clip.asset_id.clone()).or_insert(0) += 1;
    }
    for seq in &composition.image_sequencers {
        for slot in &seq.slots {
            if let Some(asset_id) = slot.asset_id.as_ref() {
                *counts.entry(asset_id.clone()).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// Filtre et trie les sources locales selon le type, la recherche textuelle et l'ordre choisi.
pub(super) fn filter_and_sort_assets(
    assets: &[CompositionAsset],
    filter: MediaAssetFilter,
    search_query: &str,
    sort: MediaSortOrder,
    usage_counts: &HashMap<String, usize>,
) -> Vec<CompositionAsset> {
    let needle = search_query.trim().to_ascii_lowercase();
    let mut result: Vec<CompositionAsset> = assets
        .iter()
        .filter(|asset| {
            filter.accepts(asset.kind)
                && (needle.is_empty() || asset.name.to_ascii_lowercase().contains(&needle))
        })
        .cloned()
        .collect();

    match sort {
        MediaSortOrder::Default => {}
        MediaSortOrder::NameAsc => {
            result.sort_by(|a, b| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
                    .then_with(|| a.asset_id.cmp(&b.asset_id))
            });
        }
        MediaSortOrder::DurationDesc => {
            result.sort_by(|a, b| {
                b.duration_us
                    .cmp(&a.duration_us)
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            });
        }
        MediaSortOrder::UnusedFirst => {
            result.sort_by(|a, b| {
                let ua = usage_counts.get(&a.asset_id).copied().unwrap_or(0);
                let ub = usage_counts.get(&b.asset_id).copied().unwrap_or(0);
                (ua > 0)
                    .cmp(&(ub > 0))
                    .then_with(|| ua.cmp(&ub))
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            });
        }
    }
    result
}

/// Point d'entrée unifié de l'onglet MÉDIAS : sélecteur segmenté Projet / Banques libres
/// + bouton `+ Importer` à droite.
#[allow(dead_code)]
pub(super) fn media_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    list_id: &'static str,
    reference_layout: bool,
) {
    let subtab_id = egui::Id::new("studio-media-panel-subtab");
    let mut subtab = ui
        .ctx()
        .data(|data| data.get_temp::<MediaPanelSubTab>(subtab_id))
        .unwrap_or_default();

    let asset_count = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |c| c.assets.len());

    // Barre supérieure unifiée : [ Projet (N) ] [ Banques libres ]   [+ Importer ▾]
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let project_label = format!("Projet ({asset_count})");
        if segmented_pill(ui, subtab == MediaPanelSubTab::Project, &project_label)
            .on_hover_text("Sources importées dans ce montage")
            .clicked()
        {
            subtab = MediaPanelSubTab::Project;
        }
        if segmented_pill(ui, subtab == MediaPanelSubTab::Stock, "Banques libres")
            .on_hover_text("Rechercher des vidéos et images libres (Pixabay / Pexels)")
            .clicked()
        {
            subtab = MediaPanelSubTab::Stock;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            composition_import_menu(
                ui,
                ctx,
                &mut workspace.composition,
                reference_layout,
                &mut editor_ui.opentoonz_action_requested,
            );
        });
    });

    ui.ctx().data_mut(|data| data.insert_temp(subtab_id, subtab));
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);

    match subtab {
        MediaPanelSubTab::Project => {
            project_assets_body_ui(
                ui,
                ctx,
                &mut workspace.composition,
                list_id,
                reference_layout,
                &mut editor_ui.vectorize_action_requested,
                &mut editor_ui.vectorize_svg_offer,
            );
        }
        MediaPanelSubTab::Stock => {
            super::super::editing_studio_media_sourcing::media_sourcing_tab_ui(
                ui,
                ctx,
                &mut workspace.composition,
                &workspace.project_id,
                &mut editor_ui.media_sourcing,
            );
        }
    }
}

/// Vue autonome des sources du projet (utilisée par `composition_assets_panel_ui` et les tests).
#[allow(dead_code, clippy::too_many_arguments)]
pub(super) fn composition_assets_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    reference_layout: bool,
    opentoonz_action_requested: &mut Option<String>,
    vectorize_action_requested: &mut Option<super::super::app_state::VectorizeStudioAction>,
    vectorize_svg_offer: &mut Option<super::super::app_state::VectorizeSvgOffer>,
) {
    if reference_layout {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let count = editor.active.as_ref().map_or(0, |c| c.assets.len());
            ui.label(
                egui::RichText::new(format!("SOURCES DU PROJET ({count})"))
                    .small()
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                composition_import_menu(ui, ctx, editor, true, opentoonz_action_requested);
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("MÉDIAS DE LA COMPOSITION")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(8.0);
            composition_import_menu(ui, ctx, editor, false, opentoonz_action_requested);
        });
        ui.separator();
        ui.add_space(6.0);
    }

    project_assets_body_ui(
        ui,
        ctx,
        editor,
        list_id,
        reference_layout,
        vectorize_action_requested,
        vectorize_svg_offer,
    );
}

fn segmented_pill(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let text = egui::RichText::new(label)
        .size(TEXT_SMALL)
        .strong()
        .color(if selected { ACCENT() } else { TEXT_MUTED() });
    ui.add(
        egui::Button::new(text)
            .min_size(egui::vec2(0.0, 26.0))
            .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
            .fill(if selected {
                STATUS_ACCENT_BG()
            } else {
                PANEL_RAISED()
            })
            .stroke(egui::Stroke::new(
                1.0,
                if selected { ACCENT() } else { SEPARATOR() },
            )),
    )
}

fn project_assets_body_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    reference_layout: bool,
    vectorize_action_requested: &mut Option<super::super::app_state::VectorizeStudioAction>,
    vectorize_svg_offer: &mut Option<super::super::app_state::VectorizeSvgOffer>,
) {
    let drop_zone_rect = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let can_import = !editor.read_only()
        && !editor.loading
        && !editor.load_failed
        && editor.active.is_some()
        && !editor.media_import_pending();
    let (pointer, hovered_files, dropped_files) = read_os_file_drop_input(ctx);
    let pointer_in_drop_zone = pointer.is_some_and(|p| drop_zone_rect.contains(p));
    let drop_hovered = media_import_drop_hovered(can_import, hovered_files, pointer_in_drop_zone);

    let active_snapshot = editor.active.as_ref().map(|composition| {
        (
            composition.composition_id.clone(),
            composition.project_id.clone(),
            composition.assets.clone(),
            asset_usage_counts(composition),
        )
    });

    let mut rendered_empty_reference_card = false;

    if let Some((active_composition_id, active_project_id, assets, usage_counts)) = active_snapshot
    {
        if let Some(offer) = vectorize_svg_offer.as_ref().filter(|offer| {
            offer.project_id == editor.project_id && active_composition_id == offer.composition_id
        }) {
            let offer_path = std::path::PathBuf::from(offer.path.clone());
            let offer_sha256 = offer.sha256.clone();
            egui::Frame::new()
                .fill(STATUS_ACCENT_BG())
                .stroke(egui::Stroke::new(1.0, ACCENT()))
                .corner_radius(egui::CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("SVG Vectorize vérifié")
                                .small()
                                .strong()
                                .color(ACCENT()),
                        );
                        ui.label("Ajoute-le aux médias, puis glisse-le sur la timeline.");
                        let add = ui
                            .add_enabled(
                                !editor.read_only() && !editor.media_import_pending(),
                                egui::Button::new("Ajouter aux médias").small(),
                            )
                            .clicked();
                        if add
                            && editor.request_image_asset_import_from_path(
                                offer_path,
                                Some(offer_sha256),
                                ctx,
                            )
                        {
                            vectorize_svg_offer.take();
                        }
                    });
                });
            ui.add_space(6.0);
        }

        if assets.is_empty() {
            if reference_layout {
                empty_media_import_card(ui, ctx, editor, drop_hovered);
                rendered_empty_reference_card = true;
            } else {
                ui.strong("Aucun média importé dans ce montage");
                ui.add_space(5.0);
                ui.label("Les sources ajoutées seront copiées dans le projet actif (ou glisse-dépose des fichiers ici).");
            }
        } else {
            editor.refresh_asset_path_status(&assets, ctx);

            // Barre d'outils compacte : Recherche locale + Tri + Bascule Grille/Liste
            let search_id = egui::Id::new(("studio-media-local-search", list_id));
            let sort_id = egui::Id::new(("studio-media-local-sort", list_id));
            let view_id = egui::Id::new(("studio-media-local-view", list_id));

            let mut search_query = ui
                .ctx()
                .data(|d| d.get_temp::<String>(search_id))
                .unwrap_or_default();
            let mut sort_order = ui
                .ctx()
                .data(|d| d.get_temp::<MediaSortOrder>(sort_id))
                .unwrap_or_default();
            let mut view_mode = ui
                .ctx()
                .data(|d| d.get_temp::<MediaViewMode>(view_id))
                .unwrap_or_default();

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let has_query = !search_query.is_empty();
                let right_controls_width = 128.0 + if has_query { 22.0 } else { 0.0 };
                let field_width = (ui.available_width() - right_controls_width).max(80.0);
                ui.add(
                    egui::TextEdit::singleline(&mut search_query)
                        .hint_text("Filtrer les sources…")
                        .desired_width(field_width),
                );
                if has_query
                    && ui
                        .add(
                            egui::Button::new(egui::RichText::new("×").size(TEXT_SMALL))
                                .min_size(egui::vec2(20.0, 22.0)),
                        )
                        .on_hover_text("Effacer la recherche")
                        .clicked()
                {
                    search_query.clear();
                }

                egui::ComboBox::from_id_salt(("studio-media-sort-combo", list_id))
                    .width(66.0)
                    .selected_text(
                        egui::RichText::new(sort_order.short_label())
                            .size(TEXT_SMALL)
                            .color(if sort_order == MediaSortOrder::Default {
                                TEXT_MUTED()
                            } else {
                                ACCENT()
                            }),
                    )
                    .show_ui(ui, |ui| {
                        for option in [
                            MediaSortOrder::Default,
                            MediaSortOrder::NameAsc,
                            MediaSortOrder::DurationDesc,
                            MediaSortOrder::UnusedFirst,
                        ] {
                            ui.selectable_value(&mut sort_order, option, option.label());
                        }
                    });

                let current_filter = ui
                    .ctx()
                    .data(|d| {
                        d.get_temp::<MediaAssetFilter>(egui::Id::new(
                            "studio-media-asset-kind-filter",
                        ))
                    })
                    .unwrap_or_default();
                let effective = view_mode.effective(current_filter);

                if view_toggle_button(
                    ui,
                    effective == EffectiveMediaView::Grid,
                    "⊞",
                    "Vue grille (vignettes)",
                ) {
                    view_mode = MediaViewMode::Grid;
                }
                if view_toggle_button(
                    ui,
                    effective == EffectiveMediaView::List,
                    "☰",
                    "Vue liste compacte",
                ) {
                    view_mode = MediaViewMode::List;
                }
            });

            ui.ctx().data_mut(|d| {
                d.insert_temp(search_id, search_query.clone());
                d.insert_temp(sort_id, sort_order);
                d.insert_temp(view_id, view_mode);
            });

            ui.add_space(4.0);
            let asset_filter = kind_filter(ui, &assets);
            let effective_view = view_mode.effective(asset_filter);
            ui.add_space(5.0);

            editor
                .selected_media_asset_ids
                .retain(|asset_id| assets.iter().any(|asset| asset.asset_id == *asset_id));
            let selected_image_ids = assets
                .iter()
                .filter(|asset| {
                    asset.kind == CompositionAssetKind::Image
                        && editor.selected_media_asset_ids.contains(&asset.asset_id)
                })
                .map(|asset| asset.asset_id.clone())
                .collect::<Vec<_>>();
            if selected_image_ids.len() >= 2 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} images sélectionnées",
                            selected_image_ids.len()
                        ))
                        .small()
                        .color(TEXT_MUTED()),
                    );
                    if ui
                        .add_enabled(
                            !editor.read_only() && !editor.media_import_pending(),
                            egui::Button::new("Créer un séquenceur d’images")
                                .small()
                                .fill(CLIP_SEQUENCER_BODY())
                                .stroke(egui::Stroke::new(1.0, CLIP_SEQUENCER_HEAD())),
                        )
                        .on_hover_text(
                            "Crée un conteneur éditable avec ces images, dans leur ordre d’affichage.",
                        )
                        .clicked()
                    {
                        editor.create_image_sequencer(&selected_image_ids);
                    }
                    ui.small("Ctrl/Cmd-clic pour ajouter ou retirer.");
                });
                ui.add_space(4.0);
            }

            let visible_assets = filter_and_sort_assets(
                &assets,
                asset_filter,
                &search_query,
                sort_order,
                &usage_counts,
            );

            if visible_assets.is_empty() {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Aucun média ne correspond à ce filtre.")
                            .size(TEXT_SMALL)
                            .color(TEXT_MUTED()),
                    );
                });
            } else {
                let can_insert = !editor.read_only()
                    && !editor.loading
                    && !editor.load_failed
                    && !editor.media_import_pending()
                    && editor.active.is_some();

                egui::ScrollArea::vertical()
                    .id_salt(list_id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let content_width = (ui.available_width() - 6.0).max(120.0);
                        ui.set_width(content_width);

                        match effective_view {
                            EffectiveMediaView::Grid => {
                                render_assets_grid(
                                    ui,
                                    ctx,
                                    editor,
                                    list_id,
                                    &active_project_id,
                                    &active_composition_id,
                                    &visible_assets,
                                    &usage_counts,
                                    can_insert,
                                    content_width,
                                    vectorize_action_requested,
                                );
                            }
                            EffectiveMediaView::List => {
                                for asset in &visible_assets {
                                    render_asset_compact_row(
                                        ui,
                                        ctx,
                                        editor,
                                        list_id,
                                        &active_project_id,
                                        &active_composition_id,
                                        asset,
                                        usage_counts.get(&asset.asset_id).copied().unwrap_or(0),
                                        can_insert,
                                        vectorize_action_requested,
                                    );
                                    ui.add_space(3.0);
                                }
                            }
                        }
                    });
            }
        }
    } else if reference_layout {
        empty_media_import_card(ui, ctx, editor, drop_hovered);
        rendered_empty_reference_card = true;
    } else {
        ui.strong("Choisis ou crée un montage pour gérer ses médias");
        ui.add_space(5.0);
        ui.label("L’import créera un montage dans le projet courant si nécessaire.");
    }

    if drop_hovered && !rendered_empty_reference_card {
        paint_media_drop_overlay(ui, drop_zone_rect);
    }
    if can_import && !dropped_files.is_empty() && pointer_in_drop_zone {
        editor.request_media_import_from_paths(dropped_files, ctx);
    }
}

fn view_toggle_button(ui: &mut egui::Ui, active: bool, glyph: &str, tooltip: &str) -> bool {
    ui.add(
        egui::Button::new(
            egui::RichText::new(glyph)
                .size(TEXT_SMALL + 1.0)
                .color(if active { ACCENT() } else { TEXT_MUTED() }),
        )
        .min_size(egui::vec2(24.0, 22.0))
        .fill(if active {
            STATUS_ACCENT_BG()
        } else {
            PANEL_RAISED()
        })
        .stroke(egui::Stroke::new(
            1.0,
            if active { ACCENT() } else { SEPARATOR() },
        )),
    )
    .on_hover_text(tooltip)
    .clicked()
}

fn request_and_fetch_texture(
    editor: &mut CompositionEditorState,
    asset: &CompositionAsset,
    path_checked: bool,
    is_unavailable: bool,
    ctx: &egui::Context,
) -> Option<egui::TextureHandle> {
    if path_checked && !is_unavailable {
        match asset.kind {
            CompositionAssetKind::Image => {
                editor.request_image_preview(&asset.asset_id, &asset.path, ctx)
            }
            CompositionAssetKind::Video => {
                editor.request_video_preview(&asset.asset_id, &asset.path, 0, ctx)
            }
            CompositionAssetKind::Audio => {
                if let Some(path) = asset.waveform_path.as_deref() {
                    editor.request_waveform_preview(&asset.asset_id, path, ctx);
                }
            }
        }
    }
    if !path_checked || is_unavailable {
        None
    } else {
        match asset.kind {
            CompositionAssetKind::Image | CompositionAssetKind::Video => {
                editor.video_preview_texture(&asset.asset_id).cloned()
            }
            CompositionAssetKind::Audio => editor.waveform_texture(&asset.asset_id).cloned(),
        }
    }
}

fn is_vectorizable_bitmap(asset: &CompositionAsset) -> bool {
    asset.kind == CompositionAssetKind::Image
        && std::path::Path::new(&asset.path)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
            .is_some_and(|ext| matches!(ext, "png" | "jpg" | "jpeg" | "webp"))
}

fn asset_kind_accent(kind: CompositionAssetKind) -> egui::Color32 {
    match kind {
        CompositionAssetKind::Video => CLIP_VIDEO_HEAD(),
        CompositionAssetKind::Image => CLIP_IMAGE_HEAD(),
        CompositionAssetKind::Audio => CLIP_AUDIO_HEAD(),
    }
}

fn asset_kind_short(kind: CompositionAssetKind) -> &'static str {
    match kind {
        CompositionAssetKind::Video => "VIDÉO",
        CompositionAssetKind::Image => "IMAGE",
        CompositionAssetKind::Audio => "AUDIO",
    }
}

#[allow(clippy::too_many_arguments)]
fn render_assets_grid(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    project_id: &str,
    composition_id: &str,
    assets: &[CompositionAsset],
    usage_counts: &HashMap<String, usize>,
    can_insert: bool,
    available_width: f32,
    vectorize_action_requested: &mut Option<super::super::app_state::VectorizeStudioAction>,
) {
    const GAP: f32 = 6.0;
    let cols = if available_width >= 430.0 {
        3
    } else if available_width >= 210.0 {
        2
    } else {
        1
    };
    let card_width = ((available_width - GAP * (cols - 1) as f32) / cols as f32).floor();

    let mut index = 0;
    while index < assets.len() {
        let current = &assets[index];
        let unavailable = editor
            .asset_path_unavailable(&current.asset_id, &current.path)
            .is_some();
        if unavailable {
            render_unavailable_asset_card(
                ui,
                ctx,
                editor,
                current,
                usage_counts.get(&current.asset_id).copied().unwrap_or(0),
            );
            ui.add_space(5.0);
            index += 1;
            continue;
        }

        let mut row_items: Vec<&CompositionAsset> = Vec::with_capacity(cols);
        while index < assets.len() && row_items.len() < cols {
            let candidate = &assets[index];
            if editor
                .asset_path_unavailable(&candidate.asset_id, &candidate.path)
                .is_some()
            {
                break;
            }
            row_items.push(candidate);
            index += 1;
        }

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for asset in row_items {
                render_asset_grid_card(
                    ui,
                    ctx,
                    editor,
                    list_id,
                    project_id,
                    composition_id,
                    asset,
                    usage_counts.get(&asset.asset_id).copied().unwrap_or(0),
                    can_insert,
                    card_width,
                    vectorize_action_requested,
                );
            }
        });
        ui.add_space(GAP);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_asset_grid_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    project_id: &str,
    composition_id: &str,
    asset: &CompositionAsset,
    usage_count: usize,
    can_insert: bool,
    card_width: f32,
    vectorize_action_requested: &mut Option<super::super::app_state::VectorizeStudioAction>,
) {
    let path_checked = editor.asset_path_status_checked(&asset.asset_id, &asset.path);
    let texture = request_and_fetch_texture(editor, asset, path_checked, false, ctx);
    let is_media_selected = editor.selected_media_asset_ids.contains(&asset.asset_id);

    let drag_id = egui::Id::new(("studio-media-asset-drag", list_id, asset.asset_id.as_str()));
    ui.interact(
        egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
        drag_id,
        egui::Sense::hover(),
    );

    let thumb_width = (card_width - 10.0).max(60.0);
    let thumb_height = (thumb_width * 9.0 / 16.0).clamp(54.0, 96.0);
    let mut thumbnail_rect = egui::Rect::NOTHING;

    let card = egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(
            if is_media_selected { 2.0 } else { 1.0 },
            if is_media_selected {
                CLIP_SEQUENCER_HEAD()
            } else {
                SEPARATOR()
            },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
        .inner_margin(egui::Margin::same(5))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(thumb_width);
                ui.spacing_mut().item_spacing.y = 4.0;
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(thumb_width, thumb_height),
                    egui::Sense::hover(),
                );
                thumbnail_rect = rect;
                paint_thumbnail_box(ui, rect, asset, texture.as_ref());

                // Badge durée (MM:SS) ou résolution en bas à gauche de la vignette
                let bottom_badge = match asset.kind {
                    CompositionAssetKind::Video | CompositionAssetKind::Audio => {
                        format_media_duration(asset.duration_us)
                    }
                    CompositionAssetKind::Image => format!("{}×{}", asset.width, asset.height),
                };
                paint_corner_pill(
                    ui,
                    rect.left_bottom() + egui::vec2(4.0, -4.0),
                    egui::Align2::LEFT_BOTTOM,
                    &bottom_badge,
                    egui::Color32::from_black_alpha(195),
                    None,
                    TEXT(),
                );

                // Badge d'utilisation timeline (×N) en haut à droite si posé sur la timeline
                if usage_count > 0 {
                    paint_corner_pill(
                        ui,
                        rect.right_top() + egui::vec2(-4.0, 4.0),
                        egui::Align2::RIGHT_TOP,
                        &format!("×{usage_count}"),
                        STATUS_ACCENT_BG(),
                        Some(ACCENT()),
                        ACCENT(),
                    );
                }

                ui.add_sized(
                    egui::vec2(thumb_width, 16.0),
                    egui::Label::new(
                        egui::RichText::new(&asset.name)
                            .size(TEXT_SMALL)
                            .color(TEXT()),
                    )
                    .truncate(),
                );
            });
        });

    let add_response = add_to_timeline_button(ui, thumbnail_rect, &asset.asset_id, can_insert);
    if add_response.clicked() {
        editor.insert_asset_at_playhead(&asset.asset_id, None);
    }

    let drag_response = ui.interact(card.response.rect, drag_id, egui::Sense::click_and_drag());
    if drag_response.clicked() && asset.kind == CompositionAssetKind::Image {
        let additive = ctx.input(|input| {
            input.modifiers.command || input.modifiers.ctrl || input.modifiers.shift
        });
        editor.toggle_media_asset_selection(&asset.asset_id, additive);
    }
    if drag_response.drag_started() {
        egui::DragAndDrop::set_payload(ctx, asset.asset_id.clone());
    }

    let hover_details = build_asset_tooltip(asset, usage_count);
    let drag_response = drag_response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(hover_details);

    attach_asset_context_menu(
        &drag_response,
        editor,
        project_id,
        composition_id,
        asset,
        path_checked,
        can_insert,
        vectorize_action_requested,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_asset_compact_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    project_id: &str,
    composition_id: &str,
    asset: &CompositionAsset,
    usage_count: usize,
    can_insert: bool,
    vectorize_action_requested: &mut Option<super::super::app_state::VectorizeStudioAction>,
) {
    let path_checked = editor.asset_path_status_checked(&asset.asset_id, &asset.path);
    let is_unavailable = editor
        .asset_path_unavailable(&asset.asset_id, &asset.path)
        .is_some();
    if is_unavailable {
        render_unavailable_asset_card(ui, ctx, editor, asset, usage_count);
        return;
    }

    let texture = request_and_fetch_texture(editor, asset, path_checked, false, ctx);
    let is_media_selected = editor.selected_media_asset_ids.contains(&asset.asset_id);

    let drag_id = egui::Id::new(("studio-media-asset-drag", list_id, asset.asset_id.as_str()));
    ui.interact(
        egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
        drag_id,
        egui::Sense::hover(),
    );

    let mut insert_clicked = false;
    let card = egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(
            if is_media_selected { 2.0 } else { 1.0 },
            if is_media_selected {
                CLIP_SEQUENCER_HEAD()
            } else {
                SEPARATOR()
            },
        ))
        .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (thumb_rect, _) =
                    ui.allocate_exact_size(egui::vec2(44.0, 28.0), egui::Sense::hover());
                paint_thumbnail_box(ui, thumb_rect, asset, texture.as_ref());

                let right_reserved = 30.0 + if usage_count > 0 { 30.0 } else { 0.0 };
                let text_width = (ui.available_width() - right_reserved).max(40.0);

                ui.allocate_ui_with_layout(
                    egui::vec2(text_width, 28.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&asset.name)
                                    .size(TEXT_SMALL)
                                    .strong()
                                    .color(TEXT()),
                            )
                            .truncate(),
                        );
                        let subtitle = match asset.kind {
                            CompositionAssetKind::Image => {
                                format!("IMAGE · {} × {} px", asset.width, asset.height)
                            }
                            CompositionAssetKind::Video => {
                                format!("VIDÉO · {}", format_media_duration(asset.duration_us))
                            }
                            CompositionAssetKind::Audio => {
                                format!("AUDIO · {}", format_media_duration(asset.duration_us))
                            }
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(subtitle)
                                    .size(TEXT_TINY)
                                    .color(TEXT_MUTED()),
                            )
                            .truncate(),
                        );
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let add_btn = ui
                        .add_enabled(
                            can_insert,
                            egui::Button::new(
                                egui::RichText::new("+")
                                    .size(14.0)
                                    .strong()
                                    .color(if can_insert { TEXT() } else { TEXT_DISABLED() }),
                            )
                            .min_size(egui::vec2(24.0, 24.0))
                            .corner_radius(egui::CornerRadius::same(12))
                            .fill(STATUS_ACCENT_BG())
                            .stroke(egui::Stroke::new(1.0, ACCENT())),
                        )
                        .on_hover_text("Ajouter au montage à la tête de lecture");
                    if add_btn.clicked() {
                        insert_clicked = true;
                    }

                    if usage_count > 0 {
                        egui::Frame::new()
                            .fill(STATUS_ACCENT_BG())
                            .stroke(egui::Stroke::new(1.0, ACCENT()))
                            .corner_radius(egui::CornerRadius::same(3))
                            .inner_margin(egui::Margin::symmetric(4, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("×{usage_count}"))
                                        .size(TEXT_TINY)
                                        .strong()
                                        .color(ACCENT()),
                                );
                            });
                    }
                });
            });
        });

    if insert_clicked {
        editor.insert_asset_at_playhead(&asset.asset_id, None);
    }

    let drag_response = ui.interact(card.response.rect, drag_id, egui::Sense::click_and_drag());
    if drag_response.clicked() && asset.kind == CompositionAssetKind::Image {
        let additive = ctx.input(|input| {
            input.modifiers.command || input.modifiers.ctrl || input.modifiers.shift
        });
        editor.toggle_media_asset_selection(&asset.asset_id, additive);
    }
    if drag_response.drag_started() {
        egui::DragAndDrop::set_payload(ctx, asset.asset_id.clone());
    }

    let hover_details = build_asset_tooltip(asset, usage_count);
    let drag_response = drag_response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(hover_details);

    attach_asset_context_menu(
        &drag_response,
        editor,
        project_id,
        composition_id,
        asset,
        path_checked,
        can_insert,
        vectorize_action_requested,
    );
}

#[allow(clippy::too_many_arguments)]
fn attach_asset_context_menu(
    response: &egui::Response,
    editor: &mut CompositionEditorState,
    project_id: &str,
    composition_id: &str,
    asset: &CompositionAsset,
    path_checked: bool,
    can_insert: bool,
    vectorize_action_requested: &mut Option<super::super::app_state::VectorizeStudioAction>,
) {
    response.context_menu(|menu| {
        if menu
            .add_enabled(
                can_insert,
                egui::Button::new("Ajouter à la tête de lecture"),
            )
            .clicked()
        {
            editor.insert_asset_at_playhead(&asset.asset_id, None);
            menu.close();
        }
        if is_vectorizable_bitmap(asset) {
            menu.separator();
            if menu
                .add_enabled(path_checked, egui::Button::new("Vectoriser (SVG)"))
                .on_hover_text(
                    "Prépare une vectorisation de cette image dans Scripts agents.",
                )
                .clicked()
            {
                *vectorize_action_requested =
                    Some(super::super::app_state::VectorizeStudioAction {
                        project_id: project_id.to_owned(),
                        composition_id: composition_id.to_owned(),
                        asset_id: asset.asset_id.clone(),
                        source_path: asset.path.clone(),
                        sha256: asset.sha256.clone(),
                    });
                menu.close();
            }
        }
    });
}

fn render_unavailable_asset_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    asset: &CompositionAsset,
    dependent_clip_count: usize,
) {
    let Some((missing, reason)) = editor
        .asset_path_unavailable(&asset.asset_id, &asset.path)
        .map(|(m, r)| (m, r.to_owned()))
    else {
        return;
    };
    let confirming_removal =
        editor.pending_missing_asset_removal() == Some(asset.asset_id.as_str());

    egui::Frame::new()
        .fill(STATUS_ERROR_BG())
        .stroke(egui::Stroke::new(1.0, WARNING()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
        .inner_margin(egui::Margin::same(7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.colored_label(
                    if missing { ERROR() } else { WARNING() },
                    egui::RichText::new(if missing {
                        "! FICHIER INTROUVABLE"
                    } else {
                        "! MÉDIA INACCESSIBLE"
                    })
                    .small()
                    .strong(),
                );
                ui.add(
                    egui::Label::new(egui::RichText::new(&asset.name).small().color(TEXT()))
                        .truncate(),
                );
            });
            let path_label = composition_asset_path_label(&asset.path);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(path_label)
                        .small()
                        .color(TEXT_MUTED()),
                )
                .truncate(),
            )
            .on_hover_text(format!("{reason}\n{}", asset.path));

            ui.add_space(4.0);
            if confirming_removal {
                ui.small(format!(
                    "Le retrait supprimera {dependent_clip_count} clip(s) de ce montage. Le fichier reste sur le disque."
                ));
                if editor.missing_asset_removal_check_pending(&asset.asset_id) {
                    ui.small("Vérification du fichier en cours…");
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !editor.read_only() && !editor.media_import_pending(),
                            egui::Button::new("Confirmer le retrait")
                                .small()
                                .min_size(egui::vec2(0.0, 24.0))
                                .fill(STATUS_ERROR_BG())
                                .stroke(egui::Stroke::new(1.0, ERROR())),
                        )
                        .clicked()
                    {
                        editor.remove_missing_asset(&asset.asset_id, ctx);
                    }
                    if ui
                        .add(
                            egui::Button::new("Annuler")
                                .small()
                                .min_size(egui::vec2(0.0, 24.0)),
                        )
                        .clicked()
                    {
                        editor.cancel_missing_asset_removal();
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !editor.read_only() && !editor.media_import_pending(),
                            egui::Button::new("Choisir un autre fichier…")
                                .small()
                                .min_size(egui::vec2(0.0, 24.0))
                                .fill(STATUS_ACCENT_BG())
                                .stroke(egui::Stroke::new(1.0, ACCENT())),
                        )
                        .on_hover_text("Parcourir et importer un nouveau fichier de même type.")
                        .clicked()
                    {
                        editor.request_missing_asset_replacement(&asset.asset_id, ctx);
                    }
                    if ui
                        .add_enabled(
                            !editor.read_only() && !editor.media_import_pending(),
                            egui::Button::new("Retirer du montage")
                                .small()
                                .min_size(egui::vec2(0.0, 24.0))
                                .fill(STATUS_ERROR_BG())
                                .stroke(egui::Stroke::new(1.0, ERROR())),
                        )
                        .on_hover_text(
                            "La confirmation précisera les clips retirés. Le fichier restera sur le disque.",
                        )
                        .clicked()
                    {
                        editor.request_missing_asset_removal_confirmation(&asset.asset_id);
                    }
                });
            }
        });
}

fn paint_thumbnail_box(
    ui: &egui::Ui,
    rect: egui::Rect,
    asset: &CompositionAsset,
    texture: Option<&egui::TextureHandle>,
) {
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(3), CANVAS());
    if let Some(texture) = texture {
        let size = texture.size_vec2();
        let scale = (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
        let image_rect = egui::Rect::from_center_size(rect.center(), size * scale);
        painter.image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            TEXTURE_TINT(),
        );
    } else {
        let accent = asset_kind_accent(asset.kind);
        painter.rect_filled(
            egui::Rect::from_min_max(rect.left_top(), egui::pos2(rect.left() + 3.0, rect.bottom())),
            egui::CornerRadius {
                nw: 3,
                sw: 3,
                ne: 0,
                se: 0,
            },
            accent,
        );
        if asset.kind == CompositionAssetKind::Audio && rect.height() >= 44.0 {
            const BARS: [f32; 11] = [
                0.22, 0.48, 0.34, 0.72, 0.92, 0.56, 0.84, 0.40, 0.64, 0.30, 0.20,
            ];
            let bar_w = 3.0;
            let bar_gap = 3.0;
            let total_w = BARS.len() as f32 * bar_w + (BARS.len() - 1) as f32 * bar_gap;
            let start_x = rect.center().x - total_w * 0.5;
            let max_h = (rect.height() * 0.44).max(10.0);
            let wave_color = alpha(accent, 95);
            for (i, amp) in BARS.iter().enumerate() {
                let x = start_x + i as f32 * (bar_w + bar_gap);
                let h = (max_h * amp).max(3.0);
                let bar_rect = egui::Rect::from_center_size(
                    egui::pos2(x + bar_w * 0.5, rect.center().y),
                    egui::vec2(bar_w, h),
                );
                painter.rect_filled(bar_rect, egui::CornerRadius::same(1), wave_color);
            }
        }
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            asset_kind_short(asset.kind),
            bold_font(ui.ctx(), TEXT_TINY),
            accent,
        );
    }
}

fn paint_corner_pill(
    ui: &egui::Ui,
    anchor: egui::Pos2,
    align: egui::Align2,
    text: &str,
    fill: egui::Color32,
    stroke: Option<egui::Color32>,
    text_color: egui::Color32,
) {
    let painter = ui.painter();
    let font = mono_font(ui.ctx(), TEXT_TINY);
    let galley = painter.layout_no_wrap(text.to_owned(), font, text_color);
    let size = galley.size() + egui::vec2(8.0, 4.0);
    let min = match align {
        egui::Align2::LEFT_BOTTOM => egui::pos2(anchor.x, anchor.y - size.y),
        egui::Align2::RIGHT_TOP => egui::pos2(anchor.x - size.x, anchor.y),
        egui::Align2::RIGHT_BOTTOM => egui::pos2(anchor.x - size.x, anchor.y - size.y),
        _ => anchor,
    };
    let rect = egui::Rect::from_min_size(min, size);
    painter.rect_filled(rect, egui::CornerRadius::same(3), fill);
    if let Some(stroke_color) = stroke {
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );
    }
    painter.galley(rect.center() - galley.size() * 0.5, galley, text_color);
}

fn build_asset_tooltip(asset: &CompositionAsset, usage_count: usize) -> String {
    let meta = match asset.kind {
        CompositionAssetKind::Image => format!("IMAGE · {} × {} px", asset.width, asset.height),
        CompositionAssetKind::Video => format!(
            "VIDÉO · {} ({:.2} s)",
            format_media_duration(asset.duration_us),
            asset.duration_us.max(0) as f64 / 1_000_000.0
        ),
        CompositionAssetKind::Audio => format!(
            "AUDIO · {} ({:.2} s)",
            format_media_duration(asset.duration_us),
            asset.duration_us.max(0) as f64 / 1_000_000.0
        ),
    };
    let usage = match usage_count {
        0 => "Non utilisé sur la timeline".to_owned(),
        1 => "Utilisé 1 fois sur la timeline".to_owned(),
        n => format!("Utilisé {n} fois sur la timeline"),
    };
    let hint = if asset.kind == CompositionAssetKind::Image {
        "Glisser sur la timeline · Ctrl/Cmd-clic pour multi-sélection · Clic droit : options"
    } else {
        "Glisser sur la timeline ou cliquer + pour insérer à la tête de lecture"
    };
    format!("{}\n{meta} · {usage}\n{hint}", asset.name)
}

pub(super) fn kind_filter(
    ui: &mut egui::Ui,
    assets: &[CompositionAsset],
) -> MediaAssetFilter {
    let id = egui::Id::new("studio-media-asset-kind-filter");
    let mut selected = ui
        .ctx()
        .data(|data| data.get_temp::<MediaAssetFilter>(id))
        .unwrap_or_default();
    let count = |kind: CompositionAssetKind| {
        assets.iter().filter(|asset| asset.kind == kind).count()
    };
    let options = [
        (MediaAssetFilter::All, format!("Tous ({})", assets.len())),
        (
            MediaAssetFilter::Video,
            format!("Vidéo ({})", count(CompositionAssetKind::Video)),
        ),
        (
            MediaAssetFilter::Image,
            format!("Images ({})", count(CompositionAssetKind::Image)),
        ),
        (
            MediaAssetFilter::Audio,
            format!("Audio ({})", count(CompositionAssetKind::Audio)),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (filter, label) in options {
            if ui.selectable_label(selected == filter, label).clicked() {
                selected = filter;
            }
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, selected));
    selected
}

pub(super) fn add_to_timeline_button(
    ui: &mut egui::Ui,
    thumbnail_rect: egui::Rect,
    asset_id: &str,
    enabled: bool,
) -> egui::Response {
    let rect = egui::Rect::from_center_size(
        thumbnail_rect.right_bottom() + egui::vec2(-13.0, -13.0),
        egui::vec2(22.0, 22.0),
    );
    let response = ui.interact(
        rect,
        egui::Id::new(("studio-media-add", asset_id)),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let fill = if response.hovered() && enabled {
        ACCENT()
    } else {
        STATUS_ACCENT_BG()
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(11), fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(11),
        egui::Stroke::new(1.0, ACCENT()),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "+",
        bold_font(ui.ctx(), 16.0),
        if enabled { TEXT() } else { TEXT_DISABLED() },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            enabled,
            "Ajouter au montage à la tête de lecture",
        )
    });
    let response = response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    });
    if enabled {
        response.on_hover_text("Ajouter au montage à la tête de lecture")
    } else {
        response.on_disabled_hover_text(
            "Le montage est en lecture seule ou une opération média est en cours.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{AudioClip, AudioClipKind, ImageClip, VideoClip};

    fn sample_asset(id: &str, kind: CompositionAssetKind, name: &str, duration_us: i64) -> CompositionAsset {
        CompositionAsset {
            asset_id: id.into(),
            kind,
            name: name.into(),
            path: format!("C:/tmp/{name}"),
            sha256: "0".repeat(64),
            duration_us,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        }
    }

    #[test]
    fn format_media_duration_renders_compact_timecode() {
        assert_eq!(format_media_duration(0), "00:00");
        assert_eq!(format_media_duration(21_350_000), "00:21");
        assert_eq!(format_media_duration(942_976_000), "15:43");
        assert_eq!(format_media_duration(3_725_000_000), "1:02:05");
    }

    #[test]
    fn auto_view_mode_uses_list_for_audio_and_grid_for_visuals() {
        assert_eq!(
            MediaViewMode::Auto.effective(MediaAssetFilter::Audio),
            EffectiveMediaView::List
        );
        assert_eq!(
            MediaViewMode::Auto.effective(MediaAssetFilter::All),
            EffectiveMediaView::Grid
        );
        assert_eq!(
            MediaViewMode::Auto.effective(MediaAssetFilter::Image),
            EffectiveMediaView::Grid
        );
        assert_eq!(
            MediaViewMode::Grid.effective(MediaAssetFilter::Audio),
            EffectiveMediaView::Grid
        );
    }

    #[test]
    fn filter_and_sort_supports_search_and_unused_first() {
        let assets = vec![
            sample_asset("a1", CompositionAssetKind::Audio, "narration-v2.mp3", 942_000_000),
            sample_asset("a2", CompositionAssetKind::Audio, "ambiance.wav", 12_000_000),
            sample_asset("v1", CompositionAssetKind::Video, "drone-lac.mp4", 45_000_000),
        ];
        let mut usage = HashMap::new();
        usage.insert("a1".to_owned(), 2);

        let unused_first = filter_and_sort_assets(
            &assets,
            MediaAssetFilter::Audio,
            "",
            MediaSortOrder::UnusedFirst,
            &usage,
        );
        assert_eq!(unused_first.len(), 2);
        assert_eq!(unused_first[0].asset_id, "a2");
        assert_eq!(unused_first[1].asset_id, "a1");

        let searched = filter_and_sort_assets(
            &assets,
            MediaAssetFilter::All,
            "DRONE",
            MediaSortOrder::Default,
            &usage,
        );
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].asset_id, "v1");
    }

    #[test]
    fn asset_usage_counts_aggregates_video_image_and_audio_clips() {
        let mut comp = Composition::blank("proj", "Test");
        comp.video_clips.push(VideoClip {
            clip_id: "c1".into(),
            asset_id: "v1".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "c2".into(),
            asset_id: "v1".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        comp.image_clips.push(ImageClip {
            clip_id: "i1".into(),
            asset_id: "img1".into(),
            track_id: "track-1".into(),
            start_us: 2_000_000,
            duration_us: 1_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        comp.audio_clips.push(AudioClip {
            clip_id: "a1".into(),
            asset_id: "aud1".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });

        let counts = asset_usage_counts(&comp);
        assert_eq!(counts.get("v1"), Some(&2));
        assert_eq!(counts.get("img1"), Some(&1));
        assert_eq!(counts.get("aud1"), Some(&1));
        assert_eq!(counts.get("unused"), None);
    }
}
