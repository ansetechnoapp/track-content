import type {
  Composition,
  CompositionClipMask,
  RigNumber,
  TextClipBoxStyle,
  VectorRigElement,
  VectorRigSpec,
} from '../../../lib/types';

export interface EffectiveClipTransform {
  posX: number;
  posY: number;
  scaleX: number;
  scaleY: number;
  rotationDeg: number;
  opacity: number;
}

function clamp01(v: number): number {
  if (!Number.isFinite(v)) return 0;
  return Math.max(0, Math.min(1, v));
}

function finiteOr(v: number | undefined, fallback: number): number {
  return typeof v === 'number' && Number.isFinite(v) ? v : fallback;
}

function escapeXmlAttr(value: string): string {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;');
}

function applyRigEasing(t: number, easing: 'linear' | 'ease_out' | 'snappy' | 'spring' = 'linear'): number {
  const x = clamp01(t);
  switch (easing) {
    case 'ease_out':
      return 1 - Math.pow(1 - x, 3);
    case 'snappy':
      return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
    case 'spring': {
      const c4 = (2 * Math.PI) / 3;
      return x === 0 ? 0 : x === 1 ? 1 : Math.pow(2, -10 * x) * Math.sin((x * 10 - 0.75) * c4) + 1;
    }
    case 'linear':
    default:
      return x;
  }
}

export function evaluateRigNumber(
  num: RigNumber | undefined,
  progress: number,
  intro: number,
  fallback = 0
): number {
  if (num === undefined || num === null) return fallback;
  if (typeof num === 'number') return finiteOr(num, fallback);
  if ('from' in num && 'to' in num) {
    const phase = num.phase ?? 'progress';
    const rawT =
      phase === 'intro'
        ? intro
        : phase === 'outro'
          ? clamp01((progress - 0.75) / 0.25)
          : progress;
    const eased = applyRigEasing(rawT, num.easing ?? 'linear');
    return finiteOr(num.from, 0) + (finiteOr(num.to, 0) - finiteOr(num.from, 0)) * eased;
  }
  if ('base' in num && 'amp' in num) {
    const freq = finiteOr(num.freq, 1);
    const offset = finiteOr(num.phase_offset, 0);
    return finiteOr(num.base, 0) + finiteOr(num.amp, 0) * Math.sin((progress * freq + offset) * Math.PI * 2);
  }
  return fallback;
}

export function resolveRigColor(token: string | null | undefined, accentHex: string): string {
  if (!token) return 'none';
  const t = token.trim();
  if (!t || t === 'none' || t === 'transparent') return 'none';
  switch (t) {
    case 'accent':
      return /^#[0-9a-fA-F]{3,8}$/.test(accentHex) ? accentHex : '#22b8cf';
    case 'surface':
      return 'rgba(18, 22, 30, 0.86)';
    case 'border':
      return 'rgba(255, 255, 255, 0.22)';
    case 'text':
      return '#f8fafc';
    case 'secondary':
      return 'rgba(148, 163, 184, 0.85)';
    default:
      return /^#[0-9a-fA-F]{3,8}$/.test(t) || /^rgba?\(/.test(t) ? t : '#22b8cf';
  }
}

function renderElement(el: VectorRigElement, accentHex: string, progress: number, intro: number): string {
  switch (el.kind) {
    case 'rect': {
      const op = clamp01(evaluateRigNumber(el.alpha, progress, intro, 1));
      const opAttr = op < 0.999 ? ` opacity="${op.toFixed(3)}"` : '';
      const x = evaluateRigNumber(el.x, progress, intro, 0);
      const y = evaluateRigNumber(el.y, progress, intro, 0);
      const w = Math.max(0, evaluateRigNumber(el.w, progress, intro, 100));
      const h = Math.max(0, evaluateRigNumber(el.h, progress, intro, 100));
      const rx = Math.max(0, finiteOr(el.rx, 0));
      const fill = escapeXmlAttr(resolveRigColor(el.fill, accentHex));
      const stroke = escapeXmlAttr(resolveRigColor(el.stroke, accentHex));
      const sw = Math.max(0, finiteOr(el.stroke_width, 1.5));
      return `<rect x="${x.toFixed(2)}" y="${y.toFixed(2)}" width="${w.toFixed(2)}" height="${h.toFixed(2)}" rx="${rx.toFixed(2)}" fill="${fill}" stroke="${stroke}" stroke-width="${sw.toFixed(2)}"${opAttr}/>`;
    }
    case 'circle': {
      const op = clamp01(evaluateRigNumber(el.alpha, progress, intro, 1));
      const opAttr = op < 0.999 ? ` opacity="${op.toFixed(3)}"` : '';
      const cx = evaluateRigNumber(el.cx, progress, intro, 50);
      const cy = evaluateRigNumber(el.cy, progress, intro, 50);
      const r = Math.max(0, evaluateRigNumber(el.r, progress, intro, 40));
      const fill = escapeXmlAttr(resolveRigColor(el.fill, accentHex));
      const stroke = escapeXmlAttr(resolveRigColor(el.stroke, accentHex));
      const sw = Math.max(0, finiteOr(el.stroke_width, 1.5));
      return `<circle cx="${cx.toFixed(2)}" cy="${cy.toFixed(2)}" r="${r.toFixed(2)}" fill="${fill}" stroke="${stroke}" stroke-width="${sw.toFixed(2)}"${opAttr}/>`;
    }
    case 'line': {
      const op = clamp01(evaluateRigNumber(el.alpha, progress, intro, 1));
      const opAttr = op < 0.999 ? ` opacity="${op.toFixed(3)}"` : '';
      const x1 = evaluateRigNumber(el.x1, progress, intro, 0);
      const y1 = evaluateRigNumber(el.y1, progress, intro, 50);
      const x2 = evaluateRigNumber(el.x2, progress, intro, 100);
      const y2 = evaluateRigNumber(el.y2, progress, intro, 50);
      const stroke = escapeXmlAttr(resolveRigColor(el.stroke ?? 'accent', accentHex));
      const sw = Math.max(0.5, finiteOr(el.stroke_width, 2));
      return `<line x1="${x1.toFixed(2)}" y1="${y1.toFixed(2)}" x2="${x2.toFixed(2)}" y2="${y2.toFixed(2)}" stroke="${stroke}" stroke-width="${sw.toFixed(2)}" stroke-linecap="round"${opAttr}/>`;
    }
    case 'grid': {
      const x = finiteOr(el.x, 0);
      const y = finiteOr(el.y, 0);
      const w = Math.max(1, finiteOr(el.w, 100));
      const h = Math.max(1, finiteOr(el.h, 100));
      const cols = Math.max(1, Math.min(24, Math.round(el.cols || 4)));
      const rows = Math.max(1, Math.min(24, Math.round(el.rows || 4)));
      const gap = Math.max(0, finiteOr(el.gap, 2));
      const rx = Math.max(0, finiteOr(el.rx, 1.5));
      const fill = escapeXmlAttr(resolveRigColor(el.fill ?? 'border', accentHex));
      const cellW = Math.max(1, (w - gap * (cols - 1)) / cols);
      const cellH = Math.max(1, (h - gap * (rows - 1)) / rows);
      const cells: string[] = [];
      for (let r = 0; r < rows; r += 1) {
        for (let c = 0; c < cols; c += 1) {
          const cx = x + c * (cellW + gap);
          const cy = y + r * (cellH + gap);
          cells.push(`<rect x="${cx.toFixed(2)}" y="${cy.toFixed(2)}" width="${cellW.toFixed(2)}" height="${cellH.toFixed(2)}" rx="${rx.toFixed(2)}"/>`);
        }
      }
      return `<g fill="${fill}">${cells.join('')}</g>`;
    }
    case 'bars': {
      const x = finiteOr(el.x, 10);
      const y = finiteOr(el.y, 15);
      const w = Math.max(1, finiteOr(el.w, 80));
      const h = Math.max(1, finiteOr(el.h, 70));
      const count = Math.max(1, Math.min(32, Math.round(el.count || 5)));
      const gap = Math.max(0, finiteOr(el.gap, 3));
      const rx = Math.max(0, finiteOr(el.rx, 1.5));
      const fill = escapeXmlAttr(resolveRigColor(el.fill ?? 'accent', accentHex));
      const barW = Math.max(1, (w - gap * (count - 1)) / count);
      const rects: string[] = [];
      for (let i = 0; i < count; i += 1) {
        const val = Array.isArray(el.values) && typeof el.values[i] === 'number'
          ? clamp01(el.values[i])
          : 0.35 + 0.65 * Math.abs(Math.sin(progress * Math.PI * 2 + i * 0.85));
        const bh = h * val;
        const bx = x + i * (barW + gap);
        const by = y + (h - bh);
        rects.push(`<rect x="${bx.toFixed(2)}" y="${by.toFixed(2)}" width="${barW.toFixed(2)}" height="${bh.toFixed(2)}" rx="${rx.toFixed(2)}"/>`);
      }
      return `<g fill="${fill}">${rects.join('')}</g>`;
    }
    case 'nodes': {
      const x = finiteOr(el.x, 10);
      const y = finiteOr(el.y, 50);
      const w = Math.max(1, finiteOr(el.w, 80));
      const count = Math.max(2, Math.min(16, Math.round(el.count || 4)));
      const r = Math.max(1.5, finiteOr(el.node_rx, 4));
      const fill = escapeXmlAttr(resolveRigColor(el.fill ?? 'surface', accentHex));
      const stroke = escapeXmlAttr(resolveRigColor(el.stroke ?? 'text', accentHex));
      const segs: string[] = [
        `<line x1="${x.toFixed(2)}" y1="${y.toFixed(2)}" x2="${(x + w).toFixed(2)}" y2="${y.toFixed(2)}" stroke="${stroke}" stroke-width="1.5"/>`,
      ];
      for (let i = 0; i < count; i += 1) {
        const cx = x + (w * i) / (count - 1);
        segs.push(`<circle cx="${cx.toFixed(2)}" cy="${y.toFixed(2)}" r="${r.toFixed(2)}" fill="${fill}" stroke="${stroke}" stroke-width="1.5"/>`);
      }
      return `<g>${segs.join('')}</g>`;
    }
    case 'viewfinder': {
      const x = 6;
      const y = 6;
      const w = 88;
      const h = 88;
      const c = Math.max(2, finiteOr(el.corner_size, 14));
      const stroke = escapeXmlAttr(resolveRigColor(el.stroke ?? 'accent', accentHex));
      const sw = Math.max(0.5, finiteOr(el.stroke_width, 2));
      const d = [
        `M ${x} ${y + c} L ${x} ${y} L ${x + c} ${y}`,
        `M ${x + w - c} ${y} L ${x + w} ${y} L ${x + w} ${y + c}`,
        `M ${x} ${y + h - c} L ${x} ${y + h} L ${x + c} ${y + h}`,
        `M ${x + w - c} ${y + h} L ${x + w} ${y + h} L ${x + w} ${y + h - c}`,
      ].join(' ');
      const dot = el.rec_dot ? `<circle cx="84" cy="16" r="3" fill="${stroke}"/>` : '';
      return `<g><path d="${d}" fill="none" stroke="${stroke}" stroke-width="${sw.toFixed(2)}" stroke-linecap="round"/>${dot}</g>`;
    }
    case 'split_backdrop': {
      const sx = Math.max(0, Math.min(100, finiteOr(el.split_percent, 50)));
      const lf = escapeXmlAttr(resolveRigColor(el.left_color ?? 'surface', accentHex));
      const rf = escapeXmlAttr(resolveRigColor(el.right_color ?? 'accent', accentHex));
      return `<g><rect x="0" y="0" width="${sx.toFixed(2)}" height="100" fill="${lf}"/><rect x="${sx.toFixed(2)}" y="0" width="${(100 - sx).toFixed(2)}" height="100" fill="${rf}"/></g>`;
    }
    case 'path': {
      const op = clamp01(evaluateRigNumber(el.alpha, progress, intro, 1));
      const opAttr = op < 0.999 ? ` opacity="${op.toFixed(3)}"` : '';
      const d = escapeXmlAttr(el.d ?? '');
      const fill = escapeXmlAttr(resolveRigColor(el.fill, accentHex));
      const stroke = escapeXmlAttr(resolveRigColor(el.stroke ?? 'accent', accentHex));
      const vb = Array.isArray(el.view_box) && el.view_box.length === 4 && el.view_box[2] > 0 && el.view_box[3] > 0 ? el.view_box : null;
      const vbScale = vb ? Math.max(vb[2], vb[3]) / 100 : 1;
      const sw = Math.max(0, finiteOr(el.stroke_width, 2.5)) * vbScale;
      const cap = el.line_cap ?? 'round';
      const ts = clamp01(evaluateRigNumber(el.trim_start, progress, intro, 0));
      const te = clamp01(evaluateRigNumber(el.trim_end, progress, intro, 1));
      const len = Math.max(0, te - ts) * 100;
      const dashAttr =
        ts > 0.001 || te < 0.999
          ? ` pathLength="100" stroke-dasharray="${len.toFixed(2)} 100" stroke-dashoffset="${(-ts * 100).toFixed(2)}"`
          : '';
      const pathMarkup = `<path d="${d}" fill="${fill}" fill-rule="evenodd" stroke="${stroke}" stroke-width="${sw.toFixed(2)}" stroke-linecap="${escapeXmlAttr(cap)}"${dashAttr}${opAttr}/>`;
      if (vb) {
        return `<svg x="0" y="0" width="100" height="100" viewBox="${vb[0]} ${vb[1]} ${vb[2]} ${vb[3]}" preserveAspectRatio="none" overflow="visible">${pathMarkup}</svg>`;
      }
      return pathMarkup;
    }
    default:
      return '';
  }
}

export function renderVectorRigToSvgMarkup(
  rig: VectorRigSpec,
  accentHex: string,
  progress: number,
  intro: number
): string {
  const elements = Array.isArray(rig?.elements) ? rig.elements : [];
  const body = elements.map((el) => renderElement(el, accentHex, progress, intro)).join('');
  return `<svg viewBox="0 0 100 100" preserveAspectRatio="none" class="stage-vector-rig-svg" aria-hidden="true">${body}</svg>`;
}

export function computeClipMaskCssParts(mask: CompositionClipMask | undefined): {
  css: string;
  extraFilter: string | null;
} {
  if (!mask) return { css: '', extraFilter: null };
  const cx = Math.max(0, Math.min(100, finiteOr(mask.x_percent, 50)));
  const cy = Math.max(0, Math.min(100, finiteOr(mask.y_percent, 50)));
  const w = Math.max(1, Math.min(100, finiteOr(mask.width_percent, 80)));
  const h = Math.max(1, Math.min(100, finiteOr(mask.height_percent, 80)));
  const left = Math.max(0, cx - w / 2);
  const right = Math.max(0, 100 - (cx + w / 2));
  const top = Math.max(0, cy - h / 2);
  const bottom = Math.max(0, 100 - (cy + h / 2));
  const feather = Math.max(0, finiteOr(mask.feather_px, 0));

  let css = '';
  if (mask.shape === 'ellipse') {
    if (mask.invert) {
      const rx = (w / 2).toFixed(2);
      const ry = (h / 2).toFixed(2);
      css = `-webkit-mask-image: radial-gradient(ellipse ${rx}% ${ry}% at ${cx.toFixed(2)}% ${cy.toFixed(2)}%, transparent 98%, #000 100%); mask-image: radial-gradient(ellipse ${rx}% ${ry}% at ${cx.toFixed(2)}% ${cy.toFixed(2)}%, transparent 98%, #000 100%);`;
    } else {
      css = `clip-path: ellipse(${(w / 2).toFixed(2)}% ${(h / 2).toFixed(2)}% at ${cx.toFixed(2)}% ${cy.toFixed(2)}%);`;
    }
  } else {
    const radius = mask.shape === 'rounded_rect' ? Math.max(0, finiteOr(mask.corner_radius_px, 12)) : 0;
    if (mask.invert) {
      const l = left.toFixed(2);
      const r = (100 - right).toFixed(2);
      const t = top.toFixed(2);
      const b = (100 - bottom).toFixed(2);
      css = `clip-path: polygon(evenodd, 0% 0%, 100% 0%, 100% 100%, 0% 100%, 0% 0%, ${l}% ${t}%, ${r}% ${t}%, ${r}% ${b}%, ${l}% ${b}%, ${l}% ${t}%);`;
    } else {
      css = `clip-path: inset(${top.toFixed(2)}% ${right.toFixed(2)}% ${bottom.toFixed(2)}% ${left.toFixed(2)}% round ${radius.toFixed(1)}px);`;
    }
  }

  return {
    css,
    extraFilter: feather > 0 ? `blur(${(feather * 0.25).toFixed(1)}px)` : null,
  };
}

export function computeClipMaskCss(mask: CompositionClipMask | undefined): string {
  return computeClipMaskCssParts(mask).css;
}

export function evaluateEffectiveClipTransform(
  comp: Composition | null,
  clipId: string,
  localUs: number,
  playheadUs: number,
  evaluateProp: (id: string, prop: string, t: number) => number
): EffectiveClipTransform {
  let posX = evaluateProp(clipId, 'PositionX', localUs);
  let posY = evaluateProp(clipId, 'PositionY', localUs);
  let scaleX = evaluateProp(clipId, 'ScaleX', localUs);
  let scaleY = evaluateProp(clipId, 'ScaleY', localUs);
  let rotationDeg = evaluateProp(clipId, 'RotationDegrees', localUs);
  let opacity = evaluateProp(clipId, 'Opacity', localUs);

  const groups = comp?.transform_groups ?? [];
  const group = groups.find((g) => Array.isArray(g.member_clip_ids) && g.member_clip_ids.includes(clipId));
  if (group && comp) {
    const allStarts: number[] = [];
    for (const mid of group.member_clip_ids) {
      const found =
        comp.video_clips.find((c) => c.clip_id === mid) ??
        comp.image_clips.find((c) => c.clip_id === mid) ??
        comp.text_clips.find((c) => c.clip_id === mid) ??
        comp.graphic_clips.find((c) => c.clip_id === mid) ??
        comp.quiz_clips.find((c) => c.clip_id === mid);
      if (found) allStarts.push(found.start_us);
    }
    const groupStartUs = allStarts.length > 0 ? Math.min(...allStarts) : 0;
    const groupLocalUs = Math.max(0, playheadUs - groupStartUs);
    posX += evaluateProp(group.group_id, 'PositionX', groupLocalUs);
    posY += evaluateProp(group.group_id, 'PositionY', groupLocalUs);
    scaleX *= evaluateProp(group.group_id, 'ScaleX', groupLocalUs);
    scaleY *= evaluateProp(group.group_id, 'ScaleY', groupLocalUs);
    rotationDeg += evaluateProp(group.group_id, 'RotationDegrees', groupLocalUs);
    opacity *= evaluateProp(group.group_id, 'Opacity', groupLocalUs);
  }

  return { posX, posY, scaleX, scaleY, rotationDeg, opacity };
}

export function createDefaultShapeRig(
  preset: 'rect' | 'rounded_rect' | 'circle' | 'line' | 'arrow' | 'viewfinder' | 'path_wave',
  colorHex: string
): { label: string; boxStyle: TextClipBoxStyle } {
  const accent = /^#[0-9a-fA-F]{3,8}$/.test(colorHex) ? colorHex : '#22b8cf';
  switch (preset) {
    case 'rect':
      return {
        label: 'Rectangle vectoriel',
        boxStyle: {
          width_percent: 28,
          height_percent: 24,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'rect', x: 4, y: 4, w: 92, h: 92, rx: 0, fill: accent, stroke: 'text', stroke_width: 2 }],
          },
        },
      };
    case 'rounded_rect':
      return {
        label: 'Carte arrondie',
        boxStyle: {
          width_percent: 30,
          height_percent: 24,
          corner_radius_px: 12,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'rect', x: 4, y: 4, w: 92, h: 92, rx: 14, fill: accent, stroke: 'text', stroke_width: 2 }],
          },
        },
      };
    case 'circle':
      return {
        label: 'Cercle vectoriel',
        boxStyle: {
          width_percent: 22,
          height_percent: 22,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'circle', cx: 50, cy: 50, r: 44, fill: accent, stroke: 'text', stroke_width: 2 }],
          },
        },
      };
    case 'line':
      return {
        label: 'Ligne vectorielle',
        boxStyle: {
          width_percent: 36,
          height_percent: 8,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'line', x1: 4, y1: 50, x2: 96, y2: 50, stroke: accent, stroke_width: 6 }],
          },
        },
      };
    case 'arrow':
      return {
        label: 'Flèche vectorielle',
        boxStyle: {
          width_percent: 34,
          height_percent: 16,
          vector_rig: {
            version: 1,
            elements: [
              { kind: 'line', x1: 6, y1: 50, x2: 88, y2: 50, stroke: accent, stroke_width: 5 },
              { kind: 'path', d: 'M 70 24 L 92 50 L 70 76', fill: 'none', stroke: accent, stroke_width: 5, line_cap: 'round' },
            ],
          },
        },
      };
    case 'viewfinder':
      return {
        label: 'Viseur caméra',
        boxStyle: {
          width_percent: 32,
          height_percent: 32,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'viewfinder', corner_size: 18, stroke: accent, stroke_width: 3, rec_dot: true }],
          },
        },
      };
    case 'path_wave':
      return {
        label: 'Tracé vectoriel',
        boxStyle: {
          width_percent: 38,
          height_percent: 20,
          vector_rig: {
            version: 1,
            elements: [
              {
                kind: 'path',
                d: 'M 6 65 Q 28 15 50 50 T 94 35',
                fill: 'none',
                stroke: accent,
                stroke_width: 4,
                line_cap: 'round',
                trim_start: 0,
                trim_end: { from: 0, to: 1, phase: 'intro', easing: 'ease_out' },
              },
            ],
          },
        },
      };
  }
}
