import path from "node:path";
import { fileURLToPath } from "node:url";
import { writeFile } from "node:fs/promises";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const W = 1920;
const H = 1028;

const C = {
  shell: "#1F1F1F",
  shellText: "#E6E6E6",
  tabbar: "#FFFFFD",
  tabInk: "#2B2B2B",
  tabMutedFill: "#F1F1F1",
  tabActiveFill: "#EAF3D9",
  tabActiveBorder: "#7E9A3E",
  appBg: "#141414",
  strip: "#303030",
  panel: "#262626",
  raised: "#3B3B3B",
  raisedHover: "#454545",
  canvas: "#292929",
  gutter: "#2A2A2A",
  rowAlt: "#262626",
  selected: "#2D2D2D",
  separator: "#404040",
  input: "#1C1C1C",
  accent: "#00C1CD",
  accentMuted: "rgba(0,193,205,0.16)",
  text: "#E0E5E5",
  muted: "#9C9C9C",
  disabled: "#6E6E6E",
  icon: "#C9C9C9",
  onAccent: "#06282B",
  error: "#ED917A",
  playhead: "#F5F5F5",
  grid: "#343434",
  clipVideo: "#263A3E",
  clipImage: "#3A2F4D",
  clipText: "#204653",
  clipAudio: "#263A48",
  clipPassage: "#213B31",
  headVideo: "#00C1CD",
  headImage: "#9B84D6",
  headText: "#00C1CD",
  headAudio: "#5B87A8",
  headPassage: "#4FBF8F",
};
const SANS = "Segoe UI, Arial, sans-serif";
const MONO = "Consolas, 'Cascadia Mono', monospace";

const esc = (value) => String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
function rect(x, y, w, h, fill, { r = 0, stroke = null, sw = 1, opacity = 1 } = {}) {
  const s = stroke ? ` stroke="${stroke}" stroke-width="${sw}"` : "";
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}"${s} opacity="${opacity}"/>`;
}
function line(x1, y1, x2, y2, stroke = C.separator, sw = 1) {
  return `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${stroke}" stroke-width="${sw}"/>`;
}
function text(x, y, value, { size = 13, fill = C.text, weight = 400, anchor = "start", family = SANS } = {}) {
  return `<text x="${x}" y="${y}" fill="${fill}" font-family="${family}" font-size="${size}" font-weight="${weight}" text-anchor="${anchor}">${esc(value)}</text>`;
}
function button(x, y, w, h, label, { fill = C.raised, stroke = null, ink = C.text, size = 12.5, r = 4, weight = 400, align = "center" } = {}) {
  const anchor = align === "left" ? "start" : "middle";
  const tx = align === "left" ? x + 10 : x + w / 2;
  return `${rect(x, y, w, h, fill, { r, stroke })}
    ${text(tx, y + h / 2 + size * 0.36, label, { size, fill: ink, anchor, weight })}`;
}
function icon(x, y, size, body, ink, sw = 1.4) {
  return `<g transform="translate(${x} ${y}) scale(${size / 16})" color="${ink}" stroke="currentColor" fill="none" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round">${body}</g>`;
}
function iconButton(x, y, size, body, { ink = C.icon, fill = "none", pad = 4 } = {}) {
  return `${fill !== "none" ? rect(x, y, size, size, fill, { r: 4 }) : ""}
    ${icon(x + pad, y + pad, size - pad * 2, body, ink)}`;
}
const I = {
  cursor: '<path d="M3 2 L12.5 8.5 L8.5 9.5 L7 14 Z" fill="currentColor" stroke="none"/>',
  menu: '<path d="M2.5 4 H13.5 M2.5 8 H13.5 M2.5 12 H13.5"/>',
  plus: '<path d="M8 3 V13 M3 8 H13"/>',
  lock: '<rect x="4" y="7" width="8" height="6" rx="1"/><path d="M5.5 7 V5.5 a2.5 2.5 0 0 1 5 0 V7"/>',
  eye: '<path d="M2 8 C4.5 4.5 11.5 4.5 14 8 C11.5 11.5 4.5 11.5 2 8 Z"/><circle cx="8" cy="8" r="1.8" fill="currentColor" stroke="none"/>',
  speaker: '<path d="M3 6 H6 L10 3 V13 L6 10 H3 Z" fill="currentColor" stroke="none"/><path d="M11.5 5.5 a3.5 3.5 0 0 1 0 5"/>',
  kebab: '<circle cx="8" cy="4" r="1" fill="currentColor" stroke="none"/><circle cx="8" cy="8" r="1" fill="currentColor" stroke="none"/><circle cx="8" cy="12" r="1" fill="currentColor" stroke="none"/>',
  trash: '<path d="M3.5 4.5 H12.5 M6.5 4.5 V3.5 H9.5 V4.5"/><path d="M4.8 4.5 L5.5 13 H10.5 L11.2 4.5"/><path d="M7 7 V11 M9 7 V11"/>',
  split: '<circle cx="5" cy="11" r="1.6"/><circle cx="11" cy="11" r="1.6"/><path d="M6.2 9.8 L12 3.5 M9.8 9.8 L4 3.5"/>',
  ripple: '<path d="M4 4 V12 M7 4 V12"/><path d="M9.5 8 H14 M11.5 6 L14 8 L11.5 10"/>',
  frameBack: '<path d="M4 4 V12 M13 8 H6 M9 5 L6 8 L9 11"/>',
  frameForward: '<path d="M12 4 V12 M3 8 H10 M7 5 L10 8 L7 11"/>',
  undo: '<path d="M4 6 H10.5 a3.5 3.5 0 0 1 0 7 H6"/><path d="M6.5 3.5 L4 6 L6.5 8.5"/>',
  redo: '<path d="M12 6 H5.5 a3.5 3.5 0 0 0 0 7 H10"/><path d="M9.5 3.5 L12 6 L9.5 8.5"/>',
  mic: '<rect x="6" y="2.5" width="4" height="7" rx="2"/><path d="M4.5 8.5 a3.5 3.5 0 0 0 7 0 M8 12 V14"/>',
  magnet: '<path d="M4.5 3.5 V8 a3.5 3.5 0 0 0 7 0 V3.5" stroke-width="2.2"/><path d="M3.5 2.5 H6.5 M9.5 2.5 H12.5" stroke-width="2.2"/>',
  link: '<rect x="2.5" y="6.5" width="6" height="4" rx="2"/><rect x="7.5" y="5.5" width="6" height="4" rx="2"/>',
  zoomOut: '<circle cx="7" cy="7" r="3.8"/><path d="M9.8 9.8 L13.5 13.5 M5 7 H9"/>',
  zoomIn: '<circle cx="7" cy="7" r="3.8"/><path d="M9.8 9.8 L13.5 13.5 M5 7 H9 M7 5 V9"/>',
  fit: '<path d="M3 6 V3 H6 M10 3 H13 V6 M13 10 V13 H10 M6 13 H3 V10"/>',
  play: '<path d="M5 3 L13 8 L5 13 Z" fill="currentColor" stroke="none"/>',
  stop: '<rect x="4" y="4" width="8" height="8" rx="1" fill="currentColor" stroke="none"/>',
};
function chevron(x, y) {
  return `<path d="M${x + 2} ${y - 5} L${x + 7} ${y} L${x + 2} ${y + 5}" fill="none" stroke="${C.muted}" stroke-width="1.5"/>`;
}
function separator(x, y, h = 20) {
  return line(x, y, x, y + h, C.separator);
}

function shell() {
  const parts = [];
  parts.push(rect(0, 0, W, 37, C.shell));
  parts.push(rect(10, 8, 20, 20, "#2E2E2E", { r: 4 }));
  parts.push(text(20, 23, "e", { size: 13, fill: C.shellText, anchor: "middle", weight: 600 }));
  [50, 156, 264, 373].forEach((x, index) => {
    parts.push(text(x, 23, ["Fichier", "Modifier", "Affichage", "Aide"][index], { size: 12.5, fill: C.shellText }));
  });
  ["—", "▭", "✕"].forEach((glyph, index) => {
    parts.push(text(1758 + index * 46, 23, glyph, { size: 13, fill: C.shellText, anchor: "middle" }));
  });
  parts.push(text(1900, 23, "✕", { size: 13, fill: C.shellText, anchor: "middle" }));
  parts.push(rect(0, 38, W, 40, C.tabbar));
  parts.push(rect(16, 42, 196, 30, C.tabActiveFill, { r: 4, stroke: C.tabActiveBorder }));
  parts.push(text(30, 61, "Espace · Studio de montage", { size: 12.5, fill: "#4E5A25" }));
  parts.push(text(196, 61, "▾", { size: 10, fill: "#4E5A25", anchor: "middle" }));
  parts.push(rect(243, 42, 275, 30, C.tabMutedFill, { r: 4, stroke: "#DADADA" }));
  parts.push(text(257, 61, "Diagnostic natif — fixture synthétique", { size: 12.5, fill: C.tabInk }));
  parts.push(text(503, 61, "▾", { size: 10, fill: C.tabInk, anchor: "middle" }));
  parts.push(rect(530, 42, 26, 30, C.tabMutedFill, { r: 4, stroke: "#DADADA" }));
  parts.push(text(543, 61, "+", { size: 15, fill: C.tabInk, anchor: "middle" }));
  parts.push(rect(572, 42, 214, 30, C.tabActiveFill, { r: 4, stroke: C.tabActiveBorder }));
  parts.push(text(590, 61, "▶", { size: 10, fill: "#53751F" }));
  parts.push(text(610, 61, "Studio de montage", { size: 12.5, fill: "#40501F" }));
  parts.push(text(766, 61, "✕", { size: 10, fill: "#53751F", anchor: "middle" }));
  parts.push(text(810, 61, "▭", { size: 12, fill: C.tabInk, anchor: "middle" }));
  parts.push(text(838, 61, "Projets", { size: 12.5, fill: C.tabInk }));
  parts.push(text(922, 61, "✕", { size: 10, fill: "#777777", anchor: "middle" }));
  parts.push(text(966, 61, "▭", { size: 12, fill: C.tabInk, anchor: "middle" }));
  parts.push(text(996, 61, "Nouvelle production", { size: 12.5, fill: C.tabInk }));
  parts.push(text(1131, 61, "✕", { size: 10, fill: "#777777", anchor: "middle" }));
  return parts.join("");
}

function studioHeader(subtitle) {
  const parts = [];
  parts.push(rect(0, 78, W, 44, C.appBg));
  parts.push(text(16, 104, "Studio de montage", { size: 15, weight: 600 }));
  parts.push(text(16 + 15 * 8.2 + 12, 104, subtitle, { size: 11, fill: C.muted }));
  parts.push(iconButton(1482, 88, 28, I.menu, { ink: C.icon }));
  parts.push(button(1520, 88, 136, 28, "Importer des médias"));
  parts.push(button(1662, 88, 84, 28, "Bibliothèque"));
  parts.push(button(1754, 88, 150, 28, "Exporter la timeline", { fill: "#2E2E2E", ink: C.disabled }));
  return parts.join("");
}

function viewNav(activeIndex) {
  const items = [
    ["Montage vidéo", 16, 112],
    ["Frame sélectionnée", 140, 160],
    ["Lecteur vidéo", 312, 146],
    ["Timeline", 470, 92],
    ["Texte & audio", 574, 118],
  ];
  const parts = [rect(0, 122, W, 34, C.strip), line(0, 155, W, 155, C.separator)];
  items.forEach(([label, x, w], index) => {
    const active = index === activeIndex;
    parts.push(text(x + 10, 144, label, { size: 12.5, fill: active ? "#FFFFFF" : C.muted, weight: active ? 600 : 400 }));
    if (active) parts.push(rect(x + 6, 152, w - 12, 2, C.accent, { r: 1 }));
  });
  return parts.join("");
}

function compositionBar(kind) {
  const parts = [rect(0, 156, W, 38, C.strip)];
  if (kind === "timeline") {
    parts.push(text(16, 180, "Timeline de composition", { size: 12.5, weight: 600 }));
    parts.push(text(184, 180, "Montage multi-assets", { size: 11, fill: C.muted }));
    parts.push(separator(310, 163, 24));
    parts.push(button(326, 163, 84, 24, "Enregistrer", { fill: "none", stroke: C.separator, ink: C.disabled, size: 11.5 }));
    parts.push(button(420, 163, 125, 24, "▶ Rendre la vidéo", { fill: "#2E2E2E", ink: C.disabled, size: 11.5 }));
    parts.push(text(556, 179, "Enregistré", { size: 11, fill: C.muted }));
    parts.push(button(623, 163, 58, 24, "Médias", { fill: "none", stroke: C.separator, ink: C.muted, size: 11.5 }));
    parts.push(button(694, 163, 78, 24, "Séquences", { fill: "none", stroke: C.separator, ink: C.muted, size: 11.5 }));
    parts.push(button(785, 163, 78, 24, "Inspecteur", { fill: "none", stroke: C.separator, ink: C.muted, size: 11.5 }));
  } else {
    parts.push(text(16, 180, "Texte & audio", { size: 14, weight: 600 }));
    parts.push(text(115, 180, "Texte et audio — fixture", { size: 11, fill: C.muted }));
    parts.push(separator(237, 163, 24));
    parts.push(button(251, 163, 66, 24, "Annuler", { fill: C.raised, ink: C.disabled, size: 11.5 }));
    parts.push(button(327, 163, 60, 24, "Rétablir", { fill: C.raised, ink: C.disabled, size: 11.5 }));
    parts.push(button(402, 163, 84, 24, "Enregistrer", { fill: C.raised, ink: C.disabled, size: 11.5 }));
    parts.push(button(496, 163, 125, 24, "▶ Rendre la vidéo", { fill: C.raised, ink: C.text, size: 11.5 }));
    parts.push(text(632, 179, "Enregistré", { size: 11, fill: C.muted }));
  }
  return parts.join("");
}

function panelHeader(x, y, w, label, { right = "" } = {}) {
  return `${rect(x, y, w, 32, C.strip)}${text(x + 12, y + 21, label, { size: 11.5, fill: C.text, weight: 600 })}${right}`;
}

function previewPanel(x, y, w, h, { timecode = "00:09.000 / 00:16.000", playerW = 540, playerH = 304 } = {}) {
  const parts = [];
  parts.push(rect(x, y, w, h, C.panel, { r: 4, stroke: C.separator }));
  parts.push(panelHeader(x + 1, y + 1, w - 2, "APERÇU DU MONTAGE",
    { right: `${text(x + w - 190, y + 21, "1920 × 1080", { size: 11, fill: C.muted })}${button(x + w - 118, y + 7, 74, 20, "Agrandir", { fill: C.raised, ink: C.text, size: 11 })}` }));
  const px = x + (w - playerW) / 2;
  const py = y + 32 + (h - 32 - 62 - playerH) / 2;
  parts.push(rect(px, py, playerW, playerH, "#000000", { stroke: C.separator }));
  const tY = y + h - 36;
  parts.push(iconButton(x + 12, tY, 30, I.play, { ink: C.text, fill: C.raised, pad: 9 }));
  parts.push(iconButton(x + 48, tY, 30, I.stop, { ink: C.text, fill: C.raised, pad: 9 }));
  parts.push(rect(x + 88, tY + 11, 140, 4, C.separator, { r: 2 }));
  parts.push(rect(x + 88, tY + 11, 84, 4, C.accent, { r: 2 }));
  parts.push(rect(x + 166, tY + 5, 10, 16, C.text, { r: 2 }));
  parts.push(text(x + w / 2, tY + 18, timecode, { size: 11, fill: C.muted, family: MONO, anchor: "middle" }));
  parts.push(rect(x + w / 2 - 24, y + h - 10, 48, 5, C.separator, { r: 2.5 }));
  return parts.join("");
}

function timelineToolbar(x, y) {
  const parts = [rect(x, y, 1886, 32, C.panel)];
  parts.push(iconButton(x + 12, y + 2, 32, I.plus, { ink: C.text, fill: "#333333", pad: 8 }));
  parts.push(button(x + 50, y + 5, 63, 22, "＋ Calque", { fill: "#333333", ink: C.icon, size: 11, r: 3 }));
  parts.push(iconButton(x + 118, y + 4, 24, I.cursor, { ink: C.icon, pad: 5 }));
  parts.push(separator(x + 152, y + 6, 20));
  parts.push(iconButton(x + 158, y + 4, 24, I.undo, { ink: C.disabled, pad: 4 }));
  parts.push(iconButton(x + 184, y + 4, 24, I.redo, { ink: C.disabled, pad: 4 }));
  parts.push(separator(x + 220, y + 6, 20));
  parts.push(iconButton(x + 226, y + 4, 24, I.split, { ink: C.disabled, pad: 4 }));
  parts.push(iconButton(x + 256, y + 4, 24, I.trash, { ink: C.disabled, pad: 4 }));
  parts.push(iconButton(x + 286, y + 4, 24, I.ripple, { ink: C.disabled, pad: 4 }));
  parts.push(separator(x + 322, y + 6, 20));
  parts.push(iconButton(x + 328, y + 4, 24, I.frameBack, { ink: C.icon, pad: 4 }));
  parts.push(rect(x + 358, y + 4, 86, 24, C.input, { r: 4, stroke: C.separator }));
  parts.push(text(x + 401, y + 20, "9.000 s", { size: 11.5, fill: C.text, family: MONO, anchor: "middle" }));
  parts.push(iconButton(x + 452, y + 4, 24, I.frameForward, { ink: C.icon, pad: 4 }));
  parts.push(separator(x + 486, y + 6, 20));
  parts.push(iconButton(x + 492, y + 4, 24, I.mic, { ink: C.icon, pad: 4 }));
  parts.push(iconButton(x + 520, y + 4, 24, I.magnet, { ink: C.icon, pad: 4 }));
  parts.push(iconButton(x + 548, y + 4, 24, I.link, { ink: C.disabled, pad: 4 }));
  parts.push(separator(x + 584, y + 6, 20));
  parts.push(iconButton(x + 590, y + 4, 24, I.zoomOut, { ink: C.disabled, pad: 4 }));
  parts.push(rect(x + 620, y + 14, 86, 4, C.separator, { r: 2 }));
  parts.push(rect(x + 622, y + 9, 8, 14, C.icon, { r: 2 }));
  parts.push(iconButton(x + 712, y + 4, 24, I.zoomIn, { ink: C.icon, pad: 4 }));
  parts.push(iconButton(x + 742, y + 4, 24, I.fit, { ink: C.disabled, pad: 4 }));
  return parts.join("");
}

function ruler(x, y, w, { start = 0, end = 16 } = {}) {
  const parts = [rect(x, y, w, 24, C.canvas), line(x, y + 23, x + w, y + 23, C.separator)];
  const pxPer = w / (end - start);
  for (let second = start; second <= end; second += 1) {
    const px = x + (second - start) * pxPer;
    parts.push(line(px, y + 8, px, y + 22, "#5A5A5A"));
    const label = `00:${String(second % 60).padStart(2, "0")}.000`;
    if (px + label.length * 5.4 < x + w - 6) {
      parts.push(text(px + 4, y + 20, label, { size: 10, fill: C.muted, family: MONO }));
    }
  }
  return parts.join("");
}

function clip(x, y, w, h, label, { body, head, selected = false, waveform = false } = {}) {
  const parts = [rect(x, y, w, h, body, { r: 4, stroke: selected ? C.accent : C.separator })];
  parts.push(rect(x, y, w, 3, head, { r: 2 }));
  parts.push(text(x + 8, y + 17, label, { size: 11, fill: C.text }));
  if (waveform) {
    const count = Math.max(6, Math.floor((w - 16) / 5));
    for (let index = 0; index < count; index += 1) {
      const px = x + 8 + index * ((w - 16) / count);
      const amplitude = 3 + ((index * 7) % 8);
      parts.push(line(px, y + h - 8 - amplitude, px, y + h - 8 + amplitude, head, 1));
    }
  }
  return parts.join("");
}

function timelineView() {
  const parts = [rect(0, 0, W, H, C.appBg), shell(), studioHeader("Montage vidéo · Timeline"), viewNav(3), compositionBar("timeline")];
  parts.push(previewPanel(16, 198, 1888, 448));
  parts.push(rect(16, 652, 1888, 368, C.panel, { r: 4, stroke: C.separator }));
  parts.push(timelineToolbar(17, 653));
  const gut = 175;
  const left = 192;
  const right = 1903;
  parts.push(rect(17, 686, 1886, 333, C.panel));
  parts.push(rect(17, 686, gut, 333, C.gutter));
  parts.push(line(17 + gut, 686, 17 + gut, 1019, C.separator));
  parts.push(ruler(left, 686, right - left, { end: 16 }));
  const rowY = 714;
  parts.push(rect(left, rowY, right - left, 78, C.canvas));
  parts.push(line(17, rowY + 78, 1903, rowY + 78, C.separator));
  ["menu", "lock", "eye", "speaker"].forEach((name, index) => {
    parts.push(iconButton(30 + index * 22, rowY + 30, 20, I[name], { ink: C.muted, pad: 3 }));
  });
  parts.push(iconButton(120, rowY + 30, 20, I.kebab, { ink: C.muted, pad: 3 }));
  parts.push(text(140, rowY + 46, "Calque 1", { size: 12, fill: C.muted }));
  const span = right - left;
  const px = (t) => left + (t / 16) * span;
  const clipY = rowY + 6;
  const clipH = 66;
  parts.push(clip(px(0), clipY, px(4) - px(0) - 1, clipH, "VIDÉO · Plan vidéo.mp4", { body: C.clipVideo, head: C.headVideo }));
  parts.push(clip(px(4) + 1, clipY, px(8) - px(4) - 2, clipH, "IMAGE · Visuel photo.png", { body: C.clipImage, head: C.headImage }));
  parts.push(clip(px(8) + 1, clipY, px(12) - px(8) - 2, clipH, "TEXTE · Titre sur la même piste", { body: C.clipText, head: C.headText }));
  parts.push(clip(px(12) + 1, clipY, px(16) - px(12) - 2, clipH, "AUDIO · Ambiance.wav", { body: C.clipAudio, head: C.headAudio, waveform: true }));
  const playX = px(9);
  parts.push(rect(playX - 5, 686, 11, 5, C.playhead, { r: 2 }));
  parts.push(line(playX, 691, playX, rowY + 78, C.playhead, 1));
  parts.push(rect(1894, 692, 6, 66, C.separator, { r: 3 }));
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${parts.join("")}</svg>`;
}

function scriptPanel(x, y, w, h) {
  const parts = [rect(x, y, w, h, C.panel, { r: 4, stroke: C.separator })];
  parts.push(panelHeader(x + 1, y + 1, w - 2, "SCRIPT SOURCE"));
  parts.push(rect(x + 12, y + 44, w - 24, 206, C.input, { r: 4, stroke: C.separator }));
  parts.push(text(x + 22, y + 68, "La bouteille semble ordinaire. Un détail change tout.", { size: 13 }));
  parts.push(text(x + 22, y + 86, "Regardez bien.", { size: 13 }));
  parts.push(text(x + 12, y + 270, "Passages", { size: 12.5, weight: 600 }));
  parts.push(button(x + 84, y + 254, 82, 22, "＋ Passage", { fill: C.raised, ink: C.icon, size: 11 }));
  parts.push(text(x + 30, y + 302, "À revoir  ·  Un détail change tout.", { size: 12.5 }));
  parts.push(text(x + 16, y + 323, "2.5–4 s · timing importé", { size: 10.5, fill: C.muted }));
  parts.push(button(x + 16, y + 336, 240, 22, "détail · groupe fixture-group 2.8–3.15 s", { fill: C.raised, ink: C.text, size: 10.5, align: "left" }));
  parts.push(button(x + 16, y + 366, 168, 22, "Groupe fixture-group · 1 mots", { fill: C.raised, ink: C.text, size: 10.5, align: "left" }));
  parts.push(line(x + 1, y + h - 24, x + w - 1, y + h - 24, C.separator));
  return parts.join("");
}

function inspectorPanel(x, y, w, h) {
  const parts = [rect(x, y, w, h, C.panel, { r: 4, stroke: C.separator })];
  parts.push(panelHeader(x + 1, y + 1, w - 2, "INSPECTEUR"));
  ["Compréhension", "Texte & mouvement", "Son", "Revue"].forEach((label, index) => {
    const rowY = y + 33 + index * 40;
    parts.push(text(x + 30, rowY + 25, label, { size: 12.5, fill: C.text }));
    parts.push(chevron(x + 14, rowY + 20));
    parts.push(line(x + 1, rowY + 40, x + w - 1, rowY + 40, C.separator));
  });
  return parts.join("");
}

function partitionPanel(x, y, w, h) {
  const parts = [rect(x, y, w, h, C.panel, { r: 4, stroke: C.separator })];
  parts.push(panelHeader(x + 1, y + 1, w - 2, "PARTITION TEMPORALE",
    { right: text(x + w - 12, y + 21, "Curseur · 3.000 s", { size: 11, fill: C.muted, anchor: "end" }) }));
  const rulerY = y + 36;
  const left = x + 1;
  const right = x + w - 1;
  const span = right - left;
  const duration = 10;
  const px = (seconds) => left + (seconds / duration) * span;
  parts.push(rect(left, rulerY, span, 22, C.canvas));
  for (const second of [0, 5, 10]) {
    const tickX = px(second);
    parts.push(line(tickX, rulerY + 4, tickX, rulerY + 21, "#3A4647"));
    if (second < duration) {
      parts.push(text(tickX + 4, rulerY + 17, `${second}s`, { size: 10.5, fill: C.muted, family: MONO }));
    }
  }
  const rows = [
    "Passages",
    "Texte · narration",
    "Sous-titres",
    "Texte graphique",
    "Voix",
    "Musique",
    "Effets sonores",
  ];
  const rowH = 30;
  const top = rulerY + 22;
  rows.forEach((label, index) => {
    const rowY = top + index * rowH;
    parts.push(rect(left, rowY, span, rowH, index % 2 === 0 ? C.canvas : C.rowAlt));
    parts.push(line(left, rowY + rowH, right, rowY + rowH, C.separator));
    parts.push(text(left + 12, rowY + 19, label, { size: 11.5, fill: C.muted }));
  });
  const lane = (index) => ({ y: top + index * rowH + 4, h: 22 });
  parts.push(clip(px(2.5), lane(0).y, px(4) - px(2.5), lane(0).h, "Un détail change tout", { body: C.clipPassage, head: C.headPassage }));
  parts.push(clip(px(0), lane(1).y, px(5) - px(0), lane(1).h, "La bouteille semble ordinaire.", { body: C.clipText, head: C.headText }));
  parts.push(clip(px(1.5), lane(2).y, px(5) - px(1.5), lane(2).h, "Regardez bien.", { body: C.clipText, head: C.headText }));
  parts.push(clip(px(2.5), lane(3).y, px(4) - px(2.5), lane(3).h, "Un détail change tout", { body: C.clipText, head: C.headText }));
  const playX = px(3);
  parts.push(rect(playX - 5, rulerY - 4, 11, 5, C.playhead, { r: 2 }));
  parts.push(line(playX, rulerY + 1, playX, top + rows.length * rowH, C.playhead));
  return parts.join("");
}

function textAudioView() {
  const parts = [rect(0, 0, W, H, C.appBg), shell(), studioHeader("Texte & audio · atelier de narration, mouvement et son"), viewNav(4), compositionBar("textAudio")];
  parts.push(scriptPanel(16, 198, 370, 492));
  parts.push(previewPanel(404, 198, 968, 492, { timecode: "00:03.000 / 00:05.000", playerW: 654, playerH: 367 }));
  parts.push(inspectorPanel(1382, 198, 522, 492));
  parts.push(partitionPanel(16, 706, 1888, 308));
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${parts.join("")}</svg>`;
}

const outputs = [
  ["timeline-restyle-1920x1028", timelineView()],
  ["text-audio-restyle-1920x1028", textAudioView()],
];
for (const [name, svg] of outputs) {
  await writeFile(path.join(here, `${name}.svg`), svg, "utf8");
  await sharp(Buffer.from(svg)).png().toFile(path.join(here, `${name}.png`));
  console.log(`wrote ${name}.png`);
}
