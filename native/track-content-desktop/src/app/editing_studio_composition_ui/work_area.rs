use std::path::PathBuf;

use eframe::egui;
use serde_json::Value;

use crate::editing_studio::{
    AudioClipKind, Composition, CompositionTrack, TimelineEdit, TimelineShareContext,
    TimelineShareSnapshot, TimelineShareTarget, WorkAreaRange, snap_time_to_timeline,
};

use super::*;

const WORK_AREA_VIOLET: egui::Color32 = egui::Color32::from_rgb(184, 133, 255);
const WORK_AREA_DRAG_ID: &str = "studio-work-area-translate";
const WORK_AREA_NOTE_OPEN_ID: &str = "studio-work-area-note-open";
const WORK_AREA_NOTE_TEXT_ID: &str = "studio-work-area-note-text";

#[derive(Clone, Copy)]
enum QuickAction {
    AnimateStill,
    FindBroll,
    AudioCuts,
    Subrender,
    AddMarkers,
    CopyContext,
}
pub(super) fn draw_hud(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    tracks: &[CompositionTrack],
    project_title: &str,
) {
    if workspace.composition.work_area.is_none() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Zone In/Out").color(TEXT_MUTED));
            ui.label(egui::RichText::new("I · O · X").monospace().color(TEXT_DISABLED));
            ui.label("Marque une plage pour afficher ses actions rapides.");
        });
        return;
    }

    let (in_us, out_us, track_ids, duration_us, frame_count) = {
        let area = workspace.composition.work_area.as_ref().expect("zone is present");
        let composition = workspace.composition.active.as_ref();
        let duration = area.duration_us();
        let frame_count = composition.and_then(|composition| {
            area.frame_count(composition.fps_num, composition.fps_den)
        });
        (
            area.in_us,
            area.out_us,
            area.track_ids.clone(),
            duration,
            frame_count,
        )
    };
    let (can_animate, can_find_broll, can_cut_audio, can_subrender, can_markers) = {
        let comp = workspace.composition.active.as_ref();
        let bounds = workspace
            .composition
            .work_area
            .as_ref()
            .and_then(WorkAreaRange::bounds);
        let static_clip = comp.zip(bounds).is_some_and(|(composition, (start, end))| {
            has_overlapping_static(composition, start, end, track_ids.as_deref())
        });
        let voiceover = comp.zip(bounds).is_some_and(|(composition, (start, end))| {
            has_overlapping_voiceover(composition, start, end, track_ids.as_deref())
        });
        let broll_context = comp.zip(bounds).is_some_and(|(composition, (start, end))| {
            has_broll_context(composition, start, end, track_ids.as_deref())
        });
        let renderable = duration_us.is_some_and(|duration| (1_000_000..=30_000_000).contains(&duration));
        (
            static_clip,
            broll_context,
            voiceover,
            renderable,
            workspace.composition.can_add_timeline_marker() && duration_us.is_some(),
        )
    };
    let mut action = None;
    let violet_dim = WORK_AREA_VIOLET.gamma_multiply(0.72);
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(38, 30, 51))
        .stroke(egui::Stroke::new(1.0, violet_dim))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("ZONE").strong().color(WORK_AREA_VIOLET));
                ui.label(format!(
                    "IN {}",
                    in_us.map_or_else(|| "—".to_owned(), |value| super::format_timestamp(value as f64 / 1_000_000.0))
                ));
                ui.label(format!(
                    "OUT {}",
                    out_us.map_or_else(|| "—".to_owned(), |value| super::format_timestamp(value as f64 / 1_000_000.0))
                ));
                match (duration_us, frame_count) {
                    (Some(duration), Some(frames)) => ui.label(format!(
                        "{} · {frames} frames",
                        super::format_timestamp(duration as f64 / 1_000_000.0)
                    )),
                    _ => ui.label(egui::RichText::new("Complète In et Out").color(TEXT_MUTED)),
                };
                scope_selector(ui, workspace, tracks);
                ui.menu_button("⚡ Actions rapides", |menu| {
                    if menu
                        .add_enabled(can_animate, egui::Button::new("🎨 Animer plan statique"))
                        .clicked()
                    {
                        action = Some(QuickAction::AnimateStill);
                        menu.close();
                    }
                    if menu
                        .add_enabled(can_find_broll, egui::Button::new("🎬 Trouver B-Roll"))
                        .clicked()
                    {
                        action = Some(QuickAction::FindBroll);
                        menu.close();
                    }
                    if menu
                        .add_enabled(can_cut_audio, egui::Button::new("✂ Coupe audio / Hésitations"))
                        .clicked()
                    {
                        action = Some(QuickAction::AudioCuts);
                        menu.close();
                    }
                    if menu
                        .add_enabled(can_subrender, egui::Button::new("🧪 Rendu test isolé · MP4 en boucle"))
                        .clicked()
                    {
                        action = Some(QuickAction::Subrender);
                        menu.close();
                    }
                    if menu
                        .add_enabled(can_markers, egui::Button::new("📌 Poser un marqueur et une note"))
                        .clicked()
                    {
                        action = Some(QuickAction::AddMarkers);
                        menu.close();
                    }
                    menu.separator();
                    if menu
                        .add_enabled(
                            duration_us.is_some(),
                            egui::Button::new("📋 Copier le contexte complet en JSON"),
                        )
                        .clicked()
                    {
                        action = Some(QuickAction::CopyContext);
                        menu.close();
                    }
                });
                if workspace.subrender_preview.is_some() || workspace.subrender_preview_pending {
                    let label = if workspace.subrender_preview_pending { "Arrêter le rendu" } else { "Arrêter la boucle" };
                    if ui.button(label).clicked() {
                        let pending = workspace.subrender_preview_pending;
                        workspace.stop_subrender_preview();
                        if !pending {
                            workspace.current_time_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
                            let _ = workspace.player.command("seek", Some(workspace.current_time_seconds));
                        }
                    }
                }
                if ui.small_button("×").on_hover_text("Effacer la zone · D / Alt+X").clicked() {
                    workspace.stop_subrender_preview();
                    workspace.composition.clear_work_area();
                }
            });
        });

    if let Some(action) = action {
        run_action(action, ctx, workspace, project_title);
    }
    draw_note_dialog(ctx, workspace);
}

fn scope_selector(ui: &mut egui::Ui, workspace: &mut StudioWorkspace, tracks: &[CompositionTrack]) {
    let selected = workspace
        .composition
        .work_area
        .as_ref()
        .and_then(|area| area.track_ids.clone());
    let selected_label = match selected.as_deref() {
        None => "Toutes les pistes".to_owned(),
        Some([track_id]) => tracks
            .iter()
            .find(|track| track.track_id == *track_id)
            .map_or_else(|| "1 piste".to_owned(), |track| track.name.clone()),
        Some(ids) => format!("{} pistes", ids.len()),
    };
    let mut changed = false;
    egui::ComboBox::from_id_salt("studio-work-area-track-scope")
        .selected_text(selected_label)
        .width(132.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(selected.is_none(), "Toutes les pistes").clicked()
                && let Some(area) = workspace.composition.work_area.as_mut()
            {
                area.track_ids = None;
                changed = true;
            }
            for track in tracks {
                let is_selected = selected.as_ref().is_some_and(|ids| ids.iter().any(|id| id == &track.track_id));
                if ui.selectable_label(is_selected, &track.name).clicked()
                    && let Some(area) = workspace.composition.work_area.as_mut()
                {
                    area.track_ids = Some(vec![track.track_id.clone()]);
                    changed = true;
                }
            }
        });
    if changed {
        workspace.stop_subrender_preview();
    }
}

fn run_action(
    action: QuickAction,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
) {
    match action {
        QuickAction::AnimateStill => copy_action_prompt(ctx, workspace, project_title, PromptKind::AnimateStill),
        QuickAction::FindBroll => copy_action_prompt(ctx, workspace, project_title, PromptKind::FindBroll),
        QuickAction::AudioCuts => copy_action_prompt(ctx, workspace, project_title, PromptKind::AudioCuts),
        QuickAction::Subrender => match workspace.start_work_area_preview() {
            Ok((run_id, _)) => workspace.composition.notice = Some(format!(
                "Rendu test {run_id} en cours. Le MP4 s’ouvrira en boucle dans le lecteur à la fin du calcul."
            )),
            Err(error) => workspace.composition.notice = Some(error),
        },
        QuickAction::AddMarkers => {
            workspace.stop_subrender_preview();
            ctx.data_mut(|data| {
                data.insert_temp(egui::Id::new(WORK_AREA_NOTE_OPEN_ID), true);
                data.insert_temp(egui::Id::new(WORK_AREA_NOTE_TEXT_ID), "À retravailler".to_owned());
            });
        }
        QuickAction::CopyContext => copy_full_context(ctx, workspace, project_title),
    }
}

#[derive(Clone, Copy)]
enum PromptKind {
    AnimateStill,
    FindBroll,
    AudioCuts,
}

fn copy_action_prompt(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    kind: PromptKind,
) {
    let prompt = workspace
        .composition
        .active
        .as_ref()
        .zip(workspace.composition.work_area.as_ref())
        .and_then(|(composition, area)| {
            let (start_us, end_us) = area.bounds()?;
            Some((composition, area, start_us, end_us))
        })
        .and_then(|(composition, area, start_us, end_us)| {
            build_prompt(kind, project_title, composition, area, start_us, end_us)
        });
    if let Some((prompt, label)) = prompt {
        ctx.copy_text(prompt);
        workspace.composition.notice = Some(format!("Prompt « {label} » copié avec les timecodes et médias présents dans la zone."));
    } else {
        workspace.composition.notice = Some("Aucun clip ou texte exploitable ne recoupe cette zone et ces pistes.".into());
    }
}

fn build_prompt(
    kind: PromptKind,
    project_title: &str,
    composition: &Composition,
    area: &WorkAreaRange,
    start_us: i64,
    end_us: i64,
) -> Option<(String, &'static str)> {
    let start = super::format_timestamp(start_us as f64 / 1_000_000.0);
    let end = super::format_timestamp(end_us as f64 / 1_000_000.0);
    let project = format!("Projet : {project_title}\nComposition : {}\nZone : {start} → {end}\n", composition.name);
    match kind {
        PromptKind::AnimateStill => {
            let target = composition
                .image_clips
                .iter()
                .filter(|clip| overlaps(clip.start_us, clip.duration_us, start_us, end_us, area, &clip.track_id))
                .find_map(|clip| {
                    let asset = composition.asset(&clip.asset_id)?;
                    Some(format!("Image « {} »\nPiste : {}\nMédia : {}", asset.name, track_name(composition, &clip.track_id), asset.path))
                })
                .or_else(|| {
                    composition.video_clips.iter()
                        .filter(|clip| overlaps(clip.start_us, clip.duration_us, start_us, end_us, area, &clip.track_id))
                        .find_map(|clip| {
                            let asset = composition.asset(&clip.asset_id)?;
                            Some(format!("Plan vidéo « {} » · prendre une image de référence au timecode {start}\nPiste : {}\nMédia : {}", asset.name, track_name(composition, &clip.track_id), asset.path))
                        })
                })?;
            Some((format!(
                "{project}Cible détectée :\n{target}\n\nPrépare un prompt de motion design pour dynamiser ce plan sans remplacer son sujet ni inventer de contenu. Propose un mouvement de caméra mesuré, une évolution visuelle lisible sur la durée de la zone, le point de départ et d’arrivée, et les précautions pour éviter déformations, scintillement ou texte illisible."
            ), "Animer plan statique"))
        }
        PromptKind::FindBroll => {
            let context = broll_context(composition, start_us, end_us, area)?;
            let source_instruction = if has_overlapping_voiceover(
                composition,
                start_us,
                end_us,
                area.track_ids.as_deref(),
            ) {
                "Écoute et transcris uniquement les portions des médias audio indiquées par leurs timecodes."
            } else {
                "Aucune voix off n’est fournie : appuie-toi sur les textes affichés comme indices visuels, sans les présenter comme une narration orale."
            };
            Some((format!(
                "{project}{context}\n\nPrépare une recherche B-Roll précise à partir de ces éléments. {source_instruction} Le texte stocké au niveau d’un clip peut couvrir une plage plus large et n’est pas aligné mot à mot : ne le présente pas comme la transcription exacte de la sélection. Donne des mots-clés français et anglais, les sujets/cadrages à privilégier, les transitions possibles et les termes à éviter. Ne reformule pas la narration et ne propose pas de visuel sans lien explicite."
            ), "Trouver B-Roll"))
        }
        PromptKind::AudioCuts => {
            let clips = composition.audio_clips.iter()
                .filter(|clip| {
                    if clip.kind != AudioClipKind::Voiceover {
                        return false;
                    }
                    let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                    overlaps(start, clip.duration_us, start_us, end_us, area, &clip.track_id)
                })
                .map(|clip| {
                    let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                    let media_path = composition.asset(&clip.asset_id).map_or("média audio inconnu", |asset| asset.path.as_str());
                    format!("- {} · {} · {} → {} · média : {}", track_name(composition, &clip.track_id), clip.narration_text.trim().chars().take(110).collect::<String>(), super::format_timestamp(start.max(start_us) as f64 / 1_000_000.0), super::format_timestamp(start.saturating_add(clip.duration_us).min(end_us) as f64 / 1_000_000.0), media_path)
                })
                .collect::<Vec<_>>();
            if clips.is_empty() {
                return None;
            }
            Some((format!(
                "{project}Clips audio qui recoupent la zone :\n{}\n\nAnalyse l’audio de cette plage pour repérer les silences au-delà de 400 ms, hésitations, reprises et respirations gênantes. Retourne des timecodes de début/fin précis, distingue les hésitations utiles des pauses naturelles, conserve le sens et les respirations nécessaires, et propose des coupes non destructives avec fondus de 30 ms. Signale les incertitudes au lieu d’inventer des détections.",
                clips.join("\n")
            ), "Coupe audio / Hésitations"))
        }
    }
}

fn overlaps(start: i64, duration: i64, range_start: i64, range_end: i64, area: &WorkAreaRange, track_id: &str) -> bool {
    area.includes_track(track_id)
        && start < range_end
        && start.saturating_add(duration) > range_start
}

fn track_name<'a>(composition: &'a Composition, track_id: &str) -> &'a str {
    composition.tracks.iter().find(|track| track.track_id == track_id)
        .map_or("Piste inconnue", |track| track.name.as_str())
}

fn has_overlapping_static(composition: &Composition, start_us: i64, end_us: i64, tracks: Option<&[String]>) -> bool {
    composition.image_clips.iter().any(|clip| {
        clip.start_us < end_us && clip.start_us.saturating_add(clip.duration_us) > start_us
            && tracks.is_none_or(|tracks| tracks.iter().any(|id| id == &clip.track_id))
    }) || composition.video_clips.iter().any(|clip| {
        clip.start_us < end_us && clip.start_us.saturating_add(clip.duration_us) > start_us
            && tracks.is_none_or(|tracks| tracks.iter().any(|id| id == &clip.track_id))
    })
}

fn has_broll_context(
    composition: &Composition,
    start_us: i64,
    end_us: i64,
    tracks: Option<&[String]>,
) -> bool {
    has_overlapping_voiceover(composition, start_us, end_us, tracks)
        || composition.text_clips.iter().any(|clip| {
            clip.start_us < end_us
                && clip.start_us.saturating_add(clip.duration_us) > start_us
                && tracks.is_none_or(|tracks| tracks.iter().any(|id| id == &clip.track_id))
        })
}

fn has_overlapping_voiceover(
    composition: &Composition,
    start_us: i64,
    end_us: i64,
    tracks: Option<&[String]>,
) -> bool {
    composition.audio_clips.iter().any(|clip| {
        if clip.kind != AudioClipKind::Voiceover
            || tracks.is_some_and(|tracks| !tracks.iter().any(|id| id == &clip.track_id))
        {
            return false;
        }
        let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
        start < end_us && start.saturating_add(clip.duration_us) > start_us
    })
}

fn broll_context(
    composition: &Composition,
    start_us: i64,
    end_us: i64,
    area: &WorkAreaRange,
) -> Option<String> {
    let voiceovers = composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == AudioClipKind::Voiceover)
        .filter_map(|clip| {
            let clip_start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            if !overlaps(clip_start, clip.duration_us, start_us, end_us, area, &clip.track_id) {
                return None;
            }
            let segment_start = clip_start.max(start_us);
            let segment_end = clip_start.saturating_add(clip.duration_us).min(end_us);
            let source_start = clip.source_in_us.saturating_add(segment_start.saturating_sub(clip_start));
            let source_end = source_start.saturating_add(segment_end.saturating_sub(segment_start));
            let media = composition
                .asset(&clip.asset_id)
                .map_or("média source indisponible", |asset| asset.path.as_str());
            let transcript = clip.narration_text.trim();
            Some(format!(
                "- {} · montage {} → {} · source {} → {} · média : {}{}",
                track_name(composition, &clip.track_id),
                super::format_timestamp(segment_start as f64 / 1_000_000.0),
                super::format_timestamp(segment_end as f64 / 1_000_000.0),
                super::format_timestamp(source_start as f64 / 1_000_000.0),
                super::format_timestamp(source_end as f64 / 1_000_000.0),
                media,
                if transcript.is_empty() {
                    String::new()
                } else {
                    format!("\n  Texte stocké pour le clip entier (non aligné mot à mot) : « {transcript} »")
                }
            ))
        })
        .collect::<Vec<_>>();
    let text_clips = composition
        .text_clips
        .iter()
        .filter(|clip| overlaps(clip.start_us, clip.duration_us, start_us, end_us, area, &clip.track_id))
        .map(|clip| {
            let clip_start = clip.start_us.max(start_us);
            let clip_end = clip.start_us.saturating_add(clip.duration_us).min(end_us);
            format!(
                "- {} · {} → {} · « {} »",
                track_name(composition, &clip.track_id),
                super::format_timestamp(clip_start as f64 / 1_000_000.0),
                super::format_timestamp(clip_end as f64 / 1_000_000.0),
                clip.text.trim()
            )
        })
        .collect::<Vec<_>>();
    if voiceovers.is_empty() && text_clips.is_empty() {
        return None;
    }
    let mut context = String::new();
    if !voiceovers.is_empty() {
        context.push_str("Voix off qui recoupent la zone (timecodes du montage et du média source) :\n");
        context.push_str(&voiceovers.join("\n"));
    }
    if !text_clips.is_empty() {
        if !context.is_empty() {
            context.push_str("\n\n");
        }
        context.push_str("Textes affichés dans la zone (indices visuels, pas une transcription orale) :\n");
        context.push_str(&text_clips.join("\n"));
    }
    Some(context)
}

fn work_area_marker_label(edge: &str, note: &str) -> String {
    const MAX_MARKER_LABEL_BYTES: usize = 120;
    let prefix = format!("Révision · {edge} · ");
    let note = note.trim();
    let note = if note.is_empty() { "Révision" } else { note };
    let available = MAX_MARKER_LABEL_BYTES.saturating_sub(prefix.len());
    let end = note
        .char_indices()
        .take_while(|(index, character)| index + character.len_utf8() <= available)
        .map(|(index, character)| index + character.len_utf8())
        .last()
        .unwrap_or(0);
    format!("{prefix}{}", &note[..end])
}

fn copy_full_context(ctx: &egui::Context, workspace: &mut StudioWorkspace, project_title: &str) {
    let result = workspace.composition.active.as_ref().zip(workspace.composition.work_area.as_ref())
        .and_then(|(composition, area)| {
            let (start_us, end_us) = area.bounds()?;
            let snapshot = TimelineShareSnapshot {
                context: TimelineShareContext {
                    project_id: composition.project_id.clone(),
                    composition_id: composition.composition_id.clone(),
                    composition_revision: composition.revision,
                    edit_revision: workspace.composition.edit_revision(),
                    fps_num: composition.fps_num,
                    fps_den: composition.fps_den,
                },
                targets: vec![TimelineShareTarget::Range {
                    start_us,
                    end_us,
                    track_ids: area.track_ids.clone(),
                }],
            };
            super::selection_payload(
                project_title,
                Some(&snapshot),
                composition,
                workspace.composition.edit_revision(),
                workspace.composition.dirty,
                workspace.composition.playhead_us,
                None,
            ).ok().and_then(|mut payload| {
                absolutize_manifest_paths(&mut payload.manifest);
                serde_json::to_string_pretty(&payload.manifest).ok()
            })
        });
    if let Some(json) = result {
        ctx.copy_text(json);
        workspace.composition.notice = Some("Contexte JSON complet copié avec les timecodes, le contenu des clips et les chemins médias absolus.".into());
    } else {
        workspace.composition.notice = Some("La plage doit être complète et correspondre au montage actif avant de copier son contexte.".into());
    }
}

fn absolutize_manifest_paths(value: &mut Value) {
    match value {
        Value::Array(values) => values.iter_mut().for_each(absolutize_manifest_paths),
        Value::Object(values) => {
            for (key, value) in values.iter_mut() {
                if key == "path" && let Value::String(path) = value {
                    absolutize_path(path);
                } else if key == "useful_paths" && let Value::Array(paths) = value {
                    for path in paths.iter_mut() {
                        if let Value::String(path) = path {
                            absolutize_path(path);
                        }
                    }
                } else {
                    absolutize_manifest_paths(value);
                }
            }
        }
        _ => {}
    }
}

fn absolutize_path(path: &mut String) {
    let path_buf = PathBuf::from(path.as_str());
    if !path_buf.is_absolute() {
        *path = std::env::current_dir()
            .unwrap_or_default()
            .join(path_buf)
            .to_string_lossy()
            .into_owned();
    }
}

fn draw_note_dialog(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let open_id = egui::Id::new(WORK_AREA_NOTE_OPEN_ID);
    let note_id = egui::Id::new(WORK_AREA_NOTE_TEXT_ID);
    let mut open = ctx.data(|data| data.get_temp::<bool>(open_id).unwrap_or(false));
    if !open {
        return;
    }
    let mut note = ctx.data(|data| data.get_temp::<String>(note_id).unwrap_or_default());
    let mut create = false;
    let mut cancel = false;
    egui::Window::new("Marqueurs In/Out")
        .id(egui::Id::new("studio-work-area-note-dialog"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label("Les deux marqueurs persistants recevront cette note.");
            ui.horizontal_wrapped(|ui| {
                for preset in ["À retravailler", "Ajouter bruitage", "Validation client"] {
                    if ui.small_button(preset).clicked() {
                        note = preset.to_owned();
                    }
                }
            });
            ui.text_edit_singleline(&mut note);
            ui.horizontal(|ui| {
                if ui.button("Poser IN et OUT").clicked() {
                    create = true;
                }
                cancel = ui.button("Annuler").clicked();
            });
        });
    if cancel {
        open = false;
    }
    if create {
        let bounds = workspace.composition.work_area.as_ref().and_then(WorkAreaRange::bounds);
        let can_add = workspace.composition.can_add_timeline_marker();
        if let Some((start_us, end_us)) = bounds.filter(|_| can_add) {
            let note = note.trim();
            let note = if note.is_empty() { "Révision" } else { note };
            let edits = [
                TimelineEdit::AddMarker {
                    marker_id: uuid::Uuid::new_v4().to_string(),
                    time_us: start_us,
                    label: work_area_marker_label("IN", note),
                },
                TimelineEdit::AddMarker {
                    marker_id: uuid::Uuid::new_v4().to_string(),
                    time_us: end_us,
                    label: work_area_marker_label("OUT", note),
                },
            ];
            if workspace.composition.apply_edits(&edits) {
                workspace.composition.notice = Some("Marqueurs persistants IN et OUT ajoutés à la timeline.".into());
                open = false;
            }
        } else {
            workspace.composition.notice = Some("Complète la plage In/Out et vérifie que le montage autorise les marqueurs.".into());
            open = false;
        }
    }
    ctx.data_mut(|data| {
        data.insert_temp(open_id, open);
        data.insert_temp(note_id, note);
    });
}

pub(super) fn paint_ruler(
    ui: &egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    scale: &super::TimelineTimeScale,
) -> bool {
    let Some((composition_id, duration_us, fps_num, fps_den)) = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| (
            composition.composition_id.clone(),
            composition.duration_us().max(0),
            composition.fps_num,
            composition.fps_den.max(1),
        ))
    else {
        return false;
    };
    let share_mode = workspace.composition.timeline_share_selection().enabled();
    if share_mode {
        return false;
    }
    let range = workspace.composition.work_area.clone().unwrap_or_default();
    let start_seconds = scale.start;
    let end_seconds = scale.end;
    let x_for_time = |time_us: i64| {
        scale.timeline_left
            + ((time_us as f64 / 1_000_000.0 - start_seconds) * scale.px_per_second) as f32
    };
    let visible_start = (start_seconds * 1_000_000.0).round() as i64;
    let visible_end = (end_seconds * 1_000_000.0).round() as i64;
    let painter = ui.painter_at(rect);
    let mut handled = false;
    if let Some((start_us, end_us)) = range.bounds()
        && end_us > visible_start
        && start_us < visible_end
    {
        let left = x_for_time(start_us).clamp(scale.timeline_left, scale.timeline_right);
        let right = x_for_time(end_us).clamp(scale.timeline_left, scale.timeline_right);
        let fill_rect = egui::Rect::from_min_max(
            egui::pos2(left, rect.top() + 9.0),
            egui::pos2(right.max(left + 1.0), rect.bottom() - 1.0),
        );
        painter.rect_filled(fill_rect, egui::CornerRadius::same(2), WORK_AREA_VIOLET.gamma_multiply(0.19));
        for (x, glyph, side) in [(left, "{", "in"), (right, "}", "out")] {
            let handle = egui::Rect::from_center_size(
                egui::pos2(x, rect.center().y + 1.0),
                egui::vec2(14.0, rect.height().min(28.0)),
            );
            let response = ui.interact(
                handle,
                egui::Id::new(("studio-work-area-handle", composition_id.as_str(), side)),
                egui::Sense::drag(),
            );
            handled |= response.hovered() || response.dragged() || response.drag_started();
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if response.drag_started() || response.dragged() {
                workspace.stop_subrender_preview();
                if let Some(pointer) = response.interact_pointer_pos() {
                    let raw_us = (start_seconds + (pointer.x - scale.timeline_left) as f64 / scale.px_per_second)
                        .mul_add(1_000_000.0, 0.0).round() as i64;
                    let tolerance_us = (8.0 / scale.px_per_second.max(0.001) * 1_000_000.0).round() as i64;
                    let snapped = workspace
                        .composition
                        .active
                        .as_ref()
                        .map(|composition| snap_time_to_timeline(composition, raw_us, tolerance_us));
                    let Some(snapped) = snapped else { continue };
                    let one_frame = ((1_000_000_i128 * i128::from(fps_den))
                        / i128::from(fps_num.max(1))).max(1) as i64;
                    if side == "in" {
                        let max_in = range.out_us.map_or(duration_us, |out| out.saturating_sub(one_frame));
                        workspace.composition.set_work_area_in(snapped.min(max_in));
                    } else {
                        let min_out = range.in_us.map_or(0, |start| start.saturating_add(one_frame));
                        workspace.composition.set_work_area_out(snapped.max(min_out));
                    }
                    ctx.request_repaint();
                }
            }
            painter.line_segment(
                [egui::pos2(x, rect.top() + 8.0), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(2.0, WORK_AREA_VIOLET),
            );
            painter.text(
                egui::pos2(x, rect.top() + 7.0),
                egui::Align2::CENTER_TOP,
                glyph,
                mono_font(ctx, TEXT_MONO),
                WORK_AREA_VIOLET,
            );
        }

        let body_rect = egui::Rect::from_min_max(
            egui::pos2(left + 8.0, rect.top() + 11.0),
            egui::pos2((right - 8.0).max(left + 8.0), rect.bottom()),
        );
        let body = ui.interact(
            body_rect,
            egui::Id::new((WORK_AREA_DRAG_ID, composition_id.as_str())),
            egui::Sense::drag(),
        );
        handled |= body.hovered() || body.dragged() || body.drag_started();
        if body.hovered() && !body.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        } else if body.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let drag_state_id = egui::Id::new((WORK_AREA_DRAG_ID, composition_id.as_str(), "origin"));
        if body.drag_started()
            && let Some(pointer) = body.interact_pointer_pos()
        {
            let pointer_us = (start_seconds + (pointer.x - scale.timeline_left) as f64 / scale.px_per_second)
                .mul_add(1_000_000.0, 0.0).round() as i64;
            ctx.data_mut(|data| data.insert_temp(drag_state_id, (start_us, end_us, pointer_us)));
            workspace.stop_subrender_preview();
        }
        if body.dragged()
            && let Some(pointer) = body.interact_pointer_pos()
        {
            let state = ctx.data(|data| data.get_temp::<(i64, i64, i64)>(drag_state_id));
            if let Some((original_start, original_end, pointer_start)) = state {
                let raw_pointer = (start_seconds + (pointer.x - scale.timeline_left) as f64 / scale.px_per_second)
                    .mul_add(1_000_000.0, 0.0).round() as i64;
                let delta = raw_pointer.saturating_sub(pointer_start);
                let length = original_end.saturating_sub(original_start);
                let start = original_start.saturating_add(delta).clamp(0, duration_us.saturating_sub(length));
                let tolerance_us = (8.0 / scale.px_per_second.max(0.001) * 1_000_000.0).round() as i64;
                let snapped_start = workspace.composition.active.as_ref()
                    .map(|composition| snap_time_to_timeline(composition, start, tolerance_us))
                    .unwrap_or(start)
                    .clamp(0, duration_us.saturating_sub(length));
                workspace.composition.set_work_area_bounds(snapped_start, snapped_start.saturating_add(length));
                ctx.request_repaint();
            }
        }
        if body.drag_stopped() {
            ctx.data_mut(|data| data.remove_temp::<(i64, i64, i64)>(drag_state_id));
        }
    } else {
        for (value, side, glyph) in [(range.in_us, "in", "{"), (range.out_us, "out", "}")] {
            let Some(value) = value else { continue };
            if value < visible_start || value > visible_end {
                continue;
            }
            let x = x_for_time(value);
            let handle = egui::Rect::from_center_size(egui::pos2(x, rect.center().y), egui::vec2(15.0, rect.height()));
            let response = ui.interact(
                handle,
                egui::Id::new(("studio-work-area-partial", composition_id.as_str(), side)),
                egui::Sense::drag(),
            );
            handled |= response.hovered() || response.dragged();
            if (response.drag_started() || response.dragged())
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let raw_us = (start_seconds + (pointer.x - scale.timeline_left) as f64 / scale.px_per_second)
                    .mul_add(1_000_000.0, 0.0).round() as i64;
                let tolerance_us = (8.0 / scale.px_per_second.max(0.001) * 1_000_000.0).round() as i64;
                let snapped = workspace
                    .composition
                    .active
                    .as_ref()
                    .map(|composition| snap_time_to_timeline(composition, raw_us, tolerance_us))
                    .unwrap_or(raw_us);
                workspace.stop_subrender_preview();
                if side == "in" {
                    workspace.composition.set_work_area_in(snapped);
                } else {
                    workspace.composition.set_work_area_out(snapped);
                }
                ctx.request_repaint();
            }
            painter.line_segment(
                [egui::pos2(x, rect.top() + 8.0), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(2.0, WORK_AREA_VIOLET),
            );
            painter.text(egui::pos2(x, rect.top() + 7.0), egui::Align2::CENTER_TOP, glyph, mono_font(ctx, TEXT_MONO), WORK_AREA_VIOLET);
        }
    }
    handled
}

pub(super) fn paint_track_guides(
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    rect: egui::Rect,
    timeline_left: f32,
    timeline_start: f64,
    px_per_second: f64,
) {
    let Some(area) = workspace.composition.work_area.as_ref() else { return };
    let Some((start_us, end_us)) = area.bounds() else { return };
    let x_for_time = |time_us: i64| timeline_left + ((time_us as f64 / 1_000_000.0 - timeline_start) * px_per_second) as f32;
    let left = x_for_time(start_us);
    let right = x_for_time(end_us);
    let visible = egui::Rect::from_min_max(egui::pos2(timeline_left, rect.top()), egui::pos2(rect.right(), rect.bottom()));
    let left = left.clamp(visible.left(), visible.right());
    let right = right.clamp(visible.left(), visible.right());
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("studio-work-area-track-guides")));
    let x0 = left.round();
    let x1 = right.round();
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1.max(x0 + 1.0), rect.bottom())),
        egui::CornerRadius::ZERO,
        WORK_AREA_VIOLET.gamma_multiply(0.045),
    );
    for x in [x0, x1] {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, WORK_AREA_VIOLET.gamma_multiply(0.5)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AudioClipKind, Composition, WorkAreaRange, broll_context, has_broll_context,
        has_overlapping_voiceover, work_area_marker_label,
    };
    use crate::editing_studio::AudioClip;

    fn audio_clip(kind: AudioClipKind, narration_text: &str) -> AudioClip {
        AudioClip {
            clip_id: "audio-1".into(),
            asset_id: "asset-1".into(),
            track_id: Composition::blank("project", "Test").tracks[0]
                .track_id
                .clone(),
            kind,
            start_us: 0,
            source_in_us: 3_000_000,
            duration_us: 10_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: narration_text.into(),
            voiceover_generation: None,
        }
    }

    fn selected_area() -> WorkAreaRange {
        WorkAreaRange {
            in_us: Some(4_000_000),
            out_us: Some(5_000_000),
            track_ids: None,
        }
    }

    #[test]
    fn broll_is_disabled_for_music_alone_and_enabled_for_voiceover() {
        let mut composition = Composition::blank("project", "Test");
        composition
            .audio_clips
            .push(audio_clip(AudioClipKind::Music, ""));
        assert!(!has_broll_context(&composition, 4_000_000, 5_000_000, None));
        assert!(!has_overlapping_voiceover(
            &composition,
            4_000_000,
            5_000_000,
            None,
        ));

        composition.audio_clips[0].kind = AudioClipKind::Voiceover;
        assert!(has_broll_context(&composition, 4_000_000, 5_000_000, None));
        assert!(has_overlapping_voiceover(
            &composition,
            4_000_000,
            5_000_000,
            None,
        ));
        assert!(!has_broll_context(
            &composition,
            4_000_000,
            5_000_000,
            Some(&["unselected-track".into()]),
        ));
    }

    #[test]
    fn broll_context_marks_clip_transcript_as_unaligned_and_timecodes_the_overlap() {
        let mut composition = Composition::blank("project", "Test");
        composition.audio_clips.push(audio_clip(
            AudioClipKind::Voiceover,
            "Texte complet de la narration du clip",
        ));

        let context = broll_context(&composition, 4_000_000, 5_000_000, &selected_area()).unwrap();

        assert!(context.contains("montage 00:04.000 → 00:05.000"));
        assert!(context.contains("source 00:07.000 → 00:08.000"));
        assert!(context.contains("non aligné mot à mot"));
        assert!(context.contains("Texte complet de la narration du clip"));
    }

    #[test]
    fn marker_labels_respect_the_utf8_byte_limit() {
        let label = work_area_marker_label("IN", &"é".repeat(100));

        assert!(label.len() <= 120);
        assert!(label.starts_with("Révision · IN · "));
        assert!(label.is_char_boundary(label.len()));
    }
}
