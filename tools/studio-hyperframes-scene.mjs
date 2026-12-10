import { renderImageSequencerMarkup } from "./studio-hyperframes-image-sequencer.mjs";
import {
  codeMotionBridgeScript,
  codeMotionFrameMarkup,
  codeMotionRuntimesForLayers,
} from "./studio-code-motion.mjs";

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/gu, (character) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;",
  })[character]);
}

function color(value, label) {
  const result = String(value || "");
  if (!/^#[0-9a-f]{6}(?:[0-9a-f]{2})?$/iu.test(result)) throw new Error(label + " doit être une couleur hexadécimale.");
  return result;
}

function number(value, min, max, label) {
  const result = Number(value);
  if (!Number.isFinite(result) || result < min || result > max) throw new Error(label + " est hors limites.");
  return Number(result.toFixed(3));
}

function seconds(microseconds) {
  return Number((microseconds / 1_000_000).toFixed(6));
}

const motionPatterns = new Set([
  "paper_grain_backdrop", "angled_neon_badge", "terminal_window", "typewriter_code",
  "odometer_counter", "bezier_agent_tree", "node_step_card", "tilt_3d_card",
  "sphere_card_mosaic", "neural_network_mesh", "ember_campfire_glow",
  "singularity_rays_curve", "chronology_axis_bar",
]);

export const MOTION_PATTERNS = [...motionPatterns];


function isMotionPattern(pattern) {
  return typeof pattern === "string" && motionPatterns.has(pattern);
}

function boxColorOr(value, fallback) {
  return typeof value === "string" && value.trim() ? color(value, "La couleur du cadre du motif") : fallback;
}

// Ces deux fonctions sont injectées telles quelles dans le runtime de la scène : elles doivent rester autonomes.
export function motionPrimitiveMarkup(spec, progress, intro) {
  const clamp = (value) => Math.min(1, Math.max(0, Number(value) || 0));
  const round = (value) => Number(value).toFixed(2);
  const accent = spec.accent || "#ffffff";
  const surface = spec.surface || "#0a0c10";
  const border = spec.border || accent;
  const width = Math.max(0.5, Number(spec.strokeWidth) || 1.5);
  const line = (x1, y1, x2, y2, alpha) => "<line x1=\"" + round(x1) + "\" y1=\"" + round(y1)
    + "\" x2=\"" + round(x2) + "\" y2=\"" + round(y2) + "\" stroke=\"" + border + "\" stroke-width=\""
    + round(width) + "\" stroke-opacity=\"" + round(clamp(alpha ?? 1)) + "\" vector-effect=\"non-scaling-stroke\"/>";
  const dot = (cx, cy, r, fill, alpha) => "<circle cx=\"" + round(cx) + "\" cy=\"" + round(cy)
    + "\" r=\"" + round(r) + "\" fill=\"" + (fill || accent) + "\" fill-opacity=\"" + round(clamp(alpha ?? 1)) + "\"/>";
  const box = (x, y, w, h, fill, alpha, rx) => "<rect x=\"" + round(x) + "\" y=\"" + round(y)
    + "\" width=\"" + round(w) + "\" height=\"" + round(h) + "\" rx=\"" + round(rx || 0)
    + "\" fill=\"" + (fill || accent) + "\" fill-opacity=\"" + round(clamp(alpha ?? 1)) + "\"/>";
  const poly = (points, fill, fillAlpha, strokeColor, strokeAlpha) => "<polygon points=\""
    + points.map(([x, y]) => round(x) + "," + round(y)).join(" ") + "\" fill=\"" + (fill || "none")
    + "\" fill-opacity=\"" + round(clamp(fillAlpha ?? 1)) + "\"" + (strokeColor
      ? " stroke=\"" + strokeColor + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\""
        + round(clamp(strokeAlpha ?? 1)) + "\" vector-effect=\"non-scaling-stroke\"" : "") + "/>";
  const path = (d, strokeColor, alpha) => "<path d=\"" + d + "\" fill=\"none\" stroke=\"" + strokeColor
    + "\" stroke-width=\"" + round(width) + "\" stroke-opacity=\"" + round(clamp(alpha ?? 1))
    + "\" vector-effect=\"non-scaling-stroke\"/>";
  const noise = (index, salt) => {
    const angle = (index % 4096) * 12.9898 + (salt % 4096) * 78.233;
    const value = Math.sin(angle) * 43758.5453;
    return value - Math.floor(value);
  };
  const easeOut = (value) => { const inv = 1 - clamp(value); return 1 - inv * inv * inv; };
  const tilt = (-2.2 * Math.PI) / 180;
  const rotate = (x, y, angle) => {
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
      const corners = (inset) => [[inset, inset], [100 - inset, inset], [100 - inset, 100 - inset], [inset, 100 - inset]]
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
      const master = [50, 8];
      let out = "";
      for (let leaf = 0; leaf < 6; leaf += 1) {
        const share = (leaf + 0.5) / 6;
        const target = [share * 100, 100];
        const control = [master, [master[0], master[1] + 45], [target[0], target[1] - 45], target];
        const local = clamp(i * 1.35 - share * 0.3);
        if (local <= 0) continue;
        const cubic = (t) => {
          const mt = 1 - t;
          const lerp = (a, b) => [a[0] * mt + b[0] * t, a[1] * mt + b[1] * t];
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
      const corners = [[6 + sway * 100, 0], [100, 10 * (1 - sway)], [94 - sway * 100, 100], [0, 90 * (1 - sway)]];
      let out = poly(corners.map(([x, y]) => {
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
        (_unused, node) => [((layerIndex + 0.5) / layers.length) * 100, ((node + 0.5) / count) * 100]));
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
      let previous = null;
      for (let step = 0; step <= 40; step += 1) {
        const t = step / 40;
        const growth = (Math.exp(7 * t) - 1) / (Math.exp(7) - 1);
        const point = [t * 100, 100 - growth * 100 * i];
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

export function vectorRigMarkup(spec, progress, intro) {
  const rig = spec.vectorRig;
  if (!rig || !Array.isArray(rig.elements)) return "";
  const clamp = (v) => Math.min(1, Math.max(0, Number(v) || 0));
  const round = (v) => Number(v).toFixed(2);
  const p = clamp(progress), i = clamp(intro);
  const accent = spec.accent || "#ffffff";
  const surface = spec.surface || "#0a0c10";
  const border = spec.border || accent;
  const col = (token, fallback) => {
    if (!token) return fallback;
    const t = String(token).trim();
    if (t === "none") return null;
    if (t === "accent") return accent;
    if (t === "surface") return surface;
    if (t === "border") return border;
    if (t === "text" || t === "secondary") return "#f2f4f7";
    return /^#[0-9a-f]{6}$/iu.test(t) ? t : fallback;
  };
  const blendColor = (from, to, amount) => {
    const left = String(from || "#000000").match(/^#([0-9a-f]{6})$/iu)?.[1];
    const right = String(to || "#000000").match(/^#([0-9a-f]{6})$/iu)?.[1];
    if (!left || !right) return amount >= 0.5 ? to : from;
    const t = clamp(amount);
    const channel = (index) => {
      const a = parseInt(left.slice(index, index + 2), 16), b = parseInt(right.slice(index, index + 2), 16);
      return Math.round(a + (b - a) * t).toString(16).padStart(2, "0");
    };
    return `#${channel(0)}${channel(2)}${channel(4)}`;
  };
  const evalNum = (expr) => {
    if (typeof expr === "number") return Number.isFinite(expr) ? expr : 0;
    if (!expr || typeof expr !== "object") return 0;
    if ("base" in expr) {
      const freq = Number(expr.freq ?? 1), off = Number(expr.phase_offset ?? expr.phaseOffset ?? 0);
      return Number(expr.base || 0) + Number(expr.amp || 0) * Math.sin(p * Math.PI * 2 * freq + off);
    }
    const phase = expr.phase || "intro";
    const raw = phase === "progress" ? p : phase === "outro" ? clamp((p - 0.72) / 0.28) : i;
    const easing = expr.easing || "linear";
    let t = raw;
    if (easing === "ease_out") t = 1 - (1 - raw) ** 3;
    else if (easing === "snappy") t = 1 - (1 - raw) ** 4;
    else if (easing === "spring") t = raw >= 1 ? 1 : clamp(1 - Math.exp(-6 * raw) * Math.cos(raw * 14));
    return Number(expr.from || 0) + (Number(expr.to || 0) - Number(expr.from || 0)) * t;
  };
  const easeOut = (v) => { const inv = 1 - clamp(v); return 1 - inv * inv * inv; };
  let out = "";
  for (const el of rig.elements) {
    switch (el.kind) {
      case "rect": {
        const a = clamp(evalNum(el.alpha ?? 1));
        const fill = col(el.fill, null), stroke = col(el.stroke, null);
        const sw = Number(el.stroke_width ?? 1.5);
        out += `<rect x="${round(evalNum(el.x ?? 0))}" y="${round(evalNum(el.y ?? 0))}" width="${round(Math.max(0, evalNum(el.w)))}" height="${round(Math.max(0, evalNum(el.h)))}" rx="${round(Number(el.rx || 0))}" fill="${fill || "none"}" fill-opacity="${fill ? round(a) : "0"}"${stroke && sw > 0 ? ` stroke="${stroke}" stroke-width="${round(sw)}" stroke-opacity="${round(a)}" vector-effect="non-scaling-stroke"` : ""}/>`;
        break;
      }
      case "circle": {
        const a = clamp(evalNum(el.alpha ?? 1));
        const fill = col(el.fill, null), stroke = col(el.stroke, null);
        const sw = Number(el.stroke_width ?? 1.5);
        out += `<circle cx="${round(evalNum(el.cx))}" cy="${round(evalNum(el.cy))}" r="${round(Math.max(0, evalNum(el.r)))}" fill="${fill || "none"}" fill-opacity="${fill ? round(a) : "0"}"${stroke && sw > 0 ? ` stroke="${stroke}" stroke-width="${round(sw)}" stroke-opacity="${round(a)}" vector-effect="non-scaling-stroke"` : ""}/>`;
        break;
      }
      case "line": {
        const a = clamp(evalNum(el.alpha ?? 1));
        const stroke = col(el.stroke, border);
        if (stroke) out += `<line x1="${round(evalNum(el.x1))}" y1="${round(evalNum(el.y1))}" x2="${round(evalNum(el.x2))}" y2="${round(evalNum(el.y2))}" stroke="${stroke}" stroke-width="${round(Number(el.stroke_width ?? 1.5))}" stroke-opacity="${round(a)}" vector-effect="non-scaling-stroke"/>`;
        break;
      }
      case "grid": {
        const cols = Math.max(1, Number(el.cols || 1)), rows = Math.max(1, Number(el.rows || 1)), gap = Number(el.gap ?? 2.5);
        const gx = Number(el.x ?? 0), gy = Number(el.y ?? 0), gw = Number(el.w ?? 100), gh = Number(el.h ?? 100);
        const cellW = (gw - gap * (cols - 1)) / cols, cellH = (gh - gap * (rows - 1)) / rows;
        const baseCol = col(el.fill, accent) || accent, waveCol = col(el.wave_fill, null), centerCol = col(el.center_fill, null), hiCol = col(el.active_fill, baseCol) || baseCol;
        const rx = Number(el.rx ?? 2), ws = Number(el.wave_speed ?? 1);
        const explicitCenterSpan = el.center_band_size == null
          ? null
          : Math.max(1, Math.min(Math.min(cols, rows), Math.floor(Number(el.center_band_size) || 1)));
        const centerSpanX = explicitCenterSpan ?? (cols % 2 === 0 ? 2 : 1);
        const centerSpanY = explicitCenterSpan ?? (rows % 2 === 0 ? 2 : 1);
        const centerStartX = Math.floor((cols - centerSpanX) / 2);
        const centerStartY = Math.floor((rows - centerSpanY) / 2);
        const usesAlignedWaveCenter = el.center_band_size != null
          || el.wave_scale_min != null
          || Number(el.wave_rotation_degrees ?? 0) !== 0
          || Number(el.wave_phase_offset ?? 0) !== 0;
        const waveCenterX = usesAlignedWaveCenter ? (cols - 1) * 0.5 : cols * 0.5;
        const waveCenterY = usesAlignedWaveCenter ? (rows - 1) * 0.5 : rows * 0.5;
        const settleStart = el.settle_start == null ? null : Number(el.settle_start);
        const settleEnd = el.settle_end == null ? null : Number(el.settle_end);
        const settleT = settleStart === null || settleEnd === null
          ? 0 : clamp((p - settleStart) / (settleEnd - settleStart));
        const settle = settleT * settleT * (3 - 2 * settleT);
        const settledColor = col(el.settle_fill, null) || waveCol || baseCol;
        const introScale = el.skip_intro === true ? 1 : easeOut(i);
        for (let r = 0; r < rows; r += 1) {
          for (let c = 0; c < cols; c += 1) {
            const isCenter = el.active_col === c && el.active_row === r;
            const isCenterBand = c >= centerStartX && c < centerStartX + centerSpanX
              && r >= centerStartY && r < centerStartY + centerSpanY;
            const dist = Math.hypot(c - waveCenterX, r - waveCenterY);
            const phase = p * Math.PI * 2 * ws - dist * 0.7 + Number(el.wave_phase_offset ?? 0);
            const wave = 0.55 + 0.45 * Math.sin(phase);
            const pulse = 0.5 - 0.5 * Math.cos(phase);
            const waveBlend = clamp((wave - 0.25) / 0.65);
            const waveScaleMin = el.wave_scale_min == null ? null : Number(el.wave_scale_min);
            const animatedScale = waveScaleMin !== null && Number.isFinite(waveScaleMin)
              ? (1 - (1 - Math.min(1, Math.max(0, waveScaleMin))) * pulse) * introScale
              : isCenter ? 0.45 + 0.55 * wave : (0.65 + 0.35 * wave) * introScale;
            const s = animatedScale * (1 - settle) + settle;
            const cw = Math.max(0.5, cellW * s), ch = Math.max(0.5, cellH * s);
            const cx = gx + c * (cellW + gap) + cellW * 0.5, cy = gy + r * (cellH + gap) + cellH * 0.5;
            const animatedColor = isCenter ? hiCol : isCenterBand && centerCol ? centerCol : waveCol ? blendColor(baseCol, waveCol, waveBlend) : baseCol;
            const cellCol = blendColor(animatedColor, settledColor, settle);
            const rotation = Number(el.wave_rotation_degrees ?? 0) * pulse * (1 - settle);
            const transform = Math.abs(rotation) < 0.001 ? "" : ` transform="rotate(${round(rotation)} ${round(cx)} ${round(cy)})"`;
            const opacity = (0.35 + 0.65 * wave) * (1 - settle) + settle;
            out += `<rect x="${round(cx - cw / 2)}" y="${round(cy - ch / 2)}" width="${round(cw)}" height="${round(ch)}" rx="${round(rx)}" fill="${cellCol}" fill-opacity="${round(opacity)}"${transform}/>`;
          }
        }
        break;
      }
      case "bars": {
        const n = Math.max(1, Number(el.count || 1)), gap = Number(el.gap ?? 2.5);
        const bx = Number(el.x ?? 0), by = Number(el.y ?? 0), bw = Number(el.w ?? 100), bh = Number(el.h ?? 100);
        const barCol = col(el.fill, accent) || accent, trackCol = col(el.track_fill, surface) || surface;
        const rx = Number(el.rx ?? 2), isWave = el.mode === "waveform", vert = el.orientation === "vertical" || isWave;
        const vals = Array.isArray(el.values) ? el.values : [];
        for (let idx = 0; idx < n; idx += 1) {
          const target = Number(vals[idx] ?? 0.65);
          const av = isWave ? clamp(0.2 + 0.75 * Math.abs(Math.sin(p * 18 + idx * 0.85)) * target) : clamp(target * easeOut(clamp(i * 1.25 - idx * 0.08)));
          if (vert) {
            const sw = Math.max(0.5, (bw - gap * Math.max(0, n - 1)) / n), sx = bx + idx * (sw + gap), fh = Math.max(1, bh * av), fy = isWave ? by + (bh - fh) * 0.5 : by + bh - fh;
            out += `<rect x="${round(sx)}" y="${round(fy)}" width="${round(sw)}" height="${round(fh)}" rx="${round(rx)}" fill="${barCol}"/>`;
          } else {
            const sh = Math.max(0.5, (bh - gap * Math.max(0, n - 1)) / n), sy = by + idx * (sh + gap);
            out += `<rect x="${round(bx)}" y="${round(sy)}" width="${round(bw)}" height="${round(sh)}" rx="${round(rx)}" fill="${trackCol}" fill-opacity="0.75"/>`
              + `<rect x="${round(bx)}" y="${round(sy)}" width="${round(Math.max(1, bw * av))}" height="${round(sh)}" rx="${round(rx)}" fill="${barCol}"/>`;
          }
        }
        break;
      }
      case "nodes": {
        const n = Math.max(2, Number(el.count || 2)), nx = Number(el.x ?? 0), ny = Number(el.y ?? 0), nw = Number(el.w ?? 100), nh = Number(el.h ?? 100);
        const nf = col(el.fill, surface) || surface, ns = col(el.stroke, border) || border, pc = col(el.accent, accent) || accent;
        const rx = Number(el.node_rx ?? 2), vert = el.orientation !== "horizontal", activePos = ((p * Number(el.pulse_speed ?? 1)) % 1) * (n - 1);
        for (let idx = 0; idx < n; idx += 1) {
          const t = idx / (n - 1);
          const rxW = vert ? nw * 0.82 : (nw / n) * 0.68, rxH = vert ? (nh / n) * 0.62 : nh * 0.72;
          const cx = vert ? nx + nw * 0.5 : nx + rxW * 0.5 + t * (nw - rxW), cy = vert ? ny + rxH * 0.5 + t * (nh - rxH) : ny + nh * 0.5;
          if (idx + 1 < n) {
            const nt = (idx + 1) / (n - 1);
            if (vert) out += `<line x1="${round(cx)}" y1="${round(cy + rxH * 0.5)}" x2="${round(cx)}" y2="${round(ny + rxH * 0.5 + nt * (nh - rxH) - rxH * 0.5)}" stroke="${ns}" stroke-width="1.5" stroke-opacity="0.55" vector-effect="non-scaling-stroke"/>`;
            else out += `<line x1="${round(cx + rxW * 0.5)}" y1="${round(cy)}" x2="${round(nx + rxW * 0.5 + nt * (nw - rxW) - rxW * 0.5)}" y2="${round(cy)}" stroke="${ns}" stroke-width="1.5" stroke-opacity="0.55" vector-effect="non-scaling-stroke"/>`;
          }
          const lit = Math.abs(activePos - idx) < 0.7;
          out += `<rect x="${round(cx - rxW / 2)}" y="${round(cy - rxH / 2)}" width="${round(rxW)}" height="${round(rxH)}" rx="${round(rx)}" fill="${nf}" stroke="${lit ? pc : ns}" stroke-width="${lit ? 2.2 : 1.1}" stroke-opacity="${lit ? 1 : 0.5}" vector-effect="non-scaling-stroke"/>`;
        }
        break;
      }
      case "viewfinder": {
        const stroke = col(el.stroke, accent) || accent, sw = Number(el.stroke_width ?? 1.5), cs = Number(el.corner_size ?? 7);
        const l = 4, r = 96, t = 4, b = 96, a = easeOut(i);
        const ln = (x1, y1, x2, y2) => `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${stroke}" stroke-width="${round(sw)}" stroke-opacity="${round(a)}" vector-effect="non-scaling-stroke"/>`;
        out += ln(l, t, l + cs, t) + ln(l, t, l, t + cs) + ln(r, t, r - cs, t) + ln(r, t, r, t + cs)
          + ln(l, b, l + cs, b) + ln(l, b, l, b - cs) + ln(r, b, r - cs, b) + ln(r, b, r, b - cs);
        if (el.rec_dot !== false && Math.floor(p * 6) % 2 === 0) out += `<circle cx="${round(l + cs * 0.5)}" cy="${round(t + cs * 0.45)}" r="1.8" fill="#ef4444"/>`;
        break;
      }
      case "split_backdrop": {
        const left = col(el.left_color, accent) || accent, right = col(el.right_color, surface) || surface;
        const ratio = Math.min(95, Math.max(5, Number(el.split_percent ?? 50)));
        if (el.orientation === "vertical") out += `<rect x="0" y="0" width="100" height="${round(ratio)}" fill="${left}"/><rect x="0" y="${round(ratio)}" width="100" height="${round(100 - ratio)}" fill="${right}"/>`;
        else out += `<rect x="0" y="0" width="${round(ratio)}" height="100" fill="${left}"/><rect x="${round(ratio)}" y="0" width="${round(100 - ratio)}" height="100" fill="${right}"/>`;
        break;
      }
      case "path": {
        const a = clamp(evalNum(el.alpha ?? 1));
        const fill = col(el.fill, null), stroke = col(el.stroke, null);
        const sw = Number(el.stroke_width ?? 1.5);
        const vb = Array.isArray(el.view_box) && el.view_box.length === 4 ? el.view_box.map((n) => Number(n) || 0) : [0, 0, 100, 100];
        const ts = clamp(evalNum(el.trim_start ?? 0)), te = clamp(evalNum(el.trim_end ?? 1));
        const lo = Math.min(ts, te), hi = Math.max(ts, te), span = hi - lo;
        const cap = ["round", "butt", "square"].includes(el.line_cap) ? el.line_cap : "round";
        const escapedD = String(el.d || "").replace(/[&<>"']/gu, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" })[c]);
        let strokeAttrs = "";
        if (stroke && sw > 0 && span > 0.0001) {
          strokeAttrs = ` stroke="${stroke}" stroke-width="${round(sw)}" stroke-opacity="${round(a)}" stroke-linecap="${cap}" stroke-linejoin="round" vector-effect="non-scaling-stroke"`;
          if (lo > 0.0001 || hi < 0.9999) {
            strokeAttrs += ` pathLength="1" stroke-dasharray="${span.toFixed(4)} 2" stroke-dashoffset="${(-lo).toFixed(4)}"`;
          }
        }
        out += `<svg x="0" y="0" width="100" height="100" viewBox="${vb[0]} ${vb[1]} ${vb[2]} ${vb[3]}" preserveAspectRatio="none" overflow="visible">`
          + `<path d="${escapedD}" fill="${fill || "none"}" fill-opacity="${fill ? round(a) : "0"}"${strokeAttrs}/></svg>`;
        break;
      }
    }
  }
  return out;
}

export function motionAnimatedText(pattern, text, introProgress) {
  if (pattern === "typewriter_code") {
    const graphemes = Array.from(String(text || ""));
    if (!graphemes.length) return null;
    const shown = Math.round(graphemes.length * Math.min(1, Math.max(0, introProgress)));
    return graphemes.slice(0, shown).join("") + (shown < graphemes.length ? "_" : "");
  }
  if (pattern !== "odometer_counter") return null;
  const chars = Array.from(String(text || ""));
  const isDigit = (ch) => ch >= "0" && ch <= "9";
  if (!chars.length || !isDigit(chars[0]) || !isDigit(chars[chars.length - 1])) return null;
  const tokens = [];
  let digits = "";
  for (const ch of chars) {
    if (isDigit(ch)) {
      tokens.push(null);
      digits += ch;
    } else if (digits) {
      tokens.push(ch);
    }
  }
  if (digits.length < 2) return null;
  const target = Number(digits);
  if (!Number.isSafeInteger(target)) return null;
  const inv = 1 - Math.min(1, Math.max(0, introProgress));
  const rendered = String(Math.round(target * (1 - inv * inv * inv)));
  const offset = digits.length - rendered.length;
  let next = 0;
  let out = "";
  for (const token of tokens) {
    if (token === null) {
      out += next < offset ? "0" : (rendered[next - offset] ?? "0");
      next += 1;
    } else {
      out += token;
    }
  }
  return out;
}

function quizVideoTiming(durationSeconds, fps) {
  const rate = Math.max(1, Number(fps) || 30);
  const exactFrames = Math.max(0, durationSeconds) * rate;
  const duration = Math.max(1, Math.round(exactFrames)) / rate;
  const frameCount = Math.max(1, Math.ceil(exactFrames));
  const extended = duration >= 8;
  const revealStart = extended ? Math.max(5.8, duration - 3.2) : Math.max(3.45, duration - 1.55);
  const revealEnd = Math.min(duration - 0.65, revealStart + 0.85);
  const explanationStart = Math.min(revealEnd - 0.15, revealStart + 0.58);
  const ctaStart = extended
    ? Math.max(explanationStart + 0.75, duration - 1.15)
    : Math.max(explanationStart + 0.3, duration - 0.55);
  return {
    duration, frameCount, fps: rate,
    introStart: 0, introEnd: 0.8, flagStart: 0.55, flagEnd: 1.35,
    optionsStart: 1.35, optionsEnd: extended ? 2.25 : 2.1,
    revealStart, revealEnd, explanationStart,
    explanationEnd: Math.min(duration - 0.3, explanationStart + 0.7),
    ctaStart, ctaEnd: Math.max(ctaStart + 0.2, duration - 0.15),
    timerStart: extended ? 2.25 : 2.1,
  };
}

function quizMarkup(layer, timing, htmlTrack, zIndex, assetUrl, dimensions, settings = {}) {
  const draft = layer.draft || {};
  const options = Array.isArray(draft.options) ? draft.options.slice(0, 3) : [];
  while (options.length < 3) options.push(`Option ${String.fromCharCode(65 + options.length)}`);
  const correctIndex = Math.max(0, Math.min(2, Math.round(Number(draft.correctIndex ?? draft.correct_index) || 0)));
  const templateId = String(draft.templateId ?? draft.template_id ?? "");
  const variant = templateId.includes("scanner") ? "scanner-reveal" : templateId.includes("scoreboard") ? "score-punch" : "mosaic-pop";
  const country = String(draft.countryId ?? draft.country_id ?? "ghana").toLowerCase();
  const flagBackground = country === "ghana"
    ? "linear-gradient(#d64a51 0 33.33%,#f3c84b 33.33% 66.66%,#3caa6d 66.66%)"
    : country === "senegal"
      ? "linear-gradient(90deg,#158447 0 33.33%,#f4d83d 33.33% 66.66%,#d9474f 66.66%)"
      : country === "nigeria"
        ? "linear-gradient(90deg,#16834b 0 33.33%,#f7f7ef 33.33% 66.66%,#16834b 66.66%)"
        : null;
  const star = country === "ghana" ? "#182033" : "#158447";
  const clue = layer.clueAssetId
    ? "<img class=\"qvh-clue-image\" src=\"" + escapeHtml(assetUrl(layer.clueAssetId))
      + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:contain;background:#f7f7f2\">"
    : flagBackground
      ? "<div class=\"qvh-flag\" style=\"position:absolute;inset:0;background:" + flagBackground + "\">"
        + (country === "ghana" || country === "senegal"
          ? "<span class=\"qvh-star\" style=\"background:" + star + "\"></span>"
          : "")
        + "<span class=\"qvh-sheen\"></span></div>"
      : "<div class=\"qvh-flag\" style=\"position:absolute;inset:0\"></div>";
  const cards = options.map((option, index) =>
    "<div class=\"qvh-choice\" data-qvh-choice=\"" + index + "\" style=\"opacity:0;transform:translateY(26px) scale(.96);border-color:#f7fbff25;background:#101d2f\">"
    + "<span class=\"qvh-choice-letter\" style=\"background:#14263a;color:#f7fbff\">" + String.fromCharCode(65 + index) + "</span>"
    + "<span class=\"qvh-choice-text\">" + escapeHtml(option) + "</span><span class=\"qvh-choice-check\"></span></div>").join("");
  const subject = escapeHtml(layer.subject || draft.title || "QUIZ");
  const question = escapeHtml(draft.question || "Quel pays correspond à ce drapeau ?");
  const explanation = escapeHtml(draft.explanation || "La réponse correcte est révélée.");
  const correctAnswer = escapeHtml(options[correctIndex] || options[0] || "Réponse").toUpperCase();
  const background = color(layer.backgroundColor, "Le fond du quiz");
  const accent = color(layer.accentColor, "L’accent du quiz");
  const secondary = color(layer.secondaryColor, "La couleur secondaire du quiz");
  const cta = escapeHtml(layer.ctaText || "Tu avais bon ? Commente A, B ou C");
  const fitMode = settings.fitMode === "cover" ? "cover" : "contain";
  const fitScale = (fitMode === "cover" ? Math.max : Math.min)(dimensions.width / 1080, dimensions.height / 1920);
  const transform = "translate(-50%,-50%) scale(" + fitScale + ")";
  const backgroundStyle = "";
  return "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip qvh-quiz\" data-start=\"" + timing.start
    + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-qvh-variant=\"" + variant
    + "\" data-qvh-duration=\"" + timing.duration + "\" data-qvh-fps=\"" + timing.fps + "\" data-qvh-correct=\"" + correctIndex
    + "\" style=\"position:absolute;left:50%;top:50%;width:1080px;height:1920px;transform:" + transform
    + ";transform-origin:center center;overflow:hidden;background:" + background + ";color:#f7fbff;z-index:" + zIndex
    + ";--qvh-accent:" + accent + ";--qvh-secondary:" + secondary + backgroundStyle + "\">"
    + "<div class=\"qvh-grid\" data-qvh-grid style=\"opacity:.12\"></div>"
    + "<div class=\"qvh-inner\">"
    + "<header data-qvh-header style=\"opacity:0;transform:translateY(-18px)\"><span class=\"qvh-brand\"><i></i>QUIZ EXPRESS</span><span class=\"qvh-counter\">01 / 01</span></header>"
    + "<section data-qvh-question style=\"opacity:0;transform:translateY(28px)\"><div class=\"qvh-subject\">" + subject
    + "</div><div class=\"qvh-title\">" + question + "</div></section>"
    + "<div class=\"qvh-clue\" data-qvh-clue style=\"opacity:0;transform:translateY(24px) scale(.96)\">" + clue
    + "<span class=\"qvh-clue-label\">INDICE VISUEL</span><span class=\"qvh-reveal-outline\" data-qvh-outline></span></div>"
    + "<div class=\"qvh-instruction\" data-qvh-instruction style=\"opacity:0\">Observe les couleurs et choisis une réponse</div>"
    + "<div class=\"qvh-options\" data-qvh-options style=\"opacity:0\">" + cards + "</div>"
    + "<div class=\"qvh-timer\" data-qvh-timer style=\"opacity:0\"><div class=\"qvh-meter\"><i data-qvh-timer-fill></i></div><b data-qvh-countdown>03</b></div>"
    + "<div class=\"qvh-bottom\"><div class=\"qvh-wait\" data-qvh-wait style=\"opacity:0;transform:translateY(24px)\"><span>Ta réponse ?</span><b>Le résultat arrive ensuite</b></div>"
    + "<div class=\"qvh-answer\" data-qvh-answer-card style=\"opacity:0;transform:translateY(24px)\"><div class=\"qvh-answer-title\">BONNE RÉPONSE · "
    + correctAnswer + "</div><div class=\"qvh-explanation\" data-qvh-explanation>" + explanation + "</div></div></div>"
    + "<footer class=\"qvh-cta\" data-qvh-cta style=\"opacity:0\"><div class=\"qvh-progress\"><i data-qvh-progress></i></div><span>" + cta + "</span></footer>"
    + "</div></div>";
}

function collectKeys(layer, fps) {
  const keys = [];
  for (const key of layer.keyframes || []) {
    keys.push({ property: String(key.property), frame: Number(key.frame), value: Number(key.value), interpolation: key.interpolation || { kind: "linear" } });
  }
  for (const animation of layer.animations || []) {
    for (const key of animation.keys || []) {
      keys.push({ property: String(key.property), frame: Number(key.frame), value: Number(key.value), interpolation: key.interpolation || "linear" });
    }
    if ((animation.keys || []).length || !animation.recipe) continue;
    if (["word_reveal", "word_emphasis", "group_reveal"].includes(String(animation.recipe))) continue;
    const lastFrame = Math.max(1, Math.min(Math.round(fps * 0.45), Math.floor((layer.endUs - layer.startUs) * fps / 1_000_000) - 1));
    const recipe = String(animation.recipe);
    const add = (property, frame, value) => keys.push({ property, frame, value, interpolation: "linear" });
    if (["fade", "group_reveal", "word_reveal", "frame_reveal"].includes(recipe)) {
      add("opacity", 0, 0);
      add("opacity", lastFrame, 1);
    } else if (recipe === "slide") {
      add("opacity", 0, 0);
      add("opacity", lastFrame, 1);
      add("position_y", 0, 28);
      add("position_y", lastFrame, 0);
    } else if (recipe === "word_emphasis") {
      add("scale_x", 0, 0.94);
      add("scale_y", 0, 0.94);
      add("scale_x", lastFrame, 1);
      add("scale_y", lastFrame, 1);
    }
  }
  const grouped = new Map();
  for (const key of keys) {
    const property = key.property === "reveal_progress" ? "opacity" : key.property;
    if (!new Set(["position_x", "position_y", "scale_x", "scale_y", "rotation_degrees", "opacity"]).has(property)
      || !Number.isSafeInteger(key.frame) || key.frame < 0 || !Number.isFinite(key.value)) {
      throw new Error("Une propriété d’image clé n’est pas prise en charge par HyperFrames.");
    }
    const entries = grouped.get(property) || [];
    entries.push({ frame: key.frame, value: key.value, interpolation: key.interpolation });
    grouped.set(property, entries);
  }
  for (const entries of grouped.values()) entries.sort((left, right) => left.frame - right.frame);
  return Object.fromEntries(grouped);
}

function textAnchorTransform(alignment) {
  const horizontalAnchor = alignment === "left" ? "0" : alignment === "right" ? "-100%" : "-50%";
  return "translate(" + horizontalAnchor + ",-50%)";
}

function textStyle(layer, zIndex) {
  const treatment = layer.treatment || {};
  const boxStyle = layer.boxStyle || null;
  const styles = [
    "position:absolute",
    "left:" + number(layer.xPercent, 0, 100, "La position X du texte") + "%",
    "top:" + number(layer.yPercent, 0, 100, "La position Y du texte") + "%",
    "transform:" + textAnchorTransform(layer.alignment),
    "max-width:" + number(treatment.max_width_percent ?? 94, 1, 100, "La largeur du texte") + "%",
    "white-space:" + (treatment.wrap === false ? "pre" : "pre-wrap"),
    "font-size:" + number(layer.fontSize, 1, 1_024, "La taille du texte") + "px",
    "font-weight:" + number(treatment.font_weight ?? (layer.bold ? 700 : 400), 100, 900, "La graisse typographique"),
    "line-height:" + number(treatment.line_height ?? 1.15, 0.5, 3, "La hauteur de ligne"),
    "letter-spacing:" + number(treatment.letter_spacing_px ?? 0, -100, 100, "L’espacement typographique") + "px",
    "color:" + color(layer.color, "La couleur du texte"),
    "text-align:" + layer.alignment,
    "font-family:Arial,sans-serif",
    "z-index:" + zIndex,
  ];
  if (boxStyle) {
    const motionPattern = isMotionPattern(boxStyle.proceduralPattern) ? boxStyle.proceduralPattern : null;
    if (boxStyle.widthPercent !== undefined && boxStyle.widthPercent !== null) {
      styles.push("width:" + number(boxStyle.widthPercent, 0.01, 100, "La largeur du cadre texte") + "%");
    }
    if (boxStyle.heightPercent !== undefined && boxStyle.heightPercent !== null) {
      styles.push("height:" + number(boxStyle.heightPercent, 0.01, 100, "La hauteur du cadre texte") + "%");
    }
    if (motionPattern) styles.push("overflow:visible");
    if (!motionPattern && boxStyle.backgroundColor) styles.push("background:" + color(boxStyle.backgroundColor, "Le fond du cadre texte"));
    if (!motionPattern && boxStyle.borderColor && Number(boxStyle.borderWidthPx) > 0) {
      styles.push("border:" + number(boxStyle.borderWidthPx, 0, 64, "La bordure du cadre texte") + "px solid "
        + color(boxStyle.borderColor, "La bordure du cadre texte"));
    }
    if (Number(boxStyle.paddingXPx) > 0 || Number(boxStyle.paddingYPx) > 0) {
      styles.push("padding:" + number(boxStyle.paddingYPx || 0, 0, 512, "Le retrait vertical du cadre texte") + "px "
        + number(boxStyle.paddingXPx || 0, 0, 512, "Le retrait horizontal du cadre texte") + "px");
    }
    if (Number(boxStyle.cornerRadiusPx) > 0) {
      styles.push("border-radius:" + number(boxStyle.cornerRadiusPx, 0, 512, "Le rayon du cadre texte") + "px");
    }
    if (boxStyle.proceduralFlagPattern) {
      const pattern = boxStyle.proceduralFlagPattern;
      const background = pattern === "ghana"
        ? "linear-gradient(#d64a51 0 33.33%,#f3c84b 33.33% 66.66%,#3caa6d 66.66%)"
        : pattern === "senegal"
          ? "linear-gradient(90deg,#158447 0 33.33%,#f4d83d 33.33% 66.66%,#d9474f 66.66%)"
          : "linear-gradient(90deg,#16834b 0 33.33%,#f7f7ef 33.33% 66.66%,#16834b 66.66%)";
      styles.push("background:" + background, "overflow:hidden");
    }
  }
  if (treatment.font_family) {
    const family = String(treatment.font_family);
    if (!/^[A-Za-z0-9 _,-]{1,80}$/u.test(family)) throw new Error("La police doit être installée localement et utiliser un nom simple.");
    styles[styles.indexOf("font-family:Arial,sans-serif")] = "font-family:" + family;
  }
  if (treatment.outline) styles.push("-webkit-text-stroke:" + number(treatment.outline.width_px, 0, 64, "Le contour") + "px "
    + color(treatment.outline.color_hex, "La couleur du contour"));
  if (treatment.shadow) styles.push("text-shadow:" + number(treatment.shadow.offset_x_px, -512, 512, "L’ombre X") + "px "
    + number(treatment.shadow.offset_y_px, -512, 512, "L’ombre Y") + "px "
    + number(treatment.shadow.blur_px, 0, 512, "Le flou de l’ombre") + "px " + color(treatment.shadow.color_hex, "La couleur de l’ombre"));
  if (treatment.background) styles.push("background:" + color(treatment.background.color_hex, "Le fond du texte"),
    "padding:" + number(treatment.background.padding_y_px, 0, 512, "La marge verticale du fond") + "px "
      + number(treatment.background.padding_x_px, 0, 512, "La marge horizontale du fond") + "px",
    "border-radius:" + number(treatment.background.radius_px, 0, 512, "Le rayon du fond") + "px");
  if (treatment.frame) styles.push("border:" + number(treatment.frame.width_px, 0, 128, "L’épaisseur du cadre") + "px solid "
    + color(treatment.frame.color_hex, "La couleur du cadre"),
  "padding:" + number(treatment.frame.padding_px, 0, 512, "La marge du cadre") + "px",
  "border-radius:" + number(treatment.frame.radius_px, 0, 512, "Le rayon du cadre") + "px");
  const staticDecoration = (layer.decorations || []).find((item) => !(item.token_ids || []).length && item.kind === "underline");
  if (staticDecoration) styles.push("text-decoration:underline", "text-decoration-color:" + color(staticDecoration.color_hex, "Le soulignement"),
    "text-decoration-thickness:" + number(staticDecoration.thickness_px, 0.5, 128, "L’épaisseur du soulignement") + "px",
    "text-underline-offset:" + number(staticDecoration.offset_px, -512, 512, "Le décalage du soulignement") + "px");
  return styles;
}

function motionMarkup(layer, timing, trackIndex, zIndex, maxDepthLayers) {
  const style = layer.style || {};
  const x = number(layer.xPercent, 0, 100, "La position X du motion design");
  const y = number(layer.yPercent, 0, 100, "La position Y du motion design");
  const styles = ["position:absolute", "left:" + x + "%", "top:" + y + "%", "transform:translate(-50%,-50%)", "z-index:" + zIndex];
  let content = "";
  let baseTransform = "";
  if (style.kind === "frame") {
    styles.push("min-width:40%", "min-height:8%", "padding:" + number(style.padding_px, 0, 512, "La marge du cadre") + "px",
      "border:" + number(style.width_px, 0.5, 128, "L’épaisseur du cadre") + "px solid " + color(style.color_hex, "La couleur du cadre"),
      "border-radius:" + number(style.radius_px, 0, 512, "Le rayon du cadre") + "px");
    if (style.fill_color_hex) styles.push("background:" + color(style.fill_color_hex, "Le fond du cadre"));
    content = escapeHtml(layer.label);
  } else if (style.kind === "badge") {
    const corners = { top_left: ["left:0", "top:0"], top_right: ["right:0", "top:0"], bottom_left: ["left:0", "bottom:0"], bottom_right: ["right:0", "bottom:0"] };
    if (!corners[style.corner]) throw new Error("L’angle du badge est invalide.");
    styles.splice(1, 2, ...corners[style.corner]);
    styles.push("transform:none", "display:inline-flex", "align-items:center", "justify-content:center",
      "background:" + color(style.color_hex, "La couleur du badge"), "color:" + color(style.text_color_hex, "Le texte du badge"),
      "font-size:" + number(style.font_size_px, 1, 1_024, "La taille du badge") + "px",
      "padding:" + number(style.padding_px, 0, 512, "La marge du badge") + "px",
      "border-radius:" + number(style.radius_px, 0, 512, "Le rayon du badge") + "px", "font-family:Arial,sans-serif", "font-weight:700");
    baseTransform = "";
    content = escapeHtml(style.text);
  } else if (style.kind === "checklist") {
    const textColor = color(style.text_color_hex, "La checklist");
    const marker = style.marker === "check" ? "✓" : style.marker === "number" ? "#" : "•";
    content = "<div style=\"display:flex;flex-direction:column;gap:" + number(style.row_gap_px, 0, 512, "L’espacement de checklist")
      + "px;color:" + textColor + ";font-size:" + number(style.font_size_px, 1, 1_024, "La taille de checklist") + "px;font-family:Arial,sans-serif\">"
      + (style.items || []).map((item, index) => "<div style=\"display:flex;gap:.6em;align-items:baseline\"><span style=\"color:"
        + (item.done ? "#55D6A1" : textColor) + "\">" + (style.marker === "number" ? index + 1 : marker)
        + "</span><span>" + escapeHtml(item.text) + "</span></div>").join("") + "</div>";
  } else if (style.kind === "accent") {
    const accentColor = color(style.color_hex, "L’accent graphique");
    const thickness = number(style.thickness_px, 0.5, 128, "L’épaisseur de l’accent");
    const length = number(style.length_percent, 1, 100, "La longueur de l’accent");
    styles.push("width:" + length + "%", "height:0");
    if (style.shape === "circle") styles.push("height:" + length + "%", "border:" + thickness + "px solid " + accentColor, "border-radius:50%");
    else if (style.shape === "highlight") styles.push("height:1.1em", "background:" + accentColor, "opacity:.35");
    else if (style.shape === "bracket") styles.push("height:1.2em", "border-left:" + thickness + "px solid " + accentColor, "border-right:" + thickness + "px solid " + accentColor);
    else if (style.shape === "line") styles.push("border-top:" + thickness + "px solid " + accentColor);
    else throw new Error("La forme de l’accent est invalide.");
  } else if (style.kind === "depth_text") {
    const extrusion = color(style.extrusion_color_hex, "L’extrusion typographique");
    const layers = Math.min(maxDepthLayers, Math.ceil(number(style.depth_px, 0, 128, "La profondeur typographique")));
    const shadows = Array.from({ length: layers }, (_, index) => (index + 1) + "px " + (index + 1) + "px 0 " + extrusion).join(",");
    styles.push("font-family:Arial,sans-serif", "font-size:" + number(style.font_size_px, 1, 1_024, "La taille de la typographie en profondeur") + "px",
      "font-weight:800", "color:" + color(style.color_hex, "La couleur de la typographie en profondeur"),
      "perspective:" + number(style.perspective_px, 1, 10_000, "La perspective") + "px");
    baseTransform = "translate(-50%,-50%) rotateX(" + number(style.rotation_x_deg, -360, 360, "La rotation X") + "deg) rotateY("
      + number(style.rotation_y_deg, -360, 360, "La rotation Y") + "deg)";
    if (shadows) styles.push("text-shadow:" + shadows);
    content = escapeHtml(style.text);
  } else throw new Error("Le type d’élément créatif n’est pas pris en charge par HyperFrames.");
  return {
    html: "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
      + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + trackIndex
      + "\" style=\"" + styles.join(";") + "\">" + content + "</div>",
    baseTransform,
  };
}

export function makeSceneHtml(prepared, assetUrl) {
  const hasQuiz = prepared.layers.some((layer) => layer.kind === "quiz");
  const portrait = Number(prepared.width) * 16 === Number(prepared.height) * 9;
  const landscape = Number(prepared.width) * 9 === Number(prepared.height) * 16;
  if (hasQuiz && !portrait && !landscape) {
    throw new Error("Un clip Quiz exige une composition au format exact 9:16 vertical ou 16:9 paysage.");
  }
  const landscapeStyles = "";
  const duration = prepared.durationSeconds;
  const sourceWidth = prepared.sourceWidth ?? prepared.width;
  const sourceHeight = prepared.sourceHeight ?? prepared.height;
  const canvasWidth = prepared.sourceWidth ?? prepared.width;
  const canvasHeight = prepared.sourceHeight ?? prepared.height;
  const renderScale = prepared.renderScale ?? 1;
  const offsetX = (prepared.width - sourceWidth * renderScale) / 2;
  const offsetY = (prepared.height - sourceHeight * renderScale) / 2;
  const maxDepthLayers = { light: 2, balanced: 4, cinematic: 8 }[prepared.costProfile];
  if (!maxDepthLayers) throw new Error("Le profil créatif du rendu est invalide.");
  const codeMotionLayers = prepared.layers.map((layer) => ({
    ...layer,
    codeMotion: layer.codeMotion || layer.boxStyle?.codeMotion || null,
  }));
  const codeMotionRuntimes = codeMotionRuntimesForLayers(codeMotionLayers);
  const hasCodeMotion = Object.keys(codeMotionRuntimes).length > 0;
  const kindOrder = { video: 0, image: 1, sequencer: 1.5, graphic: 2, text: 2.1, motion: 3, quiz: 4 };
  const sortedLayers = [...prepared.layers].filter((layer) => layer.visible).sort((left, right) =>
    left.trackIndex - right.trackIndex || kindOrder[left.kind] - kindOrder[right.kind] || left.order - right.order);
  const timelineLayers = [];
  const blurredLowerMediaBackdrop = (layer, htmlTrack, zIndex) => prepared.layers
    .filter((source) => (source.kind === "video" || source.kind === "image")
      && source.visible
      && source.trackIndex < layer.trackIndex
      && source.startUs < layer.endUs
      && source.endUs > layer.startUs)
    .sort((left, right) => left.trackIndex - right.trackIndex || left.startUs - right.startUs)
    .map((source) => {
      const startUs = Math.max(source.startUs, layer.startUs, prepared.range.startUs);
      const endUs = Math.min(source.endUs, layer.endUs, prepared.range.endUs);
      if (endUs <= startUs) return "";
      const timing = {
        start: seconds(startUs - prepared.range.startUs),
        duration: seconds(endUs - startUs),
      };
      const id = layer.clipId + "-blurred-lower-" + source.clipId;
      const mediaStart = source.sourceInUs
        + (startUs - source.startUs) * Number(source.playbackRate || 1);
      const style = "position:absolute;inset:0;width:100%;height:100%;object-fit:cover;"
        + "filter:blur(24px) brightness(.7);opacity:.6;transform:scale(1.04);z-index:" + zIndex;
      if (source.kind === "video") {
        return "<video id=\"" + escapeHtml(id) + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack
          + "\" data-media-start=\"" + seconds(mediaStart) + "\" data-volume=\"0\" src=\""
          + escapeHtml(assetUrl(source.assetId)) + "\" muted playsinline style=\"" + style + "\"></video>";
      }
      return "<img id=\"" + escapeHtml(id) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack
        + "\" src=\"" + escapeHtml(assetUrl(source.assetId)) + "\" alt=\"\" draggable=\"false\" style=\""
        + style + "\">";
    })
    .join("");
  const solidCanvasBackdrop = (layer, timing, htmlTrack, zIndex) => layer.canvasBackgroundMode === "solid_color"
    ? "<div class=\"clip\" data-start=\"" + timing.start + "\" data-duration=\"" + timing.duration
      + "\" data-track-index=\"" + htmlTrack + "\" style=\"position:absolute;inset:0;background:"
      + color(layer.canvasBackgroundColor, "Le fond de canevas") + ";z-index:" + zIndex + "\"></div>"
    : "";
  const cssFilterForEffects = (effects) => (effects || [])
    .filter((effect) => effect.enabled !== false && Number(effect.intensity) > 0)
    .map((effect) => {
      const intensity = Number(effect.intensity);
      if (effect.kind === "grayscale") return `grayscale(${(intensity * 100).toFixed(2)}%)`;
      if (effect.kind === "sepia") return `sepia(${(intensity * 100).toFixed(2)}%)`;
      if (effect.kind === "gaussian_blur") return `blur(${(intensity * 12).toFixed(2)}px)`;
      if (effect.kind === "drop_shadow") {
        return `drop-shadow(0px ${(intensity * 18).toFixed(2)}px ${(intensity * 22).toFixed(2)}px rgba(0,0,0,${(intensity * 0.72).toFixed(2)}))`;
      }
      if (effect.kind === "glow") {
        return `drop-shadow(0px 0px ${(intensity * 24).toFixed(2)}px rgba(255,255,255,${(intensity * 0.75).toFixed(2)})) brightness(${(1 + intensity * 0.14).toFixed(2)})`;
      }
      if (effect.kind === "color_adjust") {
        return `contrast(${(1 + intensity * 0.28).toFixed(2)}) saturate(${(1 + intensity * 0.35).toFixed(2)}) brightness(${(1 + intensity * 0.06).toFixed(2)})`;
      }
      return "";
    })
    .filter(Boolean)
    .join(" ");
  const vignetteStrength = (effects) => (effects || [])
    .filter((effect) => effect.enabled !== false && effect.kind === "vignette" && Number(effect.intensity) > 0)
    .reduce((best, effect) => Math.max(best, Number(effect.intensity)), 0);
  const vignetteMarkup = (effects) => {
    const strength = vignetteStrength(effects);
    if (strength <= 0) return "";
    return "<div data-vignette=\"\" style=\"position:absolute;inset:0;pointer-events:none;background:radial-gradient(circle, rgba(0,0,0,0) 48%, rgba(0,0,0,"
      + (strength * 0.78).toFixed(2) + ") 100%)\"></div>";
  };
  const cssBlendMode = (mode) => ({
    normal: "normal",
    add: "plus-lighter",
    multiply: "multiply",
    screen: "screen",
    darken: "darken",
    lighten: "lighten",
  })[String(mode || "normal")] || "normal";
  const maskSvgDefs = [];
  const clipMaskCssProps = (layer) => {
    const mask = layer.clipMask;
    if (!mask) return [];
    const x = Math.min(100, Math.max(0, Number(mask.x_percent ?? 50)));
    const y = Math.min(100, Math.max(0, Number(mask.y_percent ?? 50)));
    const w = Math.min(100, Math.max(0.1, Number(mask.width_percent ?? 80)));
    const h = Math.min(100, Math.max(0.1, Number(mask.height_percent ?? 80)));
    const left = x - w / 2;
    const right = 100 - (x + w / 2);
    const top = y - h / 2;
    const bottom = 100 - (y + h / 2);
    const shape = String(mask.shape || "rectangle");
    const radius = Math.max(0, Number(mask.corner_radius_px || 0));
    const feather = Math.max(0, Number(mask.feather_px || 0));
    const invert = Boolean(mask.invert);
    if (!invert && feather === 0) {
      if (shape === "ellipse") {
        return ["clip-path:ellipse(" + (w / 2).toFixed(3) + "% " + (h / 2).toFixed(3) + "% at " + x.toFixed(3) + "% " + y.toFixed(3) + "%)"];
      }
      const round = shape === "rounded_rect" && radius > 0 ? " round " + radius.toFixed(2) + "px" : "";
      return ["clip-path:inset(" + top.toFixed(3) + "% " + right.toFixed(3) + "% " + bottom.toFixed(3) + "% " + left.toFixed(3) + "%" + round + ")"];
    }
    const maskId = "hf-mask-" + maskSvgDefs.length;
    const filterId = feather > 0 ? "hf-mask-blur-" + maskSvgDefs.length : "";
    const stdDev = (feather / Math.max(1, Math.min(canvasWidth, canvasHeight))).toFixed(5);
    const bgFill = invert ? "#ffffff" : "#000000";
    const fgFill = invert ? "#000000" : "#ffffff";
    const filterAttr = filterId ? " filter=\"url(#" + filterId + ")\"" : "";
    const geom = shape === "ellipse"
      ? "<ellipse cx=\"" + (x / 100).toFixed(4) + "\" cy=\"" + (y / 100).toFixed(4) + "\" rx=\"" + (w / 200).toFixed(4) + "\" ry=\"" + (h / 200).toFixed(4) + "\" fill=\"" + fgFill + "\"" + filterAttr + "/>"
      : "<rect x=\"" + (left / 100).toFixed(4) + "\" y=\"" + (top / 100).toFixed(4) + "\" width=\"" + (w / 100).toFixed(4) + "\" height=\"" + (h / 100).toFixed(4) + "\" rx=\"" + (shape === "rounded_rect" ? Math.min(0.5, radius / Math.max(1, canvasWidth)).toFixed(4) : "0") + "\" fill=\"" + fgFill + "\"" + filterAttr + "/>";
    const blurDef = filterId ? "<filter id=\"" + filterId + "\"><feGaussianBlur stdDeviation=\"" + stdDev + "\"/></filter>" : "";
    maskSvgDefs.push(blurDef + "<mask id=\"" + maskId + "\" maskUnits=\"objectBoundingBox\" maskContentUnits=\"objectBoundingBox\"><rect x=\"0\" y=\"0\" width=\"1\" height=\"1\" fill=\"" + bgFill + "\"/>" + geom + "</mask>");
    return ["mask:url(#" + maskId + ")", "-webkit-mask:url(#" + maskId + ")"];
  };
  const layerCompositeStyles = (layer) => {
    const out = [];
    const blend = cssBlendMode(layer.blendMode);
    if (blend !== "normal") out.push("mix-blend-mode:" + blend);
    out.push(...clipMaskCssProps(layer));
    return out;
  };
  let trackIndex = 0;
  const markup = sortedLayers.map((layer) => {
    const renderStartUs = Math.max(layer.startUs, prepared.range.startUs);
    const renderEndUs = Math.min(layer.endUs, prepared.range.endUs);
    if (renderEndUs <= renderStartUs) return "";
    const timing = { start: seconds(renderStartUs - prepared.range.startUs), duration: seconds(renderEndUs - renderStartUs) };
    const htmlTrack = trackIndex++;
    const zIndex = htmlTrack;
    const timelineId = layer.kind === "video" ? layer.clipId + "-motion-wrapper" : layer.clipId;
    const base = { x: 0, y: 0, scaleX: 1, scaleY: 1, rotation: 0, opacity: 1 };
    const filter = cssFilterForEffects(layer.effects);
    const videoLook = layer.visualVariations?.subtle_look ? "saturate(1.02) contrast(1.04)" : "";
    const videoFilter = [filter, videoLook].filter(Boolean).join(" ");
    if (layer.kind === "text") base.transform = textAnchorTransform(layer.alignment);
    if (layer.kind === "video" || layer.kind === "sequencer") base.transform = "";
    if (layer.kind === "quiz") {
      const quizFitMode = layer.canvasBackgroundMode === "blur" ? "contain" : layer.fitMode;
      const quizScale = (quizFitMode === "cover" ? Math.max : Math.min)(canvasWidth / 1080, canvasHeight / 1920);
      base.transform = "translate(-50%,-50%) scale(" + quizScale + ")";
    }
    let html = "";
    let extraHtml = "";
    let quiz = null;
    let motion = null;
    if (layer.kind === "quiz") {
      const draft = layer.draft || {};
      const durationSeconds = Number(draft.durationSeconds ?? draft.duration_seconds);
      const quizTiming = quizVideoTiming(durationSeconds, prepared.fps);
      quiz = {
        variant: String(draft.templateId ?? draft.template_id ?? "").includes("scanner")
          ? "scanner-reveal"
          : String(draft.templateId ?? draft.template_id ?? "").includes("scoreboard") ? "score-punch" : "mosaic-pop",
        correctIndex: Math.max(0, Math.min(2, Math.round(Number(draft.correctIndex ?? draft.correct_index) || 0))),
        timing: quizTiming,
      };
      extraHtml = solidCanvasBackdrop(layer, timing, htmlTrack, zIndex);
      if (layer.canvasBackgroundMode === "blur") {
        extraHtml += blurredLowerMediaBackdrop(layer, htmlTrack, zIndex);
      }
      html = quizMarkup(layer, timing, htmlTrack, zIndex, assetUrl,
        { width: canvasWidth, height: canvasHeight },
        { fitMode: layer.canvasBackgroundMode === "blur" ? "contain" : layer.fitMode });
    } else if (layer.kind === "image") {
      const backgroundMode = layer.canvasBackgroundMode || "none";
      const fitMode = backgroundMode === "blur" ? "contain" : layer.fitMode === "cover" ? "cover" : "contain";
      extraHtml = solidCanvasBackdrop(layer, timing, htmlTrack, zIndex);
      if (backgroundMode === "blur") {
        extraHtml += "<img id=\"" + escapeHtml(layer.clipId + "-canvas-background") + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" src=\""
          + escapeHtml(assetUrl(layer.assetId)) + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:cover;filter:blur(24px) brightness(.7);opacity:.6;transform:scale(1.04);z-index:" + zIndex + "\">";
      }
      const vig = vignetteMarkup(layer.effects);
      const composite = layerCompositeStyles(layer);
      if (vig) {
        html = "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack
          + "\" style=\"position:absolute;left:50%;top:50%;width:100%;height:100%;transform:translate(-50%,-50%);z-index:" + zIndex
          + (composite.length ? ";" + composite.join(";") : "") + "\">"
          + "<img src=\"" + escapeHtml(assetUrl(layer.assetId)) + "\" alt=\"\" draggable=\"false\" style=\"width:100%;height:100%;object-fit:" + fitMode
          + (filter ? ";filter:" + filter : "") + "\">" + vig + "</div>";
      } else {
        html = "<img id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" src=\""
          + escapeHtml(assetUrl(layer.assetId)) + "\" alt=\"\" draggable=\"false\" style=\"position:absolute;left:50%;top:50%;"
          + "width:100%;height:100%;transform:translate(-50%,-50%);object-fit:" + fitMode + ";z-index:" + zIndex
          + (filter ? ";filter:" + filter : "")
          + (composite.length ? ";" + composite.join(";") : "") + "\">";
      }
    } else if (layer.kind === "sequencer") {
      html = "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip image-sequencer\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack
        + "\" data-sequencer-layout=\"" + escapeHtml(layer.frame.layout)
        + "\" style=\"position:absolute;inset:0;overflow:hidden;z-index:" + zIndex + "\">"
        + renderImageSequencerMarkup(layer.frame, assetUrl) + "</div>";
    } else if (layer.kind === "video") {
      const mediaStart = seconds(layer.sourceInUs + renderStartUs - layer.startUs);
      const backgroundMode = layer.canvasBackgroundMode || "none";
      const fitMode = backgroundMode === "blur" ? "contain" : layer.fitMode === "cover" ? "cover" : "contain";
      extraHtml = solidCanvasBackdrop(layer, timing, htmlTrack, zIndex);
      if (backgroundMode === "blur") {
        extraHtml += "<video id=\"" + escapeHtml(layer.clipId + "-canvas-background") + "\" class=\"clip\" data-start=\"" + timing.start
          + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-media-start=\"" + mediaStart
          + "\" data-volume=\"0\" src=\"" + escapeHtml(assetUrl(layer.assetId))
          + "\" muted playsinline style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:cover;filter:blur(24px) brightness(.7);opacity:.6;transform:scale(1.04);z-index:" + zIndex + "\"></video>";
      }
      const composite = layerCompositeStyles(layer);
      html = "<div id=\"" + escapeHtml(timelineId) + "\" style=\"position:absolute;inset:0;z-index:" + zIndex
        + (composite.length ? ";" + composite.join(";") : "") + "\">"
        + "<video id=\"" + escapeHtml(layer.clipId) + "\" data-start=\"" + timing.start + "\" data-duration=\""
        + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" data-media-start=\"" + mediaStart
        + "\" data-volume=\"0\" src=\"" + escapeHtml(assetUrl(layer.assetId))
        + "\" muted playsinline style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:" + fitMode
        + (videoFilter ? ";filter:" + videoFilter : "") + "\"></video>" + vignetteMarkup(layer.effects) + "</div>";
    } else if (layer.kind === "text") {
      const tokenCount = String(layer.text).match(/\S+/gu)?.length || 0;
      const tokens = (layer.tokens || []).slice(0, tokenCount);
      const decorations = layer.decorations || [];
      const words = tokens.map((token, index) => ({
        id: layer.clipId + "-word-" + index,
        start: seconds(Math.max(layer.animations.some((animation) => animation.recipe === "group_reveal") && token.group_id
          ? Math.min(...tokens.filter((candidate) => candidate.group_id === token.group_id).map((candidate) => candidate.start_us))
          : token.start_us, prepared.range.startUs) - prepared.range.startUs),
        end: seconds(Math.min(token.end_us, prepared.range.endUs) - prepared.range.startUs),
        reveal: layer.animations.some((animation) => ["word_reveal", "group_reveal"].includes(animation.recipe)),
        emphasize: layer.animations.some((animation) => animation.recipe === "word_emphasis"),
        decorations: decorations.filter((item) => (item.token_ids || []).includes(token.token_id)).map((item) => ({
          kind: item.kind,
          color: color(item.color_hex, "La décoration de mot"),
          thickness: number(item.thickness_px, 0.5, 128, "L’épaisseur de décoration"),
        })),
      }));
      const chunks = String(layer.text).match(/\s+|\S+/gu) || [];
      let wordIndex = 0;
      const body = chunks.map((chunk) => {
        if (/^\s+$/u.test(chunk)) return escapeHtml(chunk);
        const word = words[wordIndex];
        const output = word ? "<span id=\"" + escapeHtml(word.id) + "\" style=\"display:inline-block\">" + escapeHtml(chunk) + "</span>" : escapeHtml(chunk);
        wordIndex += 1;
        return output;
      }).join("");
      const styles = textStyle(layer, zIndex);
      if (filter) styles.push("filter:" + filter);
      styles.push(...layerCompositeStyles(layer));
      const vig = vignetteMarkup(layer.effects);
      const codeMotion = layer.codeMotion || layer.boxStyle?.codeMotion || null;
      const flagPattern = layer.boxStyle?.proceduralFlagPattern;
      const motionPattern = isMotionPattern(layer.boxStyle?.proceduralPattern) ? layer.boxStyle.proceduralPattern : null;
      const vectorRig = layer.boxStyle?.vectorRig || null;
      const htmlWidget = layer.boxStyle?.htmlWidget || null;
      const flagStar = flagPattern && flagPattern !== "nigeria"
        ? "<span aria-hidden=\"true\" style=\"position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);font-size:clamp(32px,12vw,108px);line-height:1;color:"
          + (flagPattern === "ghana" ? "#182033" : "#158447") + ";text-shadow:0 4px 4px #0003\">★</span>"
        : "";
      const arrow = decorations.filter((item) => !(item.token_ids || []).length && item.kind === "arrow").map((item) =>
        "<span aria-hidden=\"true\" style=\"position:absolute;right:-.8em;top:-.5em;color:"
          + color(item.color_hex, "La couleur de la flèche") + ";font-size:"
          + number(item.thickness_px * 8, 4, 256, "La taille de la flèche") + "px\">↗</span>").join("");
      const motionSvg = (motionPattern || vectorRig)
        ? "<svg data-motion-svg=\"\" aria-hidden=\"true\" viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\""
          + " style=\"position:absolute;inset:0;width:100%;height:100%;pointer-events:none;overflow:visible\"></svg>"
        : "";
      const widgetMarkup = htmlWidget
        ? "<div data-html-widget=\"\" style=\"position:absolute;inset:0;pointer-events:none\">"
          + (htmlWidget.css_template || htmlWidget.cssTemplate ? "<style>" + String(htmlWidget.css_template || htmlWidget.cssTemplate).replace(/<\/style/giu, "") + "</style>" : "")
          + String(htmlWidget.html_template || htmlWidget.htmlTemplate || "") + "</div>"
        : "";
      motion = !codeMotion && (motionPattern || vectorRig)
        ? (() => {
            const accent = color(layer.color, "La couleur du texte");
            return {
              pattern: motionPattern,
              vectorRig,
              text: String(layer.text ?? ""),
              accent,
              surface: boxColorOr(layer.boxStyle?.backgroundColor, "#0a0c10"),
              border: boxColorOr(layer.boxStyle?.borderColor, accent),
              strokeWidth: Number(layer.boxStyle?.borderWidthPx) > 0 ? Number(layer.boxStyle.borderWidthPx) : 1.5,
            };
          })()
        : null;
      html = "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" data-start=\"" + timing.start
        + "\" data-duration=\"" + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" style=\""
        + styles.join(";") + "\">" + (codeMotion ? codeMotionFrameMarkup(layer.clipId)
          : motionSvg + widgetMarkup + "<span" + (motionPattern ? " data-motion-text=\"\"" : "") + ">" + body + "</span>" + flagStar + arrow)
        + vig + "</div>";
      base.words = codeMotion ? [] : words;
    } else if (layer.kind === "graphic") {
      const boxStyle = layer.boxStyle || {};
      const x = number(layer.xPercent, 0, 100, "La position X du graphisme");
      const y = number(layer.yPercent, 0, 100, "La position Y du graphisme");
      const width = number(boxStyle.widthPercent ?? 40, 0.1, 100, "La largeur du graphisme");
      const height = number(boxStyle.heightPercent ?? 20, 0.1, 100, "La hauteur du graphisme");
      const accent = color(layer.color, "La couleur du graphisme");
      const fill = boxStyle.backgroundColor ? color(boxStyle.backgroundColor, "Le fond du graphisme") : "";
      const border = boxStyle.borderColor ? color(boxStyle.borderColor, "Le contour du graphisme") : "";
      const borderWidth = number(boxStyle.borderWidthPx ?? 0, 0, 64, "L’épaisseur du contour graphique");
      const radius = number(boxStyle.cornerRadiusPx ?? 0, 0, 512, "Le rayon du graphisme");
      const styles = ["position:absolute", "left:" + x + "%", "top:" + y + "%", "transform:translate(-50%,-50%)",
        "width:" + width + "%", "height:" + height + "%", "overflow:hidden", "z-index:" + zIndex];
      if (filter) styles.push("filter:" + filter);
      styles.push(...layerCompositeStyles(layer));
      const vig = vignetteMarkup(layer.effects);
      if (fill) styles.push("background:" + fill);
      if (border && borderWidth > 0) styles.push("border:" + borderWidth + "px " + (layer.placeholderLabel ? "dashed " : "solid ") + border);
      if (radius > 0) styles.push("border-radius:" + radius + "px");
      const placeholder = layer.placeholderLabel
        ? "<span style=\"position:absolute;inset:0;display:flex;align-items:center;justify-content:center;padding:6%;text-align:center;color:#e2e8f0;font:600 16px/1.25 sans-serif\">"
          + escapeHtml(String(layer.placeholderLabel)) + "</span>"
        : "";
      const motionPattern = isMotionPattern(boxStyle.proceduralPattern) ? boxStyle.proceduralPattern : null;
      const vectorRig = boxStyle.vectorRig || null;
      const htmlWidget = boxStyle.htmlWidget || null;
      const codeMotion = layer.codeMotion || boxStyle.codeMotion || null;
      const svg = motionPattern || vectorRig
        ? "<svg data-motion-svg=\"\" aria-hidden=\"true\" viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" style=\"position:absolute;inset:0;width:100%;height:100%;pointer-events:none;overflow:visible\"></svg>"
        : "";
      const widget = htmlWidget
        ? "<div data-html-widget=\"\" style=\"position:absolute;inset:0;pointer-events:none\">"
          + (htmlWidget.cssTemplate || htmlWidget.css_template
            ? "<style>" + String(htmlWidget.cssTemplate || htmlWidget.css_template).replace(/<\/style/giu, "") + "</style>"
            : "")
          + String(htmlWidget.htmlTemplate || htmlWidget.html_template || "") + "</div>"
        : "";
      html = "<div id=\"" + escapeHtml(layer.clipId) + "\" class=\"clip\" role=\"img\" aria-label=\""
        + escapeHtml(layer.label || "Graphisme") + "\" data-start=\"" + timing.start + "\" data-duration=\""
        + timing.duration + "\" data-track-index=\"" + htmlTrack + "\" style=\"" + styles.join(";")
        + "\">" + (codeMotion ? codeMotionFrameMarkup(layer.clipId) : svg + widget + placeholder) + vig + "</div>";
      motion = !codeMotion && (motionPattern || vectorRig)
        ? {
            pattern: motionPattern,
            vectorRig,
            text: "",
            accent,
            surface: boxColorOr(boxStyle.backgroundColor, "#0a0c10"),
            border: boxColorOr(boxStyle.borderColor, accent),
            strokeWidth: borderWidth > 0 ? borderWidth : 1.5,
          }
        : null;
    } else {
      const motionShape = motionMarkup(layer, timing, htmlTrack, zIndex, maxDepthLayers);
      html = motionShape.html;
      base.transform = motionShape.baseTransform;
    }
    const frameOffset = Math.max(0, (renderStartUs - layer.startUs) * prepared.fps / 1_000_000);
    timelineLayers.push({
      id: timelineId,
      start: timing.start,
      fps: prepared.fps,
      frameOffset,
      clipDurationSeconds: (layer.endUs - layer.startUs) / 1_000_000,
      clipProgressStart: (renderStartUs - layer.startUs) / 1_000_000,
      visualVariations: layer.kind === "video" ? (layer.visualVariations || {}) : null,
      puppet: layer.puppet || (layer.body_rig || layer.stage_actions
        ? {
            rig: layer.body_rig || null,
            actions: layer.stage_actions || [],
            width: prepared.width,
            height: prepared.height,
          }
        : null),
      keys: collectKeys(layer, prepared.fps),
      base,
      quiz,
      motion,
      codeMotion: layer.codeMotion || layer.boxStyle?.codeMotion || null,
      codeMotionParams: {
        ...(layer.codeMotionParams || {}),
        ...(layer.kind === "text" ? { text: String(layer.text || "") } : {}),
        ...(layer.kind === "graphic" ? { label: String(layer.label || "") } : {}),
        color: String(layer.color || "#ffffff"),
        backgroundColor: layer.boxStyle?.backgroundColor || null,
      },
    });
    return extraHtml + html;
  }).join("");
  const groupTransforms = (prepared.transformGroups || []).map((group) => ({
    groupId: group.groupId,
    memberIds: group.memberClipIds || [],
    start: seconds(Math.max(0, Number(group.startUs || 0)) - prepared.range.startUs),
    fps: prepared.fps,
    keys: collectKeys({ startUs: Number(group.startUs || 0), endUs: prepared.durationUs, keyframes: group.keyframes || [] }, prepared.fps),
  }));
  const maskDefsHtml = maskSvgDefs.length
    ? "<svg aria-hidden=\"true\" width=\"0\" height=\"0\" style=\"position:absolute;width:0;height:0;pointer-events:none\"><defs>" + maskSvgDefs.join("") + "</defs></svg>"
    : "";
  const sceneState = JSON.stringify({ compositionId: prepared.compositionId, duration, runtimes: codeMotionRuntimes, layers: timelineLayers, groups: groupTransforms }).replace(/</gu, "\\u003c");
  const script = (hasCodeMotion ? codeMotionBridgeScript(timelineLayers, codeMotionRuntimes) : "")
    + "(function(){const c=" + sceneState + ";let current=0;const nodes=new Map(c.layers.map(x=>[x.id,document.getElementById(x.id)]));"
    + "function ease(k,t){if(typeof k==='string')return k==='hold'?0:t;const v=k||{};if(v.kind==='hold')return 0;if(v.kind!=='cubic_bezier')return t;"
    + "const bez=(u,a,b)=>3*(1-u)*(1-u)*u*a+3*(1-u)*u*u*b+u*u*u;let lo=0,hi=1;for(let i=0;i<22;i++){const m=(lo+hi)/2;if(bez(m,v.x1,v.x2)<t)lo=m;else hi=m;}return bez((lo+hi)/2,v.y1,v.y2);}"
    + "function value(keys,frame,fallback){if(!keys||!keys.length)return fallback;if(frame<=keys[0].frame)return keys[0].value;const last=keys[keys.length-1];if(frame>=last.frame)return last.value;"
    + "for(let i=0;i<keys.length-1;i++){const a=keys[i],b=keys[i+1];if(frame<b.frame){const p=(frame-a.frame)/Math.max(1,b.frame-a.frame);const q=ease(a.interpolation,p);return a.value+(b.value-a.value)*q;}}return last.value;}"
    + "function quizClamp(v,min=0,max=1){return Math.min(max,Math.max(min,v));}"
    + "function puppetEase(name,t){const u=quizClamp(t);const curves={smooth:[.42,0,.58,1],snappy:[.2,.9,.25,1],expo_out:[.16,1,.3,1],overshoot:[.34,1.56,.64,1]};"
    + "if(name==='linear'||!curves[name])return u;const c=curves[name],bez=(s,a,b)=>3*(1-s)*(1-s)*s*a+3*(1-s)*s*s*b+s*s*s;let lo=0,hi=1;"
    + "for(let i=0;i<18;i++){const m=(lo+hi)/2;if(bez(m,c[0],c[2])<u)lo=m;else hi=m;}return bez((lo+hi)/2,c[1],c[3]);}"
    + "function puppetDelta(p,timeUs){const list=p.actions||[],rig=p.rig&&p.rig.enabled!==false?p.rig:{head:[50,18],shoulders:[50,34],pelvis:[50,62]};"
    + "let dx=0,dy=0,rot=0,sx=1,sy=1,ox=rig.pelvis[0],oy=rig.pelvis[1],has=false;const w=Math.max(1,Number(p.width)||1920),h=Math.max(1,Number(p.height)||1080);"
    + "for(const a of list){const start=Number(a.start_us||0),dur=Math.max(1,Number(a.duration_us||1)),end=start+dur,k=Number(a.intensity||1),ed=a.easing||'smooth',kind=a.kind;"
    + "if(kind==='head_tilt'){if(timeUs<start||timeUs>end)continue;const t=(timeUs-start)/dur,ph=Math.sin(t*2*Math.PI);rot+=4.5*k*ph;dx+=w*.004*k*ph;ox=rig.shoulders[0];oy=rig.shoulders[1];has=true;}"
    + "else if(kind==='breathing'){if(timeUs<start||timeUs>end)continue;const t=(timeUs-start)/dur,cy=.5*(1-Math.cos(t*2*Math.PI));sy*=1+.018*k*cy;sx*=1-.006*k*cy;dy-=h*.004*k*cy;has=true;}"
    + "else if(kind==='subtle_nod'){if(timeUs<start||timeUs>end)continue;const t=(timeUs-start)/dur,pu=Math.max(0,Math.sin(t*4*Math.PI));dy+=h*.009*k*pu;rot+=1.8*k*pu;ox=rig.shoulders[0];oy=rig.shoulders[1];has=true;}"
    + "else if(kind==='lean_in'){if(timeUs<start)continue;const t=timeUs>end?1:(timeUs-start)/dur,e=puppetEase(ed,t);sx*=1+.06*k*e;sy*=1+.06*k*e;rot+=2*k*e;dy-=h*.012*k*e;has=true;}}"
    + "return {dx:dx,dy:dy,rot:rot,sx:sx,sy:sy,ox:ox,oy:oy,has:has};}"
    + "function quizEase(value,start,end){return 1-Math.pow(1-quizClamp((value-start)/Math.max(.001,end-start)),3);}"
    + "function quizSpring(frame,delay,fps){const seconds=Math.max(0,frame-Math.round(fps*delay))/fps,stiffness=145,mass=.8,damping=15,omega=Math.sqrt(stiffness/mass),zeta=damping/(2*Math.sqrt(stiffness*mass)),damped=omega*Math.sqrt(Math.max(.001,1-zeta*zeta));return quizClamp(1-Math.exp(-zeta*omega*seconds)*(Math.cos(damped*seconds)+(zeta*omega/damped)*Math.sin(damped*seconds)),0,1.08);}"
    + "function updateQuiz(root,q,seconds){const t=q.timing,frame=Math.max(0,Math.min(t.frameCount-1,Math.round(seconds*t.fps))),time=frame/t.fps;"
    + "const intro=quizEase(time,t.introStart,t.introEnd),flagIn=quizEase(time,t.flagStart,t.flagEnd),options=quizEase(time,t.optionsStart,t.optionsEnd),reveal=quizEase(time,t.revealStart,t.revealEnd),explanationIn=quizEase(time,t.explanationStart,t.explanationEnd),ctaIn=quizEase(time,t.ctaStart,t.ctaEnd);"
    + "const timerProgress=quizClamp((time-t.timerStart)/Math.max(.001,t.revealStart-t.timerStart)),count=Math.max(1,Math.min(3,3-Math.floor(timerProgress*3))),answerSpring=quizSpring(frame,t.revealStart+.05,t.fps),optionsVisible=Math.max(options,reveal),bottomVisible=Math.max(options,reveal,explanationIn,ctaIn),revealShown=reveal>.05;"
    + "const find=(s)=>root.querySelector(s),header=find('[data-qvh-header]'),question=find('[data-qvh-question]'),clue=find('[data-qvh-clue]'),outline=find('[data-qvh-outline]'),instruction=find('[data-qvh-instruction]'),optionsWrap=find('[data-qvh-options]'),timer=find('[data-qvh-timer]'),timerFill=find('[data-qvh-timer-fill]'),countdown=find('[data-qvh-countdown]'),wait=find('[data-qvh-wait]'),answer=find('[data-qvh-answer-card]'),explanation=find('[data-qvh-explanation]'),cta=find('[data-qvh-cta]'),progress=find('[data-qvh-progress]'),grid=find('[data-qvh-grid]');"
    + "header.style.opacity=String(intro);header.style.transform='translateY('+((1-intro)*-18)+'px)';question.style.opacity=String(intro);question.style.transform='translateY('+((1-intro)*28)+'px)';clue.style.opacity=String(flagIn);clue.style.transform='translateY('+((1-flagIn)*24)+'px) scale('+(0.96+reveal*.04)+')';outline.style.opacity=reveal>.15?String(reveal):'0';instruction.style.opacity=String(Math.min(1,options*1.4));optionsWrap.style.opacity=String(optionsVisible);timer.style.opacity=String(Math.max(options,1-reveal));timerFill.style.width=((1-timerProgress)*100)+'%';countdown.textContent=reveal>.05?'RÉPONSE':'0'+count;"
    + "root.querySelectorAll('[data-qvh-choice]').forEach((card,index)=>{const delay=index*.1,local=quizClamp((options-delay)/Math.max(.01,1-delay)),correct=index===q.correctIndex,revealed=reveal>.1,wrong=revealed&&!correct;let transform;if(q.variant==='scanner-reveal')transform='translateX('+((1-local)*42)+'px)';else if(q.variant==='score-punch')transform='translateY('+((1-local)*30)+'px) scale('+(0.96+local*.04)+')';else transform='translateY('+((1-local)*26)+'px) scale('+(0.96+local*.04)+')';card.style.opacity=String((wrong?.52:1)*local);card.style.transform=transform;card.style.borderColor=correct&&revealed?'#48d597':wrong?'#ff6f6866':'#f7fbff25';card.style.background=correct&&revealed?'#48d5971c':wrong?'#ff6f680a':'#101d2f';const letter=card.querySelector('.qvh-choice-letter'),check=card.querySelector('.qvh-choice-check');letter.style.background=correct&&revealed?'#48d597':wrong?'#ff6f6888':'#14263a';letter.style.color=correct&&revealed?'#08111f':'#f7fbff';check.textContent=correct&&revealed?'✓':'';});"
    + "wait.style.display=revealShown?'none':'flex';answer.style.display=revealShown?'block':'none';wait.style.opacity=String(bottomVisible*(revealShown?0:1));wait.style.transform='translateY('+((1-bottomVisible)*24)+'px)';answer.style.opacity=String(bottomVisible*(revealShown?Math.max(reveal,explanationIn):0));answer.style.transform='translateY('+((1-bottomVisible)*24)+'px)';explanation.style.transform='scale('+(0.97+answerSpring*.03)+')';cta.style.opacity=String(Math.max(ctaIn,reveal));progress.style.width=(frame/Math.max(1,t.frameCount-1)*100)+'%';grid.style.transform='translate('+((1-intro)*12)+'px,'+((1-intro)*-12)+'px)';}"
    + "const motionMarkup=(" + motionPrimitiveMarkup.toString() + ");const rigMarkup=(" + vectorRigMarkup.toString() + ");const motionText=(" + motionAnimatedText.toString() + ");"
    + "function updateMotion(root,x,progress,intro){const svg=root.querySelector('[data-motion-svg]');if(svg)svg.innerHTML=x.vectorRig?rigMarkup(x,progress,intro):motionMarkup(x,progress,intro);"
    + "const label=root.querySelector('[data-motion-text]');if(!label)return;if(x.pattern==='angled_neon_badge'){label.style.display='inline-block';label.style.transform='rotate(-2.2deg)';}"
    + "const animated=x.pattern?motionText(x.pattern,x.text,intro):null;if(animated!==null)label.textContent=animated;}"
    + "function apply(v){current=Math.max(0,Math.min(c.duration,Number(v)||0));const memberGroup=new Map();for(const g of c.groups||[]){const gf=Math.max(0,(current-g.start)*g.fps);const gk=g.keys||{};const gt={px:value(gk.position_x,gf,0),py:value(gk.position_y,gf,0),sx:value(gk.scale_x,gf,1),sy:value(gk.scale_y,gf,1),r:value(gk.rotation_degrees,gf,0),o:value(gk.opacity,gf,1)};for(const m of g.memberIds||[])memberGroup.set(m,gt);}for(const x of c.layers){const n=nodes.get(x.id);if(!n)continue;const frame=Math.max(0,(current-x.start)*x.fps+x.frameOffset);const grp=memberGroup.get(x.id.replace(/-motion-wrapper$/,''))||memberGroup.get(x.id);"
    + "const k=x.keys||{},b=x.base,v=x.visualVariations||{},progress=x.clipDurationSeconds>0?Math.min(1,Math.max(0,(x.clipProgressStart+current-x.start)/x.clipDurationSeconds)):0,variationScale=(v.reframe_crop?1.04:1)*(v.slow_zoom?1+.05*progress:1);const px=value(k.position_x,frame,b.x||0)+(grp?grp.px:0),py=value(k.position_y,frame,b.y||0)+(grp?grp.py:0);const sx=value(k.scale_x,frame,b.scaleX||1)*variationScale*(v.flip_horizontal?-1:1)*(grp?grp.sx:1),sy=value(k.scale_y,frame,b.scaleY||1)*variationScale*(grp?grp.sy:1);"
    + "const r=value(k.rotation_degrees,frame,b.rotation||0)+(grp?grp.r:0),o=value(k.opacity,frame,b.opacity===undefined?1:b.opacity)*(grp?grp.o:1);"
    + "const anchor=b.transform===undefined?'translate(-50%,-50%)':(b.transform||'');if(k.opacity||grp)n.style.opacity=String(Math.max(0,Math.min(1,o)));"
    + "const pd=x.puppet?puppetDelta(x.puppet,current*1000000):null;n.style.transformOrigin=pd&&pd.has?(pd.ox.toFixed(1)+'% '+pd.oy.toFixed(1)+'%'):'';"
    + "n.style.transform=(anchor?anchor+' ':'')+'translate('+(px+(pd?pd.dx:0))+'px,'+(py+(pd?pd.dy:0))+'px) scale('+(sx*(pd?pd.sx:1))+','+(sy*(pd?pd.sy:1))+') rotate('+(r+(pd?pd.rot:0))+'deg)';if(x.quiz)updateQuiz(n,x.quiz,current-x.start+x.frameOffset/x.fps);"
    + "if(x.motion)updateMotion(n,x.motion,progress,Math.min(1,Math.max(0,(x.clipProgressStart+current-x.start)/Math.max(x.clipDurationSeconds*.45,.4))));"
    + "for(const w of b.words||[]){const t=document.getElementById(w.id);if(!t)continue;const active=current>=w.start&&current<w.end;"
    + "if(w.reveal)t.style.opacity=current>=w.start?'1':'0';if(w.emphasize)t.style.transform=active?'scale(1.06)':'scale(1)';"
    + "if(active){for(const d of w.decorations){t.style.color=d.color;if(d.kind==='underline'){t.style.textDecoration='underline';t.style.textDecorationColor=d.color;t.style.textDecorationThickness=d.thickness+'px';}}}"
    + "else{t.style.removeProperty('color');t.style.removeProperty('text-decoration');t.style.removeProperty('text-decoration-color');t.style.removeProperty('text-decoration-thickness');}}"
    + "if(x.codeMotion){const local=x.clipProgressStart+current-x.start;if(local>=0&&local<x.clipDurationSeconds){const timeUs=Math.round(local*1000000),durationUs=Math.round(x.clipDurationSeconds*1000000);"
    + "if(!Number.isSafeInteger(timeUs)||!Number.isSafeInteger(durationUs)||durationUs<=0)throw new Error('Le temps CodeMotion est hors limites.');codeMotionBridge.requestFrame(codeMotionBridge.states.get(x.id),timeUs,durationUs);}}}}"
    + "const tl={duration:function(){return c.duration;},totalDuration:function(){return c.duration;},time:function(v){if(arguments.length){apply(v);return this;}return current;},"
    + "/* stage_world & stage_lights parity: doc_old_paper, tech_neon */"
    + "seek:function(v){apply(v);return this;},progress:function(v){if(arguments.length){apply(Number(v)*c.duration);return this;}return c.duration?current/c.duration:0;},play:function(){return this;},pause:function(){return this;},paused:function(){return true;}};"
    + "window.__timelines=window.__timelines||{};window.__timelines[c.compositionId]=tl;apply(0);})();";
  const origin = assetUrl("__origin__").split("/asset/")[0];
  const html = "<!doctype html><html lang=\"fr\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width="
    + prepared.width + ",height=" + prepared.height + ",initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';"
    + "script-src 'self' 'unsafe-inline';style-src 'self' 'unsafe-inline';img-src 'self' data: " + escapeHtml(origin) + ";media-src 'self' "
    + escapeHtml(origin) + ";font-src 'self' data:;connect-src 'self' " + escapeHtml(origin) + ";object-src 'none';base-uri 'none'"
    + (hasCodeMotion ? ";frame-src 'self' blob:" : "") + "\">"
    + "<style>*{box-sizing:border-box}html,body{margin:0;width:" + prepared.width + "px;height:" + prepared.height
    + "px;overflow:hidden}body{position:relative;background:#080d0f}#root{position:relative;width:" + prepared.width + "px;height:" + prepared.height
    + "px;overflow:hidden;contain:layout paint size}#scene{position:absolute;left:" + offsetX + "px;top:" + offsetY
    + "px;width:" + sourceWidth + "px;height:" + sourceHeight + "px;overflow:hidden;transform:scale(" + renderScale
    + ");transform-origin:0 0;contain:layout paint size}img,video{display:block}.qvh-quiz{font-family:Arial,Helvetica,sans-serif}.qvh-grid{position:absolute;inset:0;opacity:.12;background-image:linear-gradient(var(--qvh-accent) 1px,transparent 1px),linear-gradient(90deg,var(--qvh-accent) 1px,transparent 1px);background-size:72px 72px}.qvh-inner{position:absolute;inset:3.6% 7% 3.2%}.qvh-inner header{position:absolute;left:0;right:0;top:0;display:flex;align-items:center;justify-content:space-between}.qvh-brand{display:flex;align-items:center;gap:12px;color:var(--qvh-accent);font-size:clamp(12px,1.95vw,21px);font-weight:950;letter-spacing:2.2px}.qvh-brand i{width:14px;height:14px;border-radius:50%;background:var(--qvh-accent);box-shadow:0 0 0 7px color-mix(in srgb,var(--qvh-accent) 12%,transparent)}.qvh-counter{border:1px solid #f7fbff33;border-radius:999px;padding:8px 16px;color:#9ab0c4;font-size:clamp(10px,1.58vw,17px);font-weight:850}.qvh-inner section{position:absolute;left:0;right:0;top:5.3%}.qvh-subject{color:var(--qvh-accent);font-size:clamp(11px,1.67vw,18px);font-weight:900;letter-spacing:1.8px}.qvh-title{margin-top:14px;font-size:clamp(28px,5.65vw,61px);font-weight:950;line-height:1.03;letter-spacing:-2.2px}.qvh-clue{position:absolute;left:5.8%;top:20.3%;width:88.4%;height:22.4%;overflow:hidden;border:2px solid color-mix(in srgb,var(--qvh-accent) 55%,transparent);border-radius:34px;background:#f7f7f2;box-shadow:0 26px 70px #0005,0 0 0 10px color-mix(in srgb,var(--qvh-accent) 5%,transparent)}.qvh-flag{width:100%;height:100%;overflow:hidden}.qvh-star{position:absolute;left:50%;top:50%;width:13.2%;aspect-ratio:1;transform:translate(-50%,-50%);clip-path:polygon(50% 0%,61% 35%,98% 35%,68% 56%,79% 92%,50% 70%,21% 92%,32% 56%,2% 35%,39% 35%);filter:drop-shadow(0 4px 4px #0003)}.qvh-sheen{position:absolute;inset:0;background:linear-gradient(120deg,#ffffff3d,transparent 38%,#0002)}.qvh-clue-label{position:absolute;left:24px;top:22px;border-radius:999px;background:#08111fcc;padding:10px 15px;color:#f7fbff;font-size:clamp(10px,1.58vw,17px);font-weight:900;letter-spacing:1.5px}.qvh-reveal-outline{position:absolute;inset:0;border:6px solid #48d597;border-radius:34px;box-shadow:inset 0 0 34px #48d59766;opacity:0}.qvh-instruction{position:absolute;top:44.2%;width:100%;text-align:center;color:#9ab0c4;font-size:clamp(12px,1.95vw,21px);font-weight:750}.qvh-options{position:absolute;left:0;right:0;top:48.4%;display:grid;gap:.8%}.qvh-choice{height:5.65vh;min-height:34px;display:flex;align-items:center;gap:20px;border:2px solid #f7fbff25;border-radius:24px;padding:0 24px;box-shadow:0 10px 24px #0002}.qvh-choice-letter{width:58px;height:58px;flex:0 0 58px;border-radius:16px;display:grid;place-items:center;font-size:29px;font-weight:950}.qvh-choice-text{flex:1;font-size:clamp(17px,2.87vw,31px);font-weight:850;letter-spacing:-.4px}.qvh-choice-check{width:42px;text-align:right;font-size:34px;font-weight:950;color:#48d597}.qvh-timer{position:absolute;left:0;right:0;top:71.4%;display:flex;align-items:center;gap:18px}.qvh-meter{height:12px;flex:1;overflow:hidden;border-radius:999px;background:#ffffff1a}.qvh-meter i{display:block;width:0;height:100%;border-radius:inherit;background:linear-gradient(90deg,var(--qvh-accent),var(--qvh-secondary))}.qvh-timer b{color:var(--qvh-accent);font-size:22px}.qvh-bottom{position:absolute;left:0;right:0;top:80.2%;min-height:8.6%}.qvh-wait,.qvh-answer{height:100%;border:2px solid #f7fbff20;border-radius:26px;padding:22px 26px;background:#101d2fcc;display:flex;align-items:center;justify-content:space-between}.qvh-wait{color:#9ab0c4;font-size:22px;font-weight:750}.qvh-wait b{color:var(--qvh-accent);font-size:20px}.qvh-answer{display:block;border-color:#48d597;background:#48d59712;box-shadow:0 0 0 8px #48d5970b}.qvh-answer-title{color:#48d597;font-size:20px;font-weight:950;letter-spacing:1.6px}.qvh-explanation{margin-top:10px;color:#f7fbff;font-size:clamp(14px,2.13vw,23px);font-weight:700;line-height:1.25}.qvh-cta{position:absolute;left:0;right:0;top:93.4%;display:flex;align-items:center;gap:14px;color:#9ab0c4;font-size:clamp(12px,1.85vw,20px);font-weight:850}.qvh-progress{height:7px;flex:1;overflow:hidden;border-radius:999px;background:#ffffff1a}.qvh-progress i{display:block;width:0;height:100%;background:var(--qvh-accent)}</style></head><body>"
    + maskDefsHtml + "<div id=\"root\" data-composition-id=\"" + escapeHtml(prepared.compositionId) + "\" data-start=\"0\" data-width=\""
    + prepared.width + "\" data-height=\"" + prepared.height + "\" data-duration=\"" + duration + "\"><div id=\"scene\">" + markup
    + "</div></div><script>" + script + "</script></body></html>";
  const portraitSizingStyles = "<style>.qvh-quiz{container-type:size}.qvh-brand{font-size:clamp(12px,1.95cqw,21px)}.qvh-counter{font-size:clamp(10px,1.58cqw,17px)}.qvh-subject{font-size:clamp(11px,1.67cqw,18px)}.qvh-title{font-size:clamp(28px,5.65cqw,61px)}.qvh-clue-label{font-size:clamp(10px,1.58cqw,17px)}.qvh-instruction{font-size:clamp(12px,1.95cqw,21px)}.qvh-choice{height:5.65cqh}.qvh-choice-text{font-size:clamp(17px,2.87cqw,31px)}.qvh-explanation{font-size:clamp(14px,2.13cqw,23px)}.qvh-cta{font-size:clamp(12px,1.85cqw,20px)}.qvh-meter i{width:100%}.qvh-answer{box-shadow:0 0 0 8px #48d59718,0 0 26px #48d5973d}</style>";
  return html.replace("</head>", portraitSizingStyles + landscapeStyles + "</head>");
}
