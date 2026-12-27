import type { MotionShapePreset } from '../../../lib/motionWorkspace.svelte';
import type { RigNumber, TextClipBoxStyle, VectorRigElement, VectorRigSpec } from '../../../lib/types';

export interface Vec2 {
  x: number;
  y: number;
}

export interface EditableNode {
  x: number;
  y: number;
  inHandle: Vec2 | null;
  outHandle: Vec2 | null;
}

export interface EditableVectorPath {
  nodes: EditableNode[];
  closed: boolean;
  viewBox: [number, number, number, number];
}

function r2(n: number): number {
  return Math.round(n * 100) / 100;
}

function rigConst(n: RigNumber | undefined, fallback: number): number {
  return typeof n === 'number' && Number.isFinite(n) ? n : fallback;
}

export function parseEditableSvgPath(
  d: string,
  viewBox?: [number, number, number, number] | null,
): EditableVectorPath {
  const vb: [number, number, number, number] =
    Array.isArray(viewBox) && viewBox.length === 4 && viewBox[2] > 0 && viewBox[3] > 0
      ? [viewBox[0], viewBox[1], viewBox[2], viewBox[3]]
      : [0, 0, 100, 100];

  const tokens = d.match(/[a-zA-Z]|[-+]?(?:\d*\.\d+|\d+)(?:[eE][-+]?\d+)?/g) ?? [];
  const nodes: EditableNode[] = [];
  let closed = false;
  let i = 0;
  let cmd = '';
  let cx = 0;
  let cy = 0;
  let lastCmd = '';
  let lastCubicCp: Vec2 | null = null;
  let lastQuadCp: Vec2 | null = null;

  const nextNum = (): number => {
    const v = Number(tokens[i++]);
    return Number.isFinite(v) ? v : 0;
  };

  while (i < tokens.length) {
    if (/^[a-zA-Z]$/.test(tokens[i])) {
      cmd = tokens[i++];
      if (cmd === 'Z' || cmd === 'z') {
        closed = true;
        lastCmd = 'Z';
        lastCubicCp = null;
        lastQuadCp = null;
        continue;
      }
    }
    const isRel = cmd === cmd.toLowerCase();
    const upper = cmd.toUpperCase();
    if (upper === 'M' || upper === 'L') {
      const nx = nextNum() + (isRel ? cx : 0);
      const ny = nextNum() + (isRel ? cy : 0);
      cx = nx;
      cy = ny;
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: null, outHandle: null });
      lastCubicCp = null;
      lastQuadCp = null;
      lastCmd = upper;
      if (upper === 'M') cmd = isRel ? 'l' : 'L';
    } else if (upper === 'H') {
      cx = nextNum() + (isRel ? cx : 0);
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: null, outHandle: null });
      lastCubicCp = null;
      lastQuadCp = null;
      lastCmd = 'H';
    } else if (upper === 'V') {
      cy = nextNum() + (isRel ? cy : 0);
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: null, outHandle: null });
      lastCubicCp = null;
      lastQuadCp = null;
      lastCmd = 'V';
    } else if (upper === 'C') {
      const c1x = nextNum() + (isRel ? cx : 0);
      const c1y = nextNum() + (isRel ? cy : 0);
      const c2x = nextNum() + (isRel ? cx : 0);
      const c2y = nextNum() + (isRel ? cy : 0);
      const nx = nextNum() + (isRel ? cx : 0);
      const ny = nextNum() + (isRel ? cy : 0);
      if (nodes.length > 0) {
        nodes[nodes.length - 1].outHandle = { x: r2(c1x), y: r2(c1y) };
      }
      cx = nx;
      cy = ny;
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: { x: r2(c2x), y: r2(c2y) }, outHandle: null });
      lastCubicCp = { x: c2x, y: c2y };
      lastQuadCp = null;
      lastCmd = 'C';
    } else if (upper === 'S') {
      const c1x = (lastCmd === 'C' || lastCmd === 'S') && lastCubicCp ? 2 * cx - lastCubicCp.x : cx;
      const c1y = (lastCmd === 'C' || lastCmd === 'S') && lastCubicCp ? 2 * cy - lastCubicCp.y : cy;
      const c2x = nextNum() + (isRel ? cx : 0);
      const c2y = nextNum() + (isRel ? cy : 0);
      const nx = nextNum() + (isRel ? cx : 0);
      const ny = nextNum() + (isRel ? cy : 0);
      if (nodes.length > 0) {
        nodes[nodes.length - 1].outHandle = { x: r2(c1x), y: r2(c1y) };
      }
      cx = nx;
      cy = ny;
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: { x: r2(c2x), y: r2(c2y) }, outHandle: null });
      lastCubicCp = { x: c2x, y: c2y };
      lastQuadCp = null;
      lastCmd = 'S';
    } else if (upper === 'Q') {
      const qx = nextNum() + (isRel ? cx : 0);
      const qy = nextNum() + (isRel ? cy : 0);
      const nx = nextNum() + (isRel ? cx : 0);
      const ny = nextNum() + (isRel ? cy : 0);
      const c1x = cx + (2 / 3) * (qx - cx);
      const c1y = cy + (2 / 3) * (qy - cy);
      const c2x = nx + (2 / 3) * (qx - nx);
      const c2y = ny + (2 / 3) * (qy - ny);
      if (nodes.length > 0) {
        nodes[nodes.length - 1].outHandle = { x: r2(c1x), y: r2(c1y) };
      }
      cx = nx;
      cy = ny;
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: { x: r2(c2x), y: r2(c2y) }, outHandle: null });
      lastQuadCp = { x: qx, y: qy };
      lastCubicCp = null;
      lastCmd = 'Q';
    } else if (upper === 'T') {
      const qx: number = (lastCmd === 'Q' || lastCmd === 'T') && lastQuadCp ? 2 * cx - lastQuadCp.x : cx;
      const qy: number = (lastCmd === 'Q' || lastCmd === 'T') && lastQuadCp ? 2 * cy - lastQuadCp.y : cy;
      const nx = nextNum() + (isRel ? cx : 0);
      const ny = nextNum() + (isRel ? cy : 0);
      const c1x = cx + (2 / 3) * (qx - cx);
      const c1y = cy + (2 / 3) * (qy - cy);
      const c2x = nx + (2 / 3) * (qx - nx);
      const c2y = ny + (2 / 3) * (qy - ny);
      if (nodes.length > 0) {
        nodes[nodes.length - 1].outHandle = { x: r2(c1x), y: r2(c1y) };
      }
      cx = nx;
      cy = ny;
      nodes.push({ x: r2(cx), y: r2(cy), inHandle: { x: r2(c2x), y: r2(c2y) }, outHandle: null });
      lastQuadCp = { x: qx, y: qy };
      lastCubicCp = null;
      lastCmd = 'T';
    } else {
      i += 1;
    }
  }

  return { nodes, closed, viewBox: vb };
}

export function serializeEditableSvgPath(path: EditableVectorPath): string {
  const { nodes, closed } = path;
  if (nodes.length === 0) return '';
  const parts: string[] = [`M ${r2(nodes[0].x)} ${r2(nodes[0].y)}`];
  for (let i = 1; i < nodes.length; i += 1) {
    const prev = nodes[i - 1];
    const curr = nodes[i];
    if (prev.outHandle || curr.inHandle) {
      const c1 = prev.outHandle ?? { x: prev.x, y: prev.y };
      const c2 = curr.inHandle ?? { x: curr.x, y: curr.y };
      parts.push(`C ${r2(c1.x)} ${r2(c1.y)} ${r2(c2.x)} ${r2(c2.y)} ${r2(curr.x)} ${r2(curr.y)}`);
    } else {
      parts.push(`L ${r2(curr.x)} ${r2(curr.y)}`);
    }
  }
  if (closed && nodes.length >= 2) {
    const last = nodes[nodes.length - 1];
    const first = nodes[0];
    if (last.outHandle || first.inHandle) {
      const c1 = last.outHandle ?? { x: last.x, y: last.y };
      const c2 = first.inHandle ?? { x: first.x, y: first.y };
      parts.push(`C ${r2(c1.x)} ${r2(c1.y)} ${r2(c2.x)} ${r2(c2.y)} ${r2(first.x)} ${r2(first.y)}`);
    }
    parts.push('Z');
  }
  return parts.join(' ');
}

export function convertElementToEditablePath(el: VectorRigElement): VectorRigElement {
  if (el.kind === 'path') return el;
  if (el.kind === 'rect') {
    const x = rigConst(el.x, 0);
    const y = rigConst(el.y, 0);
    const w = rigConst(el.w, 100);
    const h = rigConst(el.h, 100);
    const rx = Math.max(0, Math.min(el.rx ?? 0, w / 2, h / 2));
    let d: string;
    if (rx > 0.01) {
      const k = rx * 0.55228475;
      d = [
        `M ${r2(x + rx)} ${r2(y)}`,
        `L ${r2(x + w - rx)} ${r2(y)}`,
        `C ${r2(x + w - rx + k)} ${r2(y)} ${r2(x + w)} ${r2(y + rx - k)} ${r2(x + w)} ${r2(y + rx)}`,
        `L ${r2(x + w)} ${r2(y + h - rx)}`,
        `C ${r2(x + w)} ${r2(y + h - rx + k)} ${r2(x + w - rx + k)} ${r2(y + h)} ${r2(x + w - rx)} ${r2(y + h)}`,
        `L ${r2(x + rx)} ${r2(y + h)}`,
        `C ${r2(x + rx - k)} ${r2(y + h)} ${r2(x)} ${r2(y + h - rx + k)} ${r2(x)} ${r2(y + h - rx)}`,
        `L ${r2(x)} ${r2(y + rx)}`,
        `C ${r2(x)} ${r2(y + rx - k)} ${r2(x + rx - k)} ${r2(y)} ${r2(x + rx)} ${r2(y)}`,
        'Z',
      ].join(' ');
    } else {
      d = `M ${r2(x)} ${r2(y)} L ${r2(x + w)} ${r2(y)} L ${r2(x + w)} ${r2(y + h)} L ${r2(x)} ${r2(y + h)} Z`;
    }
    return {
      kind: 'path',
      d,
      view_box: [0, 0, 100, 100],
      fill: el.fill ?? null,
      stroke: el.stroke ?? null,
      stroke_width: el.stroke_width ?? 2,
      line_cap: 'round',
      trim_start: 0,
      trim_end: 1,
      alpha: el.alpha ?? 1,
    };
  }
  if (el.kind === 'circle') {
    const cx = rigConst(el.cx, 50);
    const cy = rigConst(el.cy, 50);
    const r = rigConst(el.r, 40);
    const k = r * 0.55228475;
    const d = [
      `M ${r2(cx)} ${r2(cy - r)}`,
      `C ${r2(cx + k)} ${r2(cy - r)} ${r2(cx + r)} ${r2(cy - k)} ${r2(cx + r)} ${r2(cy)}`,
      `C ${r2(cx + r)} ${r2(cy + k)} ${r2(cx + k)} ${r2(cy + r)} ${r2(cx)} ${r2(cy + r)}`,
      `C ${r2(cx - k)} ${r2(cy + r)} ${r2(cx - r)} ${r2(cy + k)} ${r2(cx - r)} ${r2(cy)}`,
      `C ${r2(cx - r)} ${r2(cy - k)} ${r2(cx - k)} ${r2(cy - r)} ${r2(cx)} ${r2(cy - r)}`,
      'Z',
    ].join(' ');
    return {
      kind: 'path',
      d,
      view_box: [0, 0, 100, 100],
      fill: el.fill ?? null,
      stroke: el.stroke ?? null,
      stroke_width: el.stroke_width ?? 2,
      line_cap: 'round',
      trim_start: 0,
      trim_end: 1,
      alpha: el.alpha ?? 1,
    };
  }
  if (el.kind === 'line') {
    const x1 = rigConst(el.x1, 0);
    const y1 = rigConst(el.y1, 50);
    const x2 = rigConst(el.x2, 100);
    const y2 = rigConst(el.y2, 50);
    return {
      kind: 'path',
      d: `M ${r2(x1)} ${r2(y1)} L ${r2(x2)} ${r2(y2)}`,
      view_box: [0, 0, 100, 100],
      fill: 'none',
      stroke: el.stroke ?? 'accent',
      stroke_width: el.stroke_width ?? 2,
      line_cap: 'round',
      trim_start: 0,
      trim_end: 1,
      alpha: el.alpha ?? 1,
    };
  }
  return el;
}

function perpDist(p: Vec2, a: Vec2, b: Vec2): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const lenSq = dx * dx + dy * dy;
  if (lenSq < 1e-6) return Math.hypot(p.x - a.x, p.y - a.y);
  const t = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / lenSq));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

function rdpIndices(pts: EditableNode[], start: number, end: number, eps: number, keep: Set<number>): void {
  if (end <= start + 1) return;
  let maxD = 0;
  let maxIdx = -1;
  for (let i = start + 1; i < end; i += 1) {
    const d = perpDist(pts[i], pts[start], pts[end]);
    if (d > maxD) {
      maxD = d;
      maxIdx = i;
    }
  }
  if (maxD > eps && maxIdx !== -1) {
    keep.add(maxIdx);
    rdpIndices(pts, start, maxIdx, eps, keep);
    rdpIndices(pts, maxIdx, end, eps, keep);
  }
}

export function simplifyEditablePathRdp(path: EditableVectorPath, epsilon = 1.6): EditableVectorPath {
  if (path.nodes.length <= 3) return path;
  const keep = new Set<number>([0, path.nodes.length - 1]);
  rdpIndices(path.nodes, 0, path.nodes.length - 1, epsilon, keep);
  const nextNodes = path.nodes.filter((_, idx) => keep.has(idx));
  return { ...path, nodes: nextNodes };
}

export function buildNormalizedPathClipFromCanvasPoints(
  nodes: EditableNode[],
  closed: boolean,
  strokeColor: string,
  fillColor: string | null,
  strokeWidth: number,
): {
  xPercent: number;
  yPercent: number;
  widthPercent: number;
  heightPercent: number;
  vectorRig: VectorRigSpec;
} {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const n of nodes) {
    minX = Math.min(minX, n.x);
    minY = Math.min(minY, n.y);
    maxX = Math.max(maxX, n.x);
    maxY = Math.max(maxY, n.y);
    if (n.inHandle) {
      minX = Math.min(minX, n.inHandle.x);
      minY = Math.min(minY, n.inHandle.y);
      maxX = Math.max(maxX, n.inHandle.x);
      maxY = Math.max(maxY, n.inHandle.y);
    }
    if (n.outHandle) {
      minX = Math.min(minX, n.outHandle.x);
      minY = Math.min(minY, n.outHandle.y);
      maxX = Math.max(maxX, n.outHandle.x);
      maxY = Math.max(maxY, n.outHandle.y);
    }
  }
  const w = Math.max(6, maxX - minX);
  const h = Math.max(6, maxY - minY);
  const xPercent = r2(minX + (maxX - minX) * 0.5);
  const yPercent = r2(minY + (maxY - minY) * 0.5);
  const normNodes: EditableNode[] = nodes.map((n) => ({
    x: r2(((n.x - minX) / w) * 100),
    y: r2(((n.y - minY) / h) * 100),
    inHandle: n.inHandle ? { x: r2(((n.inHandle.x - minX) / w) * 100), y: r2(((n.inHandle.y - minY) / h) * 100) } : null,
    outHandle: n.outHandle ? { x: r2(((n.outHandle.x - minX) / w) * 100), y: r2(((n.outHandle.y - minY) / h) * 100) } : null,
  }));
  const d = serializeEditableSvgPath({ nodes: normNodes, closed, viewBox: [0, 0, 100, 100] });
  return {
    xPercent,
    yPercent,
    widthPercent: r2(w),
    heightPercent: r2(h),
    vectorRig: {
      version: 1,
      elements: [
        {
          kind: 'path',
          d,
          view_box: [0, 0, 100, 100],
          fill: fillColor ?? 'none',
          stroke: strokeColor,
          stroke_width: strokeWidth,
          line_cap: 'round',
          trim_start: 0,
          trim_end: 1,
          alpha: 1,
        },
      ],
    },
  };
}

export function buildDragShapeSpec(
  preset: MotionShapePreset,
  start: Vec2,
  end: Vec2,
  opts: {
    shiftKey: boolean;
    altKey: boolean;
    aspectRatio: number;
    colorHex: string;
    strokeColor: string;
    strokeWidth: number;
  },
): {
  xPercent: number;
  yPercent: number;
  widthPercent: number;
  heightPercent: number;
  label: string;
  boxStyle: TextClipBoxStyle;
} {
  let dx = end.x - start.x;
  let dy = end.y - start.y;
  if (opts.shiftKey) {
    const ar = Math.max(0.2, opts.aspectRatio || 1);
    const sizeNorm = Math.max(Math.abs(dx) * ar, Math.abs(dy));
    dx = (dx >= 0 ? 1 : -1) * (sizeNorm / ar);
    dy = (dy >= 0 ? 1 : -1) * sizeNorm;
  }
  const left = opts.altKey ? start.x - Math.abs(dx) : Math.min(start.x, start.x + dx);
  const top = opts.altKey ? start.y - Math.abs(dy) : Math.min(start.y, start.y + dy);
  const w = Math.max(4, opts.altKey ? Math.abs(dx) * 2 : Math.abs(dx));
  const h = Math.max(4, opts.altKey ? Math.abs(dy) * 2 : Math.abs(dy));
  const xPercent = r2(left + w * 0.5);
  const yPercent = r2(top + h * 0.5);

  const lineX1 = dx >= 0 ? 4 : 96;
  const lineY1 = dy >= 0 ? 4 : 96;
  const lineX2 = dx >= 0 ? 96 : 4;
  const lineY2 = dy >= 0 ? 96 : 4;

  let elements: VectorRigElement[];
  let label = 'Forme';
  if (preset === 'circle') {
    label = 'Cercle';
    elements = [
      { kind: 'circle', cx: 50, cy: 50, r: 46, fill: opts.colorHex, stroke: opts.strokeColor, stroke_width: opts.strokeWidth },
    ];
  } else if (preset === 'line') {
    label = 'Ligne';
    elements = [
      { kind: 'line', x1: lineX1, y1: lineY1, x2: lineX2, y2: lineY2, stroke: opts.colorHex, stroke_width: Math.max(2, opts.strokeWidth) },
    ];
  } else if (preset === 'arrow') {
    label = 'Flèche';
    elements = [
      { kind: 'line', x1: 6, y1: 50, x2: 88, y2: 50, stroke: opts.colorHex, stroke_width: Math.max(3, opts.strokeWidth) },
      { kind: 'path', d: 'M 70 24 L 94 50 L 70 76', view_box: [0, 0, 100, 100], fill: 'none', stroke: opts.colorHex, stroke_width: Math.max(3, opts.strokeWidth), line_cap: 'round' },
    ];
  } else if (preset === 'viewfinder') {
    label = 'Viseur';
    elements = [
      { kind: 'path', d: 'M 6 24 L 6 6 L 24 6 M 76 6 L 94 6 L 94 24 M 94 76 L 94 94 L 76 94 M 24 94 L 6 94 L 6 76', view_box: [0, 0, 100, 100], fill: 'none', stroke: opts.colorHex, stroke_width: Math.max(3, opts.strokeWidth), line_cap: 'round' },
    ];
  } else if (preset === 'path_wave') {
    label = 'Onde';
    elements = [
      { kind: 'path', d: 'M 6 65 Q 28 15 50 50 T 94 35', view_box: [0, 0, 100, 100], fill: 'none', stroke: opts.colorHex, stroke_width: Math.max(3, opts.strokeWidth), line_cap: 'round' },
    ];
  } else {
    label = preset === 'rounded_rect' ? 'Rectangle arrondi' : 'Rectangle';
    elements = [
      {
        kind: 'rect',
        x: 2,
        y: 2,
        w: 96,
        h: 96,
        rx: preset === 'rounded_rect' ? 12 : 0,
        fill: opts.colorHex,
        stroke: opts.strokeColor,
        stroke_width: opts.strokeWidth,
      },
    ];
  }

  return {
    xPercent,
    yPercent,
    widthPercent: r2(w),
    heightPercent: r2(h),
    label,
    boxStyle: {
      width_percent: r2(w),
      height_percent: r2(h),
      vector_rig: { version: 1, elements },
    },
  };
}
