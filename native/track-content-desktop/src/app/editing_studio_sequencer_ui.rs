//! Inspecteur dédié au Séquenceur d'Images dans le Studio de montage.

use super::{editing_studio_theme::*, egui};
use crate::editing_studio::{
    CompositionAssetKind, ImageClip,
    image_sequencer::{
        DEFAULT_SEQUENCER_CADENCE_US, ImageSequencerInstance, MAX_SEQUENCER_CADENCE_US,
        MIN_SEQUENCER_CADENCE_US, SequencerCropMode, SequencerLayout, SequencerPacingMode,
        SequencerSlot,
    },
    Workspace as StudioWorkspace,
};

pub(super) fn sequencer_inspector(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(mut instance) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .image_sequencers
                .iter()
                .find(|seq| seq.instance_id == clip_id)
                .cloned()
        })
    else {
        return;
    };

    let track_locked = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| composition.track_is_locked(&instance.track_id));

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("🎞️ SÉQUENCEUR D’IMAGES")
                .small()
                .strong()
                .color(CLIP_SEQUENCER_HEAD()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let collapse_label = if instance.is_collapsed { "▾ Déplier" } else { "▴ Replier" };
            if ui.small_button(collapse_label).clicked() {
                instance.is_collapsed = !instance.is_collapsed;
                commit_instance_mutation(workspace, &clip_id, instance.clone());
            }
        });
    });

    let total_sec = instance.duration_us as f64 / 1_000_000.0;
    ui.label(
        egui::RichText::new(format!(
            "{:.2} s · {} image(s) · Cadence : {:.2} s",
            total_sec,
            instance.slots.len(),
            instance.cadence_us as f64 / 1_000_000.0
        ))
        .small()
        .color(TEXT_MUTED()),
    );
    ui.add_space(8.0);

    if track_locked {
        ui.colored_label(
            egui::Color32::YELLOW,
            "La piste est verrouillée. Déverrouille-la pour modifier ce séquenceur.",
        );
        return;
    }

    let mut changed = false;

    // ── SECTION 1 : MISE EN PAGE (LAYOUT) ──────────────────────────────────
    egui::CollapsingHeader::new(egui::RichText::new("1. Mise en page (Layout)").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("Choisis l'agencement visuel des images à l'écran :")
                    .small()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(4.0);

            let layouts = [
                (SequencerLayout::FullBleed, "Plein écran", "1 image dynamique"),
                (SequencerLayout::DetailPair, "Hero + Détails", "Fenêtre N-1, N, N+1"),
                (SequencerLayout::CollageThree, "Mosaïque 3", "Grille asymétrique"),
                (SequencerLayout::SplitCompare, "Split A/B", "Comparatif 50/50"),
                (SequencerLayout::Filmstrip, "Pellicule", "Image + 3 cellules"),
                (SequencerLayout::AnnotatedCard, "Carte annotée", "Focus & bordure"),
                (SequencerLayout::TimelineAxis, "Chronologie", "Barre de progression"),
                (SequencerLayout::ProofStats, "Preuve chiffrée", "Pourcentage dynamique"),
                (SequencerLayout::RevealCta, "Révélation CTA", "Gradient d'accent"),
            ];

            egui::Grid::new("sequencer_layout_grid")
                .num_columns(3)
                .spacing([6.0, 6.0])
                .show(ui, |ui| {
                    for (index, (layout, title, subtitle)) in layouts.iter().enumerate() {
                        let selected = instance.layout == *layout;
                        let text = egui::RichText::new(format!("{}\n{}", title, subtitle))
                            .small()
                            .color(if selected { egui::Color32::WHITE } else { TEXT() });

                        let btn = egui::Button::new(text)
                            .fill(if selected { CLIP_SEQUENCER_HEAD() } else { MENU_PRESSED_BG() })
                            .min_size(egui::vec2(90.0, 38.0));
                        let supported = !matches!(*layout, SequencerLayout::ProofStats | SequencerLayout::RevealCta);
                        let response = ui.add_enabled(supported, btn);
                        let response = if supported {
                            response
                        } else {
                            response.on_hover_text(
                                "Ce layout attend des champs de contenu dédiés qui ne sont pas encore dans le modèle.",
                            )
                        };

                        if response.clicked() {
                            instance.layout = *layout;
                            changed = true;
                        }

                        if (index + 1) % 3 == 0 {
                            ui.end_row();
                        }
                    }
                });

            ui.add_space(8.0);
            let has_assigned_images = instance.has_assigned_images();
            let read_only = workspace.composition.read_only();
            let import_pending = workspace.composition.media_import_pending();
            let track_locked = workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| composition.track_is_locked(&instance.track_id));
            let decompose_enabled =
                has_assigned_images && !read_only && !import_pending && !track_locked;
            let decompose_disabled_hint = if workspace.composition.read_only() {
                "Le montage est en lecture seule."
            } else if import_pending {
                "Attends la fin de l’opération média en cours."
            } else if track_locked {
                "Déverrouille la piste avant de décomposer le séquenceur."
            } else {
                "Ajoute au moins une image au séquenceur avant de le décomposer."
            };
            if ui
                .add_enabled(
                    decompose_enabled,
                    egui::Button::new("📦 Décomposer en clips d'images libres"),
                )
                .on_hover_text(
                    "Extrait chaque slot renseigné sous forme de clip Image standard sur la timeline",
                )
                .on_disabled_hover_text(decompose_disabled_hint)
                .clicked()
            {
                decompose_sequencer_to_clips(workspace, &instance);
                return;
            }
        });

    ui.add_space(8.0);

    // ── SECTION 2 : RYTHME & CALAGE (PACING) ────────────────────────────────
    egui::CollapsingHeader::new(egui::RichText::new("2. Rythme & Calage (Pacing)").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("Stratégie de distribution du temps entre les images :")
                    .small()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(
                        instance.pacing_mode == SequencerPacingMode::FixedCadence,
                        "Cadence fixe",
                    )
                    .clicked()
                {
                    instance.pacing_mode = SequencerPacingMode::FixedCadence;
                    changed = true;
                }
                if ui
                    .selectable_label(
                        instance.pacing_mode == SequencerPacingMode::EqualDuration,
                        "Durée répartie",
                    )
                    .clicked()
                {
                    instance.pacing_mode = SequencerPacingMode::EqualDuration;
                    changed = true;
                }
                if ui
                    .selectable_label(
                        instance.pacing_mode == SequencerPacingMode::VoiceSync,
                        "Aligné sur la voix",
                    )
                    .clicked()
                {
                    instance.pacing_mode = SequencerPacingMode::VoiceSync;
                    changed = true;
                }
                if ui
                    .selectable_label(
                        instance.pacing_mode == SequencerPacingMode::MarkerSync,
                        "Aligné sur repères",
                    )
                    .clicked()
                {
                    instance.pacing_mode = SequencerPacingMode::MarkerSync;
                    changed = true;
                }
            });

            ui.add_space(6.0);

            match instance.pacing_mode {
                SequencerPacingMode::FixedCadence => {
                    let mut cadence_sec = instance.cadence_us as f32 / 1_000_000.0;
                    ui.horizontal(|ui| {
                        ui.label("Cadence :");
                        if ui
                            .add(
                                egui::Slider::new(&mut cadence_sec, 0.25..=3.0)
                                    .step_by(0.05)
                                    .suffix(" s / image"),
                            )
                            .changed()
                        {
                            instance.cadence_us =
                                ((cadence_sec * 1_000_000.0) as i64).clamp(
                                    MIN_SEQUENCER_CADENCE_US,
                                    MAX_SEQUENCER_CADENCE_US,
                                );
                            changed = true;
                        }
                    });
                }
                SequencerPacingMode::EqualDuration => {
                    let count = instance.slots.len().max(1);
                    let sec_per_slot = total_sec / count as f64;
                    ui.label(
                        egui::RichText::new(format!(
                            "Durée totale divisée également : {:.2} s par image ({} images)",
                            sec_per_slot, count
                        ))
                        .small()
                        .color(TEXT_MUTED()),
                    );
                }
                SequencerPacingMode::VoiceSync => {
                    ui.label(
                        egui::RichText::new(
                            "Les images se calent automatiquement sur les silences et pauses de la voix off.",
                        )
                        .small()
                        .color(TEXT_MUTED()),
                    );
                    if ui.button("⚡ Aligner maintenant sur la narration").clicked() {
                        recalculate_instance_timing(workspace, &instance.instance_id);
                        return;
                    }
                }
                SequencerPacingMode::MarkerSync => {
                    ui.label(
                        egui::RichText::new("Chaque repère posé sur la timeline déclenche l'image suivante.")
                            .small()
                            .color(TEXT_MUTED()),
                    );
                }
            }

            if ui.small_button("🔄 Recalculer la distribution").clicked() {
                recalculate_instance_timing(workspace, &instance.instance_id);
                return;
            }
        });

    ui.add_space(8.0);

    // ── SECTION 3 : STYLE & ANIMATION ───────────────────────────────────────
    let has_unrendered_style = instance.motion_style != "none"
        || instance.transition_style != "none"
        || instance.effect_style != "none";
    egui::CollapsingHeader::new(egui::RichText::new("3. Style, mouvement & couleurs").strong())
        .default_open(has_unrendered_style)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Le rendu statique est pris en charge. Les préréglages animés restent indisponibles jusqu'à leur projection dans les lecteurs et l'export.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            if has_unrendered_style {
                ui.colored_label(
                    ERROR(),
                    "Ce séquenceur contient un style hérité non rendu à l'export.",
                );
                if ui.small_button("Passer au style statique").clicked() {
                    instance.motion_style = "none".to_owned();
                    instance.transition_style = "none".to_owned();
                    instance.effect_style = "none".to_owned();
                    changed = true;
                }
            }
            ui.horizontal(|ui| {
                ui.label("Mouvement :");
                egui::ComboBox::from_id_salt("seq_motion_combo")
                    .selected_text(motion_style_label(&instance.motion_style))
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(instance.motion_style == "none", "Aucun · statique")
                            .clicked()
                            && instance.motion_style != "none"
                        {
                            instance.motion_style = "none".to_owned();
                            changed = true;
                        }
                    });
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Transition :");
                egui::ComboBox::from_id_salt("seq_trans_combo")
                    .selected_text(transition_style_label(&instance.transition_style))
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(instance.transition_style == "none", "Aucune · coupe directe")
                            .clicked()
                            && instance.transition_style != "none"
                        {
                            instance.transition_style = "none".to_owned();
                            changed = true;
                        }
                    });
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Look / Effet :");
                egui::ComboBox::from_id_salt("seq_effect_combo")
                    .selected_text(effect_style_label(&instance.effect_style))
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(instance.effect_style == "none", "Aucun filtre")
                            .clicked()
                            && instance.effect_style != "none"
                        {
                            instance.effect_style = "none".to_owned();
                            changed = true;
                        }
                    });
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Couleur d'accent :");
                let rgb = crate::editing_studio::parse_color(&instance.accent_color)
                    .unwrap_or([239, 71, 111]);
                let mut color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    instance.accent_color =
                        format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
                    changed = true;
                }
            });
        });

    ui.add_space(8.0);

    // ── SECTION 4 : GESTIONNAIRE DES SLOTS D'IMAGES ─────────────────────────
    egui::CollapsingHeader::new(egui::RichText::new(format!("4. Images ({})", instance.slots.len())).strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("➕ Ajouter des images du projet").clicked() {
                    changed |= append_available_project_images(workspace, &mut instance);
                }
                if ui.button("🔄 Inverser l'ordre").clicked() {
                    instance.slots.reverse();
                    for (idx, slot) in instance.slots.iter_mut().enumerate() {
                        slot.index = idx;
                    }
                    changed = true;
                }
            });

            ui.add_space(6.0);

            let image_assets = workspace
                .composition
                .active
                .as_ref()
                .map(|comp| {
                    comp.assets
                        .iter()
                        .filter(|asset| asset.kind == CompositionAssetKind::Image)
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            let mut delete_index = None;
            let mut move_up_index = None;
            let mut move_down_index = None;

            let slot_count = instance.slots.len();
            for (idx, slot) in instance.slots.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{:02}", idx + 1)).strong());

                        // Nom de l'asset ou Sélecteur
                        let current_asset_name = slot
                            .asset_id
                            .as_ref()
                            .and_then(|id| image_assets.iter().find(|a| &a.asset_id == id))
                            .map_or("Image absente", |a| a.name.as_str());

                        egui::ComboBox::from_id_salt(format!("slot_asset_combo_{}", slot.slot_id))
                            .selected_text(current_asset_name)
                            .width(140.0)
                            .show_ui(ui, |ui| {
                                for asset in &image_assets {
                                    let is_selected = slot.asset_id.as_deref() == Some(&asset.asset_id);
                                    if ui.selectable_label(is_selected, &asset.name).clicked() {
                                        slot.asset_id = Some(asset.asset_id.clone());
                                        changed = true;
                                    }
                                }
                            });

                        // Cadrage Cover / Contain
                        let crop_label = match slot.crop_mode {
                            SequencerCropMode::Cover => "Cover",
                            SequencerCropMode::Contain => "Contain",
                        };
                        if ui.small_button(crop_label).on_hover_text("Bascule le cadrage Cover / Contain").clicked() {
                            slot.crop_mode = match slot.crop_mode {
                                SequencerCropMode::Cover => SequencerCropMode::Contain,
                                SequencerCropMode::Contain => SequencerCropMode::Cover,
                            };
                            changed = true;
                        }

                        // Ordre
                        if idx > 0 && ui.small_button("▲").clicked() {
                            move_up_index = Some(idx);
                        }
                        if idx + 1 < slot_count && ui.small_button("▼").clicked() {
                            move_down_index = Some(idx);
                        }

                        // Suppression
                        if ui.small_button("🗑").on_hover_text("Retirer ce slot").clicked() {
                            delete_index = Some(idx);
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Légende :").small().color(TEXT_MUTED()));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut slot.custom_label)
                                    .hint_text("Rôle ou légende facultative...")
                                    .desired_width(180.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }

                        let slot_sec = slot.duration_us as f64 / 1_000_000.0;
                        ui.label(egui::RichText::new(format!("{:.2} s", slot_sec)).small().color(TEXT_MUTED()));
                    });
                });
            }

            if let Some(idx) = delete_index {
                instance.slots.remove(idx);
                for (i, slot) in instance.slots.iter_mut().enumerate() {
                    slot.index = i;
                }
                changed = true;
            } else if let Some(idx) = move_up_index {
                instance.slots.swap(idx, idx - 1);
                instance.slots[idx].index = idx;
                instance.slots[idx - 1].index = idx - 1;
                changed = true;
            } else if let Some(idx) = move_down_index {
                instance.slots.swap(idx, idx + 1);
                instance.slots[idx].index = idx;
                instance.slots[idx + 1].index = idx + 1;
                changed = true;
            }
        });

    if changed {
        commit_instance_mutation(workspace, &clip_id, instance);
    }
}

fn commit_instance_mutation(
    workspace: &mut StudioWorkspace,
    instance_id: &str,
    mut instance: ImageSequencerInstance,
) {
    if workspace.composition.read_only() {
        workspace.composition.error = Some("Le montage est en lecture seule.".into());
        return;
    }
    if workspace.composition.media_import_pending() {
        workspace.composition.error =
            Some("Attends la fin de l’opération média en cours.".into());
        return;
    }
    let Some(mut updated) = workspace.composition.active.clone() else {
        return;
    };
    let Some(previous) = updated
        .image_sequencers
        .iter()
        .find(|stored| stored.instance_id == instance_id)
        .cloned()
    else {
        workspace.composition.error = Some("Le séquenceur sélectionné n’existe plus.".into());
        return;
    };
    if instance == previous {
        return;
    }

    let cues = match instance.pacing_mode {
        SequencerPacingMode::MarkerSync => Some(
            updated
                .timeline_markers
                .iter()
                .map(|marker| marker.time_us)
                .collect::<Vec<_>>(),
        ),
        SequencerPacingMode::VoiceSync => extract_voice_pauses(workspace),
        SequencerPacingMode::FixedCadence | SequencerPacingMode::EqualDuration => Some(Vec::new()),
    };
    if let Some(cues) = cues {
        if let Err(error) = crate::editing_studio::image_sequencer::recalculate_sequencer_timing(
            &mut instance,
            &cues,
        ) {
            workspace.composition.error = Some(error);
            return;
        }
    } else {
        let slot_duration_us = instance
            .slots
            .iter()
            .try_fold(0_i64, |sum, slot| sum.checked_add(slot.duration_us));
        let Some(slot_duration_us) = slot_duration_us else {
            workspace.composition.error =
                Some("La durée totale des slots dépasse les limites temporelles.".into());
            return;
        };
        if slot_duration_us > 0 {
            instance.duration_us = slot_duration_us;
        } else {
            instance.duration_us = previous.duration_us;
        }
    }

    let Some(stored) = updated
        .image_sequencers
        .iter_mut()
        .find(|stored| stored.instance_id == instance_id)
    else {
        workspace.composition.error = Some("Le séquenceur sélectionné n’existe plus.".into());
        return;
    };
    *stored = instance;
    if let Err(error) = updated.validate() {
        workspace.composition.error = Some(error);
        return;
    }

    workspace
        .composition
        .snapshot_undo_coalesced(&format!("sequencer:{}", instance_id));
    workspace.composition.active = Some(updated);
    workspace.composition.mark_changed();
    workspace.composition.error = None;
}

fn recalculate_instance_timing(workspace: &mut StudioWorkspace, instance_id: &str) {
    if workspace.composition.read_only() {
        workspace.composition.error = Some("Le montage est en lecture seule.".into());
        return;
    }
    let Some(mut updated) = workspace.composition.active.clone() else {
        return;
    };
    let Some(instance) = updated
        .image_sequencers
        .iter()
        .find(|instance| instance.instance_id == instance_id)
    else {
        workspace.composition.error = Some("Le séquenceur sélectionné n’existe plus.".into());
        return;
    };
    let cues = match instance.pacing_mode {
        SequencerPacingMode::VoiceSync => match extract_voice_pauses(workspace) {
            Some(cues) => cues,
            None => {
                workspace.composition.error = Some(
                    "Aucune analyse de pauses actuelle n’est disponible pour la voix. Lance l’analyse sur le clip audio, puis réessaie.".into(),
                );
                return;
            }
        },
        SequencerPacingMode::MarkerSync => updated
            .timeline_markers
            .iter()
            .map(|marker| marker.time_us)
            .collect(),
        SequencerPacingMode::FixedCadence | SequencerPacingMode::EqualDuration => Vec::new(),
    };
    if let Err(error) = updated.recalculate_image_sequencer_timing(instance_id, &cues) {
        workspace.composition.error = Some(error);
        return;
    }
    if let Err(error) = updated.validate() {
        workspace.composition.error = Some(error);
        return;
    }
    workspace
        .composition
        .snapshot_undo_coalesced(&format!("sequencer:{}:timing", instance_id));
    workspace.composition.active = Some(updated);
    workspace.composition.mark_changed();
    workspace.composition.error = None;
}

pub(super) fn decompose_sequencer_to_clips(
    workspace: &mut StudioWorkspace,
    instance: &ImageSequencerInstance,
) {
    if workspace.composition.read_only() {
        workspace.composition.error = Some("Le montage est en lecture seule.".into());
        return;
    }
    if workspace.composition.media_import_pending() {
        workspace.composition.error =
            Some("Attends la fin de l’opération média en cours.".into());
        return;
    }
    let Some(mut updated) = workspace.composition.active.clone() else {
        return;
    };
    let Some(instance) = updated
        .image_sequencers
        .iter()
        .find(|current| current.instance_id == instance.instance_id)
        .cloned()
    else {
        workspace.composition.error = Some("Le séquenceur ciblé n’existe plus.".into());
        return;
    };
    if !instance.has_assigned_images() {
        workspace.composition.error =
            Some("Ajoute au moins une image au séquenceur avant de le décomposer.".into());
        return;
    }
    if updated.track_is_locked(&instance.track_id) {
        workspace.composition.error = Some("Déverrouille la piste avant de décomposer le séquenceur.".into());
        return;
    }

    let mut current_offset = instance.start_us;
    let mut new_clips = Vec::new();

    for slot in &instance.slots {
        if let Some(asset_id) = &slot.asset_id {
            new_clips.push(ImageClip {
                clip_id: format!(
                    "{}-clip-{}",
                    instance.instance_id,
                    uuid::Uuid::new_v4().simple()
                ),
                asset_id: asset_id.clone(),
                track_id: instance.track_id.clone(),
                start_us: current_offset,
                duration_us: slot.duration_us,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        current_offset += slot.duration_us;
    }

    let instance_id = instance.instance_id.clone();
    let first_clip_id = new_clips.first().map(|clip| clip.clip_id.clone());
    updated.image_clips.extend(new_clips);
    if let Err(error) = updated.remove_image_sequencer(&instance_id) {
        workspace.composition.error = Some(error);
        return;
    }
    workspace.composition.snapshot_undo();
    workspace.composition.active = Some(updated);
    workspace.composition.select_clip(first_clip_id);
    workspace.composition.mark_changed();
    workspace.composition.error = None;
}

fn append_available_project_images(
    workspace: &mut StudioWorkspace,
    instance: &mut ImageSequencerInstance,
) -> bool {
    let Some(active) = &workspace.composition.active else {
        return false;
    };

    let used_assets = instance
        .slots
        .iter()
        .filter_map(|s| s.asset_id.as_deref())
        .collect::<std::collections::HashSet<_>>();

    let available_images = active
        .assets
        .iter()
        .filter(|asset| asset.kind == CompositionAssetKind::Image && !used_assets.contains(asset.asset_id.as_str()))
        .collect::<Vec<_>>();
    if available_images.is_empty() {
        return false;
    }

    let slot_duration = if instance.slots.is_empty() {
        DEFAULT_SEQUENCER_CADENCE_US
    } else {
        instance.duration_us / (instance.slots.len() + available_images.len()).max(1) as i64
    };

    let base_idx = instance.slots.len();
    for (i, asset) in available_images.iter().enumerate() {
        let mut slot = SequencerSlot::new(
            format!(
                "{}-slot-{}-{}",
                instance.instance_id,
                base_idx + i + 1,
                uuid::Uuid::new_v4().simple()
            ),
            base_idx + i,
            Some(asset.asset_id.clone()),
            slot_duration,
        );
        slot.custom_label = asset.name.clone();
        instance.slots.push(slot);
    }
    true
}

fn extract_voice_pauses(workspace: &StudioWorkspace) -> Option<Vec<i64>> {
    workspace
        .composition_silence
        .current_voice_pause_cues(&workspace.composition, &workspace.project_id)
}

fn motion_style_label(key: &str) -> &'static str {
    match key {
        "none" => "Aucun · statique",
        "cinematic_push" => "Push cinématique",
        "detail_drift" => "Dérive lente",
        "orbit" => "Orbite dynamique",
        "sweep" => "Balayage latéral",
        "curtain" => "Rideau fluide",
        _ => "Personnalisé",
    }
}

fn transition_style_label(key: &str) -> &'static str {
    match key {
        "none" => "Aucune · coupe directe",
        "soft_dissolve" => "Fondu doux",
        "vertical_wipe" => "Volet vertical",
        "pop_mosaic" => "Pop mosaïque",
        "iris" => "Iris circulaire",
        "filmstrip" => "Pellicule cinéma",
        _ => "Personnalisé",
    }
}

fn effect_style_label(key: &str) -> &'static str {
    match key {
        "none" => "Aucun filtre",
        "story_contrast" => "Contraste narratif",
        "blueprint" => "Blueprint technique",
        "travel_grain" => "Grain voyage",
        "neon_glow" => "Lueur néon",
        _ => "Standard",
    }
}

#[cfg(test)]
mod tests {
    use super::{StudioWorkspace, decompose_sequencer_to_clips};
    use crate::editing_studio::{
        Composition,
        image_sequencer::{ImageSequencerInstance, SequencerSlot},
    };

    #[test]
    fn decomposing_an_empty_sequencer_preserves_the_container() {
        let instance = ImageSequencerInstance::new(
            "sequencer-empty",
            "track-main",
            2_000_000,
            2_000_000,
            vec![SequencerSlot::new("slot-empty", 0, None, 2_000_000)],
        );
        let mut composition = Composition::blank("project-empty", "Séquenceur vide");
        composition.image_sequencers.push(instance.clone());

        let mut workspace = StudioWorkspace::default();
        workspace.composition.active = Some(composition);
        decompose_sequencer_to_clips(&mut workspace, &instance);

        let actual = workspace.composition.active.as_ref().unwrap();
        assert_eq!(actual.image_sequencers.len(), 1);
        assert!(actual.image_clips.is_empty());
        assert!(!workspace.composition.dirty);
        assert!(
            workspace
                .composition
                .error
                .as_deref()
                .is_some_and(|error| error.contains("au moins une image"))
        );
    }
}
