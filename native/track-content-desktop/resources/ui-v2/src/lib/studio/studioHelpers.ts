import type {
  ExtendedComposition,
  KeyframeInterpolationValue,
  UnifiedClipRef,
} from './studioTypes';

export const MAX_UNDO_HISTORY = 30;
export const MEDIA_WIDTH_STORAGE_KEY = 'tc_ui_v2_media_width_override';
export const INSPECTOR_WIDTH_STORAGE_KEY = 'tc_ui_v2_inspector_width_override';
export const TIMELINE_WORKSPACE_WIDTH_KEY = 'tc_ui_v2_timeline_workspace_width';
export const TIMELINE_INSPECTOR_WIDTH_KEY = 'tc_ui_v2_timeline_inspector_width';
export const TIMELINE_HEIGHT_KEY = 'tc_ui_v2_timeline_height';

export function readStoredWidth(key: string): number | null {
  if (typeof window === 'undefined') return null;
  const raw = window.localStorage.getItem(key);
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

export function writeStoredWidth(key: string, value: number | null): void {
  if (typeof window === 'undefined') return;
  if (value === null) window.localStorage.removeItem(key);
  else window.localStorage.setItem(key, String(Math.round(value)));
}

export function buildUnifiedClips(comp: ExtendedComposition | null): UnifiedClipRef[] {
  if (!comp) return [];
  const assetName = (id: string) =>
    comp.assets.find((a) => a.asset_id === id)?.name || id.slice(0, 8);
  const out: UnifiedClipRef[] = [];
  for (const v of comp.video_clips) {
    out.push({
      clipId: v.clip_id,
      kind: 'video',
      trackId: v.track_id,
      startUs: v.start_us,
      durationUs: v.duration_us,
      label: assetName(v.asset_id),
      assetId: v.asset_id,
      sourceInUs: v.source_in_us,
    });
  }
  for (const im of comp.image_clips) {
    out.push({
      clipId: im.clip_id,
      kind: 'image',
      trackId: im.track_id,
      startUs: im.start_us,
      durationUs: im.duration_us,
      label: assetName(im.asset_id),
      assetId: im.asset_id,
    });
  }
  for (const t of comp.text_clips) {
    out.push({
      clipId: t.clip_id,
      kind: 'text',
      trackId: t.track_id,
      startUs: t.start_us,
      durationUs: t.duration_us,
      label: t.text || 'Texte',
    });
  }
  for (const g of comp.graphic_clips) {
    out.push({
      clipId: g.clip_id,
      kind: 'graphic',
      trackId: g.track_id,
      startUs: g.start_us,
      durationUs: g.duration_us,
      label: g.label || g.placeholder_label || 'Graphique',
    });
  }
  for (const q of comp.quiz_clips) {
    out.push({
      clipId: q.clip_id,
      kind: 'quiz',
      trackId: q.track_id,
      startUs: q.start_us,
      durationUs: q.duration_us ?? 8_000_000,
      label: q.draft?.question || 'Quiz',
    });
  }
  for (const a of comp.audio_clips) {
    out.push({
      clipId: a.clip_id,
      kind: 'audio',
      trackId: a.track_id,
      startUs: a.start_us,
      durationUs: a.duration_us,
      label: assetName(a.asset_id),
      assetId: a.asset_id,
      sourceInUs: a.source_in_us,
    });
  }
  return out;
}

export function computeAssetUsageCounts(comp: ExtendedComposition | null): Record<string, number> {
  if (!comp) return {};
  const counts: Record<string, number> = {};
  for (const v of comp.video_clips) counts[v.asset_id] = (counts[v.asset_id] ?? 0) + 1;
  for (const im of comp.image_clips) counts[im.asset_id] = (counts[im.asset_id] ?? 0) + 1;
  for (const a of comp.audio_clips) counts[a.asset_id] = (counts[a.asset_id] ?? 0) + 1;
  return counts;
}

const ANIM_PROP_CANONICAL: Record<string, string> = {
  positionx: 'position_x',
  position_x: 'position_x',
  positiony: 'position_y',
  position_y: 'position_y',
  scalex: 'scale_x',
  scale_x: 'scale_x',
  scaley: 'scale_y',
  scale_y: 'scale_y',
  rotationdegrees: 'rotation_degrees',
  rotation_degrees: 'rotation_degrees',
  opacity: 'opacity',
};

export function normalizeAnimationProperty(property: string): string {
  const key = property.trim().toLowerCase().replace(/[\s-]+/g, '_');
  return ANIM_PROP_CANONICAL[key] ?? ANIM_PROP_CANONICAL[key.replace(/_/g, '')] ?? key;
}

export interface NormalizedKeyframeInterpolation {
  kind: 'Hold' | 'Linear' | 'CubicBezier';
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

export function normalizeKeyframeInterpolation(
  interp: KeyframeInterpolationValue | null | undefined,
): NormalizedKeyframeInterpolation {
  const defaults = { x1: 0.25, y1: 0.1, x2: 0.25, y2: 1.0 };
  if (!interp) return { kind: 'Linear', ...defaults };
  if (typeof interp === 'string') {
    return interp.trim().toLowerCase() === 'hold'
      ? { kind: 'Hold', ...defaults }
      : { kind: 'Linear', ...defaults };
  }
  if ('kind' in interp) {
    if (interp.kind === 'hold') return { kind: 'Hold', ...defaults };
    if (interp.kind === 'cubic_bezier') {
      return {
        kind: 'CubicBezier',
        x1: Number.isFinite(interp.x1) ? interp.x1 : defaults.x1,
        y1: Number.isFinite(interp.y1) ? interp.y1 : defaults.y1,
        x2: Number.isFinite(interp.x2) ? interp.x2 : defaults.x2,
        y2: Number.isFinite(interp.y2) ? interp.y2 : defaults.y2,
      };
    }
    return { kind: 'Linear', ...defaults };
  }
  if ('CubicBezier' in interp && interp.CubicBezier) {
    const c = interp.CubicBezier;
    return {
      kind: 'CubicBezier',
      x1: Number.isFinite(c.x1) ? c.x1 : defaults.x1,
      y1: Number.isFinite(c.y1) ? c.y1 : defaults.y1,
      x2: Number.isFinite(c.x2) ? c.x2 : defaults.x2,
      y2: Number.isFinite(c.y2) ? c.y2 : defaults.y2,
    };
  }
  return { kind: 'Linear', ...defaults };
}

function cubicBezierSample(t: number, p1: number, p2: number): number {
  const inv = 1 - t;
  return 3 * inv * inv * t * p1 + 3 * inv * t * t * p2 + t * t * t;
}

function bezierParameterForX(targetX: number, x1: number, x2: number): number {
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 24; i++) {
    const mid = 0.5 * (lo + hi);
    const x = cubicBezierSample(mid, x1, x2);
    if (x < targetX) lo = mid;
    else hi = mid;
  }
  return 0.5 * (lo + hi);
}

export function evaluateCubicBezierProgress(
  progress: number,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
): number {
  const clamped = Math.max(0, Math.min(1, progress));
  const param = bezierParameterForX(clamped, Math.max(0, Math.min(1, x1)), Math.max(0, Math.min(1, x2)));
  return cubicBezierSample(param, y1, y2);
}

/** Évalue une propriété animée à `localTimeUs` (parité `evaluate_property` dans `animation.rs`). */
export function evaluateAnimatedProperty(
  comp: ExtendedComposition | null,
  clipId: string,
  property: string,
  localTimeUs: number,
): number {
  const targetProp = normalizeAnimationProperty(property);
  const defaultVal =
    targetProp === 'scale_x' || targetProp === 'scale_y' || targetProp === 'opacity' ? 1.0 : 0.0;
  if (!comp?.keyframes) return defaultVal;
  const keys = comp.keyframes
    .filter((k) => k.clip_id === clipId && normalizeAnimationProperty(k.property) === targetProp)
    .sort((a, b) => a.frame - b.frame);
  if (keys.length === 0) return defaultVal;
  const fps = comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30;
  const currentFrame = Math.max(0, (localTimeUs / 1_000_000) * fps);
  if (currentFrame <= keys[0].frame) return keys[0].value;
  if (currentFrame >= keys[keys.length - 1].frame) return keys[keys.length - 1].value;
  for (let i = 0; i < keys.length - 1; i++) {
    const a = keys[i];
    const b = keys[i + 1];
    if (currentFrame >= a.frame && currentFrame <= b.frame) {
      const interp = normalizeKeyframeInterpolation(a.interpolation);
      if (interp.kind === 'Hold') return a.value;
      const span = Math.max(1, b.frame - a.frame);
      const t = (currentFrame - a.frame) / span;
      const eased =
        interp.kind === 'CubicBezier'
          ? evaluateCubicBezierProgress(t, interp.x1, interp.y1, interp.x2, interp.y2)
          : t;
      return a.value + (b.value - a.value) * eased;
    }
  }
  return keys[keys.length - 1].value;
}

/**
 * Pistes masquées par le pli d’un gabarit motion ou quiz
 * (miroir de `folded_template_hidden_track_ids`).
 */
export function computeFoldedTemplateHiddenTrackIds(
  comp: ExtendedComposition | null,
  allClips: UnifiedClipRef[],
): Set<string> {
  const instances = comp?.template_instances ?? [];
  const folded = instances.filter((instance) => instance.is_collapsed);
  const hidden = new Set<string>();
  if (!comp || folded.length === 0) return hidden;
  const owned = new Set(folded.flatMap((instance) => instance.member_clip_ids));
  const masterTracks = new Set<string>();
  for (const instance of instances) {
    const master = allClips.find((clip) => clip.clipId === instance.master_clip_id);
    if (master) masterTracks.add(master.trackId);
  }
  for (const track of comp.tracks) {
    if (masterTracks.has(track.track_id)) continue;
    const clips = allClips.filter((clip) => clip.trackId === track.track_id);
    if (clips.length > 0 && clips.every((clip) => owned.has(clip.clipId))) {
      hidden.add(track.track_id);
    }
  }
  return hidden;
}

/**
 * Pistes pilotées par une ligne de timeline
 * (miroir de `timeline_row_controlled_track_ids`).
 */
export function computeControlledTrackIds(
  comp: ExtendedComposition | null,
  allClips: UnifiedClipRef[],
  trackId: string,
): string[] {
  const ids = [trackId];
  const hidden = computeFoldedTemplateHiddenTrackIds(comp, allClips);
  if (!comp || hidden.size === 0) return ids;
  for (const instance of comp.template_instances ?? []) {
    if (!instance.is_collapsed) continue;
    const master = allClips.find((clip) => clip.clipId === instance.master_clip_id);
    if (master?.trackId !== trackId) continue;
    for (const subTrackId of Object.values(instance.track_ids ?? {})) {
      if (subTrackId !== trackId && hidden.has(subTrackId) && !ids.includes(subTrackId)) {
        ids.push(subTrackId);
      }
    }
  }
  return ids;
}

export function buildClipContextPayload(
  projectId: string,
  projectTitle: string,
  comp: ExtendedComposition,
  clip: UnifiedClipRef,
): Record<string, unknown> {
  const asset = clip.assetId ? comp.assets.find((a) => a.asset_id === clip.assetId) : null;
  const track = comp.tracks.find((t) => t.track_id === clip.trackId);
  return {
    projectId,
    projectTitle,
    compositionId: comp.composition_id,
    compositionName: comp.name,
    clip: {
      clipId: clip.clipId,
      kind: clip.kind,
      label: clip.label,
      trackName: track?.name ?? clip.trackId,
      startUs: clip.startUs,
      endUs: clip.startUs + clip.durationUs,
      durationUs: clip.durationUs,
      mediaPath: asset?.path ?? null,
    },
  };
}

export function buildWorkAreaPromptText(
  kind: 'animate_still' | 'find_broll' | 'audio_cuts' | 'full_context',
  projectId: string,
  projectTitle: string,
  comp: ExtendedComposition,
  workArea: { inUs: number; outUs: number; trackIds: string[] | null },
  allClips: UnifiedClipRef[],
): { ok: true; text: string; successMsg: string } | { ok: false; errorMsg: string } {
  const { inUs, outUs, trackIds } = workArea;
  const startSec = (inUs / 1_000_000).toFixed(3);
  const endSec = (outUs / 1_000_000).toFixed(3);
  const header = `Projet : ${projectTitle}\nComposition : ${comp.name}\nZone : ${startSec}s → ${endSec}s\n`;
  const overlapping = allClips.filter(
    (c) =>
      c.startUs < outUs &&
      c.startUs + c.durationUs > inUs &&
      (!trackIds || trackIds.includes(c.trackId)),
  );

  if (kind === 'full_context') {
    const manifest = {
      projectId,
      projectTitle,
      compositionId: comp.composition_id,
      compositionName: comp.name,
      workArea: { inUs, outUs, trackIds },
      clips: overlapping.map((c) => ({
        ...c,
        mediaPath: c.assetId ? (comp.assets.find((a) => a.asset_id === c.assetId)?.path ?? null) : null,
      })),
    };
    return {
      ok: true,
      text: JSON.stringify(manifest, null, 2),
      successMsg: 'Contexte JSON complet copié.',
    };
  }

  if (kind === 'animate_still') {
    const target = overlapping.find((c) => c.kind === 'image' || c.kind === 'video');
    if (!target) return { ok: false, errorMsg: 'Aucun plan image ou vidéo dans cette zone.' };
    const asset = target.assetId ? comp.assets.find((a) => a.asset_id === target.assetId) : null;
    const prompt = `${header}Cible détectée : ${target.label}\nMédia : ${asset?.path ?? '—'}\n\nPrépare un prompt de motion design pour dynamiser ce plan sans remplacer son sujet ni inventer de contenu.`;
    return { ok: true, text: prompt, successMsg: 'Prompt « Animer plan statique » copié.' };
  }

  if (kind === 'find_broll') {
    const lines = overlapping.map(
      (c) => `- [${c.kind}] ${(c.startUs / 1_000_000).toFixed(2)}s → ${((c.startUs + c.durationUs) / 1_000_000).toFixed(2)}s : ${c.label}`,
    );
    const prompt = `${header}Éléments dans la zone :\n${lines.join('\n')}\n\nPrépare une recherche B-Roll précise à partir de ces éléments (mots-clés FR/EN, sujets/cadrages à privilégier, transitions).`;
    return { ok: true, text: prompt, successMsg: 'Prompt « Trouver B-Roll » copié.' };
  }

  const audioLines = overlapping
    .filter((c) => c.kind === 'audio')
    .map((c) => {
      const asset = c.assetId ? comp.assets.find((a) => a.asset_id === c.assetId) : null;
      return `- ${c.label} · ${(c.startUs / 1_000_000).toFixed(2)}s → ${((c.startUs + c.durationUs) / 1_000_000).toFixed(2)}s · média : ${asset?.path ?? 'inconnu'}`;
    });
  if (audioLines.length === 0) {
    return { ok: false, errorMsg: 'Aucun clip audio dans cette zone.' };
  }
  const prompt = `${header}Clips audio qui recoupent la zone :\n${audioLines.join('\n')}\n\nAnalyse l’audio de cette plage pour repérer les silences > 400 ms, hésitations et reprises, et propose des coupes non destructives.`;
  return { ok: true, text: prompt, successMsg: 'Prompt « Coupe audio / Hésitations » copié.' };
}

export function formatTimecode(us: number, fps = 30): string {
  const safe = Math.max(0, us);
  const totalSeconds = Math.floor(safe / 1_000_000);
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  const frames = Math.floor(((safe % 1_000_000) / 1_000_000) * Math.max(1, fps));
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(frames).padStart(2, '0')}`;
}

export function formatDurationShort(us: number): string {
  const totalSecs = Math.round(Math.max(0, us) / 1_000_000);
  const hours = Math.floor(totalSecs / 3600);
  const mins = Math.floor((totalSecs % 3600) / 60);
  const secs = totalSecs % 60;
  if (hours > 0) return `${hours}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}
