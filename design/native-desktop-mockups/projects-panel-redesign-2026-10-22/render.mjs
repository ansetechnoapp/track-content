import fs from 'node:fs';
import path from 'node:path';
import sharp from 'sharp';

const outDir = path.dirname(new URL(import.meta.url).pathname.replace(/^\//, '').replaceAll('%20', ' '));
const repo = path.resolve(outDir, '..', '..', '..');
const baselinePath = path.join(repo, 'design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/projects-current-v519-active.png');
const baseline = fs.readFileSync(baselinePath);
const W = 1280;
const H = 800;

const esc = (v) => String(v).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
const R = (x, y, w, h, fill, stroke = 'none', radius = 0, sw = 1, extra = '') => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}" ${extra}/>`;
const L = (x1, y1, x2, y2, color = '#d8ddd7', sw = 1, extra = '') => `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="${sw}" ${extra}/>`;
const T = (x, y, value, size = 13, fill = '#4a5554', weight = 400, extra = '') => `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}" ${extra}>${esc(value)}</text>`;
const C = (x, y, value, size = 13, fill = '#4a5554', weight = 400) => T(x, y, value, size, fill, weight, 'text-anchor="middle"');

function button(x, y, w, label, primary = false, small = false) {
  const h = small ? 27 : 34;
  const fill = primary ? '#2563eb' : '#f4f6f3';
  const stroke = primary ? '#2563eb' : '#d2d8d2';
  const color = primary ? '#ffffff' : '#43504f';
  return R(x, y, w, h, fill, stroke, 5) + C(x + w / 2, y + h / 2 + 4, label, small ? 11 : 12, color, primary ? 600 : 500);
}

function shell(panelOpen) {
  let s = R(0, 0, W, H, '#f3f5ef');
  s += R(0, 0, W, 38, '#252729');
  s += R(11, 10, 18, 18, '#131619', 'none', 3) + C(20, 23, 'e', 14, '#ffffff', 700);
  let mx = 42;
  for (const item of ['Fichier', 'Modifier', 'Affichage', 'Aide']) {
    s += T(mx, 24, item, 12, '#d6d9dc', 400);
    mx += item.length * 7 + 22;
  }
  // The real Windows titlebar keeps these four accessible actions on the right.
  const actionX = 1061;
  for (let i = 0; i < 4; i++) {
    s += R(actionX + i * 37, 4, 32, 30, i === 2 && panelOpen ? '#3f482e' : 'transparent', 'none', 4);
  }
  s += C(actionX + 16, 23, '◉', 14, '#d6d9dc', 500);
  s += C(actionX + 53, 23, '▰', 13, '#d6d9dc', 500);
  s += C(actionX + 90, 23, '▣', 13, panelOpen ? '#c6ed72' : '#d6d9dc', 500);
  s += C(actionX + 127, 23, '▤', 13, '#d6d9dc', 500);
  s += L(1210, 0, 1210, 38, '#3c3e40');
  s += C(1226, 22, '—', 13, '#d7d9db') + C(1248, 22, '□', 12, '#d7d9db') + C(1270, 22, '×', 13, '#d7d9db');
  s += R(0, 38, W, 36, '#fafbf8') + L(0, 73, W, 73, '#d9ded8');
  s += R(75, 43, 115, 26, '#e8f0d4', '#9fb86c', 5) + T(88, 60, 'Espace', 12, '#4f642e', 600);
  s += T(207, 60, '⌄', 13, '#616963');
  s += L(232, 45, 232, 67, '#d8ddd7');
  s += R(244, 43, 175, 26, '#f4f6f3', '#d6dbd5', 5) + T(257, 60, 'Diagnostic natif  ⌄', 11, '#515b57');
  s += R(424, 43, 28, 26, '#f4f6f3', '#d6dbd5', 5) + C(438, 61, '+', 16, '#48534f');
  s += L(464, 45, 464, 67, '#d8ddd7');
  s += R(477, 43, 103, 26, '#edf4dc', '#a8be76', 5) + T(489, 60, '▣  Projets', 11, '#546b2f', 600);
  s += T(591, 60, '×', 12, '#69716e');
  s += T(625, 60, 'Projets (2)', 11, '#68716d') + T(703, 60, '×', 12, '#69716e');
  s += T(740, 60, '▣  Nouvelle production', 11, '#68716d') + T(871, 60, '×', 12, '#69716e');
  s += L(0, 74, W, 74, '#d6dbd5');
  // Compact navigation rail: Projects remains in its existing destination and order.
  s += R(0, 74, 62, H - 74, '#f7f8f4') + L(61, 74, 61, H, '#d6dbd5');
  const nav = [
    ['⌂', false], ['▰', true], ['⇧', false], ['▧', false], ['◷', false], ['▤', false],
  ];
  let ny = 99;
  nav.forEach(([glyph, selected], i) => {
    if (i === 5) s += L(11, ny - 6, 51, ny - 6, '#d9ded8');
    if (selected) s += R(11, ny - 8, 40, 40, '#e7f0d3', '#8ba75a', 9);
    s += C(31, ny + 18, glyph, 18, selected ? '#4e692b' : '#5c6967', 600);
    ny += i === 4 ? 54 : 48;
  });
  s += L(11, 414, 51, 414, '#d9ded8');
  s += C(31, 448, '⚙', 18, '#5c6967', 500);
  s += L(11, 474, 51, 474, '#d9ded8');
  s += C(31, 508, '▧', 18, '#5c6967', 500);
  return s;
}

const projectRows = [
  {
    title: 'Diagnostic natif — fixture synthétique',
    folder: '00000001', id: 'gui-fixture', draft: 'GUI-FIXTURE-DRAFT', active: true, canActivate: true,
    status: 'Vérification de la liaison CapCut en attente', note: '',
  },
  {
    title: 'Projet local — identité synthétique',
    folder: '00000002', id: 'gui-unverified', draft: 'absent', active: false, canActivate: false,
    status: 'Vérification de la liaison CapCut en attente', note: 'L’identité et le dossier sont disponibles; les révisions métier natives ne sont pas importées automatiquement.',
  },
  {
    title: 'Projet historique — synthétique',
    folder: '00000004', id: 'gui-legacy', draft: 'GUI-LEGACY-DRAFT', active: false, canActivate: false,
    status: 'Vérification de la liaison CapCut en attente', note: 'L’identité et le dossier sont disponibles; les révisions métier natives ne sont pas importées automatiquement.',
  },
];

function projectCard(x, y, w, h, project, redesign, archived = false) {
  let s = R(x, y, w, h, '#ffffff', redesign ? '#dce3da' : '#d3dad3', redesign ? 11 : 9, 1);
  const pad = redesign ? 16 : 14;
  const titleY = y + (redesign ? 27 : 26);
  s += T(x + pad, titleY, project.title, redesign ? 14 : 12, '#35413f', 600);
  if (project.active && !archived) {
    s += R(x + w - 71, y + 13, 55, 22, '#e9f4de', 'none', 11) + C(x + w - 43, y + 28, 'ACTIF', 10, '#3f7c39', 700);
  }
  if (archived) {
    s += R(x + w - 95, y + 13, 79, 22, '#f0f1ef', 'none', 11) + C(x + w - 55, y + 28, 'ARCHIVÉ', 10, '#7a817e', 700);
  }
  if (redesign) {
    const metaY = y + 52;
    s += T(x + pad, metaY, `Dossier ${project.folder} · projectId ${project.id}`, 10, '#68736e');
    s += T(x + pad, metaY + 18, `draftId CapCut : ${project.draft} · titre observé : ${project.draft === 'absent' ? 'absent de l’inventaire' : 'absent de l’inventaire'}`, 10, '#68736e');
    s += T(x + pad, metaY + 39, project.status, 11, project.status.includes('attente') || archived ? '#bd4442' : '#477d43', 500);
    if (project.note) s += T(x + pad, metaY + 56, project.note, 9, '#777f7a');
    const by = y + h - 36;
    if (archived) {
      s += button(x + pad, by, 125, 'Médias du projet', false, true);
    } else {
      let bx = x + pad;
      s += button(bx, by, 112, 'Ouvrir le dossier', false, true); bx += 120;
      if (project.canActivate) { s += button(bx, by, 62, 'Activer', false, true); bx += 70; }
      s += button(bx, by, 125, 'Médias du projet', false, true);
    }
  } else {
    let bx = x + w - 12;
    const by = y + 13;
    if (archived) {
      bx -= 116; s += button(bx, by, 104, 'Médias du projet', false, true);
    } else {
      bx -= 116; s += button(bx, by, 104, 'Médias du projet', false, true);
      if (project.canActivate) { bx -= 70; s += button(bx, by, 62, 'Activer', false, true); }
      bx -= 124; s += button(bx, by, 116, 'Ouvrir le dossier', false, true);
    }
    const metaY = y + 57;
    s += T(x + pad, metaY, `Dossier ${project.folder} · projectId ${project.id}`, 9, '#77817c');
    s += T(x + pad, metaY + 18, `draftId CapCut : ${project.draft} · titre observé : absent de l’inventaire`, 9, '#77817c');
    s += T(x + pad, metaY + 39, project.status, 11, '#c23836', 500);
    if (project.note) s += T(x + pad, metaY + 55, project.note, 9, '#77817c');
  }
  return s;
}

function panelPlaceholder(x) {
  let s = R(x, 74, W - x, H - 74, '#eef1ed') + L(x, 74, x, H, '#cbd2cb', 1.4);
  s += R(x + 14, 89, W - x - 28, 42, '#f7f8f6', '#d9ded8', 7);
  s += T(x + 28, 115, 'ANNOTATION · ZONE DU PANNEAU PARTAGÉ', 10, '#66716d', 700);
  s += T(x + 28, 136, 'Emprise représentée; contenu réel non simulé.', 10, '#737d78');
  for (let i = 0; i < 5; i++) {
    const yy = 164 + i * 70;
    s += R(x + 15, yy, W - x - 30, 48, i % 2 ? '#f3f5f2' : '#f8f9f7', '#e1e5e0', 6);
    s += R(x + 27, yy + 13, 90 + (i % 3) * 12, 7, '#e1e5e0', 'none', 3);
    s += R(x + 27, yy + 27, W - x - 68, 5, '#e5e9e4', 'none', 3);
  }
  return s;
}

function screen({ redesign, panelOpen }) {
  let s = shell(panelOpen);
  const left = 62;
  const right = panelOpen ? 1000 : W;
  const contentLeft = left + (redesign ? 26 : 18);
  const contentWidth = right - contentLeft - (redesign ? 24 : 18);
  if (panelOpen) s += panelPlaceholder(right);

  if (!redesign) {
    // Existing vertical flow, reconstructed for hidden-dock state from current code.
    s += T(contentLeft, 101, 'Projets', 23, '#53615d', 400);
    s += T(contentLeft, 127, 'Les projets sont lus directement depuis le registre project/. Leur synchronisation est vérifiée automatiquement.', 12, '#64716d');
    s += T(contentLeft, 148, 'Registre canonique : \\\\?\\C:\\Windows\\Temp\\track-content-synthetic-projects-v519', 9, '#7e8984');
    s += T(contentLeft, 173, 'Synchronisation automatique en attente.', 12, '#8a9690');
    s += T(contentLeft, 191, '3 actifs · 1 archivés dans le registre canonique', 9, '#74807a');
    s += T(contentLeft, 209, 'Projets du registre local affichés; la correspondance avec Studio/D1 et CapCut n’est pas encore vérifiée.', 11, '#8b958f');
    s += button(contentLeft, 225, 190, '＋  Créer un projet', true);
    s += T(contentLeft, 285, 'Projets actifs (3)', 18, '#56635f', 400);
    s += T(contentLeft, 304, 'Fais défiler cette page pour voir tous les projets et les archives.', 9, '#76817b');
    let y = 314;
    projectRows.forEach((p, i) => { const h = p.note ? 108 : 94; s += projectCard(contentLeft, y, contentWidth, h, p, false); y += h + 10; });
    s += T(contentLeft, y + 17, 'Projets archivés (1)', 17, '#56635f', 400);
    s += projectCard(contentLeft, y + 28, contentWidth, 92, {
      title: 'Projet archivé — synthétique', folder: '00000003', id: 'gui-archived', draft: 'absent', active: false, canActivate: false,
      status: 'Liaison CapCut indisponible ou bloquée', note: '',
    }, false, true);
  } else {
    // New composition proposal: same data and controls, reordered and grouped.
    s += T(contentLeft, 106, 'Projets', 25, '#303c39', 650);
    s += button(right - 220, 86, 196, '＋  Créer un projet', true);
    s += T(contentLeft, 130, 'Les projets sont lus directement depuis le registre project/. Leur synchronisation est vérifiée automatiquement.', 11, '#68736e');
    const boxY = 151;
    s += R(contentLeft, boxY, contentWidth, 100, '#ffffff', '#dce3da', 10);
    s += T(contentLeft + 16, boxY + 24, 'Registre canonique : \\\\?\\C:\\Windows\\Temp\\track-content-synthetic-projects-v519', 9, '#68736e');
    s += R(contentLeft + 14, boxY + 36, 8, 8, '#d39b30', 'none', 4);
    s += T(contentLeft + 30, boxY + 46, 'Synchronisation automatique en attente.', 12, '#65716c', 600);
    s += T(contentLeft + 16, boxY + 68, '3 actifs · 1 archivés dans le registre canonique', 11, '#53615c', 600);
    s += T(contentLeft + 16, boxY + 88, 'Projets du registre local affichés; la correspondance avec Studio/D1 et CapCut n’est pas encore vérifiée.', 9, '#7b8580');
    const activeY = 278;
    s += T(contentLeft, activeY, 'Projets actifs (3)', 18, '#35413e', 650);
    s += T(right - 310, activeY, 'Fais défiler cette page pour voir tous les projets et les archives.', 9, '#77827c');
    const columns = contentWidth >= 980 ? 2 : 1;
    const gap = 12;
    const cardW = columns === 2 ? (contentWidth - gap) / 2 : contentWidth;
    const cardH = 166;
    projectRows.forEach((p, i) => {
      const col = columns === 2 ? i % 2 : 0;
      const row = columns === 2 ? Math.floor(i / 2) : i;
      const x = contentLeft + col * (cardW + gap);
      const y = 292 + row * (cardH + 10);
      s += projectCard(x, y, cardW, cardH, p, true);
    });
    const rows = columns === 2 ? 2 : 3;
    const archiveY = 302 + rows * (cardH + 10);
    s += T(contentLeft, archiveY + 13, 'Projets archivés (1)', 17, '#59645f', 650);
    s += projectCard(contentLeft, archiveY + 23, contentWidth, 166, {
      title: 'Projet archivé — synthétique', folder: '00000003', id: 'gui-archived', draft: 'absent', active: false, canActivate: false,
      status: 'Liaison CapCut indisponible ou bloquée', note: '',
    }, true, true);
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${s}</svg>`;
}

async function render(name, markup) {
  await sharp(Buffer.from(markup)).png().toFile(path.join(outDir, name));
}

const beforeClosed = screen({ redesign: false, panelOpen: false });
const afterClosed = screen({ redesign: true, panelOpen: false });
const afterOpen = screen({ redesign: true, panelOpen: true });
await fs.promises.writeFile(path.join(outDir, 'before-panel-closed-reconstruction.svg'), beforeClosed);
await fs.promises.writeFile(path.join(outDir, 'after-panel-closed-proposal.svg'), afterClosed);
await fs.promises.writeFile(path.join(outDir, 'after-panel-open-proposal.svg'), afterOpen);
await render('before-panel-closed-reconstruction.png', beforeClosed);
await render('after-panel-closed-proposal.png', afterClosed);
await render('after-panel-open-proposal.png', afterOpen);
await fs.promises.copyFile(baselinePath, path.join(outDir, 'before-panel-open-archived.png'));

const beforeClosedB64 = fs.readFileSync(path.join(outDir, 'before-panel-closed-reconstruction.png')).toString('base64');
const beforeOpenB64 = baseline.toString('base64');
const afterClosedB64 = fs.readFileSync(path.join(outDir, 'after-panel-closed-proposal.png')).toString('base64');
const afterOpenB64 = fs.readFileSync(path.join(outDir, 'after-panel-open-proposal.png')).toString('base64');
const BW = 2660, BH = 1880, tileW = 1280, tileH = 800;
let board = R(0, 0, BW, BH, '#eef1eb');
board += T(48, 46, 'PROJETS — AVANT / APRÈS · COMPARAISON DU PANNEAU DROIT', 22, '#27332f', 700);
board += T(48, 72, 'Même fenêtre illustrative · même fixture synthétique · maquette déterministe, pas une capture du build courant', 12, '#65716c');
const positions = [
  { x: 44, y: 130, b64: beforeClosedB64, title: 'AVANT · PANNEAU MASQUÉ', note: 'Reconstitution depuis le code actuel; cet état n’a pas été capturé.' },
  { x: 1336, y: 130, b64: afterClosedB64, title: 'APRÈS · PANNEAU MASQUÉ', note: 'Proposition · 2 colonnes de projets dans la largeur libérée.' },
  { x: 44, y: 1010, b64: beforeOpenB64, title: 'AVANT · PANNEAU AFFICHÉ', note: 'Capture de diagnostic archivée du 08/10/2026 · build v5.19 · fixture synthétique.' },
  { x: 1336, y: 1010, b64: afterOpenB64, title: 'APRÈS · PANNEAU AFFICHÉ', note: 'Proposition · une colonne adaptée à la largeur réduite; contenu du dock non simulé.' },
];
for (const p of positions) {
  board += T(p.x, p.y - 24, p.title, 14, '#33403b', 700);
  board += `<image href="data:image/png;base64,${p.b64}" x="${p.x}" y="${p.y}" width="${tileW}" height="${tileH}"/>`;
  board += R(p.x, p.y + tileH, tileW, 30, '#f9faf8', '#d4dbd3', 0);
  board += T(p.x + 12, p.y + tileH + 20, p.note, 11, '#58635e');
}
board += T(48, 1865, 'Le dock reste inchangé. « Médias du projet » figure dans le code actuel mais manque à la capture v5.19 archivée.', 11, '#64706b');
const boardSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="${BW}" height="${BH}" viewBox="0 0 ${BW} ${BH}">${board}</svg>`;
await fs.promises.writeFile(path.join(outDir, 'before-after-panel-states.svg'), boardSvg);
await render('before-after-panel-states.png', boardSvg);

async function pairBoard(name, leftImage, rightImage, leftTitle, rightTitle, caveat) {
  const PW = 2660, PH = 910;
  let pair = R(0, 0, PW, PH, '#eef1eb');
  pair += T(44, 30, leftTitle, 14, '#33403b', 700);
  pair += T(1336, 30, rightTitle, 14, '#33403b', 700);
  pair += `<image href="data:image/png;base64,${leftImage}" x="44" y="48" width="1280" height="800"/>`;
  pair += `<image href="data:image/png;base64,${rightImage}" x="1336" y="48" width="1280" height="800"/>`;
  pair += R(44, 848, 1280, 28, '#fafbf9', '#d4dbd3') + T(56, 867, caveat, 10, '#58635e');
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${PW}" height="${PH}" viewBox="0 0 ${PW} ${PH}">${pair}</svg>`;
  await fs.promises.writeFile(path.join(outDir, name.replace('.png', '.svg')), svg);
  await render(name, svg);
}
await pairBoard(
  'panel-hidden-before-after.png', beforeClosedB64, afterClosedB64,
  'AVANT · PANNEAU MASQUÉ · RECONSTITUTION', 'APRÈS · PANNEAU MASQUÉ · PROPOSITION',
  'L’avant masqué est reconstruit depuis le code; il ne s’agit pas d’une capture.'
);
await pairBoard(
  'panel-visible-before-after.png', beforeOpenB64, afterOpenB64,
  'AVANT · PANNEAU AFFICHÉ · CAPTURE ARCHIVÉE', 'APRÈS · PANNEAU AFFICHÉ · PROPOSITION',
  'Capture v5.19 du 08/10/2026; le bouton « Médias du projet » vient du code actuel et manque à cette capture.'
);
console.log(`Wrote comparison images to ${outDir}`);
