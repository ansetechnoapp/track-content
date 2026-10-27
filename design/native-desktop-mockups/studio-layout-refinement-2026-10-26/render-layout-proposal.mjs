import fs from 'node:fs/promises';
import path from 'node:path';
import sharp from 'sharp';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(here, 'baseline');
const out = (name) => path.join(here, name);
const W = 1920;
const COLORS = {
  shell: '#202020',
  shellLight: '#f4f5ef',
  canvas: '#0d1517',
  panel: '#141f21',
  panelAlt: '#192426',
  line: '#344547',
  text: '#e1ebe8',
  muted: '#9eb1ad',
  accent: '#42c9a2',
  selected: '#1b4b40',
  clip: '#1f6c53',
  timeline: '#0d1416',
};

const xml = (value) => String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
const rect = (x, y, w, h, fill, stroke = 'none', radius = 0) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}"${stroke === 'none' ? '' : ` stroke="${stroke}"`}/>`;
const line = (x1, y1, x2, y2, stroke = COLORS.line, width = 1) =>
  `<path d="M${x1} ${y1}H${x2}V${y2}" fill="none" stroke="${stroke}" stroke-width="${width}"/>`;
const text = (x, y, value, size = 13, fill = COLORS.text, weight = 400, anchor = 'start') =>
  `<text x="${x}" y="${y}" font-family="Segoe UI, sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}">${xml(value)}</text>`;
const button = (x, y, w, value, { active = false, primary = false, small = false, disabled = false } = {}) => {
  const fill = disabled ? '#2b2b2b' : primary || active ? COLORS.selected : '#202a2c';
  const stroke = disabled ? '#3b3b3b' : primary || active ? COLORS.accent : '#3a4b4d';
  const h = small ? 27 : 31;
  return rect(x, y, w, h, fill, stroke, 5) + text(x + w / 2, y + h / 2 + 4, value, small ? 11 : 12, disabled ? '#777777' : COLORS.text, active ? 600 : 400, 'middle');
};
const panel = (x, y, w, h) => rect(x, y, w, h, COLORS.panel, COLORS.line, 8);

const originalStudio = path.join(baseline, 'studio-video-user.png');
const previewBuffer = await sharp(originalStudio)
  .extract({ left: 752, top: 384, width: 208, height: 370 })
  .png()
  .toBuffer();
const previewData = `data:image/png;base64,${previewBuffer.toString('base64')}`;
const firstFrameBuffer = await sharp(path.join(baseline, 'capcut-reference-user.png'))
  .extract({ left: 862, top: 78, width: 248, height: 337 })
  .png()
  .toBuffer();
const firstFrameData = `data:image/png;base64,${firstFrameBuffer.toString('base64')}`;

function topShell() {
  let svg = rect(0, 0, W, 38, COLORS.shell) + text(18, 25, 'e', 15, '#d9e5e1', 600);
  svg += text(51, 25, 'Fichier     Modifier     Affichage     Aide', 12, '#c5cecb');
  svg += rect(0, 38, W, 40, COLORS.shellLight) + text(22, 63, 'Espace : Studio de montage', 13, '#3c5148', 600);
  svg += rect(248, 45, 270, 27, '#e6e9e1', '#ccd1ca', 4) + text(261, 63, 'Expérience avec une bouteille Mirinda', 12, '#47564f');
  svg += text(534, 63, '+', 18, '#41514a', 600) + rect(575, 42, 210, 32, '#e7efe5', '#729f73', 5);
  svg += text(595, 63, '▶  Studio de montage', 12, '#455c4d', 600) + text(766, 62, '×', 13, '#455c4d');
  svg += text(811, 63, '⌂', 16, '#495950') + text(844, 63, 'Accueil agents', 12, '#4b5a53') + text(1003, 63, 'Navigateur', 12, '#4b5a53');
  return svg;
}

function viewTabs(y, selected, mainWidth) {
  const labels = ['Montage vidéo', 'Frame sélectionnée', 'Lecteur vidéo', 'Timeline'];
  const widths = [176, 190, 160, 118];
  let x = 18;
  let svg = '';
  for (let i = 0; i < labels.length; i += 1) {
    svg += button(x, y, widths[i], labels[i], { active: labels[i] === selected });
    x += widths[i] + 8;
  }
  svg += line(18, y + 38, mainWidth - 18, y + 38, '#273638', 1);
  return svg;
}

function studioHeader(mainWidth, mode) {
  let svg = rect(0, 78, mainWidth, 62, COLORS.canvas);
  svg += text(22, 104, 'Studio de montage', 20, COLORS.text, 500);
  svg += text(22, 125, mode === 'timeline' ? 'Montage vidéo · timeline' : 'Montage vidéo · pistes texte et audio', 12, COLORS.muted);
  const actions = [
    ['Exporter la timeline', 150],
    ['Bibliothèque', 116],
    ['Importer des médias', 154],
  ];
  let x = mainWidth - 18;
  for (const [label, width] of actions) {
    x -= width;
    svg += button(x, 94, width, label, { small: true });
    x -= 8;
  }
  svg += line(10, 140, mainWidth - 10, 140, '#2d3a3c', 1);
  return svg;
}

function editorToolbar(y, mode, mainWidth, addMenuInTimeline = false) {
  const title = mode === 'timeline' ? 'Timeline du montage' : 'Montage vidéo';
  let svg = text(22, y + 23, title, 18, COLORS.text, 500);
  const separatorX = mode === 'timeline' ? 204 : 161;
  svg += `<path d="M${separatorX} ${y + 4}v20" stroke="#526062" stroke-width="1"/>`;
  svg += text(separatorX + 10, y + 18, 'Montage des rushs', 10, COLORS.muted);
  let x = mode === 'timeline' ? 316 : 280;
  const actions = mode === 'timeline' || addMenuInTimeline
    ? [['Enregistrer', 98, true], ['▶ Rendre la vidéo', 134, false]]
    : [['+ Texte', 74, false], ['+ Audio', 78, false], ['+ Vidéo…', 88, false], ['Enregistrer', 98, true], ['▶ Rendre la vidéo', 134, false]];
  for (const [label, width, disabled] of actions) {
    svg += button(x, y, width, label, { small: true, disabled });
    x += width + 7;
  }
  svg += text(x + 4, y + 18, 'Enregistré', 10, COLORS.muted);
  return svg;
}

function leftWorkspace(x, y, w, h, tab) {
  let svg = panel(x, y, w, h);
  const pad = 12;
  const innerX = x + pad;
  svg += text(innerX, y + 23, 'MONTAGE', 10, COLORS.accent, 600);
  svg += button(innerX, y + 31, w - pad * 2, 'Montage des rushs  ▾', { small: true });
  const tabY = y + 68;
  const firstW = Math.floor((w - pad * 2 - 6) / 2);
  svg += button(innerX, tabY, firstW, 'Séquences', { active: tab === 'Séquences', small: true });
  svg += button(innerX + firstW + 6, tabY, firstW, 'Médias', { active: tab === 'Médias', small: true });
  svg += line(innerX, tabY + 36, x + w - pad, tabY + 36, '#344547', 1);

  if (tab === 'Médias') {
    svg += text(innerX, y + 128, 'MÉDIAS DE LA COMPOSITION', 10, COLORS.accent, 600);
    svg += button(x + w - 98, y + 110, 82, '＋ Importer', { small: true });
    const rowY = y + 147;
    svg += rect(innerX, rowY, w - pad * 2, 72, '#1c292b', '#2e4143', 6);
    svg += rect(innerX + 8, rowY + 8, 52, 56, '#0a0f11', '#3b5557', 3);
    svg += `<image href="${firstFrameData}" x="${innerX + 20}" y="${rowY + 8}" width="28" height="56" preserveAspectRatio="xMidYMid slice"/>`;
    svg += text(innerX + 70, rowY + 24, 'snaptik_76880020069240086_v3.mp4', 11, COLORS.text, 500);
    svg += text(innerX + 70, rowY + 47, 'VIDÉO · 20.000 s', 10, COLORS.muted);
  } else {
    svg += text(innerX, y + 128, 'PISTES', 10, COLORS.accent, 600);
    svg += rect(innerX, y + 145, w - pad * 2, 58, COLORS.selected, '#2b8067', 5);
    svg += text(innerX + 10, y + 166, 'VIDÉO · snaptik_76880020069240086_v3.mp4', 11, COLORS.text, 500);
    svg += text(innerX + 10, y + 188, '20.000 s', 10, COLORS.muted);
  }
  return svg;
}

function previewPanel(x, y, w, h) {
  let svg = panel(x, y, w, h);
  svg += text(x + 14, y + 23, 'APERÇU DU MONTAGE', 10, COLORS.accent, 600);
  svg += text(x + w - 148, y + 22, '576 × 1024', 10, COLORS.muted);
  svg += button(x + w - 103, y + 9, 89, 'Agrandir', { small: true });
  const availableH = h - 64;
  const frameH = Math.min(availableH, w * 0.46);
  const frameW = frameH * 9 / 16;
  const frameX = x + (w - frameW) / 2;
  const frameY = y + 32 + (availableH - frameH) / 2;
  svg += rect(frameX - 1, frameY - 1, frameW + 2, frameH + 2, '#070c0d', '#26383a', 2);
  svg += `<image href="${previewData}" x="${frameX}" y="${frameY}" width="${frameW}" height="${frameH}" preserveAspectRatio="xMidYMid meet"/>`;
  svg += rect(x + 12, y + h - 39, 62, 27, '#28383a', 'none', 4) + text(x + 43, y + h - 21, '▶  ■', 10, COLORS.text, 500, 'middle');
  svg += rect(x + 84, y + h - 29, Math.max(100, w - 210), 5, '#344547', 'none', 3);
  svg += rect(x + 84 + Math.max(100, w - 210) * 0.918, y + h - 35, 3, 17, COLORS.accent, 'none', 2);
  svg += text(x + w / 2, y + h - 16, '00:18.366 / 00:20.000', 10, COLORS.muted, 400, 'middle');
  return svg;
}

function inspector(x, y, w, h) {
  let svg = panel(x, y, w, h);
  svg += text(x + 14, y + 23, 'INSPECTEUR', 10, COLORS.accent, 600);
  svg += line(x + 14, y + 34, x + w - 14, y + 34, '#344547', 1);
  svg += text(x + 14, y + 58, 'snaptik_76880020069240086_v3.mp4', 11, COLORS.text, 500);
  const labels = [
    ['Position timeline', '0.000 s'],
    ['Entrée source', '0.000 s'],
    ['Durée', '20.000 s'],
  ];
  let yy = y + 92;
  for (const [label, value] of labels) {
    svg += text(x + 14, yy, label, 12, COLORS.muted);
    svg += rect(x + 14, yy + 8, w - 28, 31, '#202a2c', '#354648', 4);
    svg += text(x + 24, yy + 29, value, 12, COLORS.text);
    yy += 56;
  }
  svg += button(x + 14, yy + 2, Math.min(194, w - 28), 'Appliquer les bornes', { small: true, disabled: true });
  return svg;
}

function timelineIcon(x, y, kind, color = '#bec7c5') {
  const s = `stroke="${color}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" fill="none"`;
  const paths = {
    pointer: `<path d="M${x + 6} ${y + 3}l11 12-5 1 3 5-3 1-3-5-3 4z" fill="${color}" stroke="none"/>`,
    undo: `<path ${s} d="M${x + 18} ${y + 8}H${x + 10}a5 5 0 1 0 0 10h5M${x + 10} ${y + 5}l-4 3 4 3"/>`,
    redo: `<path ${s} d="M${x + 5} ${y + 8}h8a5 5 0 1 1 0 10H${x + 8}M${x + 13} ${y + 5}l4 3-4 3"/>`,
    split: `<circle ${s} cx="${x + 7}" cy="${y + 7}" r="2"/><circle ${s} cx="${x + 17}" cy="${y + 17}" r="2"/><path ${s} d="M${x + 8} ${y + 16}l8-8"/>`,
    delete: `<path ${s} d="M${x + 5} ${y + 7}h14M${x + 8} ${y + 7}l1 13h6l1-13M${x + 9} ${y + 5}h6"/>`,
    ripple: `<path ${s} d="M${x + 5} ${y + 7}h10M${x + 7} ${y + 7}l1 12h5l1-12M${x + 18} ${y + 8}v9m-3-3 3 3 3-3"/>`,
    back: `<path d="M${x + 7} ${y + 6}l8 6-8 6z" fill="${color}"/><path ${s} d="M${x + 4} ${y + 5}v14"/>`,
    forward: `<path d="M${x + 17} ${y + 6}l-8 6 8 6z" fill="${color}"/><path ${s} d="M${x + 20} ${y + 5}v14"/>`,
    mic: `<rect ${s} x="${x + 9}" y="${y + 3}" width="6" height="12" rx="3"/><path ${s} d="M${x + 6} ${y + 12}a6 6 0 0 0 12 0M${x + 12} ${y + 18}v3"/>`,
    magnet: `<path ${s} d="M${x + 6} ${y + 5}v7a6 6 0 0 0 12 0v-7M${x + 6} ${y + 8}h4M${x + 14} ${y + 8}h4"/>`,
    link: `<path ${s} d="M${x + 9} ${y + 8}l-2 2a4 4 0 0 0 6 6l2-2M${x + 15} ${y + 16}l2-2a4 4 0 0 0-6-6l-2 2M${x + 8} ${y + 16}l8-8"/>`,
    zoomOut: `<circle ${s} cx="${x + 10}" cy="${y + 10}" r="6"/><path ${s} d="M${x + 14} ${y + 14}l5 5M${x + 7} ${y + 10}h6"/>`,
    zoomIn: `<circle ${s} cx="${x + 10}" cy="${y + 10}" r="6"/><path ${s} d="M${x + 14} ${y + 14}l5 5M${x + 7} ${y + 10}h6M${x + 10} ${y + 7}v6"/>`,
    fit: `<path ${s} d="M${x + 4} ${y + 8}v-4h4M${x + 16} ${y + 4}h4v4M${x + 4} ${y + 16}v4h4M${x + 16} ${y + 20}h4v-4"/>`,
  };
  return `<g>${paths[kind]}</g>`;
}

function timelineIconButton(x, y, kind, enabled = true) {
  return timelineIcon(x, y, kind, enabled ? '#bec7c5' : '#666d6f');
}

function trackControls(x, y, kind, rowHeight) {
  const centerY = y + rowHeight / 2;
  const iconColor = '#a3a3a3';
  let svg = '';
  if (kind === 'video') {
    svg += rect(x + 5, centerY - 5, 15, 10, 'none', iconColor, 1);
    svg += `<path d="M${x + 10} ${centerY - 3}l6 3-6 3z" fill="${iconColor}"/>`;
  } else if (kind === 'text') {
    svg += text(x + 12, centerY + 4, 'T', 12, iconColor, 500, 'middle');
  } else {
    for (const [i, v] of [3, 7, 4, 9, 5].entries()) {
      svg += `<path d="M${x + 6 + i * 3} ${centerY - v / 2}v${v}" stroke="${iconColor}" stroke-width="1.2"/>`;
    }
  }
  const lockX = x + 34;
  svg += `<path d="M${lockX - 3} ${centerY - 1}v-3a3 3 0 0 1 6 0v3M${lockX - 4} ${centerY - 1}h8v8h-8z" fill="none" stroke="${iconColor}" stroke-width="1.2"/>`;
  const eyeX = x + 53;
  svg += `<path d="M${eyeX - 6} ${centerY}q6-8 12 0-6 8-12 0z" fill="none" stroke="${iconColor}" stroke-width="1.2"/><circle cx="${eyeX}" cy="${centerY}" r="1.5" fill="${iconColor}"/>`;
  const speakerX = x + 73;
  svg += `<path d="M${speakerX - 5} ${centerY - 2}h3l4-3v10l-4-3h-3z" fill="${iconColor}"/><path d="M${speakerX + 4} ${centerY - 3}q4 3 0 6" fill="none" stroke="${iconColor}" stroke-width="1.2"/>`;
  svg += [0, 1, 2].map((i) => `<circle cx="${x + 92}" cy="${centerY - 3 + i * 3}" r="1" fill="${iconColor}"/>`).join('');
  return svg;
}

function timelinePanel(x, y, w, h, mode, addMenuInTimeline = false) {
  let svg = rect(x, y, w, h, '#262626', '#363636', 0);
  const toolbarY = y + 7;
  let bx = x + 10;
  if (mode === 'timeline' || addMenuInTimeline) {
    svg += rect(bx, toolbarY - 1, 28, 28, COLORS.selected, COLORS.accent, 5);
    svg += text(bx + 14, toolbarY + 18, '+', 17, '#00beca', 500, 'middle'); bx += 33;
  }
  svg += timelineIconButton(bx, toolbarY + 1, 'pointer'); bx += 25;
  svg += line(bx, toolbarY + 1, bx, toolbarY + 23, '#555'); bx += 5;
  svg += timelineIconButton(bx, toolbarY + 1, 'undo', false); bx += 23;
  svg += timelineIconButton(bx, toolbarY + 1, 'redo', false); bx += 26;
  svg += line(bx, toolbarY + 1, bx, toolbarY + 23, '#555'); bx += 5;
  svg += timelineIconButton(bx, toolbarY + 1, 'split'); bx += 23;
  svg += timelineIconButton(bx, toolbarY + 1, 'delete'); bx += 23;
  svg += timelineIconButton(bx, toolbarY + 1, 'ripple'); bx += 27;
  svg += line(bx, toolbarY + 1, bx, toolbarY + 23, '#555'); bx += 5;
  svg += timelineIconButton(bx, toolbarY + 1, 'back'); bx += 24;
  svg += rect(bx, toolbarY + 1, 86, 23, '#313131', '#494949', 2) + text(bx + 43, toolbarY + 17, '18.367 s', 10, '#d1d1d1', 400, 'middle'); bx += 88;
  svg += timelineIconButton(bx, toolbarY + 1, 'forward'); bx += 27;
  svg += line(bx, toolbarY + 1, bx, toolbarY + 23, '#555'); bx += 5;
  svg += timelineIconButton(bx, toolbarY + 1, 'mic', false); bx += 23;
  svg += timelineIconButton(bx, toolbarY + 1, 'magnet', false); bx += 23;
  svg += timelineIconButton(bx, toolbarY + 1, 'link', false); bx += 27;
  svg += line(bx, toolbarY + 1, bx, toolbarY + 23, '#555'); bx += 5;
  svg += timelineIconButton(bx, toolbarY + 1, 'zoomOut', false); bx += 23;
  svg += rect(bx, toolbarY + 11, 86, 3, '#545454', 'none', 2);
  svg += rect(bx + 6, toolbarY + 8, 9, 9, '#a8a8a8', 'none', 2); bx += 89;
  svg += timelineIconButton(bx, toolbarY + 1, 'zoomIn'); bx += 23;
  svg += timelineIconButton(bx, toolbarY + 1, 'fit', false);

  const labelW = Math.min(128, Math.max(96, w * 0.075));
  const timelineLeft = x + 5 + labelW;
  const timelineRight = x + w - 2;
  const timelineW = timelineRight - timelineLeft;
  const rulerY = y + 36;
  const rulerH = 26;
  const maxRow = mode === 'timeline' ? 88 : 64;
  const rowH = Math.min(maxRow, Math.max(22, (h - 82) / 3));
  const rowsY = rulerY + rulerH;
  const rowsEnd = rowsY + rowH * 3;
  svg += rect(x + 5, rulerY, w - 10, rulerH, '#232323', 'none', 0);
  const tickStep = w < 1200 ? 5 : 2;
  for (let t = 0; t <= 20; t += tickStep) {
    const xx = timelineLeft + timelineW * (t / 20);
    svg += `<path d="M${xx} ${rulerY}v${rulerH}" stroke="#393939" stroke-width="1"/>`;
    svg += text(xx + 4, rulerY + 16, `00:${String(t).padStart(2, '0')}.000`, 9, '#969696');
  }
  const tracks = ['video', 'text', 'audio'];
  for (let i = 0; i < tracks.length; i += 1) {
    const ry = rowsY + i * rowH;
    svg += rect(x + 5, ry, w - 10, rowH, i % 2 ? '#282828' : '#2b2b2b', 'none', 0);
    svg += trackControls(x + 6, ry, tracks[i], rowH);
    svg += `<path d="M${x + 5} ${ry + rowH}H${x + w - 2}" stroke="#393939" stroke-width="1"/>`;
  }
  svg += `<path d="M${timelineLeft} ${rulerY}V${rowsEnd}" stroke="#3d3d3d" stroke-width="1"/>`;
  for (let t = 0; t <= 20; t += tickStep) {
    const xx = timelineLeft + timelineW * (t / 20);
    svg += `<path d="M${xx} ${rowsY}V${rowsEnd}" stroke="#393939" stroke-width="1"/>`;
  }
  const clipX = timelineLeft;
  const clipW = timelineW - 3;
  const rowTop = rowsY + 2;
  const headerH = mode === 'timeline' ? 15 : 13;
  const thumbBottom = rowsY + rowH - 5;
  svg += rect(clipX, rowTop, clipW, rowH - 4, '#303f41', '#00beca', 2);
  svg += rect(clipX + 1, rowTop + 1, clipW - 2, headerH, '#008492', 'none', 0);
  svg += text(clipX + 5, rowTop + 11, 'snaptik_76880020069240086_v3.mp4', 9, '#ecfffa', 500);
  for (let xx = clipX + 1; xx < clipX + clipW; xx += 72) {
    const tileW = Math.min(72, clipX + clipW - xx);
    svg += `<image href="${firstFrameData}" x="${xx}" y="${rowTop + headerH}" width="${tileW}" height="${thumbBottom - rowTop - headerH}" preserveAspectRatio="none"/>`;
  }
  svg += rect(clipX + 1, thumbBottom, clipW - 2, 4, '#00b6c3', 'none', 0);
  const playheadX = timelineLeft + timelineW * (18.3667 / 20);
  svg += rect(playheadX - 1, rulerY, 2, rowsEnd - rulerY, '#f5f5f5');
  svg += rect(playheadX - 4, rulerY - 1, 8, 8, '#f5f5f5');
  const navY = Math.min(y + h - 13, rowsEnd + 5);
  const navW = w - 20;
  svg += rect(x + 10, navY, navW, 3, '#454545', 'none', 2);
  svg += rect(x + 10, navY, navW, 3, '#717171', 'none', 2);
  return svg;
}

function dockPanel() {
  const x = 1120;
  let svg = rect(x, 78, W - x, 66, '#302333', '#3f3044');
  svg += rect(x + 14, 96, 126, 30, '#49364f', '#6f5975', 14) + text(x + 77, 115, 'PANNEAU PARTAGÉ', 9, '#dfd4e1', 600, 'middle');
  svg += text(x + 160, 105, 'DOCK DROIT', 9, '#b6a6ba') + text(x + 160, 125, 'Surface intégrée', 12, '#ebe3ed');
  svg += rect(x, 145, W - x, 887, '#f5f5f5');
  svg += text(x + (W - x) / 2, 565, 'Contenu du dock non reproduit dans cette maquette', 13, '#727272', 400, 'middle');
  svg += text(x + (W - x) / 2, 588, 'La capture egui ne montre pas les pixels WebView2.', 11, '#929292', 400, 'middle');
  return svg;
}

function render({ mode = 'video', dock = false, libraryTab = 'Médias', height = 1080, addMenuInTimeline = false } = {}) {
  const mainWidth = dock ? 1120 : W;
  const headerY = 78;
  const navY = 151;
  const toolbarY = 204;
  const workspaceY = 246;
  const bottom = height - 22;
  const workH = bottom - workspaceY;
  const timelineRatio = mode === 'timeline' ? 0.46 : 0.34;
  const timelineH = Math.round(workH * timelineRatio);
  const gap = 12;
  const pad = 16;
  const innerW = mainWidth - pad * 2;
  const slotW = innerW - gap * 2;
  const leftW = Math.min(560, Math.max(260, slotW * 0.30));
  const inspectorW = Math.min(520, Math.max(300, slotW * 0.28));
  const previewW = slotW - leftW - inspectorW;
  const stageH = workH - timelineH - gap;
  const leftX = pad;
  const previewX = leftX + leftW + gap;
  const inspectorX = previewX + previewW + gap;
  const timelineY = workspaceY + stageH + gap;

  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${height}" viewBox="0 0 ${W} ${height}">`;
  svg += rect(0, 0, W, height, COLORS.canvas) + topShell();
  svg += studioHeader(mainWidth, mode);
  svg += rect(0, headerY + 62, mainWidth, 11, COLORS.canvas);
  svg += viewTabs(navY, mode === 'timeline' ? 'Timeline' : 'Montage vidéo', mainWidth);
  svg += editorToolbar(toolbarY, mode, mainWidth, addMenuInTimeline);
  svg += leftWorkspace(leftX, workspaceY, leftW, stageH, libraryTab);
  svg += previewPanel(previewX, workspaceY, previewW, stageH);
  svg += inspector(inspectorX, workspaceY, inspectorW, stageH);
  svg += timelinePanel(pad, timelineY, innerW, timelineH, mode, addMenuInTimeline);
  if (dock) svg += dockPanel();
  svg += '</svg>';
  return svg;
}

for (const [filename, options] of [
  ['proposal-montage-wide.png', { mode: 'video', libraryTab: 'Médias' }],
  ['proposal-montage-add-menu.png', { mode: 'video', libraryTab: 'Médias', addMenuInTimeline: true }],
  ['proposal-timeline-wide.png', { mode: 'timeline', libraryTab: 'Médias' }],
  ['proposal-timeline-sequences-wide.png', { mode: 'timeline', libraryTab: 'Séquences' }],
  ['proposal-timeline-dock-open.png', { mode: 'timeline', libraryTab: 'Médias', dock: true, height: 1032 }],
]) {
  const svg = render(options);
  await fs.writeFile(out(filename.replace('.png', '.svg')), svg);
  await sharp(Buffer.from(svg)).png().toFile(out(filename));
}
