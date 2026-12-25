/** Éléments créatifs (`MotionElement`) : cadre, badge, liste, accent et texte en relief. */
import type { ExtendedComposition, MotionElementEntry } from '../studio/studioTypes';
import type { StageNode } from './domOverlayMarkup';
import { textAnimationState } from './quizAndPatterns';
import { STAGE_FONT } from './stageTheme';
import { escapeXmlAttr } from './vectorRig';

function motionElementWindow(comp: ExtendedComposition, element: MotionElementEntry): [number, number] | null {
  const { anchor } = element;
  const offset = anchor.offset_us ?? 0;
  const span = (start?: number | null, end?: number | null): [number, number] | null =>
    start == null || end == null ? null : [start + offset, end + offset];
  if (anchor.kind === 'time') return span(anchor.start_us, anchor.end_us);
  if (anchor.kind === 'clip') {
    const all = [comp.video_clips, comp.image_clips, comp.text_clips, comp.graphic_clips, comp.quiz_clips, comp.audio_clips].flat();
    const clip = all.find((entry) => entry.clip_id === anchor.clip_id);
    return clip ? span(clip.start_us, clip.start_us + clip.duration_us) : null;
  }
  const passages = comp.text_audio?.passages ?? [];
  const hit = anchor.kind === 'passage'
    ? passages.find((entry) => entry.passage_id === anchor.passage_id)
    : passages.flatMap((entry) => entry.tokens ?? []).find((entry) => entry.token_id === anchor.token_id);
  return hit ? span(hit.start_us, hit.end_us) : null;
}

const DEPTH_LAYERS: Record<string, number> = { light: 2, balanced: 4, cinematic: 8 };
const CORNERS: Record<string, string> = { top_left: 'left:0;top:0;', top_right: 'right:0;top:0;', bottom_left: 'left:0;bottom:0;', bottom_right: 'right:0;bottom:0;' };

export function motionElementNode(comp: ExtendedComposition, element: MotionElementEntry, timeUs: number): StageNode | null {
  const window = motionElementWindow(comp, element);
  if (!window || timeUs < window[0] || timeUs >= window[1]) return null;
  const s = element.style;
  const n = (key: string) => Number(s[key]) || 0;
  const c = (key: string) => String(s[key] ?? '#ffffff').replace(/[^#0-9a-z]/gi, '');
  const t = (key: string) => escapeXmlAttr(String(s[key] ?? ''));
  const frame = ((timeUs - window[0]) / 1_000_000) * (comp.fps_num / Math.max(1, comp.fps_den));
  const a = textAnimationState([{ animation_id: element.element_id, clip_id: '', keys: element.keys }], frame);
  let place = `left:${element.x_percent}%;top:${element.y_percent}%;`;
  let anchor = 'translate(-50%,-50%)';
  let look = '';
  let html = escapeXmlAttr(element.label);
  if (s.kind === 'frame') {
    look = `min-width:40%;min-height:8%;padding:${n('padding_px')}px;border:${n('width_px')}px solid ${c('color_hex')};border-radius:${n('radius_px')}px;${s.fill_color_hex ? `background:${c('fill_color_hex')};` : ''}`;
  } else if (s.kind === 'badge') {
    place = CORNERS[String(s.corner)] ?? CORNERS.top_left;
    anchor = '';
    look = `background:${c('color_hex')};color:${c('text_color_hex')};font-size:${n('font_size_px')}px;font-weight:700;padding:${n('padding_px')}px;border-radius:${n('radius_px')}px;`;
    html = t('text');
  } else if (s.kind === 'checklist') {
    const items = (Array.isArray(s.items) ? s.items : []) as Array<{ text: string; done?: boolean }>;
    look = `display:flex;flex-direction:column;gap:${n('row_gap_px')}px;color:${c('text_color_hex')};font-size:${n('font_size_px')}px;`;
    html = items
      .map((item, index) => `<div style="display:flex;gap:.6em"><span style="color:${item.done ? '#55D6A1' : 'inherit'}">${s.marker === 'check' ? '✓' : s.marker === 'number' ? index + 1 : '•'}</span><span>${escapeXmlAttr(item.text)}</span></div>`)
      .join('');
  } else if (s.kind === 'accent') {
    const line = `${n('thickness_px')}px solid ${c('color_hex')}`;
    const shapes: Record<string, string> = {
      circle: `aspect-ratio:1;border:${line};border-radius:50%;`,
      highlight: `height:1.1em;background:${c('color_hex')};opacity:.35;`,
      bracket: `height:1.2em;border-left:${line};border-right:${line};`,
      line: `border-top:${line};`,
    };
    look = `width:${n('length_percent')}%;font-size:32px;${shapes[String(s.shape)] ?? shapes.line}`;
    html = '';
  } else if (s.kind === 'depth_text') {
    const layers = Math.min(DEPTH_LAYERS[comp.text_audio?.creative?.cost_profile ?? 'balanced'] ?? 4, Math.ceil(n('depth_px')));
    const extrusion = Array.from({ length: layers }, (_, i) => `${i + 1}px ${i + 1}px 0 ${c('extrusion_color_hex')}`).join(',');
    anchor = `translate(-50%,-50%) perspective(${Math.max(1, n('perspective_px'))}px) rotateX(${n('rotation_x_deg')}deg) rotateY(${n('rotation_y_deg')}deg)`;
    look = `font-size:${n('font_size_px')}px;font-weight:800;color:${c('color_hex')};${extrusion ? `text-shadow:${extrusion};` : ''}`;
    html = t('text');
  }
  const alpha = a.opacity * (a.reveal ?? 1);
  return {
    key: `motion:${element.element_id}`,
    clipId: null,
    kind: 'motion',
    className: 'stage-motion-element',
    style: `position:absolute;box-sizing:border-box;pointer-events:none;font-family:${STAGE_FONT};z-index:${comp.tracks.length + 3};${place}${look}transform:${anchor} translate(${a.x.toFixed(3)}px,${a.y.toFixed(3)}px) scale(${a.sx.toFixed(4)},${a.sy.toFixed(4)}) rotate(${a.rot.toFixed(3)}deg);${alpha < 1 ? `opacity:${alpha.toFixed(4)};` : ''}`,
    html,
  };
}
