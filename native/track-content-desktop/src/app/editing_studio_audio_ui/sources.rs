use super::super::{
    app_state::{AudacityUiState, EditingStudioUiState, ScriptUiState},
    editing_studio_text_audio_ui::{seconds, set_playhead},
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{AudioClipKind, Workspace as StudioWorkspace};

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AudioLeftTab {
    Sources,
    Audacity,
    ScriptCues,
    Skills,
    Library,
    Voice,
}

const AUDACITY_SOURCES_REQUEST_ID: &str = "audio-sources-audacity-request";

#[derive(Clone, Default)]
pub enum AudacitySourcesRequest {
    #[default]
    ChooseProjectFile,
    Plan(String),
    Run(String),
    RetryRegistration {
        project_id: String,
        run_id: String,
    },
    Artifact {
        run_id: String,
        artifact_id: String,
        storage_ref: String,
        name: String,
        sha256: String,
        action: super::super::script_ui::ScriptArtifactIoAction,
    },
    RetryArtifactIo,
}

pub fn take_audacity_sources_request(
    ctx: &egui::Context,
) -> Option<AudacitySourcesRequest> {
    ctx.data_mut(|data| data.remove_temp(egui::Id::new(AUDACITY_SOURCES_REQUEST_ID)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceFilter {
    All,
    Voice,
    Music,
    Effects,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortOption {
    Name,
    Duration,
    Type,
}

// ── Panel container ──────────────────────────────────────────────────────────

pub(super) fn audio_sources_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    audacity: &mut AudacityUiState,
    scripts: &mut ScriptUiState,
    width: f32,
    roomier_cards: bool,
) {
    let active_tab: AudioLeftTab = if editor_ui.audio_skills_open {
        AudioLeftTab::Skills
    } else {
        ui.data_mut(|data| {
            data.get_temp::<AudioLeftTab>(egui::Id::new("audio-left-tab"))
                .unwrap_or(AudioLeftTab::Sources)
        })
    };

    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(0))
        .show(ui, |ui| {
            ui.set_width(width.max(100.0));
            ui.set_height(ui.available_height());

            // ── Tab bar ──────────────────────────────────────────────────
            let tab_ids: egui::Id = egui::Id::new("audio-left-tab");
            let items = [
                super::super::editing_studio_tab_bar::StudioTabItem {
                    value: AudioLeftTab::Sources,
                    label: "Sources",
                    tooltip: None,
                },
                super::super::editing_studio_tab_bar::StudioTabItem {
                    value: AudioLeftTab::Audacity,
                    label: "Audacity",
                    tooltip: None,
                },
                super::super::editing_studio_tab_bar::StudioTabItem {
                    value: AudioLeftTab::ScriptCues,
                    label: "Repères",
                    tooltip: None,
                },
                super::super::editing_studio_tab_bar::StudioTabItem {
                    value: AudioLeftTab::Skills,
                    label: "Skills",
                    tooltip: None,
                },
                super::super::editing_studio_tab_bar::StudioTabItem {
                    value: AudioLeftTab::Library,
                    label: "Bibliothèque",
                    tooltip: None,
                },
                super::super::editing_studio_tab_bar::StudioTabItem {
                    value: AudioLeftTab::Voice,
                    label: "Voix",
                    tooltip: None,
                },
            ];
            let (clicked, _) = super::super::editing_studio_tab_bar::studio_panel_tab_bar(
                ui,
                "audio-workspace-tabs",
                &items,
                Some(active_tab),
            );
            if let Some(tab) = clicked {
                if active_tab != tab {
                    editor_ui.audio_skills_open = tab == AudioLeftTab::Skills;
                    ui.data_mut(|d| d.insert_temp(tab_ids, tab));
                }
            }

            // ── Tab content ──────────────────────────────────────────────
            super::super::editing_studio_tab_bar::studio_panel_body(ui, |ui| {
                match active_tab {
                    AudioLeftTab::Sources => {
                        egui::ScrollArea::vertical()
                            .id_salt("audio-sources-list-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let roomy_controls = roomier_cards && ui.available_width() >= 520.0;
                                audio_sources_list(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    roomier_cards,
                                    roomy_controls,
                                );
                            });
                    }
                    AudioLeftTab::Audacity => {
                        egui::ScrollArea::vertical()
                            .id_salt("audio-sources-audacity-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                audacity_sources_tab(
                                    ui,
                                    ctx,
                                    workspace,
                                    project_title,
                                    audacity,
                                    scripts,
                                );
                            });
                    }
                    AudioLeftTab::ScriptCues => {
                        egui::ScrollArea::vertical()
                            .id_salt("audio-script-cues-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                audio_script_cues(ui, workspace, editor_ui);
                            });
                    }
                    AudioLeftTab::Skills => {
                        super::super::editing_studio_skills_ui::audio_skills_panel_contents(
                            ui, ctx, workspace, editor_ui,
                        );
                    }
                    AudioLeftTab::Library => {
                        library_tab(ui);
                    }
                    AudioLeftTab::Voice => {
                        super::tts_generation::render_voice_generator_tab_content(
                            ui, ctx, workspace, editor_ui,
                        );
                    }
                }
            });
        });
}


// ── Sources list ─────────────────────────────────────────────────────────────

fn audio_sources_list(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    roomier_cards: bool,
    roomy_controls: bool,
) {
    let clips = workspace
        .composition
        .active
        .as_ref()
        .map(|c| c.audio_clips.clone())
        .unwrap_or_default();

    super::project_results::render_project_audio_results(ui, ctx, workspace, editor_ui);
    ui.add_space(8.0);

    // ── Empty state ──────────────────────────────────────────────────────
    if clips.is_empty() {
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("Aucun clip audio dans la composition.")
                .small()
                .color(TEXT_MUTED()),
        );
        return;
    }

    // ── Pre-loop: request waveform previews for every asset that has one ─
    // Collect (asset_id, path) pairs first to avoid holding an immutable borrow
    // on `workspace.composition.active` while calling the mutable `request_waveform_preview`.
    {
        let waveform_requests: Vec<(String, String)> = workspace
            .composition
            .active
            .as_ref()
            .map(|comp| {
                clips
                    .iter()
                    .filter_map(|clip| {
                        comp.asset(&clip.asset_id)
                            .and_then(|a| a.waveform_path.as_ref())
                            .map(|p| (clip.asset_id.clone(), p.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (asset_id, path) in waveform_requests {
            workspace
                .composition
                .request_waveform_preview(&asset_id, &path, ctx);
        }
    }

    // ── Search + sort bar ────────────────────────────────────────────────
    let search_id = egui::Id::new("audio-sources-search");
    let mut search_query: String =
        ui.data_mut(|d| d.get_temp::<String>(search_id).unwrap_or_default());

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = if roomy_controls { 8.0 } else { 4.0 };
        let reserved_for_sort = if roomy_controls { 112.0 } else { 108.0 };
        let search_width = (ui.available_width() - reserved_for_sort).max(72.0);
        ui.add(
            egui::TextEdit::singleline(&mut search_query)
                .id(egui::Id::new("audio-sources-search-input"))
                .hint_text("Rechercher\u{2026}")
                .desired_width(search_width),
        );
        sort_dropdown(ui);
    });
    ui.data_mut(|d| d.insert_temp(search_id, search_query.clone()));

    ui.add_space(4.0);

    // ── Filter counters ──────────────────────────────────────────────────
    let voice_count = clips
        .iter()
        .filter(|c| c.kind == AudioClipKind::Voiceover)
        .count();
    let music_count = clips
        .iter()
        .filter(|c| c.kind == AudioClipKind::Music)
        .count();
    let effect_count = clips
        .iter()
        .filter(|c| c.kind == AudioClipKind::Effect)
        .count();

    let filter_id = egui::Id::new("audio-source-filter");
    let mut filter: SourceFilter = ui.data_mut(|d| {
        d.get_temp::<SourceFilter>(filter_id)
            .unwrap_or(SourceFilter::All)
    });

    // Build filter labels with live counters (owned Strings, no leak).
    let filter_labels = [
        (SourceFilter::All, format!("Tout {}", clips.len())),
        (SourceFilter::Voice, format!("Voix {voice_count}")),
        (SourceFilter::Music, format!("Musique {music_count}")),
        (SourceFilter::Effects, format!("Effets {effect_count}")),
    ];

    // Pastilles segmentées avec retour à la ligne si le panneau est étroit.
    let filter_options: Vec<(SourceFilter, &str)> = filter_labels
        .iter()
        .map(|(kind, label)| (*kind, label.as_str()))
        .collect();
    super::widgets::segmented(ui, &mut filter, &filter_options);
    ui.data_mut(|d| d.insert_temp(filter_id, filter));

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);

    // ── Ducking / asset-name lookup tables ───────────────────────────────
    let ducking_clip_ids: std::collections::BTreeSet<String> = workspace
        .composition
        .active
        .as_ref()
        .map(|c| {
            c.text_audio
                .audio
                .iter()
                .filter(|t| t.ducking.is_some())
                .map(|t| t.clip_id.clone())
                .collect()
        })
        .unwrap_or_default();

    let asset_names: std::collections::BTreeMap<String, String> = workspace
        .composition
        .active
        .as_ref()
        .map(|c| {
            c.assets
                .iter()
                .map(|a| (a.asset_id.clone(), a.name.clone()))
                .collect()
        })
        .unwrap_or_default();

    // ── Filter by kind ───────────────────────────────────────────────────
    let mut filtered: Vec<_> = clips
        .iter()
        .filter(|clip| match filter {
            SourceFilter::All => true,
            SourceFilter::Voice => clip.kind == AudioClipKind::Voiceover,
            SourceFilter::Music => clip.kind == AudioClipKind::Music,
            SourceFilter::Effects => clip.kind == AudioClipKind::Effect,
        })
        .collect();

    // ── Filter by search query ───────────────────────────────────────────
    let query_lower = search_query.to_lowercase();
    if !query_lower.is_empty() {
        filtered.retain(|clip| {
            let name = asset_names
                .get(&clip.asset_id)
                .map(|s| s.as_str())
                .unwrap_or("");
            name.to_lowercase().contains(&query_lower)
                || clip.kind.label().to_lowercase().contains(&query_lower)
        });
    }

    // ── Sort ─────────────────────────────────────────────────────────────
    let sort: SortOption = ui.data_mut(|d| {
        d.get_temp::<SortOption>(egui::Id::new("audio-sort"))
            .unwrap_or(SortOption::Name)
    });
    match sort {
        SortOption::Name => {
            filtered.sort_by(|a, b| {
                let na = asset_names
                    .get(&a.asset_id)
                    .map(|s| s.as_str())
                    .unwrap_or("");
                let nb = asset_names
                    .get(&b.asset_id)
                    .map(|s| s.as_str())
                    .unwrap_or("");
                na.cmp(nb)
            });
        }
        SortOption::Duration => {
            filtered.sort_by_key(|c| c.duration_us);
        }
        SortOption::Type => {
            filtered.sort_by(|a, b| a.kind.label().cmp(b.kind.label()));
        }
    }

    // ── Render clip cards ────────────────────────────────────────────────
    for clip in &filtered {
        clip_card(
            ui,
            workspace,
            clip,
            &asset_names,
            &ducking_clip_ids,
            roomier_cards,
        );
        ui.add_space(if roomier_cards { 6.0 } else { 3.0 });
    }
}

fn audacity_sources_tab(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    audacity: &mut AudacityUiState,
    scripts: &mut ScriptUiState,
) {
    let project_is_active = !workspace.project_id.trim().is_empty();
    let state_matches_project = audacity.loaded_project_id == workspace.project_id;
    let can_read_link = scripts.catalog.iter().any(|script| {
        script.get("id").and_then(serde_json::Value::as_str) == Some("audacity.link-status")
    });
    let can_read_runs = scripts.catalog.iter().any(|script| {
        script.get("id").and_then(serde_json::Value::as_str) == Some("audacity.watch-status")
    });
    let can_inspect = scripts.catalog.iter().any(|script| {
        script.get("id").and_then(serde_json::Value::as_str) == Some("audacity.project-info")
    });
    let can_preflight = scripts.catalog.iter().any(|script| {
        script.get("id").and_then(serde_json::Value::as_str)
            == Some("audacity.link-preflight")
    });
    let can_save_link = scripts.catalog.iter().any(|script| {
        script.get("id").and_then(serde_json::Value::as_str) == Some("audacity.link-save")
    });
    let can_load_run_files = scripts.catalog.iter().any(|script| {
        script.get("id").and_then(serde_json::Value::as_str) == Some("audacity.run-files")
    });
    let linked_project = state_matches_project
        .then(|| audacity.link_status.as_ref())
        .flatten()
        .and_then(|status| status.get("link"))
        .filter(|link| !link.is_null())
        .cloned();
    let audacity_title = super::super::TrackContentApp::audacity_file_title(&audacity.project_path);
    let title_matches = !project_title.trim().is_empty() && audacity_title == project_title;

    ui.label(egui::RichText::new("Projet Audacity lié").strong());
    if !project_is_active {
        ui.colored_label(WARNING(), "Choisis un projet Desktop avant de lier Audacity.");
    } else if !state_matches_project {
        ui.small("Chargement des informations Audacity du projet actif…");
    } else if let Some(link) = linked_project.as_ref() {
        ui.monospace(
            link.get("projectPath")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Chemin absent"),
        );
        ui.small(format!(
            "Piste liée : {}",
            link.get("selectedTrackName")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("piste inconnue")
        ));
    } else {
        ui.small("Aucune liaison Audacity n’est enregistrée pour ce projet.");
    }

    ui.horizontal_wrapped(|ui| {
        if ui.button("Choisir un fichier .aup3…").clicked() {
            queue_audacity_sources_request(ctx, AudacitySourcesRequest::ChooseProjectFile);
        }
        if ui
            .add_enabled(
                project_is_active && can_read_link,
                egui::Button::new("Relire la liaison"),
            )
            .clicked()
        {
            queue_audacity_sources_request(
                ctx,
                AudacitySourcesRequest::Plan("audacity.link-status".to_owned()),
            );
        }
        if ui
            .add_enabled(
                project_is_active && can_read_runs,
                egui::Button::new("Actualiser les prises"),
            )
            .clicked()
        {
            queue_audacity_sources_request(
                ctx,
                AudacitySourcesRequest::Plan("audacity.watch-status".to_owned()),
            );
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.label("Version Audacity");
        egui::ComboBox::from_id_salt("audio-sources-audacity-version")
            .selected_text(audacity.app_version.as_str())
            .show_ui(ui, |ui| {
                let changed = ui
                    .selectable_value(&mut audacity.app_version, "3.7.x".to_owned(), "3.7.x")
                    .changed()
                    | ui
                        .selectable_value(&mut audacity.app_version, "4.x".to_owned(), "4.x")
                        .changed();
                if changed {
                    invalidate_audacity_source_inputs(audacity, scripts);
                }
            });
    });

    let mut path = audacity.project_path.clone();
    if ui
        .add(
            egui::TextEdit::singleline(&mut path)
                .hint_text("Chemin exact du projet Audacity .aup3")
                .desired_width(ui.available_width()),
        )
        .changed()
    {
        audacity.project_path = path;
        audacity.io.path_validation = None;
        audacity.project_info = None;
        audacity.link_preflight = None;
        audacity.run_files_result = None;
        invalidate_audacity_source_inputs(audacity, scripts);
    }
    let path_is_valid = audacity.io.path_validation.as_ref().is_some_and(|validation| {
        validation.project_id == workspace.project_id
            && validation.path == audacity.project_path
            && validation.result.is_ok()
    });
    if let Some(validation) = audacity.io.path_validation.as_ref().filter(|validation| {
        validation.project_id == workspace.project_id && validation.path == audacity.project_path
    }) {
        match &validation.result {
            Ok(_) => ui.colored_label(crate::ui_theme::success(ui), "Fichier .aup3 vérifié."),
            Err(error) => ui.colored_label(crate::ui_theme::error(ui), error),
        };
    } else if !audacity.project_path.is_empty() {
        ui.small("Vérification locale du fichier en cours…");
    }
    if path_is_valid && !title_matches {
        ui.colored_label(
            WARNING(),
            format!("Le nom « {audacity_title} » doit correspondre exactement à « {project_title} »."),
        );
    }

    ui.horizontal_wrapped(|ui| {
        for (script_id, label) in [
            ("audacity.project-info", "Inspecter les pistes"),
            ("audacity.link-preflight", "Précontrôler la liaison"),
        ] {
            if ui
                .add_enabled(
                    project_is_active
                        && path_is_valid
                        && title_matches
                        && if script_id == "audacity.project-info" {
                            can_inspect
                        } else {
                            can_preflight
                        },
                    egui::Button::new(label),
                )
                .clicked()
            {
                queue_audacity_sources_request(
                    ctx,
                    AudacitySourcesRequest::Plan(script_id.to_owned()),
                );
            }
        }
    });

    if let Some(project_info) = audacity.project_info.as_ref() {
        let tracks = project_info
            .get("tracks")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let selected_track = tracks
            .iter()
            .find(|track| {
                track.get("trackId").and_then(serde_json::Value::as_str)
                    == Some(audacity.selected_track_id.as_str())
            })
            .and_then(|track| track.get("name"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Choisir une piste…");
        egui::ComboBox::from_id_salt("audio-sources-audacity-track")
            .selected_text(selected_track)
            .show_ui(ui, |ui| {
                for track in tracks {
                    let id = track
                        .get("trackId")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default();
                    let name = track
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("Piste sans nom");
                    if !id.is_empty()
                        && ui
                            .selectable_value(
                                &mut audacity.selected_track_id,
                                id.to_owned(),
                                name,
                            )
                            .changed()
                    {
                        audacity.link_preflight = None;
                        invalidate_audacity_source_inputs(audacity, scripts);
                    }
                }
            });
    }
    if let Some(preflight) = audacity.link_preflight.as_ref() {
        ui.small(format!(
            "Précontrôle de liaison : {}",
            preflight
                .get("status")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("résultat reçu")
        ));
    }
    let has_matching_preflight = audacity.link_preflight.as_ref().is_some_and(|preflight| {
        preflight.get("projectPath").and_then(serde_json::Value::as_str)
            == Some(audacity.project_path.as_str())
            && preflight.get("title").and_then(serde_json::Value::as_str)
                == Some(project_title)
            && preflight.get("appVersion").and_then(serde_json::Value::as_str)
                == Some(audacity.app_version.as_str())
    });
    if ui
        .add_enabled(
            path_is_valid
                && title_matches
                && !audacity.selected_track_id.is_empty()
                && has_matching_preflight
                && can_save_link,
            egui::Button::new("Enregistrer la liaison Audacity…"),
        )
        .clicked()
    {
        queue_audacity_sources_request(
            ctx,
            AudacitySourcesRequest::Plan("audacity.link-save".to_owned()),
        );
    }

    ui.separator();
    ui.label(egui::RichText::new("Prises et sorties").strong());
    if let Some(status) = audacity.watch_status.as_ref() {
        let runs = status
            .get("runs")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let selected_run = runs
            .iter()
            .find(|run| {
                run.get("runId").and_then(serde_json::Value::as_str)
                    == Some(audacity.selected_run_id.as_str())
            })
            .map(|run| {
                format!(
                    "{} · {}",
                    run.get("selectedTrackName")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("piste"),
                    run.get("state")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("état inconnu")
                )
            })
            .unwrap_or_else(|| "Choisir une prise…".to_owned());
        egui::ComboBox::from_id_salt("audio-sources-audacity-run")
            .selected_text(selected_run)
            .show_ui(ui, |ui| {
                for run in runs {
                    let id = run
                        .get("runId")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default();
                    if id.is_empty() {
                        continue;
                    }
                    let label = format!(
                        "{} · {}",
                        run.get("selectedTrackName")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("piste"),
                        run.get("state")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("état inconnu")
                    );
                    if ui
                        .selectable_value(&mut audacity.selected_run_id, id.to_owned(), label)
                        .changed()
                    {
                        audacity.run_files_result = None;
                        invalidate_audacity_source_inputs(audacity, scripts);
                    }
                }
            });
    } else {
        ui.small("Actualise les prises après avoir lié le projet Audacity.");
    }
    let selected_run = audacity
        .watch_status
        .as_ref()
        .and_then(|status| status.get("runs"))
        .and_then(serde_json::Value::as_array)
        .and_then(|runs| {
            runs.iter().find(|run| {
                run.get("runId").and_then(serde_json::Value::as_str)
                    == Some(audacity.selected_run_id.as_str())
            })
        })
        .cloned();
    if let Some(run) = selected_run.as_ref() {
        let variants = run
            .get("variants")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !variants.is_empty() {
            egui::ComboBox::from_id_salt("audio-sources-audacity-variant")
                .selected_text(if audacity.variant_profile.is_empty() {
                    "Choisir une variante prête…"
                } else {
                    audacity.variant_profile.as_str()
                })
                .show_ui(ui, |ui| {
                    for variant in &variants {
                        let profile = variant
                            .get("profile")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default();
                        if !profile.is_empty()
                            && ui
                                .selectable_value(
                                    &mut audacity.variant_profile,
                                    profile.to_owned(),
                                    format!(
                                        "{} · {}",
                                        profile,
                                        variant
                                            .get("state")
                                            .and_then(serde_json::Value::as_str)
                                            .unwrap_or("état inconnu")
                                    ),
                                )
                                .changed()
                        {
                            audacity.approved_variant_profile.clear();
                            audacity.audio_approved = false;
                            audacity.transcription_approved = false;
                            audacity.capcut_preflight = None;
                            audacity.review = Default::default();
                            invalidate_audacity_source_inputs(audacity, scripts);
                        }
                    }
                });
        }
        ui.horizontal_wrapped(|ui| {
            if audacity.review.awaits_validation {
                ui.colored_label(WARNING(), "Cette prise attend l’approbation Desktop.");
            } else if audacity.review.run_approved {
                ui.colored_label(crate::ui_theme::success(ui), "Prise approuvée dans Audacity.");
            }
            if audacity.review.variant_ready {
                ui.small("Variante prête.");
            } else if !audacity.variant_profile.is_empty() {
                ui.colored_label(WARNING(), "La variante choisie n’est pas prête.");
            }
        });
        let audio_approval_changed = ui
            .add_enabled(
                audacity.review.variant_ready,
                egui::Checkbox::new(&mut audacity.audio_approved, "J’approuve cette sortie audio"),
            )
            .changed();
        if audio_approval_changed {
            audacity.approved_variant_profile = if audacity.audio_approved {
                audacity.variant_profile.clone()
            } else {
                String::new()
            };
            audacity.capcut_preflight = None;
            invalidate_audacity_source_inputs(audacity, scripts);
        }
        ui.add_enabled_ui(audacity.review.transcription_complete, |ui| {
            if ui
                .checkbox(
                    &mut audacity.transcription_approved,
                    "J’approuve la transcription et ses timecodes",
                )
                .changed()
            {
                invalidate_audacity_source_inputs(audacity, scripts);
            }
        });
        if !audacity.review.transcription_complete {
            ui.small("La transcription ne peut être approuvée qu’une fois ses timecodes complets.");
        }
        let can_approve = audacity.review.awaits_validation
            && audacity.review.variant_ready
            && audacity.audio_approved
            && scripts.catalog.iter().any(|script| {
                script.get("id").and_then(serde_json::Value::as_str)
                    == Some("audacity.run-approve")
            });
        if ui
            .add_enabled(can_approve, egui::Button::new("Précontrôler les approbations séparées"))
            .clicked()
        {
            queue_audacity_sources_request(
                ctx,
                AudacitySourcesRequest::Plan("audacity.run-approve".to_owned()),
            );
        }
        let can_preflight_capcut = audacity.review.run_approved
            && audacity.review.audio_approval_matches
            && scripts.catalog.iter().any(|script| {
                script.get("id").and_then(serde_json::Value::as_str)
                    == Some("audacity.capcut-preflight")
            });
        if ui
            .add_enabled(
                can_preflight_capcut,
                egui::Button::new("Précontrôler le raccord CapCut"),
            )
            .clicked()
        {
            queue_audacity_sources_request(
                ctx,
                AudacitySourcesRequest::Plan("audacity.capcut-preflight".to_owned()),
            );
        }
        let can_apply_capcut = audacity.review.run_approved
            && audacity.review.audio_approval_matches
            && audacity.review.capcut_preflight_matches
            && scripts.catalog.iter().any(|script| {
                script.get("id").and_then(serde_json::Value::as_str)
                    == Some("audacity.capcut-apply")
            });
        if ui
            .add_enabled(can_apply_capcut, egui::Button::new("Précontrôler l’écriture CapCut"))
            .clicked()
        {
            queue_audacity_sources_request(
                ctx,
                AudacitySourcesRequest::Plan("audacity.capcut-apply".to_owned()),
            );
        }
    }
    if ui
        .add_enabled(
            linked_project.is_some() && !audacity.selected_run_id.is_empty() && can_load_run_files,
            egui::Button::new("Charger les sorties de cette prise"),
        )
        .clicked()
    {
        queue_audacity_sources_request(
            ctx,
            AudacitySourcesRequest::Plan("audacity.run-files".to_owned()),
        );
    }
    if let Some(result) = audacity.run_files_result.as_ref() {
        let result_matches_run = result
            .get("format")
            .and_then(serde_json::Value::as_str)
            == Some("track-content-audacity-run-files-v1")
            && result.get("runId").and_then(serde_json::Value::as_str)
                == Some(audacity.selected_run_id.as_str());
        if result_matches_run {
            let registration_key = (
                workspace.project_id.clone(),
                audacity.selected_run_id.clone(),
            );
            if let Some(error) = audacity.io.registration_errors.get(&registration_key) {
                ui.colored_label(crate::ui_theme::error(ui), error);
                if ui.button("Réessayer l’inscription du résultat Audacity").clicked() {
                    queue_audacity_sources_request(
                        ctx,
                        AudacitySourcesRequest::RetryRegistration {
                            project_id: registration_key.0.clone(),
                            run_id: registration_key.1.clone(),
                        },
                    );
                }
            }
            let files = result
                .get("files")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default();
            if files.is_empty() {
                ui.small("Aucune sortie n’est disponible pour cette prise.");
            }
            for file in files {
                let name = file
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Fichier sans nom");
                let available = file
                    .get("available")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let is_audio = file
                    .get("mimeType")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|mime| mime.starts_with("audio/"));
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(name).strong());
                    ui.small(format!(
                        "{} octets",
                        file.get("sizeBytes")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0)
                    ));
                    if !available {
                        ui.colored_label(
                            WARNING(),
                            file.get("error")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("Fichier indisponible"),
                        );
                    } else if is_audio {
                        if let Some(path) = file
                            .get("storageRef")
                            .and_then(serde_json::Value::as_str)
                        {
                            ui.monospace(path);
                        }
                        let can_import = audacity.review.run_approved
                            && audacity.review.audio_approval_matches
                            && workspace.composition.active.is_some()
                            && !workspace.composition.read_only()
                            && !workspace.composition.media_import_pending();
                        if ui
                            .add_enabled(can_import, egui::Button::new("Importer une sortie audio…"))
                            .on_hover_text("Importe seulement une variante audio prête et approuvée pour cette prise; le sélecteur natif vérifie ensuite le fichier.")
                            .clicked()
                        {
                            workspace
                                .composition
                                .request_audio_import(AudioClipKind::Music, ctx);
                        }
                    }
                    if available {
                        let storage_ref = file
                            .get("storageRef")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default();
                        let sha256 = file
                            .get("sha256")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default();
                        let artifact_id = file
                            .get("artifactId")
                            .and_then(serde_json::Value::as_str)
                            .filter(|value| !value.is_empty())
                            .unwrap_or(storage_ref);
                        if !storage_ref.is_empty() && !artifact_id.is_empty() && !sha256.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                let run_id = audacity.selected_run_id.clone();
                                let name = name.to_owned();
                                let make_request = |action| AudacitySourcesRequest::Artifact {
                                    run_id: run_id.clone(),
                                    artifact_id: artifact_id.to_owned(),
                                    storage_ref: storage_ref.to_owned(),
                                    name: name.clone(),
                                    sha256: sha256.to_owned(),
                                    action,
                                };
                                if ui.small_button("Ouvrir").clicked() {
                                    queue_audacity_sources_request(
                                        ctx,
                                        make_request(super::super::script_ui::ScriptArtifactIoAction::Open),
                                    );
                                }
                                if file
                                    .get("mimeType")
                                    .and_then(serde_json::Value::as_str)
                                    .is_some_and(|mime| mime.starts_with("text/") || mime.contains("json"))
                                    && ui.small_button("Copier le texte").clicked()
                                {
                                    queue_audacity_sources_request(
                                        ctx,
                                        make_request(super::super::script_ui::ScriptArtifactIoAction::CopyText),
                                    );
                                }
                                if ui.small_button("Enregistrer une copie…").clicked() {
                                    queue_audacity_sources_request(
                                        ctx,
                                        make_request(super::super::script_ui::ScriptArtifactIoAction::Export(None)),
                                    );
                                }
                            });
                        }
                    }
                });
                if available {
                    if let Some(sha256) = file
                        .get("sha256")
                        .and_then(serde_json::Value::as_str)
                    {
                        ui.small(format!("SHA-256 {sha256}"));
                    }
                }
            }
        } else {
            ui.small("Le résultat affiché ne correspond plus à la prise sélectionnée.");
        }
    }

    render_audacity_action_controls(ui, ctx, &workspace.project_id, scripts);
    if super::super::script_ui::script_artifact_io_status_ui(
        ui,
        &mut scripts.artifact_io,
        &workspace.project_id,
        &audacity.selected_run_id,
    ) {
        queue_audacity_sources_request(ctx, AudacitySourcesRequest::RetryArtifactIo);
    }
    if let Some(error) = audacity.io.error.as_ref() {
        ui.colored_label(crate::ui_theme::error(ui), error);
    }
}

fn render_audacity_action_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    project_id: &str,
    scripts: &mut ScriptUiState,
) {
    let Some(script_id) = scripts.selected_id.strip_prefix("audacity.").map(|_| scripts.selected_id.clone()) else {
        return;
    };
    let current_inputs = serde_json::json!(scripts.inputs);
    let plan_matches = scripts.plan.as_ref().is_some_and(|plan| {
        plan.pointer("/script/id").and_then(serde_json::Value::as_str) == Some(script_id.as_str())
            && scripts.plan_project_id == project_id
            && plan.get("resolved_inputs") == Some(&current_inputs)
    });
    if let Some(plan) = scripts.plan.as_ref().filter(|_| plan_matches) {
        ui.collapsing("Précontrôle", |ui| {
            ui.monospace(serde_json::to_string_pretty(plan).unwrap_or_default());
        });
    }
    if scripts.plan_pending {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.small("Précontrôle Audacity en cours…");
        });
    }
    if let Some(run) = scripts.run.as_ref().filter(|run| {
        run.get("scriptId")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|id| id.starts_with("audacity."))
            && run.get("projectId").and_then(serde_json::Value::as_str) == Some(project_id)
    }) {
        ui.horizontal_wrapped(|ui| {
            ui.small(format!(
                "{} · {}",
                run.get("scriptId")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Action Audacity"),
                run.get("status")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("état inconnu")
            ));
            if matches!(
                run.get("status").and_then(serde_json::Value::as_str),
                Some("queued" | "running")
            ) {
                ui.spinner();
            }
        });
        if let Some(error) = run.get("error").and_then(serde_json::Value::as_str) {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
    }
    let script = scripts.catalog.iter().find(|script| {
        script.get("id").and_then(serde_json::Value::as_str) == Some(script_id.as_str())
    });
    let requires_approval = script.is_some_and(|script| {
        script.get("risk").and_then(serde_json::Value::as_str) != Some("read")
            || script
                .get("desktopApprovalOnly")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
    });
    if requires_approval {
        ui.checkbox(&mut scripts.write_confirmed, "Je confirme cette écriture Audacity.");
    }
    if ui
        .add_enabled(
            plan_matches && (!requires_approval || scripts.write_confirmed),
            egui::Button::new("Exécuter l’action précontrôlée"),
        )
        .clicked()
    {
        queue_audacity_sources_request(ctx, AudacitySourcesRequest::Run(script_id));
    }
}

fn invalidate_audacity_source_inputs(audacity: &mut AudacityUiState, scripts: &mut ScriptUiState) {
    audacity.link_preflight = None;
    audacity.capcut_preflight = None;
    scripts.plan = None;
    scripts.plan_pending = false;
    scripts.write_confirmed = false;
    scripts.pending_approval = None;
}

fn queue_audacity_sources_request(ctx: &egui::Context, request: AudacitySourcesRequest) {
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::new(AUDACITY_SOURCES_REQUEST_ID), request);
    });
}

// ── Clip card ────────────────────────────────────────────────────────────────

fn clip_card(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    clip: &crate::editing_studio::AudioClip,
    asset_names: &std::collections::BTreeMap<String, String>,
    ducking_clip_ids: &std::collections::BTreeSet<String>,
    roomier_cards: bool,
) {
    let is_selected = workspace.composition.selected_clip_id.as_deref() == Some(&clip.clip_id);
    let kind_label = clip.kind.label();
    let gain_db = if clip.gain > 0.0001 {
        format!("{:.1} dB", 20.0 * clip.gain.log10())
    } else {
        "-\u{221e} dB".to_owned()
    };
    let duration_s = clip.duration_us as f64 / 1_000_000.0;
    let has_ducking = ducking_clip_ids.contains(&clip.clip_id);
    let card_color = if is_selected {
        PANEL_HEADER()
    } else {
        PANEL_RAISED()
    };
    let border = if is_selected { ACCENT() } else { SEPARATOR() };
    let card_id = egui::Id::new(("audio-clip-card", clip.clip_id.as_str()));
    // Zone de clic réservée avant les boutons : egui donne le click au dernier widget enregistré sur la même zone.
    ui.interact(
        egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
        card_id,
        egui::Sense::click(),
    );

    let frame = egui::Frame::new()
        .fill(card_color)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(if roomier_cards {
            egui::Margin::symmetric(10, 6)
        } else {
            egui::Margin::symmetric(6, 4)
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // ── Row 1: badge + name on left, duration/gain + controls on right ──
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // ⋯ actions menu
                    clip_actions_menu(ui, workspace, clip);

                    // ▶ écoute rapide : positionne le curseur au début du clip et lance la lecture.
                    if ui
                        .small_button("\u{25b6}")
                        .on_hover_text("\u{00c9}couter depuis le d\u{00e9}but du clip")
                        .clicked()
                    {
                        let start = workspace
                            .composition
                            .active
                            .as_ref()
                            .map_or(clip.start_us, |c| {
                                c.effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
                            });
                        set_playhead(workspace, start);
                        workspace.is_playing = true;
                    }

                    if has_ducking {
                        ui.label(
                            egui::RichText::new("DUCK")
                                .small()
                                .color(WARNING()),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!("{duration_s:.1}s \u{00b7} {gain_db}"))
                            .small()
                            .color(TEXT_MUTED()),
                    );

                    // Now left-aligned items consume only remaining space without colliding
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        draw_waveform_or_fallback(ui, workspace, clip);

                        let badge_color = match clip.kind {
                            AudioClipKind::Voiceover => AUDIO_TRACK_VOICE_ACCENT(),
                            AudioClipKind::Music => AUDIO_TRACK_MUSIC_ACCENT(),
                            AudioClipKind::Effect => AUDIO_TRACK_EFFECT_ACCENT(),
                        };
                        ui.label(
                            egui::RichText::new(kind_label)
                                .small()
                                .strong()
                                .color(badge_color),
                        );

                        let asset_name = asset_names
                            .get(&clip.asset_id)
                            .map(|s| s.as_str())
                            .unwrap_or("?");
                        ui.add(
                            egui::Label::new(egui::RichText::new(asset_name).small().color(TEXT()))
                                .truncate(),
                        );
                    });
                });
            });
        });

    // ── Card-level click to select ───────────────────────────────────────
    let response = ui.interact(frame.response.rect, card_id, egui::Sense::click());
    if response.clicked() && !is_selected {
        workspace
            .composition
            .select_clip(Some(clip.clip_id.clone()));
    }
}

// ── Waveform / fallback ──────────────────────────────────────────────────────

fn draw_waveform_or_fallback(
    ui: &mut egui::Ui,
    workspace: &StudioWorkspace,
    clip: &crate::editing_studio::AudioClip,
) {
    let wave_size = egui::vec2(36.0, 18.0);

    if let Some(texture) = workspace.composition.waveform_texture(&clip.asset_id) {
        let tint = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 153);
        let (rect, _) = ui.allocate_exact_size(wave_size, egui::Sense::hover());
        ui.painter().image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            tint,
        );
    } else {
        let fallback_color = match clip.kind {
            AudioClipKind::Voiceover => PARTITION_VOICE_BODY(),
            AudioClipKind::Music => PARTITION_MUSIC_BODY(),
            AudioClipKind::Effect => PARTITION_EFFECT_BODY(),
        };
        let (rect, _) = ui.allocate_exact_size(wave_size, egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(2), fallback_color);
    }
}

// ── Clip actions (⋯ menu) ────────────────────────────────────────────────────

fn clip_actions_menu(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    clip: &crate::editing_studio::AudioClip,
) {
    let clip_id = clip.clip_id.clone();
    let current_kind = clip.kind;

    ui.menu_button("\u{22ef}", |ui| {
        ui.set_min_width(140.0);

        // Sauter au curseur
        if ui.button("Sauter au curseur").clicked() {
            set_playhead(workspace, clip.start_us);
            ui.close();
        }

        // Changer de type → submenu
        ui.menu_button("Changer de type", |ui| {
            for (target_kind, label) in [
                (AudioClipKind::Voiceover, "Voix"),
                (AudioClipKind::Music, "Musique"),
                (AudioClipKind::Effect, "SFX"),
            ] {
                if target_kind == current_kind {
                    continue;
                }
                if ui.button(label).clicked() {
                    workspace
                        .composition
                        .snapshot_undo_coalesced("clip-change-type");
                    if let Some(comp) = workspace.composition.active.as_mut() {
                        if let Some(c) = comp.audio_clips.iter_mut().find(|c| c.clip_id == clip_id)
                        {
                            c.kind = target_kind;
                        }
                    }
                    workspace.composition.mark_changed();
                    ui.close();
                }
            }
        });

        ui.separator();

        // Supprimer
        if ui.button("Supprimer").clicked() {
            workspace.composition.snapshot_undo_coalesced("clip-delete");
            let id = clip_id.clone();
            if let Some(comp) = workspace.composition.active.as_mut() {
                comp.audio_clips.retain(|c| c.clip_id != id);
                comp.text_audio.audio.retain(|t| t.clip_id != id);
            }
            workspace.composition.mark_changed();
            ui.close();
        }
    });
}

// ── Sort dropdown ────────────────────────────────────────────────────────────

fn sort_dropdown(ui: &mut egui::Ui) {
    let sort_id = egui::Id::new("audio-sort");
    let mut sort: SortOption = ui.data_mut(|d| {
        d.get_temp::<SortOption>(sort_id)
            .unwrap_or(SortOption::Name)
    });

    let label = match sort {
        SortOption::Name => "Nom",
        SortOption::Duration => "Dur\u{00e9}e",
        SortOption::Type => "Type",
    };

    egui::ComboBox::from_id_salt("audio-sort-combo")
        .selected_text(egui::RichText::new(format!("Tri : {label}")).small())
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut sort, SortOption::Name, "Nom");
            ui.selectable_value(&mut sort, SortOption::Duration, "Dur\u{00e9}e");
            ui.selectable_value(&mut sort, SortOption::Type, "Type");
        });

    ui.data_mut(|d| d.insert_temp(sort_id, sort));
}

// ── Script cues tab ──────────────────────────────────────────────────────────

fn audio_script_cues(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        ui.label("Aucune composition active.");
        return;
    };
    let passages = composition.text_audio.passages.clone();
    if passages.is_empty() {
        ui.label("Aucun passage dans le script.");
        return;
    }
    ui.label(
        egui::RichText::new(format!("{} passages", passages.len()))
            .small()
            .color(TEXT_MUTED()),
    );
    ui.add_space(4.0);
    for passage in &passages {
        let is_selected =
            editor_ui.text_audio_selected_passage.as_deref() == Some(&passage.passage_id);
        let border = if is_selected { ACCENT() } else { SEPARATOR() };
        let fill = if is_selected {
            PANEL_HEADER()
        } else {
            PANEL_RAISED()
        };
        let card_id = egui::Id::new(("audio-cue-card", passage.passage_id.as_str()));
        // Zone de clic réservée avant le bouton « Ancrer un SFX » : egui donne le click au dernier widget enregistré.
        ui.interact(
            egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
            card_id,
            egui::Sense::click(),
        );
        let frame = egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, border))
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let time_str = format!(
                    "{:.2}\u{2013}{:.2} s",
                    seconds(passage.start_us),
                    seconds(passage.end_us),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(time_str)
                            .small()
                            .strong()
                            .color(TEXT_MUTED()),
                    );
                    ui.label(
                        egui::RichText::new(passage.text.chars().take(40).collect::<String>())
                            .small()
                            .color(TEXT()),
                    );
                });
                if is_selected {
                    if ui.small_button("+ Ancrer un SFX ici").clicked() {
                        editor_ui.view = super::super::app_state::EditingStudioView::AudioWorkshop;
                    }
                }
            });
        let response = ui.interact(frame.response.rect, card_id, egui::Sense::click());
        if response.clicked() {
            editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
            set_playhead(workspace, passage.start_us);
        }
        ui.add_space(2.0);
    }
}

// ── Library tab ──────────────────────────────────────────────────────────────

fn library_tab(ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("audio-library-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("Biblioth\u{00e8}que m\u{00e9}dia du projet (audio)")
                    .small()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(6.0);
            if ui
                .button("+ Importer un audio\u{2026}")
                .on_hover_text("Bient\u{00f4}t disponible")
                .clicked()
            {
                // Not yet implemented.
            }
        });
}
