fn rights_label(value: &str) -> &'static str {
    match value {
        "own_or_licensed" => "Droits propres ou licence vérifiée",
        "permission_confirmed" => "Autorisation confirmée",
        _ => "À vérifier · transfert bloqué",
    }
}

struct ScriptVisualReceiptUiState {
    label: String,
    detail: Option<String>,
    color: egui::Color32,
    exact: bool,
    evidence: Vec<String>,
}

fn receipt_evidence(
    receipt: &crate::editing_studio::ScriptVisualTransferReceipt,
    composition: Option<&Composition>,
) -> Vec<String> {
    let request_hash = if receipt.request_sha256.is_empty() {
        "indisponible pour ce reçu historique".to_owned()
    } else {
        receipt.request_sha256.clone()
    };
    let provenance = receipt
        .provenance
        .as_ref()
        .map(|provenance| {
            format!(
                "{} · licence déclarée : {} · usage déclaré : {}",
                if provenance.provider.is_empty() {
                    "fichier local"
                } else {
                    provenance.provider.as_str()
                },
                if provenance.license.is_empty() {
                    "non renseignée"
                } else {
                    provenance.license.as_str()
                },
                if provenance.declared_use.is_empty() {
                    "non renseigné"
                } else {
                    provenance.declared_use.as_str()
                },
            )
        })
        .unwrap_or_else(|| "Provenance détaillée absente du reçu historique.".into());
    let expected_duration = receipt
        .placement_end_us
        .saturating_sub(receipt.placement_start_us);
    let mut evidence = vec![
        format!(
            "Opération {} · demande SHA-256 {}",
            receipt.operation_id, request_hash
        ),
        format!(
            "Asset attendu {} · média SHA-256 {}",
            receipt.asset_id, receipt.source_sha256
        ),
        format!(
            "Cible reçue · piste {} · {:.3}–{:.3} s · entrée source {:.3} s · durée {:.3} s",
            receipt.track_id,
            receipt.placement_start_us as f64 / 1_000_000.0,
            receipt.placement_end_us as f64 / 1_000_000.0,
            receipt.source_in_us as f64 / 1_000_000.0,
            expected_duration as f64 / 1_000_000.0,
        ),
        format!("Provenance enregistrée · {provenance}"),
    ];
    if let Some(composition) = composition {
        let video = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == receipt.clip_id)
            .map(|clip| {
                format!(
                    "Clip cible actuel {} · piste {} · {:.3}–{:.3} s · entrée source {:.3} s · asset {}",
                    clip.clip_id,
                    clip.track_id,
                    clip.start_us as f64 / 1_000_000.0,
                    clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0,
                    clip.source_in_us as f64 / 1_000_000.0,
                    clip.asset_id,
                )
            });
        let image = composition
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == receipt.clip_id)
            .map(|clip| {
                format!(
                    "Clip cible actuel {} · piste {} · {:.3}–{:.3} s · asset {}",
                    clip.clip_id,
                    clip.track_id,
                    clip.start_us as f64 / 1_000_000.0,
                    clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0,
                    clip.asset_id,
                )
            });
        if let Some(current_clip) = video.or(image) {
            evidence.push(current_clip);
        } else {
            evidence.push(format!(
                "Clip cible actuel {} · absent de la composition révision {}",
                receipt.clip_id, composition.revision
            ));
        }
        if let Some(asset) = composition
            .assets
            .iter()
            .find(|asset| asset.asset_id == receipt.asset_id)
        {
            evidence.push(format!(
                "Asset actuel {} · SHA-256 {}",
                asset.asset_id, asset.sha256
            ));
        } else {
            evidence.push(format!(
                "Asset actuel {} · absent de la composition",
                receipt.asset_id
            ));
        }
    } else {
        evidence.push(
            "Composition actuelle indisponible; le reçu et son intention restent conservés.".into(),
        );
    }
    evidence
}

fn format_transfer_provenance(provenance: &ScriptVisualTransferProvenance) -> String {
    let value_or_unknown = |value: &str| -> String {
        if value.trim().is_empty() {
            "non indiqué".to_owned()
        } else {
            value.to_owned()
        }
    };
    format!(
        "Provenance figée · fournisseur {} · auteur {} · droits {} · usage {}",
        value_or_unknown(&provenance.provider),
        value_or_unknown(&provenance.creator),
        value_or_unknown(&provenance.license),
        value_or_unknown(&provenance.declared_use),
    )
}

fn transfer_receipt_state(
    receipt: &crate::editing_studio::ScriptVisualTransferReceipt,
    compositions: &[Composition],
) -> ScriptVisualReceiptUiState {
    let Some(composition) = compositions
        .iter()
        .find(|composition| composition.composition_id == receipt.composition_id)
    else {
        return ScriptVisualReceiptUiState {
            label: "Montage cible introuvable".into(),
            detail: Some("Le reçu est conservé; vérifie le projet et son stockage local.".into()),
            color: WARNING(),
            exact: false,
            evidence: receipt_evidence(receipt, None),
        };
    };
    let expected_duration = receipt.placement_end_us - receipt.placement_start_us;
    let video = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == receipt.clip_id);
    let image = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == receipt.clip_id);
    let Some((asset_id, track_id, start_us, duration_us, source_in_us)) = video
        .map(|clip| {
            (
                clip.asset_id.as_str(),
                clip.track_id.as_str(),
                clip.start_us,
                clip.duration_us,
                Some(clip.source_in_us),
            )
        })
        .or_else(|| {
            image.map(|clip| {
                (
                    clip.asset_id.as_str(),
                    clip.track_id.as_str(),
                    clip.start_us,
                    clip.duration_us,
                    None,
                )
            })
        })
    else {
        return ScriptVisualReceiptUiState {
            label: "Transféré puis retiré du montage".into(),
            detail: Some(format!(
                "Le reçu {} est conservé. Aucun clip portant son identifiant n’est présent.",
                &receipt.clip_id[..8.min(receipt.clip_id.len())]
            )),
            color: WARNING(),
            exact: false,
            evidence: receipt_evidence(receipt, Some(composition)),
        };
    };
    let asset_matches = composition.assets.iter().any(|asset| {
        asset.asset_id == receipt.asset_id
            && asset.sha256.eq_ignore_ascii_case(&receipt.source_sha256)
    });
    let exact = asset_id == receipt.asset_id
        && track_id == receipt.track_id
        && start_us == receipt.placement_start_us
        && duration_us == expected_duration
        && source_in_us.is_none_or(|source_in| source_in == receipt.source_in_us)
        && asset_matches;
    if exact {
        ScriptVisualReceiptUiState {
            label: "Clip présent · transfert inchangé".into(),
            detail: Some(format!(
                "Montage révision {} · piste {} · clip {}",
                composition.revision,
                receipt.track_id,
                &receipt.clip_id[..8.min(receipt.clip_id.len())]
            )),
            color: ACCENT(),
            exact: true,
            evidence: receipt_evidence(receipt, Some(composition)),
        }
    } else {
        ScriptVisualReceiptUiState {
            label: "Transféré puis modifié dans le montage".into(),
            detail: Some(
                "Le reçu reste historique; son contenu ne sera pas rejoué ni écrasé.".into(),
            ),
            color: WARNING(),
            exact: false,
            evidence: receipt_evidence(receipt, Some(composition)),
        }
    }
}

fn render_placement_and_transfer(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let has_unresolved_transfer_operation = state.transfer_operations.values().any(|operation| {
        matches!(
            operation.status,
            crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                | crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
        )
    });
    let has_transfer_context = !document.candidates.is_empty()
        || !document.placements.is_empty()
        || !state.transfer_receipts.is_empty()
        || has_unresolved_transfer_operation;
    if !has_transfer_context {
        return;
    }

    let busy = state.save_rx.is_some()
        || state.candidate_import_rx.is_some()
        || state.transfer_rx.is_some()
        || state.file_picker_rx.is_some();
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.heading("Synchroniser et transférer");
            ui.label(egui::RichText::new("Le placement est d’abord enregistré dans cette timeline. Le transfert crée ensuite un clip dans un montage du même projet.").small().color(TEXT_MUTED()));
            ui.label(egui::RichText::new("À la création, le placement reprend les passages du candidat; ses associations restent ensuite modifiables séparément.").small().color(TEXT_MUTED()));
            ui.horizontal_wrapped(|ui| {
                ui.label("Candidat");
                if document.candidates.is_empty() {
                    ui.label("Ajoute une idée, une référence ou un média local.");
                } else {
                    if state.selected_candidate_id.as_deref().is_none_or(|selected| {
                        !document.candidates.iter().any(|candidate| candidate.candidate_id == selected)
                    }) {
                        state.selected_candidate_id = Some(document.candidates[0].candidate_id.clone());
                    }
                    egui::ComboBox::from_id_salt("script-visuals-placement-candidate")
                        .selected_text(
                            state.selected_candidate_id.as_deref()
                                .and_then(|id| document.candidate(id))
                                .map(|candidate| candidate.title.as_str())
                                .unwrap_or("Choisir un candidat"),
                        )
                        .show_ui(ui, |ui| {
                            for candidate in &document.candidates {
                                ui.selectable_value(
                                    &mut state.selected_candidate_id,
                                    Some(candidate.candidate_id.clone()),
                                    format!("{} · {}", candidate.kind.label(), candidate.title),
                                );
                            }
                        });
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Début (s)");
                ui.add(egui::DragValue::new(&mut state.placement_start_seconds).speed(0.05).range(0.0..=21_600.0));
                ui.label("Fin (s)");
                ui.add(egui::DragValue::new(&mut state.placement_end_seconds).speed(0.05).range(0.01..=21_600.0));
                ui.label("Entrée source (s)");
                ui.add(egui::DragValue::new(&mut state.placement_source_in_seconds).speed(0.05).range(0.0..=21_600.0));
                if ui
                    .add_enabled(
                        !busy
                            && !state.dirty
                            && state.selected_candidate_id.as_deref()
                                .is_some_and(|id| document.candidate(id).is_some())
                            && state.placement_end_seconds > state.placement_start_seconds,
                        egui::Button::new("Ajouter à la timeline dédiée"),
                    )
                    .clicked()
                    && let Some(candidate_id) = state.selected_candidate_id.clone() {
                        let passage_ids = document
                            .candidate(&candidate_id)
                            .map(|candidate| candidate.passage_ids.clone())
                            .unwrap_or_default();
                        let placement = ScriptVisualPlacement {
                            placement_id: uuid::Uuid::new_v4().to_string(),
                            candidate_id,
                            review_state: ScriptVisualPlacementReviewState::default(),
                            passage_ids,
                            start_us: (state.placement_start_seconds * 1_000_000.0).round() as i64,
                            end_us: (state.placement_end_seconds * 1_000_000.0).round() as i64,
                            timing_basis: VisualTimingBasis::Manual,
                            source_in_us: (state.placement_source_in_seconds * 1_000_000.0).round() as i64,
                            timing_needs_review: false,
                        };
                        state.selected_placement_id = Some(placement.placement_id.clone());
                        document.placements.push(placement);
                        mark_dirty(state);
                    }
            });
            ui.separator();
            let selected_placement_id = state.selected_placement_id.clone();
            let selected_index = selected_placement_id.as_deref().and_then(|id| {
                document.placements.iter().position(|placement| placement.placement_id == id)
            });
            if let Some(index) = selected_index {
                render_selected_placement(
                    ui,
                    state,
                    document,
                    workspace,
                    index,
                    view,
                    pending_open_composition_id,
                    ctx,
                );
            } else {
                ui.label(egui::RichText::new("Sélectionne un segment de la ligne Visuels pour voir son état et sa destination.").color(TEXT_MUTED()));
            }
        });
}

fn has_prepared_transfer_operation(state: &ScriptVisualsUiState) -> bool {
    state.transfer_operations.values().any(|operation| {
        operation.status == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
    })
}

fn has_reconcile_transfer_operation(state: &ScriptVisualsUiState) -> bool {
    state.transfer_operations.values().any(|operation| {
        operation.status == crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
    })
}

fn receipt_for_placement(
    state: &ScriptVisualsUiState,
    placement_id: &str,
) -> Option<crate::editing_studio::ScriptVisualTransferReceipt> {
    receipts_for_placement(state, placement_id)
        .into_iter()
        .last()
}

fn receipts_for_placement(
    state: &ScriptVisualsUiState,
    placement_id: &str,
) -> Vec<crate::editing_studio::ScriptVisualTransferReceipt> {
    let mut receipts = state
        .transfer_receipts
        .values()
        .filter(|receipt| receipt.placement_id == placement_id)
        .cloned()
        .collect::<Vec<_>>();
    receipts.sort_by_key(|receipt| (receipt.committed_at_ms, receipt.operation_id.clone()));
    receipts
}

fn operation_for_placement(
    state: &ScriptVisualsUiState,
    placement_id: &str,
) -> Option<crate::editing_studio::ScriptVisualTransferOperation> {
    state
        .transfer_operations
        .values()
        .filter(|operation| operation.placement_id == placement_id)
        .max_by_key(|operation| {
            let priority = match operation.status {
                crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared => 5,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile => 4,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Committed => 3,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Cancelled => 2,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Undone => 1,
            };
            (
                priority,
                operation.updated_at_ms,
                operation.operation_id.clone(),
            )
        })
        .cloned()
}

fn render_pending_transfer_recovery(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let mut unresolved = state
        .transfer_operations
        .values()
        .filter(|operation| {
            matches!(
                operation.status,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                    | crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
            )
        })
        .cloned()
        .collect::<Vec<_>>();
    unresolved.sort_by_key(|operation| (operation.updated_at_ms, operation.operation_id.clone()));
    if unresolved.is_empty() {
        return;
    }

    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, WARNING()))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.heading("Transferts à reprendre ou à vérifier");
            ui.label(
                egui::RichText::new(
                    "Chaque envoi conserve sa destination et son intention. Une reprise ne crée pas un second clip; une opération ambiguë reste bloquée jusqu’à vérification.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            for operation in unresolved {
                ui.separator();
                let target_name = state
                    .compositions
                    .iter()
                    .find(|composition| {
                        composition.composition_id == operation.request.composition_id
                    })
                    .map(|composition| composition.name.as_str())
                    .unwrap_or("Montage cible indisponible");
                let candidate_title = operation
                    .candidate_snapshot
                    .as_ref()
                    .map(|candidate| candidate.title.as_str())
                    .unwrap_or("Candidat figé");
                ui.horizontal_wrapped(|ui| {
                    ui.strong(candidate_title);
                    ui.label(format!("→ {target_name}"));
                    ui.label(format!(
                        "opération {} · placement {}",
                        &operation.operation_id[..8.min(operation.operation_id.len())],
                        &operation.placement_id[..8.min(operation.placement_id.len())]
                    ));
                });
                match operation.status {
                    crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared => {
                        let worker_alive = operation.worker_is_alive();
                        ui.label(if worker_alive {
                            egui::RichText::new(
                                "Le transfert tourne dans une autre fenêtre; attends son reçu ou recharge son état.",
                            )
                            .color(WARNING())
                        } else {
                            egui::RichText::new(
                                "Aucun commit confirmé. La reprise revérifie les révisions et l’empreinte avant d’insérer le clip réservé.",
                            )
                            .color(WARNING())
                        });
                        ui.horizontal_wrapped(|ui| {
                            if !state.loading && ui.button("Recharger l’état").clicked()
                            {
                                state.transfer_journal_refresh_required = true;
                                let project_id = state.project_id.clone();
                                start_load(&project_id, state, ctx);
                            }
                            if ui
                                .add_enabled(
                                    !worker_alive
                                        && !busy_state(state)
                                        && !state.dirty
                                        && !state.transfer_journal_refresh_required,
                                    egui::Button::new("Reprendre cet envoi"),
                                )
                                .clicked()
                            {
                                start_resume_transfer(
                                    operation.operation_id.clone(),
                                    state,
                                    ctx,
                                );
                            }
                            let cancel_label = if state.dirty {
                                "Copier le brouillon puis annuler sans insertion"
                            } else {
                                "Annuler sans insertion"
                            };
                            if ui
                                .add_enabled(
                                    !worker_alive
                                        && !busy_state(state)
                                        && !state.transfer_journal_refresh_required,
                                    egui::Button::new(cancel_label),
                                )
                                .clicked()
                            {
                                if state.dirty
                                    && let Some(document) = &state.document
                                        && let Ok(snapshot) = serde_json::to_string_pretty(document) {
                                            ctx.copy_text(snapshot);
                                        }
                                start_transfer_action(
                                    operation.project_id.clone(),
                                    operation.document_id.clone(),
                                    operation.operation_id.clone(),
                                    false,
                                    state,
                                    ctx,
                                );
                            }
                        });
                    }
                    crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile => {
                        ui.colored_label(
                            ERROR(),
                            "Le reçu, le clip ou l’asset réservé ne concorde pas. Ne relance pas cet envoi avant vérification.",
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    !busy_state(state)
                                        && !state.dirty
                                        && !state.transfer_journal_refresh_required
                                        && !operation.worker_is_alive(),
                                    egui::Button::new("Vérifier reçu, clip et asset"),
                                )
                                .on_hover_text(
                                    "Relit le reçu, le montage et l’asset réservé. N’insère jamais de clip; le fichier réservé n’est nettoyé qu’après preuve qu’il n’est référencé par aucun montage.",
                                )
                                .clicked()
                            {
                                start_transfer_reconciliation(
                                    operation.operation_id.clone(),
                                    state,
                                    ctx,
                                );
                            }
                            if state.compositions.iter().any(|composition| {
                                composition.composition_id == operation.request.composition_id
                            }) && ui.button("Ouvrir le montage cible").clicked()
                            {
                                state.destination_composition_id =
                                    operation.request.composition_id.clone();
                                state.selected_placement_id =
                                    Some(operation.placement_id.clone());
                                *pending_open_composition_id =
                                    Some(operation.request.composition_id.clone());
                                *view = EditingStudioView::MontageVideo;
                            }
                            ui.label("Le brouillon reste conservé; cette opération est bloquée.");
                        });
                    }
                    _ => {}
                }
            }
            if has_prepared_transfer_operation(state) || has_reconcile_transfer_operation(state) {
                ui.label(
                    egui::RichText::new(
                        "Le document est figé jusqu’à la reprise, l’annulation ou la vérification du transfert, car l’opération conserve sa révision source.",
                    )
                    .small()
                    .color(TEXT_MUTED()),
                );
            }
        });
}

fn render_transfer_journal_refresh_guard(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if !state.transfer_journal_refresh_required {
        return;
    }
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, WARNING()))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.colored_label(
                WARNING(),
                "L’état du dernier transfert n’est pas encore confirmé. Le document et les nouveaux envois restent bloqués jusqu’au rechargement du journal.",
            );
            ui.horizontal(|ui| {
                if state.loading {
                    ui.spinner();
                    ui.label("Relecture du journal…");
                } else if ui.button("Recharger le journal des transferts").clicked() {
                    let project_id = state.project_id.clone();
                    start_load(&project_id, state, ctx);
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn render_selected_placement(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    index: usize,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let mut placement = document.placements[index].clone();
    let stale_voice_timing =
        placement_has_stale_voice_timing(document, &placement, &state.compositions);
    let candidate = document.candidate(&placement.candidate_id).cloned();
    if let Some(candidate) = candidate
        .as_ref()
        .filter(|candidate| !candidate.media_path.trim().is_empty())
    {
        ensure_candidate_file_status(
            ScriptVisualPreviewKey {
                candidate_id: candidate.candidate_id.clone(),
                media_path: candidate.media_path.clone(),
                media_sha256: candidate.media_sha256.clone(),
            },
            state,
            ctx,
        );
    }
    let receipt = receipt_for_placement(state, &placement.placement_id);
    let placement_receipts = receipts_for_placement(state, &placement.placement_id);
    let operation = operation_for_placement(state, &placement.placement_id);
    if placement_receipts.len() > 1 {
        ui.colored_label(
            WARNING(),
            format!(
                "{} reçus distincts existent pour ce placement. Aucun autre transfert ne sera autorisé; vérifie chaque destination ci-dessous.",
                placement_receipts.len()
            ),
        );
        for historical_receipt in &placement_receipts {
            let target_name = state
                .compositions
                .iter()
                .find(|composition| composition.composition_id == historical_receipt.composition_id)
                .map(|composition| composition.name.as_str())
                .unwrap_or("Montage cible indisponible");
            let reconciliation = transfer_receipt_state(historical_receipt, &state.compositions);
            ui.collapsing(
                format!(
                    "{} · {} · opération {}",
                    reconciliation.label, target_name, historical_receipt.operation_id,
                ),
                |ui| {
                    for line in &reconciliation.evidence {
                        ui.label(egui::RichText::new(line).small().color(TEXT_MUTED()));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if state.compositions.iter().any(|composition| {
                            composition.composition_id == historical_receipt.composition_id
                        }) && ui.button("Ouvrir cette cible dans Montage vidéo").clicked()
                        {
                            state.destination_composition_id =
                                historical_receipt.composition_id.clone();
                            state.selected_placement_id =
                                Some(historical_receipt.placement_id.clone());
                            *pending_open_composition_id =
                                Some(historical_receipt.composition_id.clone());
                            *view = EditingStudioView::MontageVideo;
                        }
                    });
                },
            );
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(
                candidate
                    .as_ref()
                    .map(|candidate| candidate.title.as_str())
                    .unwrap_or("Candidat absent"),
            )
            .strong(),
        );
        ui.label(format!(
            "{}–{} s",
            placement.start_us / 1_000_000,
            placement.end_us / 1_000_000
        ));
        if let Some(receipt) = receipt.as_ref() {
            ui.label(
                egui::RichText::new(format!(
                    "Transféré · rév. {} → {}",
                    receipt.composition_revision_before, receipt.composition_revision_after
                ))
                .color(ACCENT()),
            );
        } else if let Some(operation) = &operation {
            let label = if operation.status
                == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                && operation.worker_is_alive()
            {
                "envoi en cours dans une autre fenêtre"
            } else {
                operation.status.label()
            };
            ui.label(egui::RichText::new(label).color(
                if operation.status
                    == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                {
                    WARNING()
                } else {
                    TEXT_MUTED()
                },
            ));
        } else {
            ui.label(egui::RichText::new("Pas encore transféré").color(TEXT_MUTED()));
        }
    });
    let passage_options = document
        .passages
        .iter()
        .enumerate()
        .map(|(index, passage)| {
            let occurrence = match (passage.start_us, passage.end_us) {
                (Some(start), Some(end)) => format!(
                    "Passage {} · {}–{}",
                    index + 1,
                    format_time(start / 1_000_000),
                    format_time(end / 1_000_000)
                ),
                _ => format!("Passage {}", index + 1),
            };
            (
                passage.passage_id.clone(),
                passage.text.clone(),
                format!("{occurrence} · {}", passage.text),
            )
        })
        .collect::<Vec<_>>();
    if render_passage_link_editor(
        ui,
        "Passages concernés par ce placement",
        &passage_options,
        &mut document.placements[index].passage_ids,
        state.selected_passage_id.as_deref(),
        receipt.is_none() && operation.is_none(),
        "script-visual-placement-passage-links",
    ) {
        placement.passage_ids = document.placements[index].passage_ids.clone();
        mark_dirty(state);
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            operation.status == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
        })
    {
        ui.label(
            egui::RichText::new(
                "Cette opération est affichée dans le panneau de reprise ci-dessus.",
            )
            .small()
            .color(WARNING()),
        );
        return;
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            operation.status
                == crate::editing_studio::ScriptVisualTransferOperationStatus::Cancelled
        })
    {
        if ui
            .button("Créer un nouveau placement pour réessayer")
            .clicked()
        {
            let mut replacement = placement.clone();
            replacement.placement_id = uuid::Uuid::new_v4().to_string();
            document.placements.push(replacement.clone());
            state.selected_placement_id = Some(replacement.placement_id);
            mark_dirty(state);
        }
        ui.label(egui::RichText::new("L’intention annulée reste conservée dans l’historique. Le nouveau placement aura son propre identifiant.").small().color(TEXT_MUTED()));
        return;
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            operation.status
                == crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
        })
    {
        ui.colored_label(
            ERROR(),
            "L’envoi contient un état ambigu. Il est bloqué jusqu’à vérification du montage cible.",
        );
        return;
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            matches!(
                operation.status,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Committed
                    | crate::editing_studio::ScriptVisualTransferOperationStatus::Undone
            )
        })
    {
        ui.colored_label(
            ERROR(),
            "Le journal indique un transfert terminal mais son reçu est absent. Recharge le document et vérifie le montage cible avant toute nouvelle insertion.",
        );
        return;
    }
    if receipt.is_none() && operation.is_none() {
        let mut start_seconds = placement.start_us as f64 / 1_000_000.0;
        let mut end_seconds = placement.end_us as f64 / 1_000_000.0;
        let mut source_in_seconds = placement.source_in_us as f64 / 1_000_000.0;
        let mut timing_basis = placement.timing_basis;
        let mut remove_placement = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Ajuster le segment");
            ui.add(
                egui::DragValue::new(&mut start_seconds)
                    .speed(0.05)
                    .range(0.0..=21_600.0),
            );
            ui.label("à");
            ui.add(
                egui::DragValue::new(&mut end_seconds)
                    .speed(0.05)
                    .range(0.01..=21_600.0),
            );
            ui.label("Entrée source");
            ui.add(
                egui::DragValue::new(&mut source_in_seconds)
                    .speed(0.05)
                    .range(0.0..=21_600.0),
            );
            egui::ComboBox::from_id_salt((
                "script-visual-placement-basis",
                &placement.placement_id,
            ))
            .selected_text(timing_basis.label())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut timing_basis, VisualTimingBasis::Manual, "Manuel");
                ui.selectable_value(&mut timing_basis, VisualTimingBasis::Estimated, "Estimé");
                ui.selectable_value(&mut timing_basis, VisualTimingBasis::Imported, "Importé");
            });
            remove_placement = ui.small_button("Retirer de cette timeline").clicked();
        });
        let start_us = (start_seconds.max(0.0) * 1_000_000.0).round() as i64;
        let end_us = (end_seconds.max(0.0) * 1_000_000.0).round() as i64;
        let source_in_us = (source_in_seconds.max(0.0) * 1_000_000.0).round() as i64;
        if end_us > start_us
            && end_us <= 21_600_000_000
            && source_in_us <= 21_600_000_000
            && (start_us != placement.start_us
                || end_us != placement.end_us
                || source_in_us != placement.source_in_us
                || timing_basis != placement.timing_basis)
        {
            let updated = &mut document.placements[index];
            updated.start_us = start_us;
            updated.end_us = end_us;
            updated.source_in_us = source_in_us;
            updated.timing_basis = timing_basis;
            updated.timing_needs_review = false;
            mark_dirty(state);
        }
        if remove_placement {
            document.placements.remove(index);
            state.selected_placement_id = None;
            mark_dirty(state);
            return;
        }
    }
    if placement.timing_needs_review
        && receipt.is_none()
        && operation.is_none()
        && ui
            .button("Confirmer ces temps après vérification")
            .clicked()
    {
        document.placements[index].timing_needs_review = false;
        mark_dirty(state);
    }
    let linked_passage_needs_review = placement.passage_ids.iter().any(|id| {
        document.passage(id).is_some_and(|passage| {
            passage.needs_review
                || passage.timing_needs_review
                || passage.decision != VisualDecision::Unresolved
        })
    });
    if placement.timing_needs_review {
        ui.colored_label(
            WARNING(),
            "La voix repère a changé. Vérifie cette plage puis modifie ses temps ou confirme-les explicitement.",
        );
    }
    if stale_voice_timing && !placement.timing_needs_review {
        ui.colored_label(
            WARNING(),
            "Le repère voix a changé depuis ces temps estimés/importés. Actualise la référence et vérifie les temps, ou passe ce placement à un timing manuel explicite.",
        );
    }
    if linked_passage_needs_review {
        ui.colored_label(ERROR(), "Un passage lié a changé ou porte une décision explicite. Mets-le à jour avant le transfert.");
    }
    if placement.review_state != ScriptVisualPlacementReviewState::Approved {
        ui.colored_label(
            WARNING(),
            "Valide ce plan dans l’inspecteur narratif avant de le transférer.",
        );
    }
    if let Some(receipt) = receipt.as_ref() {
        let reconciliation = transfer_receipt_state(receipt, &state.compositions);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(reconciliation.label.clone())
                    .strong()
                    .color(reconciliation.color),
            );
            if let Some(detail) = reconciliation.detail.as_deref() {
                ui.label(egui::RichText::new(detail).small().color(TEXT_MUTED()));
            }
        });
        ui.collapsing("Détails vérifiables du reçu", |ui| {
            for line in &reconciliation.evidence {
                ui.label(egui::RichText::new(line).small().color(TEXT_MUTED()));
            }
            if let Some(provenance) = receipt.provenance.as_ref() {
                ui.label(
                    egui::RichText::new(format_transfer_provenance(provenance))
                        .small()
                        .color(TEXT_MUTED()),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Afficher dans Montage vidéo").clicked() {
                state.destination_composition_id = receipt.composition_id.clone();
                state.selected_placement_id = Some(receipt.placement_id.clone());
                *pending_open_composition_id = Some(receipt.composition_id.clone());
                *view = EditingStudioView::MontageVideo;
            }
            if ui.button("Afficher dans Timeline").clicked() {
                state.destination_composition_id = receipt.composition_id.clone();
                state.selected_placement_id = Some(receipt.placement_id.clone());
                *pending_open_composition_id = Some(receipt.composition_id.clone());
                *view = EditingStudioView::Timeline;
            }
            ui.label(
                egui::RichText::new(format!(
                    "Piste {} · clip {}",
                    receipt.track_id,
                    &receipt.clip_id[..8.min(receipt.clip_id.len())]
                ))
                .small()
                .color(TEXT_MUTED()),
            );
            let target_is_unchanged = state.compositions.iter().any(|composition| {
                composition.composition_id == receipt.composition_id
                    && composition.revision == receipt.composition_revision_after
            });
            if reconciliation.exact
                && target_is_unchanged
                && state
                    .immediate_undo_available
                    .contains(&receipt.operation_id)
                && ui.button("Annuler ce transfert immédiatement").clicked()
            {
                start_transfer_action(
                    receipt.project_id.clone(),
                    receipt.document_id.clone(),
                    receipt.placement_id.clone(),
                    true,
                    state,
                    ctx,
                );
            }
        });
        if reconciliation.label == "Transféré puis retiré du montage"
            && ui.button("Préparer une nouvelle copie…").clicked()
        {
            let mut replacement = placement.clone();
            replacement.placement_id = uuid::Uuid::new_v4().to_string();
            document.placements.push(replacement.clone());
            state.selected_placement_id = Some(replacement.placement_id);
            mark_dirty(state);
            state.notice = Some(
                "Nouveau placement créé. Le reçu antérieur reste terminal; le prochain envoi aura son propre identifiant.".into(),
            );
        }
        return;
    }

    let Some(candidate) = candidate else {
        ui.label(
            egui::RichText::new(
                "Choisis un candidat transférable avant de sélectionner une composition cible.",
            )
            .small()
            .color(TEXT_MUTED()),
        );
        return;
    };
    if !candidate.kind.can_transfer() {
        ui.label(egui::RichText::new("Les idées, liens et SVG restent ici comme références; aucun transfert de fichier n’est disponible pour ce type.").small().color(TEXT_MUTED()));
        return;
    }
    render_destination_selector(ui, state, workspace);
    if !candidate.rights_declared() {
        ui.colored_label(ERROR(), "Déclare des droits ou une autorisation vérifiée avant le transfert. « À vérifier » bloque cette action.");
    }
    let candidate_preview_key = ScriptVisualPreviewKey {
        candidate_id: candidate.candidate_id.clone(),
        media_path: candidate.media_path.clone(),
        media_sha256: candidate.media_sha256.clone(),
    };
    let candidate_file_status = state
        .file_status
        .as_ref()
        .filter(|(key, _)| key == &candidate_preview_key);
    let preview_file_unavailable = state.preview_error.as_ref().is_some_and(|(key, error)| {
        key == &candidate_preview_key
            && (error.contains("n’est plus accessible")
                || error.contains("ne désigne pas un fichier"))
    });
    let candidate_file_available =
        matches!(candidate_file_status, Some((_, Ok(())))) && !preview_file_unavailable;
    if !candidate_file_available {
        match candidate_file_status {
            Some((_, Err(error))) => {
                ui.colored_label(ERROR(), format!("Fichier local indisponible : {error}"));
            }
            Some((_, Ok(()))) if preview_file_unavailable => {
                ui.colored_label(
                    ERROR(),
                    "Le fichier local n’est plus accessible. Retrouve-le avant transfert.",
                );
            }
            _ if candidate.media_path.trim().is_empty() => {
                ui.colored_label(ERROR(), "Aucun fichier local n’est associé à ce candidat.");
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Vérification du fichier local et de son empreinte…");
                });
            }
        }
    }
    let candidate_fingerprint_mismatch =
        state.preview_error.as_ref().is_some_and(|(key, error)| {
            key == &candidate_preview_key
                && (error.contains("empreinte ne correspond plus")
                    || error.contains("changé pendant la préparation"))
        });
    if candidate_fingerprint_mismatch {
        ui.colored_label(ERROR(), "L’empreinte du fichier diffère de celle du candidat. Remplace ou réimporte le média avant transfert.");
    }
    let target = state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id);
    let target_fps = target
        .map(|composition| {
            crate::editing_studio::composition_frame_rate(composition.fps_num, composition.fps_den)
        })
        .unwrap_or((30, 1));
    let source_fps = crate::editing_studio::composition_frame_rate(
        candidate.media_fps_num,
        candidate.media_fps_den,
    );
    if let Some(target) = target {
        let target_key = ScriptVisualTransferTargetKey {
            placement_id: placement.placement_id.clone(),
            composition_id: target.composition_id.clone(),
            placement_start_us: placement.start_us,
            placement_end_us: placement.end_us,
            source_in_us: placement.source_in_us,
            candidate_id: candidate.candidate_id.clone(),
            candidate_kind: candidate.kind,
            candidate_sha256: candidate.media_sha256.clone(),
            candidate_fps_num: candidate.media_fps_num,
            candidate_fps_den: candidate.media_fps_den,
            candidate_duration_us: candidate.media_duration_us,
            composition_fps_num: target_fps.0,
            composition_fps_den: target_fps.1,
        };
        if state.transfer_target_key.as_ref() != Some(&target_key) {
            state.transfer_target_key = Some(target_key);
            state.transfer_target_start_seconds = placement.start_us as f64 / 1_000_000.0;
            state.transfer_target_end_seconds = placement.end_us as f64 / 1_000_000.0;
            state.transfer_target_source_in_seconds = placement.source_in_us as f64 / 1_000_000.0;
            state.transfer_target_mapping_confirmed = false;
        }
    } else {
        state.transfer_target_key = None;
        state.transfer_target_mapping_confirmed = false;
    }
    let target_inputs_valid = state.transfer_target_start_seconds.is_finite()
        && state.transfer_target_end_seconds.is_finite()
        && state.transfer_target_source_in_seconds.is_finite()
        && (0.0..=21_600.0).contains(&state.transfer_target_start_seconds)
        && (0.0..=21_600.0).contains(&state.transfer_target_end_seconds)
        && (0.0..=21_600.0).contains(&state.transfer_target_source_in_seconds);
    let target_input_start_us =
        (state.transfer_target_start_seconds.clamp(0.0, 21_600.0) * 1_000_000.0).round() as i64;
    let target_input_end_us =
        (state.transfer_target_end_seconds.clamp(0.0, 21_600.0) * 1_000_000.0).round() as i64;
    let target_input_source_in_us =
        (state.transfer_target_source_in_seconds.clamp(0.0, 21_600.0) * 1_000_000.0).round() as i64;
    let (target_start_us, target_end_us, target_source_in_us) = target
        .map(|_| {
            (
                snap_script_visual_time_to_frame(target_input_start_us, target_fps.0, target_fps.1),
                snap_script_visual_time_to_frame(target_input_end_us, target_fps.0, target_fps.1),
                if candidate.kind == VisualCandidateKind::Video {
                    snap_script_visual_time_to_frame(
                        target_input_source_in_us,
                        source_fps.0,
                        source_fps.1,
                    )
                } else {
                    0
                },
            )
        })
        .unwrap_or((placement.start_us, placement.end_us, placement.source_in_us));
    if target.is_some() {
        let mut target_timing_changed = false;
        ui.group(|ui| {
            ui.label(egui::RichText::new("Correspondance des temps").strong());
            ui.label(
                egui::RichText::new(format!(
                    "Timeline Visuels du script : {:.2}–{:.2} s. Le temps du montage cible reste indépendant.",
                    placement.start_us as f64 / 1_000_000.0,
                    placement.end_us as f64 / 1_000_000.0
                ))
                .small()
                .color(TEXT_MUTED()),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Montage · début");
                target_timing_changed |= ui.add(
                    egui::DragValue::new(&mut state.transfer_target_start_seconds)
                        .speed(0.05)
                        .range(0.0..=21_600.0),
                ).changed();
                ui.label("fin");
                target_timing_changed |= ui.add(
                    egui::DragValue::new(&mut state.transfer_target_end_seconds)
                        .speed(0.05)
                        .range(0.01..=21_600.0),
                ).changed();
                if candidate.kind == VisualCandidateKind::Video {
                    ui.label("entrée vidéo");
                    target_timing_changed |= ui.add(
                        egui::DragValue::new(&mut state.transfer_target_source_in_seconds)
                            .speed(0.05)
                            .range(0.0..=21_600.0),
                    ).changed();
                }
            });
            ui.checkbox(
                &mut state.transfer_target_mapping_confirmed,
                "Confirmer cette correspondance dans le montage choisi",
            );
        });
        if target_timing_changed {
            state.transfer_target_mapping_confirmed = false;
        }
        ui.label(
            egui::RichText::new(format!(
                "Insertion prévue : {} fps · {:.3}–{:.3} s{}",
                target_fps.0 as f64 / target_fps.1 as f64,
                target_start_us as f64 / 1_000_000.0,
                target_end_us as f64 / 1_000_000.0,
                if candidate.kind == VisualCandidateKind::Video {
                    format!(
                        " · entrée source {} s",
                        target_source_in_us as f64 / 1_000_000.0
                    )
                } else {
                    String::new()
                }
            ))
            .small()
            .color(TEXT_MUTED()),
        );
        if candidate.kind == VisualCandidateKind::Video {
            ui.label(
                egui::RichText::new(
                    "Le son incorporé à cette vidéo sera coupé dans le montage; la voix garde sa piste dédiée.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
        }
    }
    if !target_inputs_valid {
        ui.colored_label(
            ERROR(),
            "Les temps cibles doivent être finis et rester entre 0 et 6 heures.",
        );
    }
    if target.is_some() && !state.transfer_target_mapping_confirmed {
        ui.colored_label(
            WARNING(),
            "Confirme explicitement les temps proposés avant d’insérer dans la timeline du montage.",
        );
    }
    let snapped_interval_valid = target_inputs_valid && target_end_us > target_start_us;
    if !snapped_interval_valid {
        ui.colored_label(
            ERROR(),
            "La plage cible est invalide ou devient nulle après calage sur la grille du montage. Ajuste ses bornes.",
        );
    }
    let target_source_range_valid = candidate.kind != VisualCandidateKind::Video
        || target.is_some_and(|_| {
            candidate.media_duration_us > 0
                && target_source_in_us >= 0
                && target_source_in_us
                    .checked_add(target_end_us.saturating_sub(target_start_us))
                    .is_some_and(|end| end <= candidate.media_duration_us)
        });
    if !target_source_range_valid {
        ui.colored_label(
            ERROR(),
            "L’entrée et la durée prévues dépassent la durée du fichier vidéo.",
        );
    }
    let conflicting_video_clip = (candidate.kind == VisualCandidateKind::Video)
        .then(|| {
            target.and_then(|composition| {
                composition.video_clips.iter().find(|clip| {
                    clip.track_id == state.destination_track_id
                        && target_start_us < clip.start_us.saturating_add(clip.duration_us)
                        && clip.start_us < target_end_us
                })
            })
        })
        .flatten();
    let video_track_overlap = conflicting_video_clip.is_some();
    if let Some(clip) = conflicting_video_clip {
        ui.group(|ui| {
            ui.colored_label(ERROR(), "Collision sur la piste vidéo choisie");
            ui.label(format!(
                "Clip existant {} · {:.3}–{:.3} s sur la cible",
                &clip.clip_id[..8.min(clip.clip_id.len())],
                clip.start_us as f64 / 1_000_000.0,
                clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0,
            ));
            ui.label(format!(
                "Nouveau visuel · cible {:.3}–{:.3} s · source {:.3} s · ajuste la plage ou choisis une autre piste.",
                target_start_us as f64 / 1_000_000.0,
                target_end_us as f64 / 1_000_000.0,
                target_source_in_us as f64 / 1_000_000.0,
            ));
        });
    }
    let track_valid = target.is_some_and(|composition| {
        composition.tracks.iter().any(|track| {
            track.track_id == state.destination_track_id && !track.locked && track.visible
        })
    });
    if !video_track_overlap && target.is_some() && track_valid {
        ui.label(
            egui::RichText::new(format!(
                "✓ Aucun chevauchement vidéo sur la piste {}",
                state.destination_track_id
            ))
            .small()
            .color(egui::Color32::from_rgb(52, 211, 153)),
        );
    }
    let can_transfer = !state.dirty
        && !busy_state(state)
        && !state.transfer_journal_refresh_required
        && !has_prepared_transfer_operation(state)
        && !has_reconcile_transfer_operation(state)
        && receipt.is_none()
        && operation.is_none()
        && placement_receipts.len() <= 1
        && candidate.rights_declared()
        && placement.review_state == ScriptVisualPlacementReviewState::Approved
        && state.transfer_target_mapping_confirmed
        && target.is_some()
        && track_valid
        && snapped_interval_valid
        && target_source_range_valid
        && !video_track_overlap
        && !placement.timing_needs_review
        && !stale_voice_timing
        && !linked_passage_needs_review
        && candidate_file_available
        && !candidate_fingerprint_mismatch
        && candidate.media_is_fingerprintable();
    if target.is_none() {
        ui.label(
            "Aucun montage de destination. Crée d’abord un montage dans l’onglet Montage vidéo.",
        );
    }
    if state.dirty {
        ui.label(
            egui::RichText::new(
                "Enregistre les changements de Visuels du script avant le transfert.",
            )
            .small()
            .color(TEXT_MUTED()),
        );
    }
    if ui
        .add_enabled(
            can_transfer,
            egui::Button::new(
                egui::RichText::new("✓ Transférer ce visuel dans le montage").strong(),
            ),
        )
        .clicked()
        && let Some(composition) = state
            .compositions
            .iter()
            .find(|composition| composition.composition_id == state.destination_composition_id)
        {
            let request = ScriptVisualTransferRequest {
                project_id: document.project_id.clone(),
                document_id: document.document_id.clone(),
                document_revision: document.revision,
                placement_id: placement.placement_id.clone(),
                candidate_id: candidate.candidate_id.clone(),
                source_sha256: candidate.media_sha256.clone(),
                placement_start_us: placement.start_us,
                placement_end_us: placement.end_us,
                source_in_us: placement.source_in_us,
                target_start_us,
                target_end_us,
                target_source_in_us,
                timing_basis: placement.timing_basis,
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                track_id: state.destination_track_id.clone(),
            };
            start_transfer(request, state, ctx);
        }
}

fn destination_composition_label(composition: &crate::editing_studio::Composition) -> String {
    let short_id = composition
        .composition_id
        .chars()
        .take(8)
        .collect::<String>();
    format!(
        "{} · rév. {} · {}",
        composition.name, composition.revision, short_id
    )
}

fn render_destination_selector(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Montage cible");
        if state.compositions.is_empty() {
            ui.label("Aucun montage");
            return;
        }
        if !state
            .compositions
            .iter()
            .any(|composition| composition.composition_id == state.destination_composition_id)
        {
            state.destination_composition_id.clear();
            state.destination_track_id.clear();
        }
        let selected = state
            .compositions
            .iter()
            .find(|composition| composition.composition_id == state.destination_composition_id);
        let mut selected_in_combo = None;
        egui::ComboBox::from_id_salt("script-visuals-transfer-composition")
            .selected_text(
                selected
                    .map(destination_composition_label)
                    .unwrap_or_else(|| "Choisir un montage".to_owned()),
            )
            .show_ui(ui, |ui| {
                for composition in &state.compositions {
                    if ui
                        .selectable_label(
                            state.destination_composition_id == composition.composition_id,
                            destination_composition_label(composition),
                        )
                        .clicked()
                    {
                        selected_in_combo = Some(composition.composition_id.clone());
                    }
                }
            });
        if let Some(composition_id) = selected_in_combo {
            state.destination_composition_id = composition_id.clone();
            state.destination_track_id.clear();
            if workspace
                .composition
                .compositions
                .iter()
                .any(|comp| comp.composition_id == composition_id)
                && workspace.composition.select_composition(&composition_id)
            {
                state.synced_active_composition_id = composition_id;
            }
        }
        if let Some(composition) = state
            .compositions
            .iter()
            .find(|composition| composition.composition_id == state.destination_composition_id)
        {
            let eligible_tracks = composition
                .tracks
                .iter()
                .filter(|track| track.visible && !track.locked)
                .collect::<Vec<_>>();
            if !eligible_tracks
                .iter()
                .any(|track| track.track_id == state.destination_track_id)
            {
                state.destination_track_id.clear();
            }
            if eligible_tracks.is_empty() {
                ui.colored_label(
                    WARNING(),
                    "Aucune piste visible et déverrouillée dans ce montage. Rends une piste disponible dans Montage vidéo, puis recharge Visuels du script.",
                );
            } else {
                egui::ComboBox::from_id_salt("script-visuals-transfer-track")
                    .selected_text(
                        eligible_tracks
                            .iter()
                            .find(|track| track.track_id == state.destination_track_id)
                            .map(|track| track.name.as_str())
                            .unwrap_or("Choisir une piste"),
                    )
                    .show_ui(ui, |ui| {
                        for track in eligible_tracks {
                            ui.selectable_value(
                                &mut state.destination_track_id,
                                track.track_id.clone(),
                                &track.name,
                            );
                        }
                    });
            }
        }
    });
}

fn fit_timeline_label(
    painter: &egui::Painter,
    text: &str,
    max_width: f32,
    font_id: egui::FontId,
    color: egui::Color32,
) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() || max_width <= 0.0 {
        return String::new();
    }

    let width = |value: String| {
        painter
            .layout_no_wrap(value, font_id.clone(), color)
            .size()
            .x
    };
    if width(normalized.clone()) <= max_width {
        return normalized;
    }
    if width("…".to_owned()) > max_width {
        return String::new();
    }

    let characters = normalized.chars().collect::<Vec<_>>();
    let (mut low, mut high) = (0, characters.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        let prefix = characters[..middle].iter().collect::<String>();
        if width(format!("{prefix}…")) <= max_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let prefix = characters[..low].iter().collect::<String>();
    format!("{prefix}…")
}

fn format_time(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds >= 3600 {
        format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

fn busy_state(state: &ScriptVisualsUiState) -> bool {
    state.save_rx.is_some()
        || state.candidate_import_rx.is_some()
        || state.transfer_rx.is_some()
        || state.transfer_action_rx.is_some()
        || state.research_transfer_rx.is_some()
        || state.file_picker_rx.is_some()
        || state.batch_transfer_running
        || state.gallery.is_downloading()
}

fn refresh_word_cache(state: &mut ScriptVisualsUiState, script: &str) {
    let next_hash = script_sha256(script);
    if state.cached_script_sha256 != next_hash {
        refresh_word_cache_fields(
            &mut state.cached_script_sha256,
            &mut state.script_tokens,
            script,
            &mut state.word_range_start,
            &mut state.word_range_end,
        );
    }
}

fn refresh_word_cache_fields(
    cached_hash: &mut String,
    cached_tokens: &mut Vec<ScriptVisualToken>,
    script: &str,
    word_range_start: &mut u32,
    word_range_end: &mut u32,
) {
    *cached_tokens = tokenize_script(script);
    *cached_hash = script_sha256(script);
    let max = cached_tokens.len().max(1) as u32;
    *word_range_start = (*word_range_start).clamp(1, max);
    *word_range_end = (*word_range_end).clamp(*word_range_start, max);
}

fn start_load(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    let project_id = project_id.to_owned();
    let requested_composition_id = state.loaded_composition_id.clone();
    let (tx, rx) = mpsc::channel();
    state.loading = true;
    state.load_rx = Some(rx);
    state.undo_stack.clear();
    state.redo_stack.clear();
    state.timeline_drag_snapshot_pushed = false;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-load".into())
        .spawn(move || {
            let result = (|| {
                let store = StudioStore::open()?;
                let compositions = store.list_compositions(&project_id)?;
                let loaded_doc = store.load_script_visual_document_for_composition(
                    &project_id,
                    requested_composition_id.as_deref(),
                )?;
                let loaded_doc_id = loaded_doc
                    .as_ref()
                    .map(|doc| doc.document_id.clone())
                    .unwrap_or_default();
                let mut other_agent_paths = std::collections::HashSet::new();
                let mut project_candidates: Vec<ScriptVisualCandidate> = Vec::new();
                let mut seen_candidate_ids = std::collections::HashSet::new();
                let mut seen_media_keys = std::collections::HashSet::new();
                if let Some(doc) = loaded_doc.as_ref() {
                    for c in &doc.candidates {
                        seen_candidate_ids.insert(c.candidate_id.clone());
                        if !c.media_sha256.trim().is_empty() {
                            seen_media_keys.insert(format!("sha:{}", c.media_sha256.to_ascii_lowercase()));
                        } else if !c.media_path.trim().is_empty() {
                            seen_media_keys.insert(format!(
                                "path:{}",
                                local_sources::normalize_media_path_for_match(&c.media_path)
                            ));
                        } else if !c.source_url.trim().is_empty() {
                            seen_media_keys.insert(format!("url:{}", c.source_url.trim()));
                        }
                    }
                }
                for other in store.list_script_visual_documents(&project_id)? {
                    if other.document_id == loaded_doc_id {
                        continue;
                    }
                    for candidate in other.candidates {
                        if candidate.origin == ScriptVisualOrigin::Agent
                            && !candidate.media_path.trim().is_empty()
                        {
                            other_agent_paths.insert(local_sources::normalize_media_path_for_match(
                                &candidate.media_path,
                            ));
                        }
                        if !seen_candidate_ids.insert(candidate.candidate_id.clone()) {
                            continue;
                        }
                        let media_key = if !candidate.media_sha256.trim().is_empty() {
                            Some(format!("sha:{}", candidate.media_sha256.to_ascii_lowercase()))
                        } else if !candidate.media_path.trim().is_empty() {
                            Some(format!(
                                "path:{}",
                                local_sources::normalize_media_path_for_match(&candidate.media_path)
                            ))
                        } else if !candidate.source_url.trim().is_empty() {
                            Some(format!("url:{}", candidate.source_url.trim()))
                        } else {
                            None
                        };
                        if let Some(key) = media_key
                            && !seen_media_keys.insert(key)
                        {
                            continue;
                        }
                        let mut shared = candidate;
                        shared.passage_ids.clear();
                        shared.linked_clip_id = None;
                        project_candidates.push(shared);
                    }
                }
                let document = if let Some(doc) = loaded_doc {
                    Some(doc)
                } else if let Some(cid) = requested_composition_id.as_deref() {
                    let mut fresh = ScriptVisualDocument::new_for_composition(&project_id, Some(cid));
                    if let Some(comp) = compositions.iter().find(|c| c.composition_id == cid)
                        && (!comp.text_audio.script.trim().is_empty()
                            || !comp.text_audio.passages.is_empty())
                    {
                        crate::editing_studio::sync_script_visual_document_with_composition(
                            &mut fresh,
                            comp,
                        );
                    }
                    Some(fresh)
                } else {
                    None
                };
                let receipts = if let Some(document) = &document {
                    if document.revision > 0 {
                        store.list_script_visual_transfer_receipts(
                            &project_id,
                            &document.document_id,
                        )?
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };
                let operations = if let Some(document) = &document {
                    if document.revision > 0 {
                        store.list_script_visual_transfer_operations(
                            &project_id,
                            &document.document_id,
                        )?
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };
                Ok((
                    document,
                    compositions,
                    receipts,
                    operations,
                    other_agent_paths,
                    project_candidates,
                ))
            })();
            let _ = tx.send(ScriptVisualsLoadMessage {
                project_id,
                composition_id: requested_composition_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.loading = false;
        state.load_rx = None;
        state.error = Some(format!(
            "Impossible de lancer le chargement de Visuels du script : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_save(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    if state.external_revision_pending {
        state.save_due = None;
        if state.dirty {
            state
                .error
                .get_or_insert_with(|| EXTERNAL_REVISION_CONFLICT_ERROR.to_owned());
        }
        return;
    }
    let Some(mut document) = state.document.clone() else {
        return;
    };
    if document.composition_id.is_none() {
        document.composition_id = state.loaded_composition_id.clone();
    }
    let (tx, rx) = mpsc::channel();
    state.save_rx = Some(rx);
    state.save_due = None;
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-save".into())
        .spawn(move || {
            let result = StudioStore::open()
                .and_then(|mut store| store.save_script_visual_document(&document));
            let _ = tx.send(result);
        });
    if let Err(error) = spawn {
        state.save_rx = None;
        state.error = Some(format!("Impossible de lancer la sauvegarde : {error}"));
    }
    let _ = project_id;
    ctx.request_repaint_after(Duration::from_millis(100));
}

const MAX_UNDO_HISTORY: usize = 50;

pub(super) fn push_undo_snapshot(
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    state.undo_stack.push(document.clone());
    if state.undo_stack.len() > MAX_UNDO_HISTORY {
        let excess = state.undo_stack.len() - MAX_UNDO_HISTORY;
        state.undo_stack.drain(0..excess);
    }
    state.redo_stack.clear();
}

pub(super) fn undo_document(
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
) -> bool {
    let Some(previous) = state.undo_stack.pop() else {
        return false;
    };
    state.redo_stack.push(document.clone());
    *document = previous;
    state.selected_placement_id =
        retained_placement_selection(&document.placements, state.selected_placement_id.as_deref());
    refresh_word_cache(state, document.script_text());
    mark_dirty(state);
    true
}

pub(super) fn redo_document(
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
) -> bool {
    let Some(next) = state.redo_stack.pop() else {
        return false;
    };
    state.undo_stack.push(document.clone());
    *document = next;
    state.selected_placement_id =
        retained_placement_selection(&document.placements, state.selected_placement_id.as_deref());
    refresh_word_cache(state, document.script_text());
    mark_dirty(state);
    true
}

fn mark_dirty(state: &mut ScriptVisualsUiState) {
    state.dirty = true;
    if state.external_revision_pending {
        state.error = Some(EXTERNAL_REVISION_CONFLICT_ERROR.to_owned());
        state.save_due = None;
    } else {
        state.error = None;
        state.save_due = Some(Instant::now() + Duration::from_millis(900));
    }
}

fn reload_external_revision(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    state.external_revision_pending = false;
    state.external_revision_generation = state.external_revision_generation.wrapping_add(1);
    local_sources::cancel_scan(state);
    state.loaded = false;
    state.reload_confirmation = false;
    state.error = None;
    state.notice = Some("Une nouvelle révision Visuels a été détectée; rechargement…".into());
    start_load(project_id, state, ctx);
}

fn poll_external_document_identity(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if let Some(result) = poll_receiver(&state.external_revision_rx) {
        state.external_revision_rx = None;
        match result {
            Ok(message)
                if message.project_id == project_id
                    && message.composition_id == state.loaded_composition_id
                    && message.generation == state.external_revision_generation
                    && state.loaded =>
            {
                match message.identity {
                    Ok(identity) if identity != state.observed_document_identity => {
                        state.observed_document_identity = identity;
                        state.external_revision_pending = true;
                        match external_revision_action(state, ctx.wants_keyboard_input()) {
                            ExternalRevisionAction::Reload => {
                                reload_external_revision(project_id, state, ctx);
                            }
                            ExternalRevisionAction::Wait => {}
                            ExternalRevisionAction::PreserveLocalDraft => {
                                state.save_due = None;
                                state.error = Some(EXTERNAL_REVISION_CONFLICT_ERROR.to_owned());
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(error) => {
                        state.notice = Some(format!(
                            "Vérification de la révision externe indisponible : {error}"
                        ));
                    }
                }
            }
            Ok(_) => {}
            Err(error) => {
                state.notice = Some(format!("Le watcher de révision s’est arrêté : {error}"));
            }
        }
        ctx.request_repaint();
    }

    if state.external_revision_pending {
        match external_revision_action(state, ctx.wants_keyboard_input()) {
            ExternalRevisionAction::Reload => {
                reload_external_revision(project_id, state, ctx);
            }
            ExternalRevisionAction::Wait => {
                ctx.request_repaint_after(Duration::from_millis(300));
            }
            ExternalRevisionAction::PreserveLocalDraft => {
                state.save_due = None;
                state
                    .error
                    .get_or_insert_with(|| EXTERNAL_REVISION_CONFLICT_ERROR.to_owned());
            }
        }
    }

    let due = state
        .external_revision_due
        .is_none_or(|due| due <= Instant::now());
    if state.loaded && state.external_revision_rx.is_none() && due {
        let (tx, rx) = mpsc::channel();
        let worker_project_id = project_id.to_owned();
        let worker_composition_id = state.loaded_composition_id.clone();
        let generation = state.external_revision_generation;
        state.external_revision_rx = Some(rx);
        state.external_revision_due = Some(Instant::now() + Duration::from_secs(2));
        let repaint = ctx.clone();
        let spawn = thread::Builder::new()
            .name("studio-script-visuals-revision-watch".into())
            .spawn(move || {
                let identity = StudioStore::open().and_then(|store| {
                    store.script_visual_document_identity_for_composition(
                        &worker_project_id,
                        worker_composition_id.as_deref(),
                    )
                });
                let _ = tx.send(ScriptVisualExternalRevisionMessage {
                    project_id: worker_project_id,
                    composition_id: worker_composition_id,
                    generation,
                    identity,
                });
                repaint.request_repaint();
            });
        if let Err(error) = spawn {
            state.external_revision_rx = None;
            state.notice = Some(format!(
                "Impossible de lancer la vérification des révisions : {error}"
            ));
        }
    }
    if state.external_revision_rx.is_some() {
        ctx.request_repaint_after(Duration::from_millis(300));
    }
}

fn start_file_picker_for_candidate(
    replace_candidate_id: String,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if busy_state(state) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    state.file_picker_rx = Some(rx);
    state.file_picker_relink_candidate_id =
        (!replace_candidate_id.is_empty()).then_some(replace_candidate_id);
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-file-picker".into())
        .spawn(move || {
            let path = rfd::FileDialog::new()
                .add_filter(
                    "Médias visuels",
                    &["mp4", "jpg", "jpeg", "png", "webp", "svg"],
                )
                .pick_file();
            let _ = tx.send(path);
        });
    if let Err(error) = spawn {
        state.file_picker_rx = None;
        state.file_picker_relink_candidate_id = None;
        state.error = Some(format!(
            "Impossible d’ouvrir le sélecteur de média : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_candidate_import(
    project_id: &str,
    path: PathBuf,
    passage_ids: Vec<String>,
    replace_candidate_id: Option<String>,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let Some(generation) = state.candidate_import_generation.checked_add(1) else {
        state.error = Some(
            "Le compteur de vérifications médias a atteint sa limite; redémarre l’application pour continuer."
                .to_owned(),
        );
        return;
    };
    state.candidate_import_generation = generation;
    let project_id = project_id.to_owned();
    let expected_kind = replace_candidate_id.as_deref().and_then(|candidate_id| {
        state
            .document
            .as_ref()
            .and_then(|document| document.candidate(candidate_id))
            .map(|candidate| candidate.kind)
    });
    let (tx, rx) = mpsc::channel();
    let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_cancelled = std::sync::Arc::clone(&cancelled);
    state.candidate_import_rx = Some(rx);
    state.candidate_import_cancel = Some(cancelled);
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-candidate".into())
        .spawn(move || {
            let database = crate::storage::Database::open().ok();
            let result = local_sources::build_local_candidate_with_cache(
                &path,
                passage_ids,
                &worker_cancelled,
                database.as_ref(),
            )
            .and_then(|candidate| {
                if expected_kind.is_some_and(|expected| expected != candidate.kind) {
                    return Err("Choisis un média du même type que le fichier à remplacer.".into());
                }
                Ok(candidate)
            });
            let _ = tx.send(ScriptVisualCandidateImportMessage {
                project_id,
                generation,
                replace_candidate_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.candidate_import_rx = None;
        state.candidate_import_cancel = None;
        state.error = Some(format!(
            "Impossible de vérifier le fichier candidat : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn candidate_import_result_is_current(
    active_project_id: &str,
    active_generation: u64,
    reply_project_id: &str,
    reply_generation: u64,
) -> bool {
    active_project_id == reply_project_id && active_generation == reply_generation
}

fn start_transfer(
    request: ScriptVisualTransferRequest,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let project_id = request.project_id.clone();
    state.transfer_rx = Some(rx);
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-transfer".into())
        .spawn(move || {
            let result = transfer_script_visual_placement(&request);
            let _ = tx.send(ScriptVisualTransferMessage { project_id, result });
        });
    if let Err(error) = spawn {
        state.transfer_rx = None;
        state.error = Some(format!("Impossible de lancer le transfert : {error}"));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_resume_transfer(
    operation_id: String,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let project_id = state.project_id.clone();
    let worker_project_id = project_id.clone();
    state.transfer_rx = Some(rx);
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-transfer-resume".into())
        .spawn(move || {
            let result = resume_script_visual_transfer_operation(&operation_id);
            let _ = tx.send(ScriptVisualTransferMessage {
                project_id: worker_project_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.transfer_rx = None;
        state.error = Some(format!("Impossible de reprendre l’envoi : {error}"));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_transfer_action(
    project_id: String,
    document_id: String,
    identifier: String,
    undo: bool,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let worker_project_id = project_id.clone();
    state.transfer_action_rx = Some(rx);
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-transfer-action".into())
        .spawn(move || {
            let result = if undo {
                undo_script_visual_transfer(&project_id, &document_id, &identifier)
            } else {
                cancel_script_visual_transfer_operation(&identifier)
                    .map(|_| "Envoi annulé sans insertion dans le montage.".to_owned())
            };
            let _ = tx.send(ScriptVisualTransferActionMessage {
                project_id: worker_project_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.transfer_action_rx = None;
        state.error = Some(format!(
            "Impossible de lancer l’action de transfert : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_transfer_reconciliation(
    operation_id: String,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let project_id = state.project_id.clone();
    state.transfer_action_rx = Some(rx);
    state.error = None;
    let worker_project_id = project_id.clone();
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-reconcile".into())
        .spawn(move || {
            let reconciliation: Result<ScriptVisualTransferReconciliation, String> =
                reconcile_script_visual_transfer_operation(&operation_id);
            let result = reconciliation.map(|result| {
                let mut notice = format!(
                    "Vérification terminée · {} · opération {}.",
                    result.operation.status.label(),
                    result.operation.operation_id
                );
                if let Some(message) = result.message {
                    notice.push(' ');
                    notice.push_str(&message);
                }
                notice
            });
            let _ = tx.send(ScriptVisualTransferActionMessage {
                project_id: worker_project_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.transfer_action_rx = None;
        state.error = Some(format!(
            "Impossible de lancer la vérification du transfert : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn sync_workspace_compositions(state: &mut ScriptVisualsUiState, workspace: &StudioWorkspace) {
    if workspace.composition.loaded_for(&workspace.project_id) && !workspace.composition.loading {
        let mut merged = workspace.composition.compositions.clone();
        if let Some(active) = workspace
            .composition
            .active
            .as_ref()
            .filter(|composition| composition.project_id == workspace.project_id)
        {
            if let Some(slot) = merged
                .iter_mut()
                .find(|composition| composition.composition_id == active.composition_id)
            {
                *slot = active.clone();
            } else {
                merged.push(active.clone());
            }
        }
        let changed = merged.len() != state.compositions.len()
            || merged.iter().zip(state.compositions.iter()).any(|(a, b)| {
                a.composition_id != b.composition_id
                    || a.revision != b.revision
                    || a.name != b.name
                    || a.tracks.len() != b.tracks.len()
                    || a.video_clips.len() != b.video_clips.len()
                    || a.image_clips.len() != b.image_clips.len()
                    || a.text_clips.len() != b.text_clips.len()
                    || a.audio_clips.len() != b.audio_clips.len()
            });
        if changed {
            state.compositions = merged;
        }
    }

    let active_id = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == workspace.project_id)
        .map(|composition| composition.composition_id.as_str())
        .unwrap_or("");
    if !active_id.is_empty() && state.synced_active_composition_id != active_id {
        state.synced_active_composition_id = active_id.to_owned();
        state.destination_composition_id = active_id.to_owned();
        state.transfer_target_key = None;
        state.transfer_target_mapping_confirmed = false;
        state.batch_transfer_mapping_confirmed = false;
        let track_still_valid = workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| {
                composition.tracks.iter().any(|track| {
                    track.track_id == state.destination_track_id && track.visible && !track.locked
                })
            });
        if !track_still_valid {
            state.destination_track_id.clear();
        }
    }
}

fn sync_chronology_document(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    workspace: &StudioWorkspace,
    ctx: &egui::Context,
) {
    let Some(active_id) = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == project_id)
        .map(|composition| composition.composition_id.as_str())
    else {
        return;
    };
    if state.loaded_composition_id.as_deref() == Some(active_id) {
        return;
    }
    if state.loaded_composition_id.is_none()
        && state.document.as_ref().is_some_and(|doc| {
            doc.composition_id.as_deref() == Some(active_id)
                || (doc.revision == 0 && doc.candidates.is_empty() && doc.placements.is_empty())
        })
    {
        state.loaded_composition_id = Some(active_id.to_owned());
        if let Some(doc) = state.document.as_mut()
            && doc.composition_id.is_none()
        {
            doc.composition_id = Some(active_id.to_owned());
        }
        return;
    }
    if !state.loaded || state.loading || state.load_rx.is_some() || busy_state(state) {
        return;
    }
    if state.dirty {
        if !state.external_revision_pending {
            start_save(project_id, state, ctx);
        }
        return;
    }
    local_sources::cancel_scan(state);
    state.external_revision_pending = false;
    state.external_revision_generation = state.external_revision_generation.wrapping_add(1);
    state.selected_placement_id = None;
    state.selected_candidate_id = None;
    state.loaded_composition_id = Some(active_id.to_owned());
    state.loaded = false;
    start_load(project_id, state, ctx);
}

pub(super) fn copy_research_track(
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    state.research_clipboard = Some(document.clone());
    state.notice = Some(format!(
        "Piste Visuels · Recherche copiée ({} proposition(s), {} placement(s)).",
        document.candidates.len(),
        document.placements.len()
    ));
}

pub(super) fn paste_research_track(
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
) {
    let Some(source) = state.research_clipboard.clone() else {
        state.error = Some("Aucune piste Visuels · Recherche copiée dans le presse-papiers.".into());
        return;
    };
    push_undo_snapshot(state, document);
    match crate::editing_studio::copy_visual_research_to_document(&source, document) {
        Ok((added_candidates, added_placements)) => {
            mark_dirty(state);
            state.notice = Some(format!(
                "Recherche collée sur cette chronologie : +{added_candidates} proposition(s), +{added_placements} placement(s)."
            ));
        }
        Err(error) => {
            state.undo_stack.pop();
            state.error = Some(format!("Impossible de coller la piste de recherche : {error}"));
        }
    }
}

pub(super) fn clear_research_placements(
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
) {
    if document.placements.is_empty() {
        return;
    }
    push_undo_snapshot(state, document);
    document.placements.clear();
    state.selected_placement_id = None;
    mark_dirty(state);
    state.notice = Some("Placements de la piste Visuels · Recherche effacés (Ctrl+Z pour annuler).".into());
}

pub(super) fn transfer_research_track_to_chronology(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &StudioWorkspace,
    target_composition_id: Option<String>,
    move_mode: bool,
    ctx: &egui::Context,
) {
    if state.research_transfer_rx.is_some() {
        state.error = Some("Un transfert de recherche inter-chronologies est déjà en cours.".into());
        return;
    }
    let source = document.clone();
    let project_id_owned = project_id.to_owned();
    let template_comp = workspace.composition.active.clone();
    let next_name = workspace.composition.next_chronology_name();
    let next_created_at_ms = workspace.composition.next_chronology_created_at_ms();
    if move_mode {
        push_undo_snapshot(state, document);
        document.placements.clear();
        document.candidates.clear();
        state.selected_placement_id = None;
        state.selected_candidate_id = None;
        mark_dirty(state);
    }
    let (tx, rx) = mpsc::channel();
    state.research_transfer_rx = Some(rx);
    let repaint = ctx.clone();
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-research-transfer".into())
        .spawn(move || {
            let result = (|| -> Result<(String, Option<Composition>), String> {
                let mut store = StudioStore::open()?;
                let (target_cid, created_comp, target_label) = match target_composition_id {
                    Some(cid) => {
                        let comp = store
                            .list_compositions(&project_id_owned)?
                            .into_iter()
                            .find(|c| c.composition_id == cid)
                            .ok_or("La chronologie de destination n’existe plus.")?;
                        let label = comp.name.clone();
                        (cid, None, label)
                    }
                    None => {
                        let mut next = Composition::blank(&project_id_owned, &next_name);
                        next.created_at_ms = next_created_at_ms;
                        next.updated_at_ms = next_created_at_ms;
                        if let Some(base) = template_comp.as_ref() {
                            next.width = base.width;
                            next.height = base.height;
                            next.aspect_ratio = base.aspect_ratio;
                            next.fps_num = base.fps_num;
                            next.fps_den = base.fps_den;
                            next.render_engine = base.render_engine;
                            next.assets = base.assets.clone();
                        }
                        let saved_comp = store.save_composition(&next)?;
                        let cid = saved_comp.composition_id.clone();
                        let label = saved_comp.name.clone();
                        (cid, Some(saved_comp), label)
                    }
                };
                let mut target_doc = store
                    .load_script_visual_document_for_composition(&project_id_owned, Some(&target_cid))?
                    .unwrap_or_else(|| {
                        ScriptVisualDocument::new_for_composition(&project_id_owned, Some(&target_cid))
                    });
                let (added_c, added_p) =
                    crate::editing_studio::copy_visual_research_to_document(&source, &mut target_doc)?;
                let _ = store.save_script_visual_document(&target_doc)?;
                let verb = if move_mode { "déplacée" } else { "copiée" };
                Ok((
                    format!(
                        "Recherche {verb} vers « {target_label} » : +{added_c} proposition(s), +{added_p} placement(s)."
                    ),
                    created_comp,
                ))
            })();
            let _ = tx.send(result);
            repaint.request_repaint();
        });
    if let Err(error) = spawn {
        state.research_transfer_rx = None;
        state.error = Some(format!("Impossible de lancer le transfert de recherche : {error}"));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn poll_research_transfer(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let Some(result) = poll_receiver(&state.research_transfer_rx) else {
        return;
    };
    state.research_transfer_rx = None;
    match result {
        Ok(Ok((notice, created_comp))) => {
            state.notice = Some(notice);
            state.error = None;
            if let Some(comp) = created_comp
                && comp.project_id == project_id
            {
                if !workspace
                    .composition
                    .compositions
                    .iter()
                    .any(|c| c.composition_id == comp.composition_id)
                {
                    workspace.composition.compositions.push(comp);
                }
                workspace.composition.request_reload(ctx);
            }
        }
        Ok(Err(error)) => state.error = Some(error),
        Err(error) => {
            state.error = Some(format!("Le transfert de recherche a échoué : {error}"));
        }
    }
    ctx.request_repaint();
}

fn poll_io(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) -> bool {
    let mut reload_workspace_compositions = false;
    if let Some(result) = poll_receiver(&state.load_rx) {
        state.load_rx = None;
        state.loading = false;
        match result {
            Ok(message)
                if message.project_id == project_id
                    && message.composition_id == state.loaded_composition_id =>
            {
                match message.result {
                    Ok((
                        document,
                        compositions,
                        receipts,
                        operations,
                        other_agent_paths,
                        project_candidates,
                    )) => {
                        state.document = document;
                        state.project_candidates = project_candidates;
                        state.observed_document_identity = state
                            .document
                            .as_ref()
                            .filter(|document| document.revision > 0)
                            .map(|document| (document.document_id.clone(), document.revision));
                        state.external_revision_pending = false;
                        state.compositions = compositions;
                        state.transfer_receipts = receipts
                            .into_iter()
                            .map(|receipt| {
                                let key = if receipt.operation_id.is_empty() {
                                    format!(
                                        "legacy:{}:{}",
                                        receipt.placement_id, receipt.committed_at_ms
                                    )
                                } else {
                                    receipt.operation_id.clone()
                                };
                                (key, receipt)
                            })
                            .collect();
                        state.transfer_operations = operations
                            .into_iter()
                            .map(|operation| (operation.operation_id.clone(), operation))
                            .collect();
                        if !state.compositions.iter().any(|composition| {
                            composition.composition_id == state.destination_composition_id
                        }) {
                            state.destination_composition_id.clear();
                            state.destination_track_id.clear();
                        }
                        if let Some(document) = &state.document {
                            if !state.selected_passage_id.as_ref().is_some_and(|selected| {
                                document
                                    .passages
                                    .iter()
                                    .any(|passage| &passage.passage_id == selected)
                            }) {
                                state.selected_passage_id = document
                                    .passages
                                    .first()
                                    .map(|passage| passage.passage_id.clone());
                            }
                            if !state
                                .selected_candidate_id
                                .as_ref()
                                .is_some_and(|selected| {
                                    document
                                        .candidates
                                        .iter()
                                        .any(|candidate| &candidate.candidate_id == selected)
                                })
                            {
                                state.selected_candidate_id =
                                    gallery::preferred_default_candidate_id(&document.candidates);
                            }
                            state.selected_placement_id = retained_placement_selection(
                                &document.placements,
                                state.selected_placement_id.as_deref(),
                            );
                            if let Some(source) = &document.source {
                                state.selected_source_composition_id = source.composition_id.clone();
                            }
                            if let Some(voice) = &document.voice_reference {
                                state.selected_voice_clip_id = voice.audio_clip_id.clone();
                            }
                        }
                        state.loaded = true;
                        state.transfer_journal_refresh_required = false;
                        state.error = None;
                        // Phase 2: local sources are discovered off the UI thread so
                        // the document above is already visible and interactive.
                        let mut existing_paths = state
                            .document
                            .as_ref()
                            .map(|document| {
                                document
                                    .candidates
                                    .iter()
                                    .filter(|candidate| !candidate.media_path.is_empty())
                                    .map(|candidate| {
                                        local_sources::normalize_media_path_for_match(
                                            &candidate.media_path,
                                        )
                                    })
                                    .collect::<std::collections::HashSet<_>>()
                            })
                            .unwrap_or_default();
                        existing_paths.extend(other_agent_paths);
                        local_sources::start_scan(project_id, existing_paths, state, ctx);
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Ok(_) => {}
            Err(error) => {
                state.error = Some(format!(
                    "Le chargement de Visuels du script a échoué : {error}"
                ))
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.save_rx) {
        state.save_rx = None;
        match result {
            Ok(Ok(document)) => {
                state.observed_document_identity =
                    Some((document.document_id.clone(), document.revision));
                state.document = Some(document);
                state.dirty = false;
                state.save_due = None;
                state.error = None;
                state.notice = Some("Document Visuels du script enregistré.".into());
            }
            Ok(Err(error)) => {
                state.save_due = None;
                state.error = Some(error);
            }
            Err(error) => {
                state.save_due = None;
                state.error = Some(format!(
                    "La sauvegarde n’a pas renvoyé de résultat : {error}"
                ))
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.file_picker_rx) {
        state.file_picker_rx = None;
        let replace_candidate_id = state.file_picker_relink_candidate_id.take();
        match result {
            Ok(Some(path)) => {
                let passage_ids = state.selected_passage_id.iter().cloned().collect();
                start_candidate_import(
                    project_id,
                    path,
                    passage_ids,
                    replace_candidate_id,
                    state,
                    ctx,
                );
            }
            Ok(None) => {}
            Err(error) => state.error = Some(format!("Le sélecteur de fichier a échoué : {error}")),
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.candidate_import_rx) {
        state.candidate_import_rx = None;
        state.candidate_import_cancel = None;
        match result {
            Ok(message)
                if candidate_import_result_is_current(
                    project_id,
                    state.candidate_import_generation,
                    &message.project_id,
                    message.generation,
                ) =>
            {
                match message.result {
                    Ok(mut candidate) => {
                        if let Some(document) = state.document.as_mut() {
                            if let Some(replace_candidate_id) = message.replace_candidate_id {
                                if let Some(index) =
                                    document.candidates.iter().position(|existing| {
                                        existing.candidate_id == replace_candidate_id
                                    })
                                {
                                    let previous = document.candidates[index].clone();
                                    let unchanged_content = previous
                                        .media_sha256
                                        .eq_ignore_ascii_case(&candidate.media_sha256);
                                    candidate.candidate_id = previous.candidate_id.clone();
                                    candidate.passage_ids = previous.passage_ids.clone();
                                    candidate.query = previous.query.clone();
                                    candidate.title = previous.title.clone();
                                    candidate.description = previous.description.clone();
                                    if unchanged_content {
                                        candidate.source_url = previous.source_url;
                                        candidate.provider = previous.provider;
                                        candidate.creator = previous.creator;
                                        candidate.license = previous.license;
                                        candidate.credit = previous.credit;
                                        candidate.declared_use = previous.declared_use;
                                    }
                                    document.candidates[index] = candidate.clone();
                                    state.notice = Some(if unchanged_content {
                                        "Le fichier a été retrouvé; son empreinte et son aperçu ont été revérifiés.".into()
                                    } else {
                                        "Le média a été remplacé. Le titre et les notes sont conservés; vérifie la correspondance et redéclare les droits avant transfert.".into()
                                    });
                                } else {
                                    state.error = Some(
                                        "Le candidat à remplacer n’existe plus dans ce document."
                                            .into(),
                                    );
                                    return reload_workspace_compositions;
                                }
                            } else {
                                document.candidates.push(candidate.clone());
                                state.notice = Some("Le média local a été fingerprinté. Complète sa licence et son usage avant le transfert.".into());
                            }
                            state.selected_candidate_id = Some(candidate.candidate_id.clone());
                            mark_dirty(state);
                            state.error = None;
                        }
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Ok(_) => {}
            Err(error) => {
                state.error = Some(format!(
                    "La vérification du média n’a pas renvoyé de résultat : {error}"
                ))
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.transfer_rx) {
        state.transfer_rx = None;
        match result {
            Ok(message) if message.project_id == project_id => match message.result {
                Ok(receipt) => {
                    state.batch_transfer_current = None;
                    state
                        .immediate_undo_available
                        .insert(receipt.operation_id.clone());
                    state
                        .transfer_receipts
                        .insert(receipt.operation_id.clone(), receipt.clone());
                    state.notice = Some(format!(
                        "Transfert reçu · le montage {} est passé à la révision {}.",
                        receipt.composition_id, receipt.composition_revision_after
                    ));
                    state.error = None;
                    state.transfer_journal_refresh_required = true;
                    reload_workspace_compositions = true;
                    start_load(project_id, state, ctx);
                }
                Err(error) => {
                    if let Some(placement_id) = state.batch_transfer_current.take() {
                        state
                            .batch_transfer_failures
                            .push((placement_id, error.clone()));
                    }
                    state.notice = Some(format!(
                        "Le transfert n’a pas abouti; son journal est rechargé pour déterminer s’il faut reprendre ou corriger la demande : {error}"
                    ));
                    state.transfer_journal_refresh_required = true;
                    start_load(project_id, state, ctx);
                }
            },
            Ok(_) => {}
            Err(error) => {
                if let Some(placement_id) = state.batch_transfer_current.take() {
                    state
                        .batch_transfer_failures
                        .push((placement_id, error.clone()));
                }
                state.notice = Some(format!(
                    "Le transfert n’a pas renvoyé de résultat; son journal est rechargé : {error}"
                ));
                state.transfer_journal_refresh_required = true;
                start_load(project_id, state, ctx);
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.transfer_action_rx) {
        state.transfer_action_rx = None;
        match result {
            Ok(message) if message.project_id == project_id => match message.result {
                Ok(notice) => {
                    state.notice = Some(notice);
                    state.error = None;
                    state.transfer_journal_refresh_required = true;
                    reload_workspace_compositions = true;
                    start_load(project_id, state, ctx);
                }
                Err(error) => {
                    state.notice = Some(format!(
                        "L’action n’a pas été confirmée; l’état du journal est rechargé : {error}"
                    ));
                    state.error = None;
                    state.transfer_journal_refresh_required = true;
                    reload_workspace_compositions = true;
                    start_load(project_id, state, ctx);
                }
            },
            Ok(_) => {}
            Err(error) => {
                state.notice = Some(format!(
                    "L’action de transfert n’a pas renvoyé de résultat; l’état du journal est rechargé : {error}"
                ));
                state.transfer_journal_refresh_required = true;
                start_load(project_id, state, ctx);
            }
        }
        ctx.request_repaint();
    }
    reload_workspace_compositions
}

fn poll_receiver<T>(receiver: &Option<Receiver<T>>) -> Option<Result<T, String>> {
    match receiver.as_ref()?.try_recv() {
        Ok(value) => Some(Ok(value)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("le worker est arrêté".into())),
    }
}

#[cfg(test)]
mod script_visuals_ui_tests {
    use super::*;

    #[test]
    fn loading_a_document_does_not_choose_an_implicit_replacement_target() {
        let placements = [ScriptVisualPlacement {
            placement_id: "placement-1".into(),
            candidate_id: "candidate-1".into(),
            review_state: ScriptVisualPlacementReviewState::Proposed,
            passage_ids: vec!["passage-1".into()],
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_basis: VisualTimingBasis::Estimated,
            source_in_us: 0,
            timing_needs_review: true,
        }];

        assert_eq!(retained_placement_selection(&placements, None), None);
        assert_eq!(
            retained_placement_selection(&placements, Some("placement-1")),
            Some("placement-1".into())
        );
        assert_eq!(
            retained_placement_selection(&placements, Some("removed")),
            None
        );
    }

    #[test]
    fn candidate_import_result_requires_the_current_project_and_generation() {
        assert!(candidate_import_result_is_current(
            "project-a",
            9,
            "project-a",
            9
        ));
        assert!(!candidate_import_result_is_current(
            "project-a",
            11,
            "project-a",
            9
        ));
        assert!(!candidate_import_result_is_current(
            "project-a",
            9,
            "project-b",
            9
        ));
    }

    #[test]
    fn candidate_import_checks_cancellation_before_touching_the_path() {
        let cancelled = std::sync::atomic::AtomicBool::new(true);
        let error = local_sources::build_local_candidate_cancellable(
            Path::new("missing-media.mp4"),
            Vec::new(),
            &cancelled,
        )
        .expect_err("cancellation should stop candidate inspection");
        assert!(error.contains("annulée"));
    }

    #[test]
    fn external_revision_waits_for_edits_and_reloadable_state() {
        let mut state = ScriptVisualsUiState::default();
        assert_eq!(
            external_revision_action(&state, false),
            ExternalRevisionAction::Reload
        );

        state.loading = true;
        assert_eq!(
            external_revision_action(&state, false),
            ExternalRevisionAction::Wait
        );
        state.loading = false;

        state.dirty = true;
        assert_eq!(
            external_revision_action(&state, false),
            ExternalRevisionAction::PreserveLocalDraft
        );
        state.dirty = false;

        assert_eq!(
            external_revision_action(&state, true),
            ExternalRevisionAction::Wait
        );
    }

    #[test]
    fn dirty_state_keeps_conflict_visible_and_cancels_autosave() {
        let mut state = ScriptVisualsUiState::default();
        state.external_revision_pending = true;

        mark_dirty(&mut state);

        assert!(state.dirty);
        assert_eq!(state.save_due, None);
        assert_eq!(
            state.error.as_deref(),
            Some(EXTERNAL_REVISION_CONFLICT_ERROR)
        );
    }

    #[test]
    fn local_image_import_stores_its_dimensions_and_hash() {
        let path = std::env::temp_dir().join(format!(
            "track-content-script-visual-image-{}.png",
            uuid::Uuid::new_v4()
        ));
        let image = image::RgbaImage::from_pixel(7, 5, image::Rgba([12, 34, 56, 255]));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        std::fs::write(&path, encoded.into_inner()).unwrap();

        let cancelled = std::sync::atomic::AtomicBool::new(false);
        let candidate =
            local_sources::build_local_candidate_cancellable(&path, Vec::new(), &cancelled)
                .unwrap();

        assert_eq!(candidate.media_width, 7);
        assert_eq!(candidate.media_height, 5);
        assert_eq!(
            candidate.media_sha256,
            crate::editing_studio::hash_file(&path).unwrap()
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sync_workspace_compositions_tracks_active_chronology_switch_and_clears_confirmation() {
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project-a".into();
        workspace.composition.project_id = "project-a".into();
        let mut comp_1 = Composition::blank("project-a", "Chronologie 01");
        comp_1.tracks = vec![CompositionTrack {
            track_id: "track-v1".into(),
            name: "V1".into(),
            locked: false,
            visible: true,
            muted: false,
        }];
        let mut comp_2 = Composition::blank("project-a", "Chronologie 02");
        comp_2.tracks = vec![CompositionTrack {
            track_id: "track-alt".into(),
            name: "V2".into(),
            locked: false,
            visible: true,
            muted: false,
        }];
        let comp_1_id = comp_1.composition_id.clone();
        let comp_2_id = comp_2.composition_id.clone();
        workspace.composition.compositions = vec![comp_1.clone(), comp_2.clone()];
        workspace.composition.active = Some(comp_1);

        let mut state = ScriptVisualsUiState::default();
        state.project_id = "project-a".into();
        state.destination_track_id = "track-v1".into();
        state.transfer_target_mapping_confirmed = true;

        sync_workspace_compositions(&mut state, &workspace);
        assert_eq!(state.synced_active_composition_id, comp_1_id);
        assert_eq!(state.destination_composition_id, comp_1_id);
        assert_eq!(state.destination_track_id, "track-v1");
        assert!(!state.transfer_target_mapping_confirmed);

        state.transfer_target_mapping_confirmed = true;
        workspace.composition.active = Some(comp_2);
        sync_workspace_compositions(&mut state, &workspace);
        assert_eq!(state.synced_active_composition_id, comp_2_id);
        assert_eq!(state.destination_composition_id, comp_2_id);
        assert!(state.destination_track_id.is_empty());
        assert!(!state.transfer_target_mapping_confirmed);
    }
}
