/** Les 13 motifs vectoriels procéduraux, fonction pure de (progression, entrée). */

type Point = [number, number];

export interface MotionPatternSpec {
  pattern: string;
  text: string;
  accent: string;
  surface: string;
  border: string;
  strokeWidth: number;
}

export const MOTION_PATTERNS: readonly string[] = [
  'paper_grain_backdrop', 'angled_neon_badge', 'terminal_window', 'typewriter_code',
  'odometer_counter', 'bezier_agent_tree', 'node_step_card', 'tilt_3d_card',
  'sphere_card_mosaic', 'neural_network_mesh', 'ember_campfire_glow',
  'singularity_rays_curve', 'chronology_axis_bar',
];

export function isMotionPattern(pattern: string | null | undefined): pattern is string {
  return typeof pattern === 'string' && MOTION_PATTERNS.includes(pattern);
}

export function motionPatternMarkup(spec: MotionPatternSpec, progress: number, intro: number): string {
  const clamp = (value: number) => Math.min(1, Math.max(0, Number(value) || 0));
  const round = (value: number) => Number(value).toFixed(2);
  const accent = spec.accent || "#ffffff";
  const surface = spec.surface || "#0a0c10";
  const border = spec.border || accent;
  const width = Math.max(0.5, Number(spec.strokeWidth) || 1.5);
  const line = (x1: number, y1: number, x2: number, y2: number, alpha?: number) => "<line x1=\"" + round(x1) + "\" y1=\"" + round(y1)
    + "\" x2=\"" + round(x2) + "\" y2=\"" + round(y2) + "\" stroke=\"" + border + "\" stroke-width=\""
    + round(width) + "\" stroke-opacity=\"" + round(clamp(alpha ?? 1)) + "\" vector-effect=\"non-scaling-stroke\"/>";
  const dot = (cx: number, cy: number, r: number, fill: string, alpha?: number) => "<circle cx=\"" + round(cx) + "\" cy=\"" + round(cy)
    + "\" r=\"" + round(r) + "\" fill=\"" + (fill || accent) + "\" fill-opacity=\"" + round(clamp(alpha ?? 1)) + "\"/>";
  const box = (x: number, y: number, w: number, h: number, fill: string, alpha?: number, rx?: number) => "<rect x=\"" + round(x) + "\" y=\"" + round(y)
    + "\" width=\"" + round(w) + "\" height=\"" + round(h) + "\" rx=\"" + round(rx || 0)
    + "\" fill=\"" + (fill || accent) + "\" fill-opacity=\"" + round(clamp(alpha ?? 1)) + "\"/>";
  const poly = (points: Point[], fill: string, fillAlpha: number, strokeColor: string | null, strokeAlpha?: number) => "<polygon points=\""
    + points.map(([x, y]) => round(x) + "," + round(y)).join(" ") + "\" fill=\"" + (fill || "none")
    + "\" fill-opacity=\"" + round(clamp(fillAlpha ?? 1)) + "\"" + (strokeColor
      ? " stroke=\"" + strokeColor + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\""
        + round(clamp(strokeAlpha ?? 1)) + "\" vector-effect=\"non-scaling-stroke\"" : "") + "/>";
  const path = (d: string, strokeColor: string, alpha?: number) => "<path d=\"" + d + "\" fill=\"none\" stroke=\"" + strokeColor
    + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\"" + round(clamp(alpha ?? 1))
    + "\" vector-effect=\"non-scaling-stroke\"/>";
  const noise = (index: number, salt: number) => {
    const angle = (index % 4096) * 12.9898 + (salt % 4096) * 78.233;
    const value = Math.sin(angle) * 43758.5453;
    return value - Math.floor(value);
  };
  const tilt = (-2.2 * Math.PI) / 180;
  const rotate = (x: number, y: number, angle: number): Point => {
    const dx = x - 50, dy = y - 50, cos = Math.cos(angle), sin = Math.sin(angle);
    return [50 + dx * cos - dy * sin, 50 + dx * sin + dy * cos];
  };
  const p = clamp(progress), i = clamp(intro);
  switch (spec.pattern) {
    case "paper_grain_backdrop": {
      let out = box(0, 0, 100, 100, surface, 1);
      for (let row = 0; row < 14; row += 1) {
        for (let column = 0; column < 14; column += 1) {
          const index = row * 14 + column;
          const speckle = noise(index, 7), gate = noise(index, 13);
          if (gate < 0.62) continue;
          out += box((column + speckle) / 14 * 100, (row + gate) / 14 * 100, 0.7, 0.7, "#ffffff", 0.05 + speckle * 0.07);
        }
      }
      for (let ring = 0; ring < 4; ring += 1) {
        out += "<circle cx=\"50\" cy=\"50\" r=\"" + round((65 - ring * 12) * Math.max(0.2, i))
          + "\" fill=\"none\" stroke=\"" + accent + "\" stroke-width=\"" + round(width)
          + "\" stroke-opacity=\"0.05\" vector-effect=\"non-scaling-stroke\"/>";
      }
      return out;
    }
    case "angled_neon_badge": {
      const corners = (inset: number): Point[] => ([[inset, inset], [100 - inset, inset], [100 - inset, 100 - inset], [inset, 100 - inset]] as Point[])
        .map(([x, y]) => rotate(x, y, tilt));
      let out = poly(corners(0), surface, 0.94, border, 1);
      for (let glow = 1; glow <= 2; glow += 1) out += poly(corners(glow * 2), "none", 0, border, 0.45 / glow);
      const tail = rotate(84, 78, tilt), start = rotate(0, 50, tilt);
      return out + line(start[0], start[1], tail[0], tail[1], 0.7 * i);
    }
    case "terminal_window": {
      const header = 9;
      let out = box(0, 0, 100, 100, surface, 1, 1.5) + box(0, 0, 100, header, accent, 0.12);
      for (let dotIndex = 0; dotIndex < 3; dotIndex += 1) {
        out += dot(header * (0.75 + dotIndex * 0.85), header / 2, header * 0.16, accent, 0.45 + dotIndex * 0.2);
      }
      out += "<rect x=\"0\" y=\"0\" width=\"100\" height=\"100\" rx=\"1.5\" fill=\"none\" stroke=\"" + border
        + "\" stroke-width=\"" + round(width * 1.2) + "\" vector-effect=\"non-scaling-stroke\"/>";
      return out + line(1, i * 100, 99, i * 100, 0.18);
    }
    case "typewriter_code": {
      const gutter = 2;
      let out = line(gutter, 0, gutter, 100, 0.35);
      for (let tick = 1; tick < 6; tick += 1) out += line(gutter - 1.5, tick * 100 / 6, gutter + 1.5, tick * 100 / 6, 0.25);
      return out + line(0, 99, i * 100, 99, 0.55);
    }
    case "odometer_counter": {
      const digits = (String(spec.text || "").match(/[0-9]/g) || []).length || 1;
      const cell = 100 / digits;
      let out = "";
      for (let index = 0; index <= digits; index += 1) {
        const rolling = clamp(i * digits - index);
        const half = 50 - 50 * rolling;
        out += line(index * cell, 50 - half, index * cell, 50 + half, 0.28 + 0.25 * rolling);
      }
      return out + line(0, 100, i * 100, 100, 1);
    }
    case "bezier_agent_tree": {
      const master: Point = [50, 8];
      let out = "";
      for (let leaf = 0; leaf < 6; leaf += 1) {
        const share = (leaf + 0.5) / 6;
        const target: Point = [share * 100, 100];
        const control: Point[] = [master, [master[0], master[1] + 45], [target[0], target[1] - 45], target];
        const local = clamp(i * 1.35 - share * 0.3);
        if (local <= 0) continue;
        const cubic = (t: number): Point => {
          const mt = 1 - t;
          const lerp = (a: Point, b: Point): Point => [a[0] * mt + b[0] * t, a[1] * mt + b[1] * t];
          return lerp(lerp(lerp(control[0], control[1]), lerp(control[1], control[2])),
            lerp(lerp(control[1], control[2]), lerp(control[2], control[3])));
        };
        let d = "M " + round(control[0][0]) + " " + round(control[0][1]);
        for (let step = 1; step <= 18; step += 1) {
          const point = cubic((step / 18) * local);
          d += " L " + round(point[0]) + " " + round(point[1]);
        }
        out += path(d, accent, 0.75) + dot(target[0], target[1], 3.5, accent, 0.9 * local);
      }
      return out + dot(50, 8, 5, accent, 1)
        + "<circle cx=\"50\" cy=\"8\" r=\"" + round(5 + 4 * i) + "\" fill=\"none\" stroke=\"" + accent
        + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\"" + round(0.4 * (1 - i))
        + "\" vector-effect=\"non-scaling-stroke\"/>";
    }
    case "node_step_card": {
      return box(0, 0, 100, 100, surface, 0.85)
        + "<rect x=\"0\" y=\"0\" width=\"100\" height=\"16\" fill=\"none\" stroke=\"" + accent
        + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\"0.8\" vector-effect=\"non-scaling-stroke\"/>"
        + box(-16, 42, 12, 12, accent, i)
        + "<rect x=\"0\" y=\"0\" width=\"100\" height=\"100\" fill=\"none\" stroke=\"" + accent
        + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\"0.7\" vector-effect=\"non-scaling-stroke\"/>";
    }
    case "tilt_3d_card": {
      const sway = Math.sin(p * Math.PI * 2) * 0.06;
      const corners: Point[] = [[6 + sway * 100, 0], [100, 10 * (1 - sway)], [94 - sway * 100, 100], [0, 90 * (1 - sway)]];
      let out = poly(corners.map(([x, y]): Point => {
        const [rx, ry] = rotate(x, y, sway * 0.4);
        return [rx + 2, ry + 3];
      }), "#000000", 0.45 * i, null, 1) + poly(corners, accent, 0.08, accent, 0.85);
      for (let row = 1; row < 3; row += 1) {
        const t = row / 3;
        out += line(corners[0][0] + (corners[3][0] - corners[0][0]) * t, corners[0][1] + (corners[3][1] - corners[0][1]) * t,
          corners[1][0] + (corners[2][0] - corners[1][0]) * t, corners[1][1] + (corners[2][1] - corners[1][1]) * t, 0.22);
      }
      return out;
    }
    case "sphere_card_mosaic": {
      const spin = p * Math.PI * 2 * 0.6;
      let out = "<circle cx=\"50\" cy=\"50\" r=\"46\" fill=\"none\" stroke=\"" + accent
        + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\"0.25\" vector-effect=\"non-scaling-stroke\"/>";
      for (let latIndex = 0; latIndex < 5; latIndex += 1) {
        const lat = ((-60 + latIndex * 30) * Math.PI) / 180;
        for (let lonIndex = 0; lonIndex < 12; lonIndex += 1) {
          const lon = (lonIndex * 30 * Math.PI) / 180 + spin;
          const depth = Math.cos(lat) * Math.cos(lon);
          if (depth <= 0.05) continue;
          const x = 50 + Math.cos(lat) * Math.sin(lon) * 46;
          const y = 50 - Math.sin(lat) * 46;
          const size = 46 * 0.13 * (0.55 + 0.45 * depth);
          out += box(x - size * 0.75, y - size * 0.5, size * 1.5, size, accent, 0.15 + 0.55 * depth, 1);
        }
      }
      return out;
    }
    case "neural_network_mesh": {
      const layers = [3, 5, 5, 2];
      const positions = layers.map((count, layerIndex) => Array.from({ length: count },
        (_unused, node): Point => [((layerIndex + 0.5) / layers.length) * 100, ((node + 0.5) / count) * 100]));
      let out = "";
      for (let layerIndex = 0; layerIndex < positions.length - 1; layerIndex += 1) {
        const live = clamp(i * 1.4 - layerIndex * 0.2);
        positions[layerIndex].forEach((from, fromIndex) => {
          positions[layerIndex + 1].forEach((to, toIndex) => {
            const seed = noise(layerIndex * 31 + fromIndex * 7 + toIndex, 3);
            if (seed > live) return;
            out += line(from[0], from[1], to[0], to[1], (0.18 + 0.5 * Math.abs(Math.sin(p * 4 + seed * 6.28))) * live);
          });
        });
      }
      for (const layer of positions) for (const node of layer) out += dot(node[0], node[1], 1.6, accent, 1);
      return out;
    }
    case "ember_campfire_glow": {
      const base = [50, 88];
      let out = "";
      for (let ring = 0; ring < 6; ring += 1) {
        out += dot(base[0], base[1], (10 + ring * 11) * (0.6 + 0.4 * i), ring % 2 ? "#ffd166" : accent, 0.1);
      }
      for (let log = 0; log < 2; log += 1) {
        const tiltAngle = log === 0 ? 0.35 : -0.35;
        const half = 18;
        out += "<line x1=\"" + round(base[0] - Math.cos(tiltAngle) * half) + "\" y1=\""
          + round(base[1] - Math.sin(tiltAngle) * half) + "\" x2=\"" + round(base[0] + Math.cos(tiltAngle) * half)
          + "\" y2=\"" + round(base[1] + Math.sin(tiltAngle) * half) + "\" stroke=\"" + surface
          + "\" stroke-width=\"" + round(width * 3.4) + "\" stroke-opacity=\"0.9\" vector-effect=\"non-scaling-stroke\"/>";
      }
      for (let ember = 0; ember < 22; ember += 1) {
        const phase = noise(ember, 21), drift = noise(ember, 29) - 0.5;
        const travel = (((p * (0.35 + phase * 0.55) + phase) % 1) + 1) % 1;
        out += dot(base[0] + drift * 35 + Math.sin(travel * 22) * 2, base[1] - travel * 95,
          0.4 + (1 - travel) * 0.9, travel > 0.5 ? accent : "#ffd166", (1 - travel) * i * 0.9);
      }
      return out;
    }
    case "singularity_rays_curve": {
      let out = "";
      for (let ring = 0; ring < 4; ring += 1) out += dot(50, 50, (6 + ring * 5) * i, accent, 0.12);
      for (let ray = 0; ray < 28; ray += 1) {
        const angle = (ray / 28) * Math.PI * 2;
        const wobble = 0.55 + 0.45 * Math.abs(Math.sin(p * 3 + ray));
        const outer = (35 + 65 * wobble) * i;
        out += "<line x1=\"" + round(50 + Math.cos(angle) * 12) + "\" y1=\"" + round(50 + Math.sin(angle) * 12)
          + "\" x2=\"" + round(50 + Math.cos(angle) * outer) + "\" y2=\"" + round(50 + Math.sin(angle) * outer)
          + "\" stroke=\"" + accent + "\" stroke-width=\"" + round(width * 0.8) + "\" stroke-opacity=\""
          + round(0.35 + 0.4 * wobble) + "\" vector-effect=\"non-scaling-stroke\"/>";
      }
      let d = "";
      let previous: Point | null = null;
      for (let step = 0; step <= 40; step += 1) {
        const t = step / 40;
        const growth = (Math.exp(7 * t) - 1) / (Math.exp(7) - 1);
        const point: Point = [t * 100, 100 - growth * 100 * i];
        if (previous && t <= p) d += (d ? " L " : "M ") + round(previous[0]) + " " + round(previous[1])
          + " L " + round(point[0]) + " " + round(point[1]);
        previous = point;
      }
      return out + (d ? path(d, accent, 1) : "");
    }
    case "chronology_axis_bar": {
      const head = i * 100;
      let out = line(0, 50, head, 50, 1);
      for (let tick = 0; tick < 11; tick += 1) {
        const x = tick * 10;
        if (x > head) continue;
        const tall = tick % 5 === 0;
        out += line(x, 50 - (tall ? 45 : 22), x, 50 + (tall ? 45 : 22), tall ? 0.95 : 0.5);
        if (tall) out += dot(x, 50, 2.2, accent, 0.9);
      }
      return out + poly([[head, 5], [head + 5, 50], [head, 95]], accent, 1, null, 1);
    }
    default:
      return "";
  }
}

/** Texte tapé ou compteur roulant ; `null` quand le motif ne touche pas au texte. */
export function motionAnimatedText(pattern: string, text: string, intro: number): string | null {
  const eased = Math.min(1, Math.max(0, intro));
  if (pattern === 'typewriter_code') {
    const graphemes = Array.from(text);
    if (graphemes.length === 0) return null;
    const shown = Math.round(graphemes.length * eased);
    return graphemes.slice(0, shown).join('') + (shown < graphemes.length ? '_' : '');
  }
  if (pattern !== 'odometer_counter' || !/^\d[\s\S]*\d$/.test(text)) return null;
  const digits = text.replace(/\D/g, '');
  const target = Number(digits);
  if (!Number.isSafeInteger(target)) return null;
  const rolled = String(Math.round(target * (1 - (1 - eased) ** 3))).padStart(digits.length, '0');
  let next = 0;
  return text.replace(/\d/g, () => rolled[next++] ?? '0');
}
