use super::super::{
    app_state::EditingStudioUiState,
    editing_studio_text_audio_ui::{seconds, set_playhead},
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{AudioClipKind, Workspace as StudioWorkspace};

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AudioLeftTab {
    Sources,
    ScriptCues,
    Skills,
    Library,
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

    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(width.max(100.0));
            ui.set_height(ui.available_height());

            // ── Tab bar ──────────────────────────────────────────────────
            let tab_ids: egui::Id = egui::Id::new("audio-left-tab");
            let tab_defs: [(AudioLeftTab, &str); 4] = [
                (AudioLeftTab::Sources, "Sources"),
                (AudioLeftTab::ScriptCues, "Rep\u{00e8}res"),
                (AudioLeftTab::Skills, "Skills"),
                (AudioLeftTab::Library, "Biblioth\u{00e8}que"),
            ];

            let mut tab_to_select = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for &(tab, label) in &tab_defs {
                    let selected = active_tab == tab;
                    let resp = ui.add(
                        egui::Button::new(
                            egui::RichText::new(label)
                                .small()
                                .strong()
                                .color(if selected { ACCENT } else { TEXT_MUTED }),
                        )
                        .frame(false),
                    );
                    let y = resp.rect.bottom() + 1.0;
                    let color = if selected {
                        ACCENT
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    ui.painter().line_segment(
                        [
                            egui::pos2(resp.rect.left(), y),
                            egui::pos2(resp.rect.right(), y),
                        ],
                        egui::Stroke::new(2.0, color),
                    );
                    if resp.clicked() && active_tab != tab {
                        tab_to_select = Some(tab);
                    }
                }
            });
            if let Some(tab) = tab_to_select {
                editor_ui.audio_skills_open = tab == AudioLeftTab::Skills;
                ui.data_mut(|d| d.insert_temp(tab_ids, tab));
            }

            ui.add_space(6.0);

            // ── Tab content ──────────────────────────────────────────────
            match active_tab {
                AudioLeftTab::Sources => {
                    egui::ScrollArea::vertical()
                        .id_salt("audio-sources-list-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let inline_toolbar = roomier_cards && ui.available_width() >= 520.0;
                            if !inline_toolbar {
                                render_voice_generator_button(ui, editor_ui);
                                ui.add_space(8.0);
                            }
                            audio_sources_list(
                                ui,
                                ctx,
                                workspace,
                                editor_ui,
                                roomier_cards,
                                inline_toolbar,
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
            }
        });
}

// ── Voice generation button ──────────────────────────────────────────────────

fn render_voice_generator_button(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState) {
    let generator_resp = ui.add(
        egui::Button::new(
            egui::RichText::new("+ Générer une voix")
                .color(ACCENT)
                .strong(),
        )
        .min_size(egui::vec2(200.0, 32.0))
        .stroke(egui::Stroke::new(1.0, ACCENT)),
    );
    if generator_resp.clicked() {
        if editor_ui.audio_tts_project_result.take().is_some() {
            super::invalidate_tts_result(editor_ui, true);
            editor_ui.audio_tts_composition_id.clear();
        }
        let provider = editor_ui.audio_voice_generator.provider;
        super::open_audio_voice_generator(ui.ctx(), editor_ui, provider);
    }
}

// ── Sources list ─────────────────────────────────────────────────────────────

fn audio_sources_list(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    roomier_cards: bool,
    inline_toolbar: bool,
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
        if inline_toolbar {
            render_voice_generator_button(ui, editor_ui);
            ui.add_space(8.0);
        }
        ui.add_space(16.0);
        ui.label(
            egui::RichText::new("Aucun clip audio dans la composition.")
                .small()
                .color(TEXT_MUTED),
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
        ui.spacing_mut().item_spacing.x = if inline_toolbar { 8.0 } else { 4.0 };
        if inline_toolbar {
            render_voice_generator_button(ui, editor_ui);
        }
        let reserved_for_sort = if inline_toolbar { 112.0 } else { 108.0 };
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
        PANEL_HEADER
    } else {
        PANEL_RAISED
    };
    let border = if is_selected { ACCENT } else { SEPARATOR };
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
                                .color(egui::Color32::from_rgb(255, 180, 60)),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!("{duration_s:.1}s \u{00b7} {gain_db}"))
                            .small()
                            .color(TEXT_MUTED),
                    );

                    // Now left-aligned items consume only remaining space without colliding
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        draw_waveform_or_fallback(ui, workspace, clip);

                        let badge_color = match clip.kind {
                            AudioClipKind::Voiceover => egui::Color32::from_rgb(80, 200, 180),
                            AudioClipKind::Music => egui::Color32::from_rgb(140, 120, 220),
                            AudioClipKind::Effect => egui::Color32::from_rgb(220, 160, 60),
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
                            egui::Label::new(egui::RichText::new(asset_name).small().color(TEXT))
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
            AudioClipKind::Voiceover => PARTITION_VOICE_BODY,
            AudioClipKind::Music => PARTITION_MUSIC_BODY,
            AudioClipKind::Effect => PARTITION_EFFECT_BODY,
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
            .color(TEXT_MUTED),
    );
    ui.add_space(4.0);
    for passage in &passages {
        let is_selected =
            editor_ui.text_audio_selected_passage.as_deref() == Some(&passage.passage_id);
        let border = if is_selected { ACCENT } else { SEPARATOR };
        let fill = if is_selected {
            PANEL_HEADER
        } else {
            PANEL_RAISED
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
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        egui::RichText::new(passage.text.chars().take(40).collect::<String>())
                            .small()
                            .color(TEXT),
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
                    .color(TEXT_MUTED),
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
