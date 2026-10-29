import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const BASE = path.join(ROOT, "baseline");
const TRACK = path.join(BASE, "user-trackcontent-montage-1919x1031.png");
const CAPCUT = path.join(BASE, "user-capcut-reference-1919x1025.png");
const NATIVE = path.join(BASE, "diagnostic-b95afc-editing-studio-montage-video-1920x1080.png");
const source = await readFile(TRACK);
const capcut = await readFile(CAPCUT);
const nativeCapture = await readFile(NATIVE);
const metadata = await sharp(source).metadata();
if (metadata.width !== 1919 || metadata.height !== 1031) throw new Error("Capture Track Content inattendue.");
const shell = await sharp(nativeCapture).extract({ left: 0, top: 0, width: 1919, height: 78 }).png().toBuffer();
const frame = await sharp(source).extract({ left: 906, top: 376, width: 147, height: 262 }).png().toBuffer();
const timelineFrame = await sharp(source).extract({ left: 906, top: 475, width: 147, height: 82 }).png().toBuffer();
const shell64 = shell.toString("base64");
const frame64 = frame.toString("base64");
const timelineFrame64 = timelineFrame.toString("base64");

const C = {
  bg: "#141414", strip: "#303030", panel: "#262626", raised: "#3B3B3B", canvas: "#292929",
  gutter: "#2A2A2A", row: "#2D2D2D", border: "#404040", accent: "#00C1CD", accentDim: "#1C4245",
  text: "#E0E5E5", muted: "#A6A6A6", disabled: "#777D7D", icon: "#C9C9C9", error: "#ED917A",
  errorBg: "#352724", clip: "#263A3E", clipTop: "#1D2E31", white: "#F4F6F6",
};

function esc(value) {
  return String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}
function rect(x, y, w, h, fill, stroke = "none", r = 0, sw = 1, extra = "") {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}" ${extra}/>`;
}
function line(x1, y1, x2, y2, color = C.border, sw = 1) {
  return `<path d="M${x1} ${y1}L${x2} ${y2}" fill="none" stroke="${color}" stroke-width="${sw}"/>`;
}
function text(x, y, value, size = 13, color = C.text, weight = 400, anchor = "start", extra = "") {
  return `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="${color}" text-anchor="${anchor}" dominant-baseline="middle" ${extra}>${esc(value)}</text>`;
}
function button(x, y, w, label, { fill = C.raised, color = C.text, stroke = C.border, h = 31, size = 13, disabled = false, strong = false } = {}) {
  return `${rect(x, y, w, h, fill, stroke, 6)}${text(x + w / 2, y + h / 2 + 0.5, label, size, disabled ? C.disabled : color, strong ? 600 : 400, "middle")}`;
}
function pill(x, y, w, label, { fill = C.canvas, color = C.text, stroke = C.border, h = 27, size = 12, disabled = false } = {}) {
  return `${rect(x, y, w, h, fill, stroke, 5)}${text(x + w / 2, y + h / 2, label, size, disabled ? C.disabled : color, 400, "middle")}`;
}
function iconButton(x, y, kind, active = false, disabled = false) {
  const color = disabled ? C.disabled : C.icon;
  const back = active ? rect(x, y, 28, 28, C.accentDim, "#23585C", 5) : "";
  const cx = x + 14, cy = y + 14;
  const paths = {
    pointer: `<path d="M${x + 8} ${y + 5}L${x + 8} ${y + 20}L${x + 12} ${y + 16}L${x + 15} ${y + 23}L${x + 18} ${y + 22}L${x + 15} ${y + 15}L${x + 21} ${y + 15}Z" fill="${color}"/>`,
    undo: `<path d="M${x + 8} ${y + 10}H${x + 14}Q${x + 21} ${y + 10} ${x + 21} ${y + 17}V${y + 19}M${x + 8} ${y + 10}L${x + 12} ${y + 6}M${x + 8} ${y + 10}L${x + 12} ${y + 14}" fill="none" stroke="${color}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>`,
    redo: `<path d="M${x + 20} ${y + 10}H${x + 14}Q${x + 7} ${y + 10} ${x + 7} ${y + 17}V${y + 19}M${x + 20} ${y + 10}L${x + 16} ${y + 6}M${x + 20} ${y + 10}L${x + 16} ${y + 14}" fill="none" stroke="${color}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>`,
    split: `<circle cx="${x + 9}" cy="${y + 8}" r="2.5" fill="none" stroke="${color}"/><circle cx="${x + 19}" cy="${y + 8}" r="2.5" fill="none" stroke="${color}"/><path d="M${x + 10} ${y + 10}L${x + 18} ${y + 21}M${x + 18} ${y + 10}L${x + 10} ${y + 21}" stroke="${color}" stroke-width="1.3"/>`,
    delete: `<path d="M${x + 8} ${y + 9}H${x + 20}M${x + 10} ${y + 10}L${x + 11} ${y + 21}H${x + 17}L${x + 18} ${y + 10}M${x + 12} ${y + 6}H${x + 16}" fill="none" stroke="${color}" stroke-width="1.5" stroke-linecap="round"/>`,
    ripple: `<path d="M${x + 6} ${y + 8}H${x + 22}M${x + 6} ${y + 13}H${x + 17}M${x + 6} ${y + 18}H${x + 12}M${x + 18} ${y + 16}L${x + 22} ${y + 20}L${x + 18} ${y + 23}" fill="none" stroke="${color}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>`,
    back: `<path d="M${x + 19} ${y + 7}L${x + 10} ${y + 14}L${x + 19} ${y + 21}M${x + 8} ${y + 7}V${y + 21}" fill="none" stroke="${color}" stroke-width="1.5" stroke-linejoin="round"/>`,
    forward: `<path d="M${x + 9} ${y + 7}L${x + 18} ${y + 14}L${x + 9} ${y + 21}M${x + 20} ${y + 7}V${y + 21}" fill="none" stroke="${color}" stroke-width="1.5" stroke-linejoin="round"/>`,
    mic: `<rect x="${x + 11}" y="${y + 5}" width="6" height="12" rx="3" fill="none" stroke="${color}" stroke-width="1.5"/><path d="M${x + 8} ${y + 14}V${y + 15}A6 6 0 0 0 ${x + 20} ${y + 15}V${y + 14}M${cx} ${y + 21}V${y + 24}M${x + 10} ${y + 24}H${x + 18}" fill="none" stroke="${color}" stroke-width="1.4" stroke-linecap="round"/>`,
    magnet: `<path d="M${x + 7} ${y + 7}V${y + 15}A7 7 0 0 0 ${x + 21} ${y + 15}V${y + 7}H${x + 16}V${y + 14}A2 2 0 0 1 ${x + 12} ${y + 14}V${y + 7}Z" fill="none" stroke="${active ? C.accent : color}" stroke-width="1.5"/>`,
    link: `<path d="M${x + 10} ${y + 17}L${x + 8} ${y + 19}A4 4 0 0 1 ${x + 2} ${y + 13}L${x + 6} ${y + 9}A4 4 0 0 1 ${x + 12} ${y + 9}M${x + 18} ${y + 11}L${x + 20} ${y + 9}A4 4 0 0 1 ${x + 26} ${y + 15}L${x + 22} ${y + 19}A4 4 0 0 1 ${x + 16} ${y + 19}M${x + 10} ${y + 14}H${x + 18}" fill="none" stroke="${active ? C.accent : color}" stroke-width="1.4" stroke-linecap="round"/>`,
    zoomOut: `<circle cx="${x + 12}" cy="${y + 12}" r="6" fill="none" stroke="${color}" stroke-width="1.4"/><path d="M${x + 17} ${y + 17}L${x + 22} ${y + 22}M${x + 9} ${y + 12}H${x + 15}" stroke="${color}" stroke-width="1.4" stroke-linecap="round"/>`,
    zoomIn: `<circle cx="${x + 12}" cy="${y + 12}" r="6" fill="none" stroke="${color}" stroke-width="1.4"/><path d="M${x + 17} ${y + 17}L${x + 22} ${y + 22}M${x + 9} ${y + 12}H${x + 15}M${x + 12} ${y + 9}V${x + 15}" stroke="${color}" stroke-width="1.4" stroke-linecap="round"/>`,
    fit: `<path d="M${x + 7} ${y + 11}V${y + 7}H${x + 11}M${x + 17} ${y + 7}H${x + 21}V${y + 11}M${x + 21} ${y + 17}V${y + 21}H${x + 17}M${x + 11} ${y + 21}H${x + 7}V${y + 17}" fill="none" stroke="${color}" stroke-width="1.4" stroke-linecap="round"/>`,
    eye: `<path d="M${x + 4} ${cy}Q${cx} ${y + 5} ${x + 24} ${cy}Q${cx} ${y + 23} ${x + 4} ${cy}Z" fill="none" stroke="${color}" stroke-width="1.3"/><circle cx="${cx}" cy="${cy}" r="2.5" fill="${color}"/>`,
    lock: `<rect x="${x + 7}" y="${y + 12}" width="14" height="11" rx="2" fill="none" stroke="${color}" stroke-width="1.3"/><path d="M${x + 10} ${y + 12}V${y + 9}A4 4 0 0 1 ${x + 18} ${y + 9}V${y + 12}" fill="none" stroke="${color}" stroke-width="1.3"/>`,
    sound: `<path d="M${x + 6} ${y + 11}H${x + 10}L${x + 16} ${y + 7}V${y + 21}L${x + 10} ${y + 17}H${x + 6}Z" fill="none" stroke="${color}" stroke-width="1.3"/><path d="M${x + 19} ${y + 11}Q${x + 23} ${cy} ${x + 19} ${y + 17}" fill="none" stroke="${color}" stroke-width="1.3"/>`,
    visibility: `<g fill="none" stroke="${color}" stroke-width="1"><rect x="${x + 5}" y="${y + 5}" width="4" height="4" rx=".4"/><path d="M${x + 12} ${y + 7}H${x + 23}M${x + 12} ${y + 12}H${x + 23}M${x + 12} ${y + 17}H${x + 23}M${x + 12} ${y + 22}H${x + 23}"/><path d="M${x + 5} ${y + 11}L${x + 6.5} ${y + 12.5}L${x + 9} ${y + 9.5}M${x + 5} ${y + 16}L${x + 6.5} ${y + 17.5}L${x + 9} ${y + 14.5}M${x + 5} ${y + 21}L${x + 6.5} ${y + 22.5}L${x + 9} ${y + 19.5}"/></g>`,
  };
  const key = kind === "deleteGap" || kind === "deleteRipple" ? (kind === "deleteGap" ? "delete" : "ripple") : kind;
  const pathSvg = paths[key] || "";
  if (kind === "deleteGap") return `${back}${pathSvg}`;
  if (kind === "deleteRipple") return `${back}${pathSvg}`;
  return `${back}${pathSvg}`;
}
function panel(x, y, w, h) {
  return rect(x, y, w, h, C.panel, C.border, 8);
}
function tab(x, y, w, label, selected) {
  return `${rect(x, y, w, 32, selected ? C.accentDim : C.panel, selected ? C.accent : C.panel, 5)}${text(x + w / 2, y + 16, label, 13, selected ? C.accent : C.muted, selected ? 600 : 400, "middle")}`;
}

function screen(state) {
  const isEmpty = state === "empty";
  const isError = state === "error";
  const W = 1919, H = 1031;
  const top = isError ? 218 : 181;
  const panelBottom = 631;
  const panelH = panelBottom - top;
  const L = { x: 12, w: 632 };
  const M = { x: 654, w: 655 };
  const R = { x: 1319, w: 588 };
  const timeline = { x: 8, y: 647, w: 1903, h: 364 };
  const playerH = Math.min(350, panelH - 104);
  const playerW = Math.round(playerH * 9 / 16);
  const playerY = top + 59;
  const playerX = M.x + Math.round((M.w - playerW) / 2);
  const svg = [];
  svg.push(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">`);
  svg.push(`<defs>
    <clipPath id="thumb-clip"><rect x="${L.x + 15}" y="${top + 183}" width="74" height="56" rx="3"/></clipPath>
    <clipPath id="player-clip"><rect x="${playerX}" y="${playerY}" width="${playerW}" height="${playerH}" rx="1"/></clipPath>
    <clipPath id="timeline-clip"><rect x="176" y="730" width="1724" height="78" rx="2"/></clipPath>
    <filter id="soft-shadow" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="3" stdDeviation="5" flood-color="#000000" flood-opacity=".35"/></filter>
  </defs>`);
  svg.push(rect(0, 0, W, H, C.bg));
  svg.push(`<image href="data:image/png;base64,${shell64}" x="0" y="0" width="1919" height="78"/>`);
  svg.push(`<g transform="translate(0,7)">`);
  svg.push(rect(0, 78, W, 45, "#282828"));
  svg.push(line(0, 122, W, 122, C.border));
  svg.push(rect(18, 78, 152, 43, "#303030", "none", 3));
  svg.push(text(94, 101, "Montage vidéo", 14, C.text, 600, "middle"));
  svg.push(rect(18, 118, 152, 3, C.accent, "none", 1));
  svg.push(text(197, 100, "Frame sélectionnée", 13, C.muted));
  svg.push(text(366, 100, "Timeline", 13, C.muted));
  svg.push(text(462, 100, "Texte & audio", 13, C.muted));
  svg.push(rect(0, 123, W, 49, C.strip));
  svg.push(line(0, 171, W, 171, C.border));
  svg.push(text(22, 139, "Expérience avec une bouteille Mirinda", 15, C.text, 600));
  svg.push(line(348, 130, 348, 163, "#555555"));
  svg.push(text(366, 139, "Montage vidéo", 13, C.text, 600));
  svg.push(text(481, 139, "Montage des rushs", 12, C.muted));
  svg.push(button(1198, 129, 94, "Enregistrer", { fill: "#282828", color: C.disabled, stroke: "#353535", h: 31, size: 12, disabled: true }));
  svg.push(text(1301, 145, "Enregistré", 11, C.muted));
  svg.push(iconButton(1390, 130, "visibility"));
  svg.push(button(1428, 129, 159, "Importer des médias", { h: 31, size: 12 }));
  svg.push(button(1595, 129, 111, "Bibliothèque", { h: 31, size: 12 }));
  svg.push(button(1715, 128, 184, "Exporter la timeline", { fill: isEmpty ? "#353535" : C.accent, color: isEmpty ? C.disabled : "#092629", stroke: isEmpty ? "#414141" : C.accent, h: 33, size: 12, disabled: isEmpty, strong: true }));

  if (isError) {
    svg.push(rect(12, 180, 1895, 31, C.errorBg, "#69453B", 5));
    svg.push(`<circle cx="29" cy="195.5" r="8" fill="${C.error}"/>`);
    svg.push(text(29, 196, "!", 12, C.bg, 700, "middle"));
    svg.push(text(47, 196, "Le rendu a échoué.", 12, C.error, 600));
    svg.push(text(180, 196, "La page de rendu du logiciel a été fermée.", 12, C.text));
  }

  svg.push(panel(L.x, top, L.w, panelH));
  svg.push(panel(M.x, top, M.w, panelH));
  svg.push(panel(R.x, top, R.w, panelH));

  // Composition library.
  svg.push(text(L.x + 18, top + 19, "MONTAGE", 11, C.accent, 600));
  svg.push(button(L.x + 16, top + 31, 184, "Montage des rushs  ▾", { h: 30, size: 12 }));
  svg.push(tab(L.x + 16, top + 73, 294, "Séquences", false));
  svg.push(tab(L.x + 316, top + 73, 294, "Médias", true));
  svg.push(line(L.x + 15, top + 116, L.x + L.w - 15, top + 116));
  svg.push(text(L.x + 17, top + 138, "MÉDIAS DE LA COMPOSITION", 11, C.accent, 600));
  svg.push(button(L.x + L.w - 120, top + 124, 102, "＋ Importer", { h: 28, size: 12 }));
  svg.push(line(L.x + 15, top + 160, L.x + L.w - 15, top + 160));
  if (isEmpty) {
    svg.push(text(L.x + 20, top + 198, "Aucun média importé dans ce montage", 13, C.text, 600));
    svg.push(text(L.x + 20, top + 221, "Les sources ajoutées seront copiées dans le projet actif.", 12, C.muted));
    svg.push(text(L.x + 18, top + panelH - 20, "0 média", 11, C.muted));
  } else {
    const cardY = top + 174;
    svg.push(rect(L.x + 15, cardY, L.w - 30, 74, "#222222", C.border, 6));
    svg.push(rect(L.x + 15, cardY + 9, 74, 56, "#101010", "none", 3));
    svg.push(`<image href="data:image/png;base64,${frame64}" x="${L.x + 15}" y="${cardY + 9}" width="74" height="56" preserveAspectRatio="xMidYMid meet" clip-path="url(#thumb-clip)"/>`);
    svg.push(text(L.x + 104, cardY + 19, "snaptik_7688080020069240086_v3.mp4", 12, C.text));
    svg.push(text(L.x + 104, cardY + 44, "VIDÉO · 155.367 s", 11, C.muted));
    svg.push(text(L.x + 18, top + panelH - 20, "1 média", 11, C.muted));
  }

  // Viewer.
  svg.push(text(M.x + 18, top + 20, "APERÇU DU MONTAGE", 11, C.accent, 600));
  svg.push(text(M.x + 18, top + 42, "576 × 1024", 11, C.muted));
  svg.push(button(M.x + M.w - 245, top + 9, 82, "Agrandir", { h: 28, size: 11 }));
  svg.push(button(M.x + M.w - 154, top + 9, 136, "Partager cet instant", { h: 28, size: 11 }));
  const player = { x: playerX, y: playerY, w: playerW, h: playerH };
  svg.push(rect(player.x - 6, player.y - 6, player.w + 12, player.h + 12, "#101010", "#393939", 3));
  if (isEmpty) {
    svg.push(rect(player.x, player.y, player.w, player.h, "#090909"));
    svg.push(text(player.x + player.w / 2, player.y + player.h / 2 - 11, "Ajoute une vidéo", 11, C.muted, 400, "middle"));
    svg.push(text(player.x + player.w / 2, player.y + player.h / 2 + 9, "pour démarrer l’aperçu", 10, C.muted, 400, "middle"));
  } else {
    svg.push(`<image href="data:image/png;base64,${frame64}" x="${player.x}" y="${player.y}" width="${player.w}" height="${player.h}" preserveAspectRatio="xMidYMid slice" clip-path="url(#player-clip)"/>`);
  }
  const transportY = top + panelH - 27;
  svg.push(rect(M.x + 15, transportY - 3, 28, 26, C.raised, C.border, 5));
  svg.push(`<path d="M${M.x + 26} ${transportY + 2}L${M.x + 26} ${transportY + 17}L${M.x + 38} ${transportY + 9.5}Z" fill="${C.icon}"/>`);
  svg.push(rect(M.x + 48, transportY - 3, 28, 26, C.raised, C.border, 5));
  svg.push(rect(M.x + 57, transportY + 5, 10, 10, C.icon, "none", 1));
  const sliderX = M.x + 88, sliderW = 300;
  svg.push(rect(sliderX, transportY + 8, sliderW, 4, "#5C6262", "none", 2));
  svg.push(rect(sliderX + (isEmpty ? 0 : sliderW * .54) - 6, transportY + 2, 12, 17, C.text, "#333333", 5));
  svg.push(text(M.x + M.w - 19, transportY + 10, isEmpty ? "00:00.000 / 00:00.000" : "00:10.800 / 00:20.000", 10, C.muted, 400, "end"));

  // Inspector.
  svg.push(text(R.x + 18, top + 20, "INSPECTEUR", 11, C.accent, 600));
  svg.push(line(R.x + 15, top + 43, R.x + R.w - 15, top + 43));
  svg.push(button(R.x + 16, top + 55, 187, "Partager cette sélection", { h: 29, size: 11, disabled: isEmpty }));
  svg.push(line(R.x + 15, top + 96, R.x + R.w - 15, top + 96));
  if (isEmpty) {
    svg.push(text(R.x + 18, top + 124, "Sélectionne un élément dans la piste pour régler ses propriétés.", 12, C.text));
    svg.push(text(R.x + 18, top + 161, "0 médias utilisés · 0 éléments", 11, C.muted));
    svg.push(text(R.x + 18, top + 183, "576 × 1024 · 30 i/s", 11, C.muted));
  } else {
    svg.push(text(R.x + 18, top + 119, "snaptik_7688080020069240086_v3.mp4", 12, C.text, 500));
    const field = (yy, label, value, width) => `${text(R.x + 18, yy + 13, label, 11, C.muted)}${pill(R.x + 171, yy, width, value, { h: 27, size: 11 })}`;
    svg.push(field(top + 136, "Position timeline", "8.96667 s", 107));
    svg.push(field(top + 172, "Entrée source", "8.96667 s", 107));
    svg.push(field(top + 208, "Durée", "11.03333 s", 107));
    svg.push(button(R.x + 18, top + 250, 136, "Appliquer les bornes", { h: 28, size: 11, disabled: true, fill: "#303030", stroke: "#363636" }));
  }

  // Timeline.
  svg.push(panel(timeline.x, timeline.y, timeline.w, timeline.h));
  svg.push(rect(timeline.x + 1, timeline.y + 1, timeline.w - 2, 44, "#242424", "none", 8));
  const toolbarY = timeline.y + 7;
  svg.push(rect(timeline.x + 8, toolbarY, 31, 30, C.accentDim, "#22585D", 5));
  svg.push(text(timeline.x + 23.5, toolbarY + 15, "+", 21, C.accent, 400, "middle"));
  svg.push(button(timeline.x + 48, toolbarY, 76, "＋ Piste", { h: 29, size: 11 }));
  svg.push(iconButton(timeline.x + 132, toolbarY, "pointer"));
  svg.push(iconButton(timeline.x + 168, toolbarY, "undo", false, true));
  svg.push(iconButton(timeline.x + 198, toolbarY, "redo", false, true));
  svg.push(line(timeline.x + 232, toolbarY + 3, timeline.x + 232, toolbarY + 28));
  svg.push(iconButton(timeline.x + 239, toolbarY, "split", false, isEmpty));
  svg.push(iconButton(timeline.x + 270, toolbarY, "deleteGap", false, isEmpty));
  svg.push(iconButton(timeline.x + 301, toolbarY, "deleteRipple", false, isEmpty));
  svg.push(line(timeline.x + 336, toolbarY + 3, timeline.x + 336, toolbarY + 28));
  svg.push(iconButton(timeline.x + 343, toolbarY, "back"));
  svg.push(pill(timeline.x + 374, toolbarY + 1, 94, isEmpty ? "0.000 s" : "10.800 s", { h: 27, size: 11 }));
  svg.push(iconButton(timeline.x + 474, toolbarY, "forward"));
  svg.push(line(timeline.x + 508, toolbarY + 3, timeline.x + 508, toolbarY + 28));
  svg.push(iconButton(timeline.x + 516, toolbarY, "mic", false, isEmpty));
  svg.push(iconButton(timeline.x + 548, toolbarY, "magnet", true));
  svg.push(iconButton(timeline.x + 580, toolbarY, "link"));
  svg.push(line(timeline.x + 614, toolbarY + 3, timeline.x + 614, toolbarY + 28));
  svg.push(iconButton(timeline.x + 622, toolbarY, "zoomOut", false, true));
  svg.push(rect(timeline.x + 654, toolbarY + 12, 120, 4, "#53595A", "none", 2));
  svg.push(rect(timeline.x + 705, toolbarY + 6, 13, 16, C.text, "#2B2B2B", 4));
  svg.push(iconButton(timeline.x + 779, toolbarY, "zoomIn"));
  svg.push(iconButton(timeline.x + 811, toolbarY, "fit", false, isEmpty));
  svg.push(line(timeline.x + 851, toolbarY + 3, timeline.x + 851, toolbarY + 28));
  svg.push(button(timeline.x + 862, toolbarY, 159, "Sélection de passages", { h: 29, size: 11, disabled: isEmpty }));

  const trackHeadW = 162, rulerY = timeline.y + 50, trackY = timeline.y + 87;
  const timelineX = timeline.x + trackHeadW + 7, timelineW = timeline.w - trackHeadW - 16;
  const trackCount = isEmpty ? 1 : 4;
  const trackHeight = 52;
  svg.push(rect(timeline.x + 1, rulerY, trackHeadW, 27, "#252525"));
  svg.push(rect(timelineX, rulerY, timelineW, 27, "#252525"));
  for (let sec = 0; sec <= 20; sec++) {
    const xx = timelineX + timelineW * (sec / 20);
    svg.push(line(xx, rulerY + (sec % 2 === 0 ? 13 : 18), xx, trackY + trackHeight * trackCount, sec % 2 === 0 ? "#424848" : "#343A3A", 1));
    svg.push(text(xx + 3, rulerY + 8, `00:${String(sec).padStart(2, "0")}.000`, 9, sec % 2 === 0 ? "#A6AAAA" : "#727878"));
  }
  const trackIcon = C.icon;
  for (let row = 0; row < trackCount; row++) {
    const rowY = trackY + row * trackHeight;
    const trackIconY = rowY + trackHeight / 2;
    svg.push(rect(timeline.x + 1, rowY, trackHeadW, trackHeight, "#252525"));
    svg.push(rect(timelineX, rowY, timelineW, trackHeight, row % 2 === 0 ? "#202121" : "#222323"));
    svg.push(`<path d="M${timeline.x + 9} ${trackIconY - 4}H${timeline.x + 25}M${timeline.x + 9} ${trackIconY}H${timeline.x + 25}M${timeline.x + 9} ${trackIconY + 4}H${timeline.x + 25}" stroke="${trackIcon}" stroke-width="1.1"/>`);
    svg.push(`<rect x="${timeline.x + 35}" y="${trackIconY - 3}" width="12" height="10" rx="1.5" fill="none" stroke="${trackIcon}" stroke-width="1.1"/>`);
    svg.push(`<path d="M${timeline.x + 38} ${trackIconY - 3}V${trackIconY - 6}A3 3 0 0 1 ${timeline.x + 44} ${trackIconY - 6}V${trackIconY - 3}" fill="none" stroke="${trackIcon}" stroke-width="1.1"/>`);
    svg.push(`<path d="M${timeline.x + 55} ${trackIconY + 1}Q${timeline.x + 64} ${trackIconY - 8} ${timeline.x + 73} ${trackIconY + 1}Q${timeline.x + 64} ${trackIconY + 10} ${timeline.x + 55} ${trackIconY + 1}Z" fill="none" stroke="${trackIcon}" stroke-width="1.1"/><circle cx="${timeline.x + 64}" cy="${trackIconY + 1}" r="2" fill="${trackIcon}"/>`);
    svg.push(`<path d="M${timeline.x + 80} ${trackIconY - 3}H${timeline.x + 84}L${timeline.x + 91} ${trackIconY - 7}V${trackIconY + 7}L${timeline.x + 84} ${trackIconY + 3}H${timeline.x + 80}Z" fill="none" stroke="${trackIcon}" stroke-width="1.1"/><path d="M${timeline.x + 94} ${trackIconY - 3}Q${timeline.x + 99} ${trackIconY + 1} ${timeline.x + 94} ${trackIconY + 5}" fill="none" stroke="${trackIcon}" stroke-width="1.1"/>`);
    svg.push(`<circle cx="${timeline.x + 107}" cy="${trackIconY - 4}" r="1.2" fill="${trackIcon}"/><circle cx="${timeline.x + 107}" cy="${trackIconY}" r="1.2" fill="${trackIcon}"/><circle cx="${timeline.x + 107}" cy="${trackIconY + 4}" r="1.2" fill="${trackIcon}"/>`);
    svg.push(text(timeline.x + 118, trackIconY, `Piste ${row + 1}`, 10, C.text));
  }
  const split = timelineW * (8.96667 / 20);
  if (!isEmpty) {
    const firstW = split;
    const secondW = timelineW - split;
    svg.push(rect(timelineX, trackY + 4, firstW, trackHeight - 8, C.clip, "#3E767B", 3));
    svg.push(rect(timelineX, trackY + 4, firstW, 15, C.clipTop, "none", 3));
    svg.push(`<g clip-path="url(#timeline-clip)">`);
    for (let xx = timelineX + 2; xx < timelineX + firstW - 34; xx += 72) {
      svg.push(`<image href="data:image/png;base64,${timelineFrame64}" x="${xx}" y="${trackY + 20}" width="69" height="28" preserveAspectRatio="xMidYMid slice"/>`);
    }
    svg.push(`</g>`);
    svg.push(text(timelineX + 8, trackY + 13, "VIDÉO · snaptik_7688080020069240086_v3.mp4", 9, C.text, 500));
    const secondX = timelineX + firstW;
    svg.push(rect(secondX, trackY + 4, secondW, trackHeight - 8, C.clip, C.accent, 3, 1.5));
    svg.push(rect(secondX, trackY + 4, secondW, 15, C.clipTop, "none", 3));
    svg.push(`<g clip-path="url(#timeline-clip)">`);
    for (let xx = secondX + 2; xx < timelineX + timelineW - 34; xx += 72) {
      svg.push(`<image href="data:image/png;base64,${timelineFrame64}" x="${xx}" y="${trackY + 20}" width="69" height="28" preserveAspectRatio="xMidYMid slice"/>`);
    }
    svg.push(`</g>`);
    svg.push(text(secondX + 8, trackY + 13, "VIDÉO · snaptik_7688080020069240086_v3.mp4", 9, C.text, 500));
  }
  const playheadX = timelineX + timelineW * (isEmpty ? 0 : 10.8 / 20);
  svg.push(rect(playheadX - 1, rulerY + 6, 2, timeline.h - 62, C.white));
  svg.push(`<path d="M${playheadX - 5} ${rulerY + 2}H${playheadX + 5}V${rulerY + 9}L${playheadX} ${rulerY + 14}L${playheadX - 5} ${rulerY + 9}Z" fill="${C.white}"/>`);
  svg.push(line(timeline.x + 1, trackY + trackHeight * trackCount, timeline.x + timeline.w - 1, trackY + trackHeight * trackCount, C.border));
  svg.push(rect(timeline.x + 1, timeline.y + timeline.h - 14, timeline.w - 2, 5, "#373B3B", "none", 2));
  svg.push(rect(timeline.x + timeline.w * 0.49, timeline.y + timeline.h - 16, timeline.w * 0.18, 9, "#666B6C", "none", 4));
  svg.push(`</g>`);
  svg.push(`</svg>`);
  return svg.join("");
}

async function writeScreen(name, state) {
  const svg = screen(state);
  await writeFile(path.join(ROOT, name.replace(/\.png$/u, ".svg")), svg, "utf8");
  await sharp(Buffer.from(svg)).png().toFile(path.join(ROOT, name));
}

await writeScreen("01-montage-selectionne-1919x1031.png", "selected");
await writeScreen("02-premier-montage-sans-media-1919x1031.png", "empty");
await writeScreen("03-echec-rendu-1919x1031.png", "error");

const comparisonSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="618" viewBox="0 0 1920 618">
  ${rect(0, 0, 1920, 618, C.bg)}
  ${text(28, 31, "RÉFÉRENCE DE STRUCTURE · CAPCUT / TRACK CONTENT", 14, C.accent, 600)}
  ${text(30, 65, "CapCut · capture utilisateur", 16, C.text, 600)}
  ${text(970, 65, "Track Content · V2 proposée", 16, C.text, 600)}
  ${rect(24, 88, 934, 500, "#202020", C.border, 8)}
  ${rect(962, 88, 934, 500, "#202020", C.border, 8)}
  <image href="data:image/png;base64,${capcut.toString("base64")}" x="30" y="91" width="922" height="493" preserveAspectRatio="xMidYMid meet"/>
  <image href="data:image/png;base64,${(await sharp(Buffer.from(screen("selected"))).png().toBuffer()).toString("base64")}" x="968" y="91" width="922" height="495" preserveAspectRatio="xMidYMid meet"/>
  ${text(30, 606, "Même ossature : bibliothèque à gauche · lecteur au centre · propriétés à droite · timeline en bas.", 12, C.muted)}
  ${text(1890, 606, "Les images comparent une référence et une proposition, pas deux builds équivalents.", 12, C.muted, 400, "end")}
</svg>`;
await writeFile(path.join(ROOT, "04-comparaison-capcut-track-content.svg"), comparisonSvg, "utf8");
await sharp(Buffer.from(comparisonSvg)).png().toFile(path.join(ROOT, "04-comparaison-capcut-track-content.png"));

const nativeComparisonSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="680" viewBox="0 0 1920 680">
  ${rect(0, 0, 1920, 680, C.bg)}
  ${text(28, 31, "CAPTURE NATIVE DE CONTRÔLE / MAQUETTE V2", 14, C.accent, 600)}
  ${text(30, 65, "Bundle b95afc… · docks ouverts · fixture synthétique", 15, C.text, 600)}
  ${text(970, 65, "V2 · docks repliés · média portrait utilisateur", 15, C.text, 600)}
  ${rect(24, 88, 934, 544, "#202020", C.border, 8)}
  ${rect(962, 88, 934, 544, "#202020", C.border, 8)}
  <image href="data:image/png;base64,${nativeCapture.toString("base64")}" x="34" y="96" width="914" height="514" preserveAspectRatio="xMidYMid meet"/>
  <image href="data:image/png;base64,${(await sharp(Buffer.from(screen("selected"))).png().toBuffer()).toString("base64")}" x="968" y="96" width="922" height="495" preserveAspectRatio="xMidYMid meet"/>
  ${text(30, 658, "La capture documente les libellés et l’ordre observés sur ce bundle; la maquette reprend la structure du code relu.", 12, C.muted)}
</svg>`;
await writeFile(path.join(ROOT, "05-comparaison-capture-native-v2.svg"), nativeComparisonSvg, "utf8");
await sharp(Buffer.from(nativeComparisonSvg)).png().toFile(path.join(ROOT, "05-comparaison-capture-native-v2.png"));

let guide = `# Montage vidéo — revue V2 contre CapCut\n\n**Statut : maquettes de conception, non implémentées.** Une capture native de contrôle du 29 octobre documente l’ordre et les libellés observés sur le bundle b95afc890052c145fc731c986e7c84b4c60c4d7b0a8046d5a91a1bdec75b8d9f. Elle utilise une fixture synthétique avec les docks Projets/Contexte ouverts et un aperçu noir; elle ne valide pas l’état pleine largeur avec média réel. Cet état reste une proposition basée sur la capture utilisateur et le code relu. Les visuels reconstruisent l’interface en SVG déterministe. Le premier rendu ImageGen a servi à explorer la direction, puis a été écarté parce qu’il inventait des commandes et un bac média rempli. Les images finales gardent les commandes du produit exactes.\n\n## Maquettes\n\n### Clip vidéo sélectionné\n\n![Montage vidéo V2 avec média, aperçu portrait, inspecteur et timeline](01-montage-selectionne-1919x1031.png)\n\n### Premier montage sans média\n\n![État sans média avec export désactivé et piste vide](02-premier-montage-sans-media-1919x1031.png)\n\n### Échec de rendu\n\n![Erreur de rendu dans une bannière compacte](03-echec-rendu-1919x1031.png)\n\n### Comparaison directe\n\n![Comparaison visuelle CapCut et Track Content](04-comparaison-capcut-track-content.png)\n\n### Capture native de contrôle du bundle b95afc…\n\n![Capture native avec docks et fixture synthétique comparée à la V2](05-comparaison-capture-native-v2.png)\n\nLes SVG sont éditables; \`render_mockups.mjs\` régénère les cinq PNG avec Sharp. La coque supérieure vient de la capture native archivée; le photogramme vient de la capture utilisateur Track Content. Aucun contrôle généré par ImageGen n’est repris.\n\n## Ce que montre le code actuel\n\n- **Montage vidéo** est la vue \`EditingStudioView::TextAudio\`; sa barre de navigation précède le bandeau de composition. Ce bandeau contient le projet, le titre de la vue, le nom du montage, **Enregistrer / Enregistré**, puis le contrôle des vues, **Importer des médias**, **Bibliothèque** et **Exporter la timeline**. La maquette suit cet ordre.\n- La composition actuelle répartit les panneaux autour de **32 % Médias / 38 % aperçu / 30 % Inspecteur**. La timeline standard de cette vue vise **42 %** de la hauteur disponible, plafonnée à **450 pt**; le mode agrandi vise **46 %** et le mode compact **34 %** avec un plafond de **320 pt**. La V2 donne un peu plus de largeur au bac média et à l’Inspecteur : sa proposition large vise environ **34 % / 35 % / 31 %**. Les médias longs et les valeurs de l’Inspecteur gagnent de la place; l’aperçu reste proche de CapCut.\n- Le bac affiche **MONTAGE**, le sélecteur **Montage des rushs**, **Séquences / Médias**, **MÉDIAS DE LA COMPOSITION**, le menu **＋ Importer**, puis les cartes médias. Aucun champ de recherche ni filtre n’est dessiné comme s’il existait déjà.\n- L’Inspecteur garde les vrais contrôles : **Partager cette sélection**, le nom du fichier, **Position timeline**, **Entrée source**, **Durée** et **Appliquer les bornes**. Les temps de la capture sont conservés à leur précision visible : \`8.96667 s\` et \`11.03333 s\`.\n- La barre de timeline montre les commandes existantes comme icônes : ajout de piste, sélection, annuler/rétablir, couper, supprimer, supprimer avec raccord, image précédente/suivante, position du curseur, voix off, aimantation, liaison et zoom. **Sélection de passages** conserve son libellé. Les icônes verrou/œil/son à côté de **Piste 1** sont visibles dans le code, mais leur comportement n’est pas connecté.\n- La maquette d’état vide garde **Aucun média importé dans ce montage**, le lecteur **Ajoute une vidéo pour démarrer l’aperçu**, une piste vide et un bouton **Exporter la timeline** désactivé. L’erreur garde les textes **Le rendu a échoué.** et **La page de rendu du logiciel a été fermée.**; sa bannière compacte est une proposition de présentation, pas le rendu source.\n\n## Mesure et comparaison\n\nLa capture CapCut fournie est dans l’onglet **Transitions**, avec un navigateur d’effets à gauche, un aperçu noir et les détails du projet à droite; sa timeline est vide. La capture utilisateur Track Content montre au contraire un média portrait sélectionné avec ses bornes dans l’Inspecteur. Les captures ne représentent donc pas la même tâche. La comparaison porte sur la hiérarchie générale des zones, leurs proportions et la lisibilité, pas sur la parité des outils ou des interactions.\n\n| Zone | CapCut (capture 1919 × 1025) | Track Content V2 |\n|---|---:|---:|\n| Médias / bibliothèque | environ 648 px (34 %) | environ 632 px (34 %) |\n| Aperçu / lecteur | environ 645 px (34 %) | environ 655 px (35 %) |\n| Détails / Inspecteur | environ 595 px (31 %) | environ 588 px (31 %) |\n| Timeline | environ 463 px visibles | environ 364 px dans la maquette |\n\nLa capture CapCut consacre davantage de hauteur à la timeline qu’en montre la maquette V2 (environ 463 px contre 364 px). Le code Track Content vise 42 % de la zone de travail en vue standard; le ratio passe à 46 % avec la timeline agrandie. La barre d’application et le lecteur intégré occupent aussi leur propre espace vertical. La V2 déplace légèrement la largeur vers le bac média et l’Inspecteur, garde le lecteur portrait centré et rend les noms plus lisibles. Les mesures des bordures restent approximatives; la capture native archivée ouvre les docks Projets/Contexte et ne contient pas le média de la maquette.\n\n## Options à ajouter ensuite, par ordre d’utilité\n\n1. **Recherche et filtres du bac Médias** (Tout / Vidéo / Image / Audio), à envisager quand les montages contiennent plusieurs dizaines de sources. CapCut rend ce repérage immédiat; Track Content n’a pas encore ces contrôles.\n2. **Transitions** avec catégories, vignettes et aperçu avant insertion, inspirées de l’onglet Transitions de CapCut. À intégrer dans un panneau de bibliothèque dédié plutôt que dans l’Inspecteur.\n3. **Réglages visuels** (exposition, contraste, saturation) dans l’Inspecteur, uniquement après définition d’un modèle non destructif et de commandes d’annulation.\n4. **Pistes opérantes** : connecter les commandes verrouiller, masquer et couper le son, puis rendre leur état visuel explicite. Les pictogrammes actuels ne doivent pas promettre ces comportements.\n\nLe texte & audio existe déjà comme vue distincte; formes d’onde et fondus existent également dans le code. Ils ne sont donc pas proposés comme nouvelles options.\n\n## Relecture et limites\n\nSources principales : \`editing_studio_composition_ui.rs\`, \`editing_studio_rush_ui.rs\`, \`editing_studio_editor_ui.rs\`, \`editing_studio_ui.rs\` et \`studio_message_center.rs\`. Les pièces jointes de référence sont archivées dans \`baseline/\`. La capture native archivée dans le dossier baseline provient du bundle diagnostique b95afc890052c145fc731c986e7c84b4c60c4d7b0a8046d5a91a1bdec75b8d9f, SHA-256 exécutable c582400b9820277b8ef897edb23f896637126433c88103f34922d1e29d1a231e; son PNG a pour SHA-256 7331713985c4fab971f4606ab9d5bf1fe7899bc5a1dbc75984f6a2df5414ef4c. La capture utilisateur Track Content n’identifie pas son build; elle fournit le projet et le photogramme. Les maquettes n’évaluent pas le lecteur WebView2, le clavier, le focus ni les tailles DPI.\n\nLes options de recherche/filtres, transitions et réglages visuels sont des propositions produit. La bannière d’erreur compacte est une proposition visuelle qui conserve les deux messages source. Aucun code applicatif n’a été modifié.\n`;
guide = guide.replace(
  "## Mesure et comparaison\n\nLa capture CapCut",
  "## Mesure et comparaison\n\nLa maquette sélectionnée reprend les quatre pistes visibles dans la capture utilisateur; l’état vide conserve une piste, comme une nouvelle composition vierge.\n\nLa capture CapCut",
);
await writeFile(path.join(ROOT, "README.md"), guide, "utf8");

console.log(JSON.stringify({ output: ROOT, files: ["01-montage-selectionne-1919x1031.png", "02-premier-montage-sans-media-1919x1031.png", "03-echec-rendu-1919x1031.png", "04-comparaison-capcut-track-content.png", "05-comparaison-capture-native-v2.png"] }));
