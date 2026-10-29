import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const V2 = path.resolve(ROOT, '../studio-montage-hierarchy-2026-10-29-v2');
const BASE = path.join(V2, 'baseline');
const USER_CAPTURE = path.join(BASE, 'user-trackcontent-montage-1919x1031.png');
const CAPCUT_CAPTURE = path.join(BASE, 'user-capcut-reference-1919x1025.png');
const NATIVE_CAPTURE = path.join(BASE, 'diagnostic-b95afc-editing-studio-montage-video-1920x1080.png');

const COLORS = {
  bg: '#141414',
  strip: '#303030',
  panel: '#262626',
  raised: '#3B3B3B',
  canvas: '#292929',
  gutter: '#2A2A2A',
  selectedRow: '#2D2D2D',
  border: '#404040',
  grid: '#343434',
  accent: '#00C1CD',
  accentDim: '#1C4245',
  text: '#E0E5E5',
  muted: '#9C9C9C',
  disabled: '#6E6E6E',
  icon: '#C9C9C9',
  clipVideo: '#263A3E',
  clipVideoHead: '#00C1CD',
  white: '#F4F6F6',
};
const SELECTED_SPLIT_SECONDS = 8.96667;
const SELECTED_PLAYHEAD_SECONDS = 10.8;

const sourceBytes = await readFile(USER_CAPTURE);
const capcutBytes = await readFile(CAPCUT_CAPTURE);
const nativeBytes = await readFile(NATIVE_CAPTURE);
const [sourceMeta, capcutMeta, nativeMeta] = await Promise.all([
  sharp(sourceBytes).metadata(),
  sharp(capcutBytes).metadata(),
  sharp(nativeBytes).metadata(),
]);
if (sourceMeta.width !== 1919 || sourceMeta.height !== 1031) {
  throw new Error('Capture Track Content inattendue.');
}
if (capcutMeta.width !== 1919 || capcutMeta.height !== 1025) {
  throw new Error('Capture CapCut inattendue.');
}
if (nativeMeta.width !== 1920 || nativeMeta.height !== 1080) {
  throw new Error('Capture native inattendue.');
}

const shell = await sharp(nativeBytes)
  .extract({ left: 0, top: 0, width: 1919, height: 78 })
  .png()
  .toBuffer();
const shellCompact = await sharp({
  create: { width: 1280, height: 78, channels: 4, background: '#202020' },
})
  .composite([
    { input: await sharp(shell).extract({ left: 0, top: 0, width: 960, height: 78 }).png().toBuffer(), left: 0, top: 0 },
    { input: await sharp(shell).extract({ left: 1599, top: 0, width: 320, height: 78 }).png().toBuffer(), left: 960, top: 0 },
  ])
  .png()
  .toBuffer();
const frame = await sharp(sourceBytes)
  .extract({ left: 906, top: 376, width: 147, height: 262 })
  .png()
  .toBuffer();
const shell64 = shell.toString('base64');
const shellCompact64 = shellCompact.toString('base64');
const frame64 = frame.toString('base64');

function esc(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

function rect(x, y, w, h, fill, stroke = 'none', radius = 0, strokeWidth = 1, extra = '') {
  return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h +
    '" rx="' + radius + '" fill="' + fill + '" stroke="' + stroke +
    '" stroke-width="' + strokeWidth + '" ' + extra + '/>';
}

function line(x1, y1, x2, y2, color = COLORS.border, strokeWidth = 1) {
  return '<path d="M' + x1 + ' ' + y1 + 'L' + x2 + ' ' + y2 +
    '" fill="none" stroke="' + color + '" stroke-width="' + strokeWidth + '"/>';
}

function text(x, y, value, size = 13, color = COLORS.text, weight = 400, anchor = 'start', extra = '') {
  return '<text x="' + x + '" y="' + y +
    '" font-family="Segoe UI, Arial, sans-serif" font-size="' + size +
    '" font-weight="' + weight + '" fill="' + color + '" text-anchor="' + anchor +
    '" dominant-baseline="middle" ' + extra + '>' + esc(value) + '</text>';
}

function panel(x, y, w, h) {
  return rect(x, y, w, h, COLORS.panel, COLORS.border, 4);
}

function button(x, y, w, label, options = {}) {
  const h = options.h ?? 29;
  const fill = options.fill ?? COLORS.raised;
  const color = options.disabled ? COLORS.disabled : (options.color ?? COLORS.text);
  const stroke = options.stroke ?? COLORS.border;
  const size = options.size ?? 12;
  const weight = options.strong ? 600 : 400;
  return rect(x, y, w, h, fill, stroke, 6) +
    text(x + w / 2, y + h / 2 + 0.5, label, size, color, weight, 'middle');
}

function tab(x, y, w, label, selected, height = 31) {
  const fill = selected ? COLORS.accentDim : COLORS.panel;
  const stroke = selected ? COLORS.accent : COLORS.panel;
  const color = selected ? COLORS.accent : COLORS.muted;
  return rect(x, y, w, height, fill, stroke, 4) +
    text(x + w / 2, y + height / 2, label, 12, color, selected ? 600 : 400, 'middle') +
    (selected ? rect(x + 4, y + height - 2, w - 8, 2, COLORS.accent, 'none', 1) : '');
}

function icon(kind, x, y, color = COLORS.icon, active = false) {
  const c = color;
  const cx = x + 13;
  const cy = y + 13;
  const shapes = {
    plus: '<path d="M' + (x + 6) + ' ' + cy + 'H' + (x + 20) +
      'M' + cx + ' ' + (y + 6) + 'V' + (y + 20) + '" stroke="' + c + '" stroke-width="2" stroke-linecap="round"/>',
    pointer: '<path d="M' + (x + 7) + ' ' + (y + 4) + 'V' + (y + 20) + 'L' +
      (x + 11) + ' ' + (y + 16) + 'L' + (x + 14) + ' ' + (y + 22) + 'L' +
      (x + 17) + ' ' + (y + 21) + 'L' + (x + 14) + ' ' + (y + 15) + 'H' +
      (x + 21) + 'Z" fill="' + c + '"/>',
    undo: '<path d="M' + (x + 7) + ' ' + (y + 9) + 'H' + (x + 13) +
      'Q' + (x + 20) + ' ' + (y + 9) + ' ' + (x + 20) + ' ' + (y + 16) +
      'V' + (y + 19) + 'M' + (x + 7) + ' ' + (y + 9) + 'L' + (x + 11) + ' ' + (y + 5) +
      'M' + (x + 7) + ' ' + (y + 9) + 'L' + (x + 11) + ' ' + (y + 13) +
      '" fill="none" stroke="' + c + '" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>',
    redo: '<path d="M' + (x + 19) + ' ' + (y + 9) + 'H' + (x + 13) +
      'Q' + (x + 6) + ' ' + (y + 9) + ' ' + (x + 6) + ' ' + (y + 16) +
      'V' + (y + 19) + 'M' + (x + 19) + ' ' + (y + 9) + 'L' + (x + 15) + ' ' + (y + 5) +
      'M' + (x + 19) + ' ' + (y + 9) + 'L' + (x + 15) + ' ' + (y + 13) +
      '" fill="none" stroke="' + c + '" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>',
    split: '<circle cx="' + (x + 8) + '" cy="' + (y + 7) + '" r="2.1" fill="none" stroke="' + c + '"/>' +
      '<circle cx="' + (x + 18) + '" cy="' + (y + 7) + '" r="2.1" fill="none" stroke="' + c + '"/>' +
      '<path d="M' + (x + 9) + ' ' + (y + 9) + 'L' + (x + 17) + ' ' + (y + 21) +
      'M' + (x + 17) + ' ' + (y + 9) + 'L' + (x + 9) + ' ' + (y + 21) +
      '" stroke="' + c + '" stroke-width="1.3"/>',
    delete: '<path d="M' + (x + 7) + ' ' + (y + 8) + 'H' + (x + 19) +
      'M' + (x + 9) + ' ' + (y + 9) + 'L' + (x + 10) + ' ' + (y + 21) +
      'H' + (x + 16) + 'L' + (x + 17) + ' ' + (y + 9) +
      'M' + (x + 11) + ' ' + (y + 5) + 'H' + (x + 15) +
      '" fill="none" stroke="' + c + '" stroke-width="1.5" stroke-linecap="round"/>',
    ripple: '<path d="M' + (x + 5) + ' ' + (y + 7) + 'H' + (x + 21) +
      'M' + (x + 5) + ' ' + (y + 12) + 'H' + (x + 16) +
      'M' + (x + 5) + ' ' + (y + 17) + 'H' + (x + 12) +
      'M' + (x + 17) + ' ' + (y + 16) + 'L' + (x + 21) + ' ' + (y + 20) +
      'L' + (x + 17) + ' ' + (y + 23) +
      '" fill="none" stroke="' + c + '" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>',
    back: '<path d="M' + (x + 18) + ' ' + (y + 6) + 'L' + (x + 9) + ' ' + cy +
      'L' + (x + 18) + ' ' + (y + 20) + 'M' + (x + 7) + ' ' + (y + 6) +
      'V' + (y + 20) + '" fill="none" stroke="' + c + '" stroke-width="1.5" stroke-linejoin="round"/>',
    forward: '<path d="M' + (x + 8) + ' ' + (y + 6) + 'L' + (x + 17) + ' ' + cy +
      'L' + (x + 8) + ' ' + (y + 20) + 'M' + (x + 19) + ' ' + (y + 6) +
      'V' + (y + 20) + '" fill="none" stroke="' + c + '" stroke-width="1.5" stroke-linejoin="round"/>',
    mic: '<rect x="' + (x + 10) + '" y="' + (y + 4) + '" width="6" height="12" rx="3" fill="none" stroke="' + c + '" stroke-width="1.4"/>' +
      '<path d="M' + (x + 7) + ' ' + (y + 12) + 'V' + (y + 14) +
      'A6 6 0 0 0 ' + (x + 19) + ' ' + (y + 14) + 'V' + (y + 12) +
      'M' + cx + ' ' + (y + 20) + 'V' + (y + 23) +
      'M' + (x + 10) + ' ' + (y + 23) + 'H' + (x + 16) +
      '" fill="none" stroke="' + c + '" stroke-width="1.3" stroke-linecap="round"/>',
    magnet: '<path d="M' + (x + 6) + ' ' + (y + 6) + 'V' + (y + 14) +
      'A7 7 0 0 0 ' + (x + 20) + ' ' + (y + 14) + 'V' + (y + 6) +
      'H' + (x + 15) + 'V' + (y + 13) + 'A2 2 0 0 1 ' + (x + 11) + ' ' + (y + 13) +
      'V' + (y + 6) + 'Z" fill="none" stroke="' + (active ? COLORS.accent : c) + '" stroke-width="1.4"/>',
    link: '<path d="M' + (x + 9) + ' ' + (y + 16) + 'L' + (x + 7) + ' ' + (y + 18) +
      'A4 4 0 0 1 ' + (x + 2) + ' ' + (y + 12) + 'L' + (x + 6) + ' ' + (y + 8) +
      'A4 4 0 0 1 ' + (x + 12) + ' ' + (y + 8) +
      'M' + (x + 17) + ' ' + (y + 10) + 'L' + (x + 19) + ' ' + (y + 8) +
      'A4 4 0 0 1 ' + (x + 24) + ' ' + (y + 14) + 'L' + (x + 20) + ' ' + (y + 18) +
      'A4 4 0 0 1 ' + (x + 14) + ' ' + (y + 18) +
      'M' + (x + 9) + ' ' + (y + 13) + 'H' + (x + 17) +
      '" fill="none" stroke="' + c + '" stroke-width="1.3" stroke-linecap="round"/>',
    zoomOut: '<circle cx="' + (x + 11) + '" cy="' + (y + 11) + '" r="6" fill="none" stroke="' + c + '" stroke-width="1.4"/>' +
      '<path d="M' + (x + 16) + ' ' + (y + 16) + 'L' + (x + 22) + ' ' + (y + 22) +
      'M' + (x + 8) + ' ' + (y + 11) + 'H' + (x + 14) + '" stroke="' + c + '" stroke-width="1.4" stroke-linecap="round"/>',
    zoomIn: '<circle cx="' + (x + 11) + '" cy="' + (y + 11) + '" r="6" fill="none" stroke="' + c + '" stroke-width="1.4"/>' +
      '<path d="M' + (x + 16) + ' ' + (y + 16) + 'L' + (x + 22) + ' ' + (y + 22) +
      'M' + (x + 8) + ' ' + (y + 11) + 'H' + (x + 14) +
      'M' + (x + 11) + ' ' + (y + 8) + 'V' + (y + 14) +
      '" stroke="' + c + '" stroke-width="1.4" stroke-linecap="round"/>',
    fit: '<path d="M' + (x + 7) + ' ' + (y + 10) + 'V' + (y + 6) + 'H' + (x + 11) +
      'M' + (x + 15) + ' ' + (y + 6) + 'H' + (x + 19) + 'V' + (y + 10) +
      'M' + (x + 19) + ' ' + (y + 16) + 'V' + (y + 20) + 'H' + (x + 15) +
      'M' + (x + 11) + ' ' + (y + 20) + 'H' + (x + 7) + 'V' + (y + 16) +
      '" fill="none" stroke="' + c + '" stroke-width="1.4" stroke-linecap="round"/>',
    checklist: '<g fill="none" stroke="' + c + '" stroke-width="1">' +
      '<rect x="' + (x + 4) + '" y="' + (y + 4) + '" width="4" height="4" rx=".4"/>' +
      '<path d="M' + (x + 11) + ' ' + (y + 6) + 'H' + (x + 23) +
      'M' + (x + 11) + ' ' + (y + 12) + 'H' + (x + 23) +
      'M' + (x + 11) + ' ' + (y + 18) + 'H' + (x + 23) +
      'M' + (x + 4) + ' ' + (y + 12) + 'L' + (x + 5.5) + ' ' + (y + 13.5) +
      'L' + (x + 8) + ' ' + (y + 10.5) +
      'M' + (x + 4) + ' ' + (y + 18) + 'L' + (x + 5.5) + ' ' + (y + 19.5) +
      'L' + (x + 8) + ' ' + (y + 16.5) + '"/></g>',
    handle: '<path d="M' + (x + 4) + ' ' + (y + 8) + 'H' + (x + 17) +
      'M' + (x + 4) + ' ' + (y + 13) + 'H' + (x + 15) +
      'M' + (x + 4) + ' ' + (y + 18) + 'H' + (x + 12) +
      '" stroke="' + c + '" stroke-width="1.2"/>',
    lock: '<rect x="' + (x + 7) + '" y="' + (y + 11) + '" width="12" height="9" rx="1.5" fill="none" stroke="' + c + '" stroke-width="1.2"/>' +
      '<path d="M' + (x + 10) + ' ' + (y + 11) + 'V' + (y + 8) +
      'A3 3 0 0 1 ' + (x + 16) + ' ' + (y + 8) + 'V' + (y + 11) +
      '" fill="none" stroke="' + c + '" stroke-width="1.2"/>',
    eye: '<path d="M' + (x + 3) + ' ' + (y + 13) + 'Q' + cx + ' ' + (y + 5) + ' ' +
      (x + 23) + ' ' + (y + 13) + 'Q' + cx + ' ' + (y + 21) + ' ' + (x + 3) + ' ' + (y + 13) +
      'Z" fill="none" stroke="' + c + '" stroke-width="1.2"/>' +
      '<circle cx="' + cx + '" cy="' + (y + 13) + '" r="2" fill="' + c + '"/>',
    sound: '<path d="M' + (x + 3) + ' ' + (y + 10) + 'H' + (x + 7) + 'L' +
      (x + 13) + ' ' + (y + 6) + 'V' + (y + 20) + 'L' + (x + 7) + ' ' + (y + 16) +
      'H' + (x + 3) + 'Z" fill="none" stroke="' + c + '" stroke-width="1.2"/>' +
      '<path d="M' + (x + 16) + ' ' + (y + 10) + 'Q' + (x + 20) + ' ' + (y + 13) +
      ' ' + (x + 16) + ' ' + (y + 16) + '" fill="none" stroke="' + c + '" stroke-width="1.2"/>',
    dots: '<circle cx="' + (x + 7) + '" cy="' + (y + 7) + '" r="1" fill="' + c + '"/>' +
      '<circle cx="' + (x + 7) + '" cy="' + (y + 13) + '" r="1" fill="' + c + '"/>' +
      '<circle cx="' + (x + 7) + '" cy="' + (y + 19) + '" r="1" fill="' + c + '"/>',
    play: '<path d="M' + (x + 8) + ' ' + (y + 5) + 'L' + (x + 21) + ' ' + (y + 13) +
      'L' + (x + 8) + ' ' + (y + 21) + 'Z" fill="' + c + '"/>',
    stop: '<rect x="' + (x + 7) + '" y="' + (y + 7) + '" width="12" height="12" rx="1.5" fill="' + c + '"/>',
  };
  return shapes[kind] || '';
}

function iconButton(x, y, kind, options = {}) {
  const color = options.disabled ? COLORS.disabled : COLORS.icon;
  const background = options.active
    ? rect(x, y, 26, 26, COLORS.accentDim, '#23585C', 4)
    : '';
  return background + icon(kind, x, y, color, options.active);
}

function headerTab(x, y, width, label, selected) {
  return text(x + width / 2, y + 17, label, 12, selected ? COLORS.text : COLORS.muted, selected ? 600 : 400, 'middle') +
    (selected ? rect(x + 4, y + 33, width - 8, 2, COLORS.accent, 'none', 1) : '');
}

function projectContextRow(width, compact, empty) {
  const out = [];
  if (!compact) {
    const y = 82;
    out.push(rect(0, y, width, 44, COLORS.strip));
    out.push(line(0, y + 44, width, y + 44, COLORS.border));
    out.push(text(18, y + 22, 'Expérience avec une bouteille Mirinda', 13, COLORS.text, 600));
    out.push(line(326, y + 8, 326, y + 36, '#555555'));
    let x = 340;
    const tabs = [
      ['Montage vidéo', 114, true],
      ['Frame sélectionnée', 144, false],
      ['Timeline', 80, false],
      ['Texte & audio', 116, false],
    ];
    for (const entry of tabs) {
      out.push(headerTab(x, y + 4, entry[1], entry[0], entry[2]));
      x += entry[1];
    }
    x += 8;
    out.push(button(1102, y + 7, 154, 'Montage des rushs  ▾', { size: 12 }));
    out.push(button(1266, y + 7, 88, 'Enregistrer', { fill: '#282828', color: COLORS.disabled, stroke: '#353535', h: 29, size: 12, disabled: true }));
    out.push(text(1364, y + 22, 'Enregistré', 11, COLORS.muted));
    out.push(iconButton(1432, y + 9, 'checklist'));
    out.push(button(1472, y + 7, 143, 'Importer des médias', { h: 29, size: 12 }));
    out.push(button(1625, y + 7, 96, 'Bibliothèque', { h: 29, size: 12 }));
    out.push(button(1731, y + 6, 160, 'Exporter la timeline', {
      fill: empty ? '#303030' : COLORS.accent,
      color: empty ? COLORS.disabled : '#06282B',
      stroke: empty ? '#414141' : COLORS.accent,
      h: 31,
      size: 12,
      strong: true,
      disabled: empty,
    }));
  } else {
    const y = 82;
    out.push(rect(0, y, width, 58, COLORS.strip));
    out.push(line(0, y + 58, width, y + 58, COLORS.border));
    out.push(text(14, y + 15, 'Expérience avec une bouteille Mirinda', 13, COLORS.text, 600));
    out.push(line(272, y + 5, 272, y + 27, '#555555'));
    let x = 284;
    const tabs = [
      ['Montage vidéo', 105, true],
      ['Frame sélectionnée', 128, false],
      ['Timeline', 68, false],
      ['Texte & audio', 100, false],
    ];
    for (const entry of tabs) {
      out.push(headerTab(x, y + 1, entry[1], entry[0], entry[2]));
      x += entry[1];
    }
    const actionY = y + 32;
    x = 14;
    out.push(button(x, actionY, 153, 'Montage des rushs  ▾', { h: 23, size: 12 }));
    x += 162;
    out.push(button(x, actionY, 85, 'Enregistrer', { fill: '#282828', color: COLORS.disabled, stroke: '#353535', h: 23, size: 12, disabled: true }));
    x += 91;
    out.push(text(x, actionY + 12, 'Enregistré', 11, COLORS.muted));
    x += 75;
    out.push(iconButton(x, actionY - 1, 'checklist'));
    x += 34;
    out.push(button(x, actionY, 139, 'Importer des médias', { h: 23, size: 12 }));
    x += 146;
    out.push(button(x, actionY, 94, 'Bibliothèque', { h: 23, size: 12 }));
    x += 101;
    out.push(button(x, actionY - 1, 155, 'Exporter la timeline', {
      fill: empty ? '#303030' : COLORS.accent,
      color: empty ? COLORS.disabled : '#06282B',
      stroke: empty ? '#414141' : COLORS.accent,
      h: 25,
      size: 12,
      strong: true,
      disabled: empty,
    }));
  }
  return out.join('');
}

function drawLibrary(x, y, w, h, empty, compact) {
  const out = [];
  out.push(panel(x, y, w, h));
  const innerX = x + 12;
  const tabY = y + 12;
  const tabW = Math.min(108, (w - 130) / 2);
  out.push(tab(innerX, tabY, tabW, 'Séquences', false, 29));
  out.push(tab(innerX + tabW + 5, tabY, tabW, 'Médias', true, 29));
  out.push(button(x + w - 99, tabY, 87, '＋ Importer', { h: 29, size: 12 }));
  out.push(line(innerX, tabY + 36, x + w - 12, tabY + 36, COLORS.border));
  const cardY = y + 91;
  out.push(text(innerX, y + 68, 'MÉDIAS DE LA COMPOSITION', 13, COLORS.text, 600));
  if (empty) {
    out.push(text(innerX + 2, cardY + 13, 'Aucun média importé dans ce montage', 12, COLORS.text, 500));
    out.push(text(innerX + 2, cardY + 39, 'Les sources ajoutées seront copiées dans le projet actif.', 11, COLORS.muted));
  } else {
    const cardX = innerX;
    const cardW = w - 24;
    const cardH = 88;
    out.push(rect(cardX, cardY, cardW, cardH, '#242424', COLORS.border, 5));
    out.push(rect(cardX + 10, cardY + 15, 72, 56, COLORS.canvas, '#353535', 3));
    out.push('<image href="data:image/png;base64,' + frame64 + '" x="' + (cardX + 10) + '" y="' + (cardY + 15) +
      '" width="72" height="56" preserveAspectRatio="xMidYMid meet" clip-path="url(#media-thumb)"/>');
    const nameX = cardX + 94;
    if (compact) {
      out.push('<g clip-path="url(#media-name)">' +
        text(nameX, cardY + 25, 'snaptik_7688080020069240', 11, COLORS.text, 500) +
        text(nameX, cardY + 42, '086_v3.mp4', 11, COLORS.text, 500) + '</g>');
      out.push(text(nameX, cardY + 66, 'VIDÉO · 155.367 s', 11, COLORS.muted));
    } else {
      out.push('<g clip-path="url(#media-name)">' +
        text(nameX, cardY + 30, 'snaptik_7688080020069240086_v3.mp4', 12, COLORS.text, 500) + '</g>');
      out.push(text(nameX, cardY + 57, 'VIDÉO · 155.367 s', 11, COLORS.muted));
    }
  }
  return out.join('');
}

function drawPreview(x, y, w, h, empty, compact) {
  const out = [];
  out.push(panel(x, y, w, h));
  const playerH = Math.min(compact ? 248 : 370, h - (compact ? 110 : 82));
  const playerW = Math.round(playerH * 9 / 16);
  const playerX = Math.round(x + (w - playerW) / 2);
  const playerY = y + (compact ? 52 : 50);
  const playerBottom = playerY + playerH;
  const headerY = y + 18;
  out.push(text(x + 14, headerY, 'APERÇU DU MONTAGE', 13, COLORS.accent, 600));
  out.push(text(x + 154, headerY, '576 × 1024', 11, COLORS.muted));
  const actionsRight = x + w - 12;
  const shareWidth = 154;
  const enlargeWidth = 86;
  out.push(button(actionsRight - shareWidth, y + 6, shareWidth, 'Partager cet instant', { h: 28, size: 12 }));
  out.push(button(actionsRight - shareWidth - enlargeWidth - 8, y + 6, enlargeWidth, 'Agrandir', { h: 28, size: 12 }));
  out.push(rect(playerX, playerY, playerW, playerH, COLORS.canvas, '#111111', 3, 2));
  if (empty) {
    out.push(rect(playerX + 2, playerY + 2, playerW - 4, playerH - 4, '#171717', 'none', 1));
    out.push(text(playerX + playerW / 2, playerY + playerH / 2 - 8, 'Ajoute une vidéo pour', 11, COLORS.muted, 400, 'middle'));
    out.push(text(playerX + playerW / 2, playerY + playerH / 2 + 9, 'démarrer l’aperçu', 11, COLORS.muted, 400, 'middle'));
  } else {
    out.push('<image href="data:image/png;base64,' + frame64 + '" x="' + (playerX + 2) + '" y="' + (playerY + 2) +
      '" width="' + (playerW - 4) + '" height="' + (playerH - 4) + '" preserveAspectRatio="xMidYMid slice" clip-path="url(#player-frame)"/>');
  }
  const controlsY = y + h - (compact ? 26 : 18);
  out.push(rect(x + 12, controlsY - 12, 26, 26, COLORS.raised, COLORS.border, 4));
  out.push(icon('play', x + 12, controlsY - 12, COLORS.text));
  out.push(rect(x + 47, controlsY - 12, 26, 26, COLORS.raised, COLORS.border, 4));
  out.push(icon('stop', x + 47, controlsY - 12, COLORS.text));
  const sliderLeft = x + 86;
  const sliderRight = x + w - 188;
  out.push(line(sliderLeft, controlsY + 1, sliderRight, controlsY + 1, '#5E6464', 4));
  const playheadRatio = empty ? 0 : 10.8 / 20;
  const thumbX = sliderLeft + (sliderRight - sliderLeft) * playheadRatio;
  out.push(rect(thumbX - 5, controlsY - 7, 10, 16, '#D9DEDE', '#858C8C', 4));
  out.push(text(x + w - 14, controlsY + 1, empty ? '00:00.000 / 00:00.000' : '00:10.800 / 00:20.000', 11, COLORS.muted, 400, 'end'));
  return out.join('');
}

function drawInspector(x, y, w, h, empty) {
  const out = [];
  out.push(panel(x, y, w, h));
  const left = x + 14;
  out.push(text(left, y + 18, 'INSPECTEUR', 13, COLORS.accent, 600));
  out.push(line(left, y + 38, x + w - 14, y + 38, COLORS.border));
  out.push(button(left, y + 50, 194, 'Partager cette sélection', { h: 29, size: 12, disabled: empty }));
  out.push(line(left, y + 90, x + w - 14, y + 90, COLORS.border));
  if (empty) {
    out.push(text(left, y + 116, 'Sélectionne un élément dans la piste pour régler ses propriétés.', 11, COLORS.muted));
    out.push(text(left, y + 157, '0 médias utilisés · 0 éléments', 11, COLORS.muted));
    out.push(text(left, y + 178, '576 × 1024 · 30 i/s', 11, COLORS.muted));
  } else {
    const nameY = y + 112;
    out.push('<g clip-path="url(#inspector-name)">' +
      text(left, nameY, 'snaptik_7688080020069240086_v3.mp4', 12, COLORS.text, 400) + '</g>');
    const rows = [
      ['Position timeline', '8.96667 s'],
      ['Entrée source', '8.96667 s'],
      ['Durée', '11.03333 s'],
    ];
    let rowY = y + 154;
    for (const item of rows) {
      out.push(text(left, rowY + 14, item[0], 12, COLORS.muted));
      out.push(rect(x + w - 126, rowY, 112, 28, '#1C1C1C', '#454545', 6));
      out.push(text(x + w - 70, rowY + 14, item[1], 12, COLORS.text, 400, 'middle'));
      rowY += 38;
    }
    out.push(button(left, rowY + 5, 146, 'Appliquer les bornes', { h: 28, size: 12, disabled: true, fill: '#303030', stroke: '#3B3B3B' }));
  }
  return out.join('');
}

function toolbarIcon(x, y, kind, disabled = false, active = false) {
  return iconButton(x, y, kind, { disabled, active });
}

function drawTimelineToolbar(x, y, width, empty, compact) {
  const out = [];
  let cursor = x + 10;
  const iconY = y + 6;
  out.push(iconButton(cursor, iconY, 'plus', { active: false }));
  cursor += 31;
  out.push(button(cursor, y + 5, 82, '＋ Piste', { h: 28, size: 12 }));
  cursor += 89;
  out.push(toolbarIcon(cursor, iconY, 'pointer'));
  cursor += 30;
  out.push(line(cursor, y + 9, cursor, y + 31, '#555555'));
  cursor += 5;
  out.push(toolbarIcon(cursor, iconY, 'undo', true));
  cursor += 28;
  out.push(toolbarIcon(cursor, iconY, 'redo', true));
  cursor += 30;
  out.push(line(cursor, y + 9, cursor, y + 31, '#555555'));
  cursor += 5;
  out.push(toolbarIcon(cursor, iconY, 'split', empty));
  cursor += 28;
  out.push(toolbarIcon(cursor, iconY, 'delete', empty));
  cursor += 28;
  out.push(toolbarIcon(cursor, iconY, 'ripple', empty));
  cursor += 30;
  out.push(line(cursor, y + 9, cursor, y + 31, '#555555'));
  cursor += 5;
  out.push(toolbarIcon(cursor, iconY, 'back'));
  cursor += 29;
  out.push(rect(cursor, y + 6, 82, 27, '#1C1C1C', '#454545', 4));
  out.push(text(cursor + 41, y + 19.5, empty ? '0.000 s' : '10.800 s', 11, COLORS.text, 400, 'middle'));
  cursor += 87;
  out.push(toolbarIcon(cursor, iconY, 'forward'));
  cursor += 29;
  out.push(line(cursor, y + 9, cursor, y + 31, '#555555'));
  cursor += 5;
  out.push(toolbarIcon(cursor, iconY, 'mic'));
  cursor += 28;
  out.push(toolbarIcon(cursor, iconY, 'magnet', false, false));
  cursor += 28;
  out.push(toolbarIcon(cursor, iconY, 'link'));
  cursor += 30;
  out.push(line(cursor, y + 9, cursor, y + 31, '#555555'));
  cursor += 5;
  out.push(toolbarIcon(cursor, iconY, 'zoomOut', true));
  cursor += 28;
  const zoomWidth = compact ? 72 : 98;
  out.push(line(cursor, y + 19, cursor + zoomWidth, y + 19, '#555555', 3));
  out.push(rect(cursor + zoomWidth * 0.24 - 5, y + 12, 10, 14, '#D9DEDE', '#858C8C', 4));
  cursor += zoomWidth + 5;
  out.push(toolbarIcon(cursor, iconY, 'zoomIn'));
  cursor += 28;
  out.push(toolbarIcon(cursor, iconY, 'fit', true));
  cursor += 31;
  out.push(line(cursor, y + 9, cursor, y + 31, '#555555'));
  cursor += 8;
  out.push(button(cursor, y + 5, 158, 'Sélection de passages', { h: 28, size: 12, fill: '#303030' }));
  return out.join('');
}

function timeLabel(seconds) {
  return '00:' + String(seconds).padStart(2, '0') + '.000';
}

function timelineGeometry(x, y, w, empty, compact) {
  const headerWidth = Math.max(148, Math.min(170, w * 0.085));
  const timelineX = x + headerWidth;
  const timelineW = w - headerWidth - 3;
  const rulerY = y + 43;
  const rowY = rulerY + 24;
  const rowH = 64;
  const duration = empty ? 10 : 20;
  const splitX = timelineX + timelineW * (SELECTED_SPLIT_SECONDS / 20);
  const playheadX = timelineX + timelineW * (empty ? 0 : SELECTED_PLAYHEAD_SECONDS / duration);
  return {
    headerWidth,
    timelineX,
    timelineW,
    rulerY,
    rowY,
    rowH,
    duration,
    step: compact ? 2 : 1,
    clipTop: rowY + 2,
    clipH: rowH - 6,
    splitX,
    playheadX,
  };
}

function drawTrackControls(x, rowY) {
  const out = [];
  const cy = rowY + 31;
  out.push('<path d="M' + (x + 8) + ' ' + (cy - 5) + 'H' + (x + 22) +
    'M' + (x + 8) + ' ' + cy + 'H' + (x + 19) +
    'M' + (x + 8) + ' ' + (cy + 5) + 'H' + (x + 16) +
    '" stroke="' + COLORS.icon + '" stroke-width="1.1"/>');
  out.push(icon('lock', x + 21, rowY + 20, COLORS.icon));
  out.push(icon('eye', x + 40, rowY + 20, COLORS.icon));
  out.push(icon('sound', x + 60, rowY + 20, COLORS.icon));
  out.push(icon('dots', x + 78, rowY + 20, COLORS.icon));
  out.push(text(x + 104, cy, 'Piste 1', 12, COLORS.text));
  return out.join('');
}

function drawClips(layout) {
  const firstX = layout.timelineX;
  const secondX = layout.splitX;
  const firstW = secondX - firstX;
  const secondW = layout.timelineX + layout.timelineW - secondX;
  const top = layout.clipTop;
  const clipH = layout.clipH;
  const firstLabel = 'VIDÉO · snaptik_7688080020069240086_v3.mp4';
  const secondLabel = firstLabel;
  const first = [];
  first.push('<g clip-path="url(#clip-a)">');
  for (let xx = firstX; xx < firstX + firstW; xx += 72) {
    const tileW = Math.min(72, firstX + firstW - xx);
    first.push('<image href="data:image/png;base64,' + frame64 + '" x="' + xx + '" y="' + (top + 18) +
      '" width="' + tileW + '" height="' + (clipH - 18) + '" preserveAspectRatio="xMidYMid slice"/>');
  }
  first.push(rect(firstX + 1, top + 1, firstW - 2, 18, '#111819', 'none'));
  first.push(text(firstX + 5, top + 10, firstLabel, 11, COLORS.text));
  first.push('</g>');
  first.push(rect(firstX, top, firstW, clipH, 'none', COLORS.border, 3));
  const second = [];
  second.push('<g clip-path="url(#clip-b)">');
  for (let xx = secondX; xx < secondX + secondW; xx += 72) {
    const tileW = Math.min(72, secondX + secondW - xx);
    second.push('<image href="data:image/png;base64,' + frame64 + '" x="' + xx + '" y="' + (top + 18) +
      '" width="' + tileW + '" height="' + (clipH - 18) + '" preserveAspectRatio="xMidYMid slice"/>');
  }
  second.push(rect(secondX + 1, top + 1, secondW - 2, 18, '#111819', 'none'));
  second.push(text(secondX + 5, top + 10, secondLabel, 11, COLORS.text));
  second.push('</g>');
  second.push(rect(secondX, top, secondW, clipH, 'none', COLORS.accent, 3, 2));
  return first.join('') + second.join('');
}

function drawTimeline(x, y, w, h, empty, compact, layout) {
  const out = [];
  out.push(rect(x, y, w, h, COLORS.canvas, COLORS.border, 0));
  out.push(drawTimelineToolbar(x, y, w, empty, compact));
  const { headerWidth, timelineX, timelineW, rulerY, rowY, rowH, duration, step } = layout;
  out.push(rect(x + 1, rulerY, headerWidth - 1, 24, '#252525'));
  out.push(rect(timelineX, rulerY, timelineW, 24, '#252525'));
  out.push(line(x + 1, rulerY + 24, x + w - 1, rulerY + 24, COLORS.border));
  for (let sec = 0; sec <= duration; sec += step) {
    const xx = timelineX + timelineW * (sec / duration);
    out.push(line(xx, rulerY + (sec % 2 === 0 ? 12 : 16), xx, rowY + rowH, sec % 2 === 0 ? '#444A4A' : '#383D3D'));
    const labelAnchor = sec === 0 ? 'start' : (sec === duration ? 'end' : 'middle');
    const labelX = xx + (sec === 0 ? 3 : (sec === duration ? -3 : 0));
    out.push(text(labelX, rulerY + 8, timeLabel(sec), 10, sec % 2 === 0 ? COLORS.muted : '#777D7D', 400, labelAnchor));
  }
  out.push(rect(x + 1, rowY, headerWidth - 1, rowH, COLORS.selectedRow));
  out.push(rect(timelineX, rowY, timelineW, rowH, '#202121'));
  out.push(line(x + 1, rowY + rowH, x + w - 1, rowY + rowH, COLORS.border));
  out.push(drawTrackControls(x, rowY));
  if (!empty) {
    out.push(drawClips(layout));
  }
  const playhead = layout.playheadX;
  out.push(rect(playhead - 1, rulerY, 2, rowY + rowH - rulerY, COLORS.white));
  out.push('<path d="M' + (playhead - 5) + ' ' + (rulerY - 2) + 'H' + (playhead + 5) +
    'V' + (rulerY + 5) + 'L' + playhead + ' ' + (rulerY + 10) + 'L' + (playhead - 5) + ' ' + (rulerY + 5) + 'Z" fill="' + COLORS.white + '"/>');
  const overviewY = rowY + rowH + 9;
  out.push(rect(x + 10, overviewY, w - 20, 6, '#373B3B', 'none', 3));
  out.push(rect(x + 10, overviewY - 1, w - 20, 8, '#626969', 'none', 4));
  return out.join('');
}

function makeScreen(mode) {
  const compact = mode === 'compact';
  const empty = mode === 'empty';
  const width = compact ? 1280 : 1919;
  const height = compact ? 820 : 1031;
  const panelY = compact ? 146 : 134;
  const panelH = compact ? 369 : 452;
  const timelineY = compact ? 523 : 594;
  const timelineH = compact ? 289 : 429;
  const margin = compact ? 8 : 12;
  const leftW = compact ? 280 : 420;
  const rightW = compact ? 300 : 375;
  const gap = compact ? 8 : 10;
  const centerW = width - margin * 2 - leftW - rightW - gap * 2;
  const leftX = margin;
  const centerX = leftX + leftW + gap;
  const rightX = centerX + centerW + gap;
  const playerH = Math.min(compact ? 248 : 370, panelH - (compact ? 110 : 82));
  const playerW = Math.round(playerH * 9 / 16);
  const playerX = Math.round(centerX + (centerW - playerW) / 2);
  const playerY = panelY + (compact ? 52 : 50);
  const playerClip = '<clipPath id="player-frame"><rect x="' + (playerX + 2) + '" y="' + (playerY + 2) +
    '" width="' + (playerW - 4) + '" height="' + (playerH - 4) + '" rx="1"/></clipPath>';
  const leftNameX = leftX + 12 + 94;
  const mediaNameTop = panelY + 91 + (compact ? 10 : 20);
  const mediaNameHeight = compact ? 42 : 20;
  const mediaNameClip = '<clipPath id="media-name"><rect x="' + leftNameX + '" y="' + mediaNameTop +
    '" width="' + (leftW - 24 - 94 - 10) + '" height="' + mediaNameHeight + '"/></clipPath>';
  const mediaThumbClip = '<clipPath id="media-thumb"><rect x="' + (leftX + 22) + '" y="' + (panelY + 91 + 15) +
    '" width="72" height="56" rx="3"/></clipPath>';
  const inspectorNameClip = '<clipPath id="inspector-name"><rect x="' + (rightX + 14) + '" y="' + (panelY + 102) +
    '" width="' + (rightW - 28) + '" height="20"/></clipPath>';
  const timelineX = 8;
  const timelineW = width - 16;
  const timelineLayout = timelineGeometry(timelineX, timelineY, timelineW, empty, compact);
  const header = projectContextRow(width, compact, empty);
  const out = [];
  out.push('<svg xmlns="http://www.w3.org/2000/svg" width="' + width + '" height="' + height +
    '" viewBox="0 0 ' + width + ' ' + height + '">');
  out.push('<defs>' + playerClip + mediaNameClip + mediaThumbClip + inspectorNameClip +
    '<clipPath id="clip-a"><rect x="' + timelineLayout.timelineX +
    '" y="' + timelineLayout.clipTop + '" width="' + (timelineLayout.splitX - timelineLayout.timelineX) +
    '" height="' + timelineLayout.clipH + '"/></clipPath>' +
    '<clipPath id="clip-b"><rect x="' + timelineLayout.splitX +
    '" y="' + timelineLayout.clipTop + '" width="' + (timelineLayout.timelineX + timelineLayout.timelineW - timelineLayout.splitX) +
    '" height="' + timelineLayout.clipH + '"/></clipPath></defs>');
  out.push(rect(0, 0, width, height, COLORS.bg));
  out.push('<image href="data:image/png;base64,' + (compact ? shellCompact64 : shell64) + '" x="0" y="0" width="' + width + '" height="78" preserveAspectRatio="none"/>');
  out.push(header);
  out.push(drawLibrary(leftX, panelY, leftW, panelH, empty, compact));
  out.push(drawPreview(centerX, panelY, centerW, panelH, empty, compact));
  out.push(drawInspector(rightX, panelY, rightW, panelH, empty));
  out.push(drawTimeline(timelineX, timelineY, timelineW, timelineH, empty, compact, timelineLayout));
  out.push('</svg>');
  return out.join('');
}

async function writeScreen(filenameBase, mode) {
  const svg = makeScreen(mode);
  const svgPath = path.join(ROOT, filenameBase + '.svg');
  const pngPath = path.join(ROOT, filenameBase + '.png');
  await writeFile(svgPath, svg, 'utf8');
  await sharp(Buffer.from(svg)).png().toFile(pngPath);
  return await readFile(pngPath);
}

const selectedPng = await writeScreen('01-montage-selection-1919x1031', 'selected');
await writeScreen('02-montage-sans-media-1919x1031', 'empty');
await writeScreen('03-montage-selection-1280x820', 'compact');

const comparisonWidth = 1920;
const comparisonHeight = 590;
const inset = 8;
const gap = 8;
const imageWidth = (comparisonWidth - inset * 2 - gap) / 2;
const imageHeight = 508;
const capcut64 = capcutBytes.toString('base64');
const selected64 = selectedPng.toString('base64');
const comparisonSvg = [
  '<svg xmlns="http://www.w3.org/2000/svg" width="' + comparisonWidth + '" height="' + comparisonHeight +
    '" viewBox="0 0 ' + comparisonWidth + ' ' + comparisonHeight + '">',
  rect(0, 0, comparisonWidth, comparisonHeight, COLORS.bg),
  text(inset + 4, 23, 'CAPCUT · CAPTURE FOURNIE', 13, COLORS.text, 600),
  text(inset + imageWidth + gap + 4, 23, 'TRACK CONTENT · V3 GRANDE LARGEUR', 13, COLORS.text, 600),
  rect(inset, 42, imageWidth, imageHeight + 2, COLORS.panel, COLORS.border, 3),
  rect(inset + imageWidth + gap, 42, imageWidth, imageHeight + 2, COLORS.panel, COLORS.border, 3),
  '<image href="data:image/png;base64,' + capcut64 + '" x="' + inset + '" y="43" width="' + imageWidth +
    '" height="' + imageHeight + '" preserveAspectRatio="xMidYMid meet"/>',
  '<image href="data:image/png;base64,' + selected64 + '" x="' + (inset + imageWidth + gap) +
    '" y="43" width="' + imageWidth + '" height="' + imageHeight + '" preserveAspectRatio="xMidYMid meet"/>',
  '</svg>',
].join('');
await writeFile(path.join(ROOT, '04-comparaison-capcut-v3.svg'), comparisonSvg, 'utf8');
await sharp(Buffer.from(comparisonSvg)).png().toFile(path.join(ROOT, '04-comparaison-capcut-v3.png'));

console.log('V3 générée : 3 écrans SVG/PNG et une comparaison CapCut/Track Content SVG/PNG.');
