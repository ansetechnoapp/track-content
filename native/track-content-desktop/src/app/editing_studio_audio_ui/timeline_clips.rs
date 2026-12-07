use super::super::{
    app_state::EditingStudioUiState,
    editing_studio_composition_ui::{begin_clip_menu, menu_row},
    editing_studio_text_audio_ui::{apply_edit, set_playhead},
    editing_studio_theme::*,
    egui,
};
use super::timeline::{AudioTimelineItem, paint_dotted_border, snap_clip_edge};
use super::widgets::truncate_to_width;
use crate::editing_studio::{GainPoint, TextAudioEdit, TimelineEdit, Workspace as StudioWorkspace};

/// Bandeau d’en-tête du clip : le titre et les pastilles y vivent, l’onde en
/// dessous garde toute sa hauteur utile.
const BAND_HEIGHT: f32 = 18.0;
const CLIP_INSET: f32 = 3.0;
/// Pas du bâtonnet et sa largeur : à 2,5 px, l’onde reste lisible au zoom 1×
/// comme au zoom 8× sans se transformer en bloc plein.
const BAR_PITCH: f32 = 2.5;
const BAR_WIDTH: f32 = 1.5;
/// En dessous de cette hauteur, l’onde n’a plus assez de place : on laisse le
/// corps seul et le bandeau respire.
const MIN_WAVE_HEIGHT: f32 = 10.0;
const TRIM_ZONE_WIDTH: f32 = 6.0;
const MIN_CLIP_US: i64 = 50_000;
/// Au-delà de ce niveau, le bâtonnet est écrêté à la sortie : il doit se voir.
const CLIPPING_LEVEL: f32 = 0.98;
const FADE_HANDLE_RADIUS: f32 = 4.0;
const ENVELOPE_POINT_RADIUS: f32 = 3.2;
const CURVE_SEGMENTS: usize = 12;
/// Opacité du voile noir de la cuvette de ducking, posée sur l’onde.
const DUCK_RESERVOIR_ALPHA: u8 = 96;
/// L’enveloppe est normalisée sur [0, 2] : 1 est au milieu de la zone d’onde.
const ENVELOPE_MAX_GAIN: f32 = 2.0;

/// Ce que le dessin a besoin de savoir d’un clip, copié hors de tout borrow :
/// la peinture lit, l’interaction écrit, et egui ne supporte pas les deux en
/// même temps sur `workspace`.
struct ClipView {
    start_us: i64,
    duration_us: i64,
    source_in_us: i64,
    asset_duration_us: i64,
    gain: f32,
    fade_in_us: i64,
    fade_out_us: i64,
    envelope: Vec<GainPoint>,
    duck: Option<DuckView>,
    muted: bool,
}

/// Fenêtre d’atténuation telle que la peinture la voit : les intervalles de la
/// voix qui commande le ducking, déjà résolus en temps de timeline.
struct DuckView {
    target_gain: f32,
    attack_us: i64,
    release_us: i64,
    windows: Vec<(i64, i64)>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_audio_clips(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    row_rect: egui::Rect,
    row_index: usize,
    row_muted: bool,
    row_locked: bool,
    items: &[AudioTimelineItem],
    pixels_per_second: f32,
    snap_targets: &[i64],
    snap_playhead: i64,
) {
    if pixels_per_second <= 0.0 {
        return;
    }
    for item in items {
        let item_rect = clip_rect(row_rect, item, pixels_per_second);
        if !item_rect.is_positive() {
            continue;
        }
        if row_index == 0 {
            draw_passage_clip(ui, ctx, workspace, editor_ui, item, item_rect);
            continue;
        }
        let Some(view) = clip_view(workspace, item) else {
            continue;
        };
        draw_one_clip(
            ui,
            ctx,
            workspace,
            editor_ui,
            item,
            &view,
            item_rect,
            row_index,
            row_muted,
            row_locked,
            pixels_per_second,
            snap_targets,
            snap_playhead,
        );
    }
}

fn clip_rect(row_rect: egui::Rect, item: &AudioTimelineItem, pixels_per_second: f32) -> egui::Rect {
    let left = row_rect.left() + time_to_px(item.start_us, pixels_per_second);
    let right = row_rect.left() + time_to_px(item.end_us, pixels_per_second);
    egui::Rect::from_min_max(
        egui::pos2(left.max(row_rect.left()), row_rect.top() + CLIP_INSET),
        egui::pos2(
            right.min(row_rect.right()).max(left + 6.0),
            row_rect.bottom() - CLIP_INSET,
        ),
    )
}

fn time_to_px(time_us: i64, pixels_per_second: f32) -> f32 {
    (time_us.max(0) as f64 / 1_000_000.0 * pixels_per_second as f64) as f32
}

fn px_to_time(x: f32, pixels_per_second: f32) -> i64 {
    (x as f64 / pixels_per_second as f64 * 1_000_000.0).round() as i64
}

/// Ce qu’il faut savoir du média pour déclencher les calculs d’arrière-plan,
/// copié hors du borrow : la demande de profil reprend `workspace` mutable.
fn asset_read(
    workspace: &StudioWorkspace,
    asset_id: &str,
) -> Option<(String, i64, Option<String>)> {
    if asset_id.is_empty() {
        return None;
    }
    let asset = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| composition.asset(asset_id))?;
    Some((
        asset.path.clone(),
        asset.duration_us,
        asset.waveform_path.clone(),
    ))
}

fn clip_view(workspace: &StudioWorkspace, item: &AudioTimelineItem) -> Option<ClipView> {
    let composition = workspace.composition.active.as_ref()?;
    let clip = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == item.id)?;
    let treatment = composition
        .text_audio
        .audio
        .iter()
        .find(|treatment| treatment.clip_id == item.id);
    let duck = treatment
        .and_then(|treatment| treatment.ducking.as_ref())
        .map(|settings| DuckView {
            target_gain: settings.target_gain,
            attack_us: settings.attack_us,
            release_us: settings.release_us,
            windows: settings
                .voice_clip_ids
                .iter()
                .filter_map(|voice_id| {
                    composition
                        .audio_clips
                        .iter()
                        .find(|clip| &clip.clip_id == voice_id)
                })
                .map(|voice| {
                    let start =
                        composition.effective_audio_clip_start_us(&voice.clip_id, voice.start_us);
                    (start, start + voice.duration_us)
                })
                .collect(),
        });
    let mut envelope = treatment
        .map(|treatment| treatment.envelope.clone())
        .unwrap_or_default();
    envelope.sort_by_key(|point| point.time_us);
    Some(ClipView {
        // Le début effectif (ancre comprise) est celui que joue le moteur et celui
        // qu'affiche `audio_timeline_items` : la géométrie et les gains doivent coller.
        start_us: composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
        duration_us: clip.duration_us,
        source_in_us: clip.source_in_us,
        asset_duration_us: composition
            .asset(&clip.asset_id)
            .map_or(0, |asset| asset.duration_us),
        gain: clip.gain,
        fade_in_us: clip.fade_in_us,
        fade_out_us: clip.fade_out_us,
        envelope,
        duck,
        muted: treatment.is_some_and(|treatment| treatment.muted),
    })
}

// ── Multiplicateurs de niveau ───────────────────────────────────────────────

/// Rampe cosinus (smooth-step) : le ducking et les fondus montent et redescendent
/// sans angle, comme l’applique le moteur audio.
fn smooth_step(progress: f64) -> f64 {
    if progress <= 0.0 {
        0.0
    } else if progress >= 1.0 {
        1.0
    } else {
        0.5 - 0.5 * (std::f64::consts::PI * progress).cos()
    }
}

fn fade_multiplier(view: &ClipView, time_us: i64) -> f64 {
    let local = time_us - view.start_us;
    if local < 0 || local > view.duration_us {
        return 0.0;
    }
    // Loi du moteur, reproduite à l’identique : rampe linéaire, et les deux
    // fondus se multiplient quand ils se chevauchent. Une cosinus ici dessinera
    // une courbe que l’oreille n’entend pas.
    let mut gain = 1.0;
    if view.fade_in_us > 0 {
        gain *= (local as f64 / view.fade_in_us as f64).clamp(0.0, 1.0);
    }
    if view.fade_out_us > 0 {
        let remaining = view.duration_us - local;
        gain *= (remaining as f64 / view.fade_out_us as f64).clamp(0.0, 1.0);
    }
    gain
}

/// Enveloppe : interpolation linéaire entre points, tenue aux deux extrémités.
fn envelope_multiplier(envelope: &[GainPoint], time_us: i64) -> f64 {
    let Some((first, last)) = (match envelope {
        [] => None,
        [only] => Some((only, only)),
        [first, .., last] => Some((first, last)),
    }) else {
        return 1.0;
    };
    if time_us <= first.time_us {
        return first.gain.max(0.0) as f64;
    }
    if time_us >= last.time_us {
        return last.gain.max(0.0) as f64;
    }
    envelope
        .windows(2)
        .find(|pair| time_us >= pair[0].time_us && time_us <= pair[1].time_us)
        .map_or(1.0, |pair| {
            let (a, b) = (&pair[0], &pair[1]);
            let span = (b.time_us - a.time_us).max(1) as f64;
            let progress = (time_us - a.time_us) as f64 / span;
            a.gain as f64 + (b.gain as f64 - a.gain as f64) * progress
        })
}

/// Atténuation sous la voix : 1 hors fenêtre, descente pendant l’attaque, maintien
/// sous la phrase, remontée pendant la relâche. La plus sévère des fenêtres gagne.
fn duck_multiplier(duck: Option<&DuckView>, time_us: i64) -> f64 {
    let Some(duck) = duck else {
        return 1.0;
    };
    let target = f64::from(duck.target_gain).clamp(0.0, 1.0);
    let attack = duck.attack_us.max(0);
    let release = duck.release_us.max(0);
    duck.windows
        .iter()
        .map(|&(start, end)| {
            // Même phase qu'`duck_gain` au moteur : la descente commence une
            // attaque avant la voix et la cible est tenue dès son premier
            // échantillon. Une cuvette décalée de l'attaque mentrait sur ce
            // que l'on entend.
            let attack_start = start.saturating_sub(attack);
            let release_end = end.saturating_add(release);
            if time_us >= start && time_us < end {
                target
            } else if attack > 0 && time_us >= attack_start && time_us < start {
                1.0 - (1.0 - target) * smooth_step((time_us - attack_start) as f64 / attack as f64)
            } else if release > 0 && time_us >= end && time_us < release_end {
                target + (1.0 - target) * smooth_step((time_us - end) as f64 / release as f64)
            } else {
                1.0
            }
        })
        .fold(1.0f64, f64::min)
}

fn level_multiplier(view: &ClipView, time_us: i64) -> f64 {
    if view.muted {
        return 0.0;
    }
    (f64::from(view.gain)
        * fade_multiplier(view, time_us)
        * envelope_multiplier(&view.envelope, time_us)
        * duck_multiplier(view.duck.as_ref(), time_us))
    .max(0.0)
}

/// Facteur d’atténuation seul : la silhouette de la cuvette, indépendamment du
/// gain et de l’enveloppe déjà visibles sur les bâtonnets.
fn duck_shape(view: &ClipView, time_us: i64) -> f64 {
    duck_multiplier(view.duck.as_ref(), time_us)
}

// ── Peinture ────────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn draw_one_clip(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    item: &AudioTimelineItem,
    view: &ClipView,
    item_rect: egui::Rect,
    row_index: usize,
    row_muted: bool,
    row_locked: bool,
    pixels_per_second: f32,
    snap_targets: &[i64],
    snap_playhead: i64,
) {
    let palette = clip_palette(row_index, item.is_candidate);
    let band = egui::Rect::from_min_size(
        egui::pos2(item_rect.left(), item_rect.top()),
        egui::vec2(item_rect.width(), BAND_HEIGHT.min(item_rect.height())),
    );
    let wave = egui::Rect::from_min_max(
        egui::pos2(item_rect.left() + 2.0, band.bottom()),
        egui::pos2(item_rect.right() - 2.0, item_rect.bottom() - 1.0),
    );
    let wave = if wave.height() >= MIN_WAVE_HEIGHT {
        wave
    } else {
        egui::Rect::ZERO
    };

    let painter = ui.painter_at(item_rect);
    painter.rect_filled(
        item_rect,
        egui::CornerRadius::same(RADIUS_CLIP),
        palette.body,
    );

    // Le profil de crêtes est calculé en arrière-plan : on le réclame à chaque
    // pass tant qu’il manque, et la texture PNG sert seul de repli.
    let media = asset_read(workspace, &item.asset_id);
    if let Some((path, duration_us, waveform_path)) = media.as_ref() {
        workspace
            .composition
            .request_peak_profile(&item.asset_id, path, *duration_us, ctx);
        if let Some(waveform_path) = waveform_path {
            workspace
                .composition
                .request_waveform_preview(&item.asset_id, waveform_path, ctx);
        }
    }
    let bars = sample_bars(workspace, item, view, wave, pixels_per_second);
    let texture = workspace
        .composition
        .waveform_texture(&item.asset_id)
        .map(|texture| texture.id());

    if let Some(bars) = bars {
        paint_peak_bars(&painter, wave, &bars, palette.wave);
    } else if let Some(texture) = texture {
        paint_wave_texture(
            &ui.painter_at(wave),
            texture,
            wave,
            view,
            palette.wave,
            item.is_candidate,
        );
    }

    if wave.is_positive() {
        if view.duck.is_some() {
            paint_duck_reservoir(
                &painter,
                wave,
                view,
                pixels_per_second,
                item_rect.left(),
                palette.wave,
            );
        }
        paint_silence_ranges(
            workspace,
            &painter,
            wave,
            item,
            item_rect.left(),
            row_index,
            pixels_per_second,
        );
        paint_fades(&painter, wave, item_rect, view, pixels_per_second);
        paint_envelope(&painter, wave, item_rect, view, pixels_per_second);
    }

    paint_band(ctx, &painter, band, item, view, palette.band, row_muted);

    if row_muted || view.muted {
        painter.rect_filled(
            item_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Color32::from_rgba_unmultiplied(APP_BG().r(), APP_BG().g(), APP_BG().b(), 118),
        );
    }
    if item.is_candidate {
        paint_dotted_border(
            &painter,
            item_rect.shrink(1.0),
            egui::Stroke::new(1.5, palette.edge),
        );
    }

    let selected = clip_is_selected(workspace, &item.id);
    if selected {
        painter.rect_stroke(
            item_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(1.5, TEXT()),
            egui::StrokeKind::Inside,
        );
        ui.painter_at(item_rect.expand(3.0)).rect_stroke(
            item_rect.expand(2.0),
            egui::CornerRadius::same(RADIUS_CLIP + 1),
            egui::Stroke::new(1.0, alpha(ACCENT(), 150)),
            egui::StrokeKind::Outside,
        );
    }

    let pointer_over = ctx
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|pos| item_rect.contains(pos));
    let show_controls = selected || pointer_over;
    let clip_locked = row_locked || clip_track_is_locked(workspace, &item.id);
    let movable = !clip_locked && !item.show_anchor_icon;

    // Le corps du clip est enregistré avant les poignées : egui donne le geste
    // au dernier widget inscrit sous le curseur. Dans l’ordre inverse, le corps
    // couvrait les zones de trim, de fondu et d’enveloppe, et aucun glisser ne
    // pouvait les atteindre.
    let clip_id = egui::Id::new(("audio-tl", item.id.as_str()));
    let sense = if movable {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let response = ui.interact(item_rect, clip_id, sense);
    if response.hovered() {
        response.clone().on_hover_cursor(if clip_locked {
            egui::CursorIcon::NotAllowed
        } else if response.dragged() {
            egui::CursorIcon::Grabbing
        } else if movable {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::NotAllowed
        });
    }

    if movable {
        paint_and_handle_trim(ui, ctx, workspace, item, view, item_rect, pixels_per_second);
    }
    if show_controls && movable && wave.is_positive() {
        handle_fade_drag(ui, ctx, workspace, item, view, wave, pixels_per_second);
        handle_envelope_drag(
            ui,
            ctx,
            workspace,
            item,
            view,
            item_rect,
            wave,
            pixels_per_second,
        );
    }

    if response.clicked() {
        workspace.composition.select_clip(Some(item.id.clone()));
    }
    if item.is_candidate && response.secondary_clicked() {
        workspace.composition.select_clip(Some(item.id.clone()));
    }
    if movable && response.dragged() {
        drag_move_clip(
            ui,
            workspace,
            item,
            &response,
            pixels_per_second,
            snap_targets,
            snap_playhead,
        );
    }
    if response.double_clicked() && wave.is_positive() {
        insert_envelope_point(
            ctx,
            workspace,
            item,
            view,
            item_rect,
            wave,
            pixels_per_second,
        );
    }
    clip_context_menu(ctx, workspace, editor_ui, &response, item);
    if response.hovered() {
        response.on_hover_text(clip_tooltip(view));
    }
}

struct Palette {
    body: egui::Color32,
    band: egui::Color32,
    wave: egui::Color32,
    edge: egui::Color32,
}

fn clip_palette(row_index: usize, candidate: bool) -> Palette {
    let (body, band, wave) = match row_index {
        1 => (
            AUDIO_CLIP_VOICE_BODY(),
            AUDIO_CLIP_VOICE_BAND(),
            AUDIO_CLIP_VOICE_WAVE(),
        ),
        2 => (
            AUDIO_CLIP_MUSIC_BODY(),
            AUDIO_CLIP_MUSIC_BAND(),
            AUDIO_CLIP_MUSIC_WAVE(),
        ),
        _ => (
            AUDIO_CLIP_EFFECT_BODY(),
            AUDIO_CLIP_EFFECT_BAND(),
            AUDIO_CLIP_EFFECT_WAVE(),
        ),
    };
    if candidate {
        Palette {
            body: AUDIO_CLIP_CANDIDATE_BODY(),
            band: AUDIO_CLIP_CANDIDATE_BAND(),
            wave: AUDIO_CLIP_CANDIDATE_WAVE(),
            edge: AUDIO_CLIP_CANDIDATE_EDGE(),
        }
    } else {
        Palette {
            body,
            band,
            wave,
            edge: wave,
        }
    }
}

/// Bâtonnets de crêtes échantillonnés dans le profil vectoriel. `None` quand le
/// profil n’est pas prêt : l’appelant bascule alors sur la texture.
fn sample_bars(
    workspace: &StudioWorkspace,
    item: &AudioTimelineItem,
    view: &ClipView,
    wave: egui::Rect,
    pixels_per_second: f32,
) -> Option<Vec<f32>> {
    if !wave.is_positive() {
        return None;
    }
    let profile = workspace.composition.peak_profile(&item.asset_id)?;
    let count = (wave.width() / BAR_PITCH).floor().max(0.0) as usize;
    let span_us = ((BAR_PITCH / pixels_per_second) * 1_000_000.0)
        .round()
        .max(1.0) as i64;
    Some(
        (0..count)
            .map(|index| {
                let offset_px = index as f32 * BAR_PITCH;
                let time_us = view.start_us + px_to_time(offset_px, pixels_per_second);
                let source_us = view.source_in_us + (time_us - view.start_us);
                let peak = profile
                    .max_in_range(source_us, source_us + span_us)
                    .unwrap_or(0.0);
                (f64::from(peak) * level_multiplier(view, time_us)).clamp(0.0, 1.0) as f32
            })
            .collect(),
    )
}

fn paint_peak_bars(painter: &egui::Painter, wave: egui::Rect, bars: &[f32], color: egui::Color32) {
    let center = wave.center().y;
    for (index, level) in bars.iter().enumerate() {
        let x = wave.left() + index as f32 * BAR_PITCH;
        let half = (level * wave.height() * 0.5).max(0.6);
        let bar_color = if *level > CLIPPING_LEVEL {
            ERROR()
        } else {
            color
        };
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x, center - half),
                egui::pos2(x + BAR_WIDTH, center + half),
            ),
            0.0,
            bar_color,
        );
    }
}

/// Repli bitmap : les UV sont recadrés sur la fenêtre source réelle, sinon un
/// clip tronqué étalerait toute l’onde sur sa durée réduite.
fn paint_wave_texture(
    painter: &egui::Painter,
    texture: egui::TextureId,
    wave: egui::Rect,
    view: &ClipView,
    color: egui::Color32,
    candidate: bool,
) {
    if !wave.is_positive() {
        return;
    }
    let (u_start, u_end) = uv_range(view);
    let tint = if candidate {
        egui::Color32::from_rgba_unmultiplied(255, 211, 128, 210)
    } else {
        egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 200)
    };
    painter.image(
        texture,
        wave,
        egui::Rect::from_min_max(egui::pos2(u_start, 0.0), egui::pos2(u_end, 1.0)),
        tint,
    );
}

/// Tranche horizontale de la texture d’onde. Elle suit `source_in_us` et la
/// durée réellement jouée : sans ce recadrage, un clip tronqué ou décalé
/// afficherait le début du fichier, ce qui ment sur ce que l’on entend.
fn uv_range(view: &ClipView) -> (f32, f32) {
    let asset_duration = view.asset_duration_us.max(1) as f64;
    let u_start = (view.source_in_us.max(0) as f64 / asset_duration).clamp(0.0, 1.0);
    let u_end = ((view.source_in_us + view.duration_us).max(0) as f64 / asset_duration)
        .clamp(0.0, 1.0)
        .max(u_start + 0.001);
    (u_start as f32, u_end as f32)
}

/// La cuvette : la zone mangée par l’atténuation, entre le haut de l’onde et la
/// silhouette du facteur de ducking.
fn paint_duck_reservoir(
    painter: &egui::Painter,
    wave: egui::Rect,
    view: &ClipView,
    pixels_per_second: f32,
    clip_left: f32,
    wave_color: egui::Color32,
) {
    let mut silhouette: Vec<egui::Pos2> = Vec::new();
    let mut deepest = 1.0_f32;
    let mut x = wave.left();
    while x <= wave.right() {
        let time_us = view.start_us + px_to_time(x - clip_left, pixels_per_second);
        let level = duck_shape(view, time_us).clamp(0.0, 1.0) as f32;
        deepest = deepest.min(level);
        let y = wave.bottom() - level * wave.height();
        // Pastille pleine et non hachure : un trait de 1 px tous les 2,5 px
        // n’assombrissait que la moitié de la largeur et se perdait dans un corps
        // déjà sombre — la cuvette n’apparaissait pas sur les captures.
        if level < 0.999 {
            painter.rect_filled(
                egui::Rect::from_min_max(egui::pos2(x, wave.top()), egui::pos2(x + BAR_PITCH, y)),
                egui::CornerRadius::ZERO,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, DUCK_RESERVOIR_ALPHA),
            );
        }
        silhouette.push(egui::pos2(x, y));
        x += BAR_PITCH;
    }
    if deepest > 0.999 {
        return;
    }
    painter.add(egui::Shape::line(
        silhouette,
        egui::Stroke::new(1.0, alpha(wave_color, 160)),
    ));
}

fn paint_silence_ranges(
    workspace: &StudioWorkspace,
    painter: &egui::Painter,
    wave: egui::Rect,
    item: &AudioTimelineItem,
    clip_left: f32,
    row_index: usize,
    pixels_per_second: f32,
) {
    if row_index != 1 || workspace.composition_silence.binding_clip_id() != Some(item.id.as_str()) {
        return;
    }
    let Some(review) = workspace.composition_silence.review() else {
        return;
    };
    for (index, &(start, end)) in review.ranges.iter().enumerate() {
        if !workspace.composition_silence.range_is_included(index) {
            continue;
        }
        let x0 = clip_left + time_to_px(start - item.start_us, pixels_per_second);
        let x1 = clip_left + time_to_px(end - item.start_us, pixels_per_second);
        let rect = egui::Rect::from_min_max(
            egui::pos2(x0.max(wave.left()), wave.top()),
            egui::pos2(x1.min(wave.right()), wave.bottom()),
        );
        if !rect.is_positive() {
            continue;
        }
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(237, 145, 122, 34),
        );
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(2.0, ERROR()),
        );
    }
}

/// Fondus en courbe cosinus, avec leur wedge : ce que l’oreille entendra.
fn paint_fades(
    painter: &egui::Painter,
    wave: egui::Rect,
    item_rect: egui::Rect,
    view: &ClipView,
    pixels_per_second: f32,
) {
    for fade in [FadeEnd::In, FadeEnd::Out] {
        let duration = match fade {
            FadeEnd::In => view.fade_in_us,
            FadeEnd::Out => view.fade_out_us,
        };
        if duration <= 0 {
            continue;
        }
        let width = time_to_px(duration, pixels_per_second).min(item_rect.width());
        let mut previous: Option<egui::Pos2> = None;
        for step in 0..=CURVE_SEGMENTS {
            let progress = step as f64 / CURVE_SEGMENTS as f64;
            let level = match fade {
                FadeEnd::In => smooth_step(progress),
                FadeEnd::Out => smooth_step(1.0 - progress),
            } as f32;
            let x = match fade {
                FadeEnd::In => wave.left() + width * progress as f32,
                FadeEnd::Out => wave.right() - width * progress as f32,
            };
            let y = wave.bottom() - level * wave.height();
            if let Some(previous) = previous {
                painter.line_segment(
                    [previous, egui::pos2(x, y)],
                    egui::Stroke::new(1.0, alpha(TEXT(), 150)),
                );
            }
            previous = Some(egui::pos2(x, y));
        }
    }
}

#[derive(Clone, Copy)]
enum FadeEnd {
    In,
    Out,
}

fn paint_envelope(
    painter: &egui::Painter,
    wave: egui::Rect,
    item_rect: egui::Rect,
    view: &ClipView,
    pixels_per_second: f32,
) {
    if view.envelope.len() < 2 {
        return;
    }
    let points: Vec<egui::Pos2> = view
        .envelope
        .iter()
        .map(|point| envelope_point_pos(point, view, item_rect, wave, pixels_per_second))
        .collect();
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], egui::Stroke::new(1.2, alpha(TEXT(), 190)));
    }
    for point in &points {
        painter.circle_filled(*point, 2.0, PANEL_RAISED());
        painter.circle_stroke(*point, 2.0, egui::Stroke::new(1.0, TEXT()));
    }
}

fn envelope_point_pos(
    point: &GainPoint,
    view: &ClipView,
    item_rect: egui::Rect,
    wave: egui::Rect,
    pixels_per_second: f32,
) -> egui::Pos2 {
    let x = item_rect.left() + time_to_px(point.time_us - view.start_us, pixels_per_second);
    let normalized = (point.gain / ENVELOPE_MAX_GAIN).clamp(0.0, 1.0);
    let y = wave.bottom() - normalized * wave.height();
    egui::pos2(x.clamp(wave.left(), wave.right()), y)
}

/// Titre tronqué + pastilles dB / DUCK / À VALIDER / ancre, dans le bandeau.
fn paint_band(
    ctx: &egui::Context,
    painter: &egui::Painter,
    band: egui::Rect,
    item: &AudioTimelineItem,
    view: &ClipView,
    band_color: egui::Color32,
    row_muted: bool,
) {
    if !band.is_positive() {
        return;
    }
    painter.rect_filled(band, egui::CornerRadius::same(RADIUS_CLIP), band_color);
    painter.line_segment(
        [band.left_bottom(), band.right_bottom()],
        egui::Stroke::new(0.5, alpha(SEPARATOR(), 200)),
    );

    let mut right = band.right() - 5.0;
    if item.show_anchor_icon {
        paint_anchor(painter, egui::pos2(right - 6.0, band.center().y));
        right -= 18.0;
    }
    if item.is_candidate && band.width() >= 150.0 {
        right = paint_pill(
            painter,
            ctx,
            egui::pos2(right, band.center().y),
            "À VALIDER",
            STATUS_WARNING_BG(),
            WARNING(),
        );
    }
    if view.duck.is_some() && band.width() >= 96.0 {
        right = paint_pill(
            painter,
            ctx,
            egui::pos2(right, band.center().y),
            "DUCK",
            WARNING(),
            APP_BG(),
        );
    }
    if (view.gain - 1.0).abs() > 0.01 && band.width() >= 76.0 {
        right = paint_pill(
            painter,
            ctx,
            egui::pos2(right, band.center().y),
            &format!("{:+.1} dB", amplitude_to_db(view.gain)),
            INPUT_BG(),
            TEXT_MUTED(),
        );
    }

    let label = truncate_to_width(
        painter,
        &item.label,
        bold_font(ctx, TEXT_TINY + 1.0),
        (right - band.left() - 10.0).max(0.0),
    );
    painter.text(
        egui::pos2(band.left() + 6.0, band.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        bold_font(ctx, TEXT_TINY + 1.0),
        if row_muted || view.muted {
            TEXT_DISABLED()
        } else {
            TEXT()
        },
    );
}

fn amplitude_to_db(amplitude: f32) -> f32 {
    if amplitude.is_finite() && amplitude > 0.000_1 {
        20.0 * amplitude.log10()
    } else {
        -120.0
    }
}

/// Pastille collée à `right`, renvoie le nouveau bord droit disponible.
fn paint_pill(
    painter: &egui::Painter,
    ctx: &egui::Context,
    right_center: egui::Pos2,
    label: &str,
    fill: egui::Color32,
    text: egui::Color32,
) -> f32 {
    let font = ui_font(ctx, TEXT_TINY);
    let width = painter
        .layout_no_wrap(label.to_owned(), font.clone(), text)
        .size()
        .x
        + 10.0;
    let rect = egui::Rect::from_min_size(
        egui::pos2(right_center.x - width, right_center.y - 7.0),
        egui::vec2(width, 14.0),
    );
    painter.rect_filled(rect, egui::CornerRadius::same(3), fill);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        text,
    );
    rect.left() - 4.0
}

/// Ancre peinte : la police embarquée n’a pas le glyphe, et un carré vide dans
/// le bandeau ne dirait rien au monteur.
fn paint_anchor(painter: &egui::Painter, center: egui::Pos2) {
    let stroke = egui::Stroke::new(1.2, TEXT_MUTED());
    painter.circle_stroke(egui::pos2(center.x, center.y - 4.0), 2.0, stroke);
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - 2.0),
            egui::pos2(center.x, center.y + 5.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 2.5, center.y + 0.5),
            egui::pos2(center.x + 2.5, center.y + 0.5),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 4.0, center.y + 3.0),
            egui::pos2(center.x - 4.0, center.y + 5.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x + 4.0, center.y + 3.0),
            egui::pos2(center.x + 4.0, center.y + 5.0),
        ],
        stroke,
    );
}

// ── Interactions ────────────────────────────────────────────────────────────

fn clip_is_selected(workspace: &StudioWorkspace, clip_id: &str) -> bool {
    workspace.composition.selected_clip_id.as_deref() == Some(clip_id)
        || workspace
            .composition
            .selected_clip_ids
            .iter()
            .any(|selected| selected == clip_id)
}

fn clip_tooltip(view: &ClipView) -> String {
    let mut lines = vec![format!(
        "{:+.1} dB",
        amplitude_to_db(view.gain * envelope_multiplier(&view.envelope, view.start_us) as f32)
    )];
    if view.duck.is_some() {
        lines.push("S’efface sous la voix".to_owned());
    }
    lines.join(" · ")
}

fn paint_and_handle_trim(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    item: &AudioTimelineItem,
    view: &ClipView,
    item_rect: egui::Rect,
    pixels_per_second: f32,
) {
    let painter = ui.painter_at(item_rect);
    for side in [Side::Left, Side::Right] {
        let rect = egui::Rect::from_min_size(
            match side {
                Side::Left => item_rect.left_top(),
                Side::Right => egui::pos2(item_rect.right() - TRIM_ZONE_WIDTH, item_rect.top()),
            },
            egui::vec2(TRIM_ZONE_WIDTH, item_rect.height()),
        );
        let response = ui.interact(
            rect,
            egui::Id::new(("audio-tl-trim", item.id.as_str(), side.tag())),
            egui::Sense::drag(),
        );
        let cursor = match side {
            Side::Left => egui::CursorIcon::ResizeEast,
            Side::Right => egui::CursorIcon::ResizeWest,
        };
        if response.hovered() || response.dragged() {
            response.clone().on_hover_cursor(cursor);
            ctx.set_cursor_icon(cursor);
        }
        if response.hovered() || response.dragged() {
            painter.rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(ACCENT().r(), ACCENT().g(), ACCENT().b(), 90),
            );
        }
        if !response.dragged() {
            continue;
        }
        let delta_us = px_to_time(response.drag_delta().x, pixels_per_second);
        let (start, source, duration) = match side {
            Side::Left => left_trim(view, delta_us),
            Side::Right => right_trim(view, delta_us),
        };
        if start == view.start_us && source == view.source_in_us && duration == view.duration_us {
            continue;
        }
        workspace
            .composition
            .snapshot_undo_coalesced("audio-clip-trim");
        if let Some(clip) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .audio_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == item.id)
            })
        {
            clip.start_us = start;
            clip.source_in_us = source;
            clip.duration_us = duration;
        }
        workspace.composition.mark_changed();
        ctx.request_repaint();
    }
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn tag(self) -> &'static str {
        match self {
            Side::Left => "l",
            Side::Right => "r",
        }
    }
}

/// Bords du trim en µs, de part et d’autre de la valeur courante.
fn left_trim(view: &ClipView, delta_us: i64) -> (i64, i64, i64) {
    let (low, high) = left_trim_bounds(view);
    let moved = delta_us.clamp(low, high);
    (
        view.start_us + moved,
        view.source_in_us + moved,
        view.duration_us - moved,
    )
}

fn right_trim(view: &ClipView, delta_us: i64) -> (i64, i64, i64) {
    let (low, high) = right_trim_bounds(view);
    let duration = (view.duration_us + delta_us).clamp(low, high);
    (view.start_us, view.source_in_us, duration)
}

/// Glisser le bord gauche déplace le point d’entrée dans la source : la fenêtre
/// source totale ne change pas, mais ni le début ni l’in-point ne peuvent passer
/// sous zéro, et le clip garde une durée minimale.
fn left_trim_bounds(view: &ClipView) -> (i64, i64) {
    let low = (-view.start_us).max(-view.source_in_us);
    let high = view.duration_us - MIN_CLIP_US;
    (low, high.max(low))
}

fn right_trim_bounds(view: &ClipView) -> (i64, i64) {
    let low = MIN_CLIP_US;
    let high = if view.asset_duration_us > 0 {
        (view.asset_duration_us - view.source_in_us).max(low)
    } else {
        i64::MAX / 4
    };
    (low, high)
}

fn handle_fade_drag(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    item: &AudioTimelineItem,
    view: &ClipView,
    wave: egui::Rect,
    pixels_per_second: f32,
) {
    for side in [Side::Left, Side::Right] {
        let at = match side {
            Side::Left => egui::pos2(wave.left(), wave.top() + 8.0),
            Side::Right => egui::pos2(wave.right(), wave.top() + 8.0),
        };
        let rect = egui::Rect::from_center_size(at, egui::vec2(12.0, 12.0));
        let response = ui.interact(
            rect,
            egui::Id::new(("audio-tl-fade", item.id.as_str(), side.tag())),
            egui::Sense::drag(),
        );
        let cursor = match side {
            Side::Left => egui::CursorIcon::ResizeEast,
            Side::Right => egui::CursorIcon::ResizeWest,
        };
        if response.hovered() || response.dragged() {
            response.clone().on_hover_cursor(cursor);
            ctx.set_cursor_icon(cursor);
        }
        let painter = ui.painter_at(rect.expand(2.0));
        painter.circle(
            at,
            FADE_HANDLE_RADIUS,
            if response.dragged() { ACCENT() } else { INPUT_BG() },
            egui::Stroke::new(1.2, ACCENT()),
        );
        if !response.dragged() {
            continue;
        }
        let delta_us = px_to_time(response.drag_delta().x, pixels_per_second);
        let limit = view.duration_us / 2;
        let (fade_in, fade_out) = match side {
            Side::Left => (
                (view.fade_in_us + delta_us).clamp(0, limit),
                view.fade_out_us,
            ),
            Side::Right => (
                view.fade_in_us,
                (view.fade_out_us - delta_us).clamp(0, limit),
            ),
        };
        if fade_in == view.fade_in_us && fade_out == view.fade_out_us {
            continue;
        }
        workspace
            .composition
            .snapshot_undo_coalesced("audio-fade-drag");
        if let Some(clip) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .audio_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == item.id)
            })
        {
            clip.fade_in_us = fade_in;
            clip.fade_out_us = fade_out;
        }
        workspace.composition.mark_changed();
        ctx.request_repaint();
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_envelope_drag(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    item: &AudioTimelineItem,
    view: &ClipView,
    item_rect: egui::Rect,
    wave: egui::Rect,
    pixels_per_second: f32,
) {
    for (index, point) in view.envelope.iter().enumerate() {
        let at = envelope_point_pos(point, view, item_rect, wave, pixels_per_second);
        let rect =
            egui::Rect::from_center_size(at, egui::vec2(ENVELOPE_POINT_RADIUS * 2.0 + 4.0, 12.0));
        let response = ui.interact(
            rect,
            egui::Id::new(("audio-tl-envelope", item.id.as_str(), index)),
            egui::Sense::click_and_drag(),
        );
        if response.dragged() {
            response
                .clone()
                .on_hover_and_drag_cursor(egui::CursorIcon::Grabbing);
        } else {
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter_at(rect.expand(2.0));
        painter.circle_stroke(
            at,
            ENVELOPE_POINT_RADIUS,
            egui::Stroke::new(1.2, if response.dragged() { ACCENT() } else { TEXT() }),
        );
        if response.dragged() {
            let delta_us = px_to_time(response.drag_delta().x, pixels_per_second);
            let gain_delta = -response.drag_delta().y / wave.height().max(1.0) * ENVELOPE_MAX_GAIN;
            let last_us = (view.start_us + view.duration_us - 1).max(view.start_us);
            let time = (point.time_us + delta_us).clamp(view.start_us, last_us);
            let gain = (point.gain + gain_delta).clamp(0.0, ENVELOPE_MAX_GAIN);
            if time == point.time_us && (gain - point.gain).abs() < 0.001 {
                continue;
            }
            workspace
                .composition
                .snapshot_undo_coalesced("audio-envelope-drag");
            if let Some(treatment) = workspace
                .composition
                .active
                .as_mut()
                .and_then(|composition| {
                    composition
                        .text_audio
                        .audio
                        .iter_mut()
                        .find(|treatment| treatment.clip_id == item.id)
                })
                && let Some(existing) = treatment.envelope.get_mut(index)
            {
                existing.time_us = time;
                existing.gain = gain;
            }
            workspace.composition.mark_changed();
            ctx.request_repaint();
        }
        if response.secondary_clicked() && view.envelope.len() > 2 {
            let mut treatment = super::inspector::find_treatment(workspace, &item.id);
            if index < treatment.envelope.len() {
                treatment.envelope.remove(index);
            }
            apply_edit(workspace, TextAudioEdit::SetAudioTreatment { treatment });
            ctx.request_repaint();
        }
    }
}

fn insert_envelope_point(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    item: &AudioTimelineItem,
    view: &ClipView,
    item_rect: egui::Rect,
    wave: egui::Rect,
    pixels_per_second: f32,
) {
    let Some(pos) = ctx.input(|input| input.pointer.interact_pos()) else {
        return;
    };
    if !wave.contains(pos) {
        return;
    }
    let last_us = (view.start_us + view.duration_us - 1).max(view.start_us);
    let time_us = (view.start_us + px_to_time(pos.x - item_rect.left(), pixels_per_second))
        .clamp(view.start_us, last_us);
    let normalized = ((wave.bottom() - pos.y) / wave.height().max(1.0)).clamp(0.0, 1.0);
    let gain = normalized * ENVELOPE_MAX_GAIN;
    let mut treatment = super::inspector::find_treatment(workspace, &item.id);
    if treatment
        .envelope
        .iter()
        .any(|point| (point.time_us - time_us).abs() < 10_000)
    {
        return;
    }
    treatment.envelope.push(GainPoint { time_us, gain });
    treatment.envelope.sort_by_key(|point| point.time_us);
    apply_edit(workspace, TextAudioEdit::SetAudioTreatment { treatment });
    ctx.request_repaint();
}

fn drag_move_clip(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    item: &AudioTimelineItem,
    response: &egui::Response,
    pixels_per_second: f32,
    snap_targets: &[i64],
    snap_playhead: i64,
) {
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let raw_id = egui::Id::new(("audio-tl-raw", item.id.as_str()));
    if response.drag_started() {
        ui.data_mut(|data| data.insert_temp(raw_id, item.start_us as f64));
    }
    let duration = item.end_us - item.start_us;
    let delta_us = px_to_time(response.drag_delta().x, pixels_per_second);
    let raw = ui
        .data(|data| data.get_temp::<f64>(raw_id))
        .unwrap_or(item.start_us as f64)
        + delta_us as f64;
    ui.data_mut(|data| data.insert_temp(raw_id, raw));
    let desired = raw.round() as i64;
    let others: Vec<i64> = snap_targets
        .iter()
        .copied()
        .filter(|target| *target != item.start_us && *target != item.end_us)
        .collect();
    let left = snap_clip_edge(desired, pixels_per_second, &others, snap_playhead);
    let right = snap_clip_edge(
        desired + duration,
        pixels_per_second,
        &others,
        snap_playhead,
    ) - duration;
    let snapped = if left != desired && (left - desired).abs() <= (right - desired).abs() {
        left
    } else if right != desired {
        right
    } else {
        desired
    }
    .max(0);
    if snapped == item.start_us {
        return;
    }
    workspace
        .composition
        .snapshot_undo_coalesced("audio-clip-drag");
    if let Some(clip) = workspace
        .composition
        .active
        .as_mut()
        .and_then(|composition| {
            composition
                .audio_clips
                .iter_mut()
                .find(|clip| clip.clip_id == item.id)
        })
    {
        clip.start_us = snapped;
    }
    workspace.composition.mark_changed();
    if response.drag_stopped() {
        ui.data_mut(|data| data.remove_temp::<f64>(raw_id));
    }
}

/// La piste d’un clip audio se lit dans le montage : son verrouillage coupe les gestes d’édition.
fn clip_track_is_locked(workspace: &StudioWorkspace, clip_id: &str) -> bool {
    workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| composition.track_is_locked(&clip.track_id))
        })
        .unwrap_or(false)
}

fn clip_has_media(workspace: &StudioWorkspace, asset_id: &str) -> bool {
    workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| composition.asset(asset_id).is_some())
}

/// Clic droit d’un clip audio : les gestes du ruban composition, sur le même contrat.
fn clip_context_menu(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    response: &egui::Response,
    item: &AudioTimelineItem,
) {
    let clip_id = item.id.clone();
    // Le clic droit désigne la cible de l’action sans casser une multi-sélection en cours.
    if response.secondary_clicked() {
        if workspace.composition.is_clip_selected(&clip_id) {
            workspace.composition.selected_clip_id = Some(clip_id.clone());
        } else {
            workspace.composition.select_timeline_clip(&clip_id);
        }
    }
    response.clone().context_menu(|menu| {
        begin_clip_menu(menu);
        let editable = !workspace.composition.read_only()
            && !workspace.composition.media_import_pending();
        let locked = clip_track_is_locked(workspace, &clip_id);
        let has_selection = workspace.composition.is_clip_selected(&clip_id);
        let can_delete = workspace.composition.can_delete_selected();
        let has_clipboard = workspace.composition.has_clipboard_clips();
        let has_attributes = workspace.composition.has_copied_attributes();
        let disabled = workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| composition.clip_is_disabled(&clip_id));
        let playhead_us = workspace.composition.playhead_us;
        let can_split =
            editable && !locked && playhead_us > item.start_us && playhead_us < item.end_us;
        let has_media = clip_has_media(workspace, &item.asset_id);
        if item.is_candidate {
            if menu_row(
                menu,
                "Valider la prise",
                Some("Entrée"),
                None,
                editable,
                Some("Remplace la prise candidate par la voix définitive."),
            ) {
                workspace.composition.validate_voiceover_candidate(&clip_id);
                menu.close();
            }
            if menu_row(
                menu,
                "Régénérer…",
                None,
                None,
                true,
                Some("Relance une génération de voix sur ce clip."),
            ) {
                super::start_voiceover_regeneration(workspace, editor_ui, &clip_id, ctx);
                menu.close();
            }
            let solo_label = if workspace
                .composition
                .voiceover_candidate_track_is_soloed(&clip_id)
            {
                "Arrêter le solo de la piste Voix"
            } else {
                "Écoute solo de la piste Voix"
            };
            if menu_row(
                menu,
                solo_label,
                None,
                None,
                true,
                Some("N’écoute que la piste Voix, sans modifier le montage."),
            ) {
                workspace
                    .composition
                    .toggle_temporary_voiceover_solo(&clip_id);
                menu.close();
            }
            menu.separator();
        }
        if menu_row(
            menu,
            "Copier",
            Some("Ctrl+C"),
            None,
            has_selection,
            Some("Copie la sélection dans le presse-papiers du montage."),
        ) {
            workspace.composition.copy_selected_clips();
            menu.close();
        }
        if menu_row(menu, "Couper", Some("Ctrl+X"), None, editable && !locked, None) {
            workspace.composition.cut_selected_clips();
            menu.close();
        }
        if menu_row(
            menu,
            "Coller",
            Some("Ctrl+V"),
            None,
            editable && !locked && has_clipboard,
            Some("Colle à la position du curseur, en décalant si la place est prise."),
        ) {
            workspace.composition.paste_clips_at_playhead();
            menu.close();
        }
        if menu_row(
            menu,
            "Dupliquer",
            Some("Ctrl+D"),
            None,
            editable && !locked && has_selection,
            None,
        ) {
            workspace.composition.duplicate_selected_clips();
            menu.close();
        }
        if menu_row(
            menu,
            "Copier les attributs",
            Some("Ctrl+Maj+C"),
            None,
            has_selection,
            Some("Copie vitesse, effets et variations, sans le média."),
        ) {
            workspace.composition.copy_selected_clip_attributes();
            menu.close();
        }
        if menu_row(
            menu,
            "Coller les attributs",
            Some("Ctrl+Maj+V"),
            None,
            editable && !locked && has_attributes,
            None,
        ) {
            workspace.composition.paste_attributes_to_selected_clips();
            menu.close();
        }
        menu.separator();
        if menu_row(
            menu,
            "Couper au curseur",
            Some("Ctrl+B"),
            None,
            can_split,
            Some("Scinde le clip à la tête de lecture."),
        ) {
            workspace
                .composition
                .apply_edit(TimelineEdit::Split {
                    clip_id: clip_id.clone(),
                    at_us: playhead_us,
                });
            menu.close();
        }
        if menu_row(
            menu,
            if disabled {
                "Activer le clip"
            } else {
                "Désactiver le clip"
            },
            Some("V"),
            None,
            editable && !locked,
            Some("Un clip désactivé reste en place mais ne se lit ni ne s’exporte."),
        ) {
            workspace.composition.toggle_selected_clips_enabled();
            menu.close();
        }
        if menu_row(
            menu,
            "Remplacer le clip",
            None,
            None,
            editable && !locked,
            Some("Choisit un autre fichier audio pour ce clip, durée adaptée."),
        ) {
            workspace
                .composition
                .request_single_clip_replacement(&clip_id, ctx);
            menu.close();
        }
        if menu_row(
            menu,
            "Analyser les silences…",
            None,
            None,
            editable && !locked,
            Some("Analyse les pauses acoustiques de ce clip."),
        ) {
            if let Err(message) = workspace
                .composition_silence
                .start_analysis(&workspace.composition, &workspace.project_id)
            {
                workspace.composition.notice = Some(message);
            }
            menu.close();
        }
        if menu_row(
            menu,
            "Ouvrir l’emplacement du fichier",
            None,
            None,
            has_media,
            None,
        ) {
            workspace.composition.open_clip_file_location(&clip_id);
            menu.close();
        }
        menu.separator();
        if menu_row(
            menu,
            "Supprimer",
            Some("Suppr"),
            None,
            editable && can_delete,
            None,
        ) {
            workspace.composition.remove_selected();
            menu.close();
        }
    });
}

// ── Rangée Passages ─────────────────────────────────────────────────────────

fn draw_passage_clip(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    item: &AudioTimelineItem,
    item_rect: egui::Rect,
) {
    let painter = ui.painter_at(item_rect);
    painter.rect_filled(
        item_rect,
        egui::CornerRadius::same(RADIUS_CLIP),
        alpha(item.color, 64),
    );
    painter.rect_stroke(
        item_rect,
        egui::CornerRadius::same(RADIUS_CLIP),
        egui::Stroke::new(1.0, item.color),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(item_rect.left_top(), egui::vec2(2.0, item_rect.height())),
        0.0,
        item.color,
    );
    let selected = editor_ui
        .text_audio_selected_passage
        .as_deref()
        .is_some_and(|id| id == item.id);
    let label = truncate_to_width(
        &painter,
        &item.label,
        ui_font(ctx, TEXT_TINY + 1.0),
        (item_rect.width() - 12.0).max(0.0),
    );
    painter.text(
        egui::pos2(item_rect.left() + 8.0, item_rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        ui_font(ctx, TEXT_TINY + 1.0),
        if selected { TEXT() } else { TEXT_MUTED() },
    );
    if selected {
        painter.rect_stroke(
            item_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(1.5, TEXT()),
            egui::StrokeKind::Inside,
        );
    }

    let response = ui.interact(
        item_rect,
        egui::Id::new(("audio-tl-passage", item.id.as_str())),
        egui::Sense::click(),
    );
    if response.clicked() {
        // Un passage n'est pas un clip : le sélectionner comme tel ferait
        // pointer la sélection du montage sur un identifiant absent des médias.
        editor_ui.text_audio_selected_passage = Some(item.id.clone());
        set_playhead(workspace, item.start_us);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_view(start_us: i64, duration_us: i64) -> ClipView {
        ClipView {
            start_us,
            duration_us,
            source_in_us: 0,
            asset_duration_us: 6_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            envelope: Vec::new(),
            duck: None,
            muted: false,
        }
    }

    #[test]
    fn fades_ramp_linearly_and_multiply_where_the_engine_does() {
        let mut view = sample_view(0, 10_000_000);
        view.fade_in_us = 1_000_000;
        view.fade_out_us = 2_000_000;
        assert_eq!(fade_multiplier(&view, -1), 0.0);
        assert_eq!(fade_multiplier(&view, 0), 0.0);
        assert_eq!(fade_multiplier(&view, 250_000), 0.25);
        assert_eq!(fade_multiplier(&view, 500_000), 0.5);
        assert_eq!(fade_multiplier(&view, 1_000_000), 1.0);
        assert_eq!(fade_multiplier(&view, 5_000_000), 1.0);
        assert_eq!(fade_multiplier(&view, 9_000_000), 0.5);
        assert_eq!(fade_multiplier(&view, 10_000_000), 0.0);
        // Deux rampes qui se chevauchent : le moteur les multiplie, il n'en
        // choisit pas une.
        let mut short = sample_view(0, 6_000_000);
        short.fade_in_us = 4_000_000;
        short.fade_out_us = 4_000_000;
        assert_eq!(fade_multiplier(&short, 3_000_000), 0.5625);
    }

    #[test]
    fn duck_ramp_dips_to_target_and_returns_after_the_voice() {
        let duck = DuckView {
            target_gain: 0.28,
            attack_us: 120_000,
            release_us: 350_000,
            windows: vec![(1_000_000, 3_000_000)],
        };
        let mut view = sample_view(0, 10_000_000);
        view.duck = Some(duck);
        assert!((duck_multiplier(view.duck.as_ref(), 500_000) - 1.0).abs() < 1e-9);
        assert!(
            (duck_multiplier(view.duck.as_ref(), 880_000) - 1.0).abs() < 1e-9,
            "rien ne s'efface avant le début de l'attaque"
        );
        assert!(
            (duck_multiplier(view.duck.as_ref(), 940_000) - 0.64).abs() < 0.02,
            "l'attaque est à mi-course juste avant la voix"
        );
        assert!(
            (duck_multiplier(view.duck.as_ref(), 1_000_000) - f64::from(0.28_f32)).abs() < 1e-9,
            "la cible est tenue dès le premier échantillon de la voix, comme au moteur"
        );
        assert!(
            (duck_multiplier(view.duck.as_ref(), 2_000_000) - f64::from(0.28_f32)).abs() < 1e-9
        );
        assert!(
            (duck_multiplier(view.duck.as_ref(), 3_175_000) - 0.64).abs() < 0.02,
            "la remontée est à mi-course de la relâche"
        );
        assert!((duck_multiplier(view.duck.as_ref(), 3_350_000) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn envelope_interpolates_between_points_and_holds_the_ends() {
        let envelope = vec![
            GainPoint {
                time_us: 1_500_000,
                gain: 1.3,
            },
            GainPoint {
                time_us: 4_000_000,
                gain: 0.7,
            },
        ];
        assert!((envelope_multiplier(&envelope, 0) - f64::from(1.3_f32)).abs() < 1e-9);
        assert!((envelope_multiplier(&envelope, 2_750_000) - 1.0).abs() < 1e-6);
        assert!((envelope_multiplier(&envelope, 9_000_000) - f64::from(0.7_f32)).abs() < 1e-9);
        assert!((envelope_multiplier(&[], 1_000_000) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_muted_clip_has_no_level_at_all() {
        let mut view = sample_view(0, 5_000_000);
        view.gain = 0.8;
        view.muted = true;
        assert_eq!(level_multiplier(&view, 1_000_000), 0.0);
    }

    #[test]
    fn trim_bounds_keep_the_source_window_and_a_useful_length() {
        let mut view = sample_view(2_000_000, 4_000_000);
        view.source_in_us = 500_000;
        // Vers la gauche : la fenêtre source glisse sans déformer le clip.
        assert_eq!(left_trim(&view, -200_000), (1_800_000, 300_000, 4_200_000));
        // L’in-point s’arrête à 0 : plus rien à gratter avant la source.
        assert_eq!(left_trim(&view, -1_000_000), (1_500_000, 0, 4_500_000));
        assert_eq!(left_trim(&view, -5_000_000), (1_500_000, 0, 4_500_000));
        // Vers la droite : la durée ne descend pas sous le minimum utile.
        assert_eq!(right_trim(&view, -5_000_000).2, MIN_CLIP_US);
        // Et ne dépasse jamais la fin de la source.
        assert_eq!(right_trim(&view, 5_000_000).2, 5_500_000);
    }

    #[test]
    fn time_and_pixels_round_trip_at_any_zoom() {
        for pps in [0.25_f32, 1.0, 4.0, 8.0] {
            let px = time_to_px(3_500_000, pps);
            assert!((px - 3_500_000.0 * pps / 1_000_000.0).abs() < 1e-3);
        }
    }

    #[test]
    fn uv_slice_respects_source_in_and_trimmed_duration() {
        let mut view = sample_view(0, 2_000_000);
        view.source_in_us = 1_500_000;
        // 1,5 s d’in-point sur un asset de 6 s, 2 s jouées : la texture doit
        // montrer la fenêtre source, jamais le début du fichier.
        let (start, end) = uv_range(&view);
        assert!((start - 0.25).abs() < 0.001, "{start}");
        assert!((end - 3_500_000.0 / 6_000_000.0).abs() < 0.001, "{end}");
        assert!((end - start - 2_000_000.0 / 6_000_000.0).abs() < 0.001);

        // Une durée qui déborde la source reste dans la texture.
        view.duration_us = 9_000_000;
        let (_, end) = uv_range(&view);
        assert!((end - 1.0).abs() < 0.001, "{end}");

        // Une lecture en butée garde une tranche visible : une tranche nulle se
        // peint comme un aplat trompeur.
        view.source_in_us = 5_999_000;
        view.duration_us = 10_000;
        let (start, end) = uv_range(&view);
        assert!(end > start, "{start}..{end}");
    }
}
