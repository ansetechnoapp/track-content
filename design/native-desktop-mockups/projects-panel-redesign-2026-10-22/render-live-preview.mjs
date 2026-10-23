import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const outDir = path.dirname(fileURLToPath(import.meta.url));
const captures = path.join(outDir, 'implementation-captures');
const width = 1920;
const height = 1032;
const footerHeight = 34;
const left = 84;

const esc = (value) => String(value)
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;')
  .replaceAll('"', '&quot;');

const rect = (x, y, w, h, fill, stroke = 'none', radius = 0, strokeWidth = 1) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}" stroke="${stroke}" stroke-width="${strokeWidth}"/>`;

const text = (x, y, value, size = 13, fill = '#43514f', weight = 400) =>
  `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}">${esc(value)}</text>`;

const projects = [
  {
    title: '0911',
    folder: '00000001',
    id: 'projet-9c0ae5ab-eac6-471d-81e9-21118276d66e',
    draft: '37142454-396E-4d38-90E6-1AC0D24A69F8',
    observed: '0911',
  },
  {
    title: 'La discipline bat la motivation',
    folder: '00000002',
    id: 'projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952',
    draft: 'DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84',
    observed: 'La discipline bat la motivation',
  },
  {
    title: 'Maison dans la forêt',
    folder: '00000003',
    id: 'projet-5c3f3d60-6c94-4061-af22-78567e96cd5c',
    draft: '7900113B-A39C-40E1-9791-19F8D3D29032',
    observed: 'Maison dans la forêt',
  },
  {
    title: '0925',
    folder: '00000005',
    id: 'projet-2152ed50-75a9-479e-91f4-1517190770c9',
    draft: 'AC58A86D-0E56-48B5-AF45-E47A5BAF8BFD',
    observed: '0925',
  },
  {
    title: '0927',
    folder: '00000006',
    id: 'projet-7ff0f08c-f63b-4366-a9b-12ca01958d',
    draft: '4BAA8E76-A93B-438A-9657-D2BF1A41A84A',
    observed: '0927',
  },
  {
    title: 'Le buffet du raton laveur',
    folder: '00000007',
    id: 'projet-c9c7ef9e-bc08-4380-8806-57d02259d6b',
    draft: 'B9F6CBCE-CD4E-4660-96E1-27EC142AA80F',
    observed: 'Le buffet du raton laveur',
  },
];

function button(x, y, label, buttonWidth) {
  return rect(x, y, buttonWidth, 29, '#e8ebe8', '#cbd5d0', 3)
    + text(x + 10, y + 19, label, 12, '#3e4b49', 400);
}

function card(project, x, y, cardWidth, syncSucceeded) {
  const cardHeight = 166;
  let svg = rect(x, y, cardWidth, cardHeight, '#ffffff', '#cbd8d1', 11);
  svg += text(x + 15, y + 24, project.title, 15, '#384542', 500);
  svg += text(x + 15, y + 48, `Dossier ${project.folder} · projectId ${project.id}`, 10, '#778580');
  svg += text(x + 15, y + 67, `draftId CapCut : ${project.draft} · titre observé : ${project.observed}`, 10, '#778580');
  svg += text(
    x + 15,
    y + 91,
    syncSucceeded
      ? 'Liaison CapCut vérifiée par identifiant et titre exact'
      : 'Liaison exacte observée lors de la dernière synchronisation',
    12,
    syncSucceeded ? '#27833a' : '#9ca9a5',
  );
  const actionsY = y + 119;
  svg += button(x + 15, actionsY, 'Ouvrir le dossier', 140);
  svg += button(x + 163, actionsY, 'Activer', 76);
  svg += button(x + 247, actionsY, 'Médias du projet', 145);
  return svg;
}

async function render(panelVisible) {
  const beforeName = panelVisible ? 'before-panel-visible-live.png' : 'before-panel-hidden-live.png';
  const outputName = panelVisible ? 'after-preview-panel-visible-live.png' : 'after-preview-panel-hidden-live.png';
  const background = await fs.readFile(path.join(captures, beforeName));
  const panelBoundary = panelVisible ? 1080 : width;
  const contentRight = panelBoundary - 9;
  const contentWidth = contentRight - left;
  const columns = panelVisible || contentWidth < 1120 ? 1 : 2;
  const gap = 12;
  const cardWidth = (contentWidth - gap * (columns - 1)) / columns;
  const syncSucceeded = panelVisible;

  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height + footerHeight}" viewBox="0 0 ${width} ${height + footerHeight}">`;
  svg += `<image href="data:image/png;base64,${background.toString('base64')}" x="0" y="0" width="${width}" height="${height}"/>`;
  svg += rect(76, 78, panelBoundary - 76, height - 78, '#f4f7f0');

  svg += text(left, 111, 'Projets', 21, '#43504d', 500);
  const createX = contentRight - 190;
  svg += rect(createX, 89, 190, 40, '#2563eb', '#2563eb', 4);
  svg += text(createX + 28, 114, '＋  Créer un projet', 14, '#ffffff', 600);
  svg += text(left, 143, 'Les projets sont lus directement depuis le registre project/. Leur synchronisation est vérifiée automatiquement.', 13, '#67736f');

  const bandY = 160;
  const bandHeight = syncSucceeded ? 82 : 104;
  svg += rect(left, bandY, contentWidth, bandHeight, '#ffffff', '#cbd8d1', 10);
  svg += text(left + 15, bandY + 22, String.raw`Registre canonique : \\?\C:\Users\kevin\Allproject\track_content\project`, 9, '#778580');
  svg += text(
    left + 15,
    bandY + 44,
    syncSucceeded
      ? 'Synchronisé : 11 projets · 10 actifs · 1 archivés · 1 liaisons à vérifier.'
      : 'Synchronisation des projets en cours…',
    12,
    '#27833a',
    500,
  );
  svg += text(left + 15, bandY + 63, '10 actifs · 1 archivés dans le registre canonique', 10, '#778580');
  if (!syncSucceeded) {
    svg += text(left + 15, bandY + 84, 'Projets du registre local affichés; la correspondance avec Studio/D1 et CapCut n’est pas encore vérifiée.', 10, '#27833a');
  }

  const sectionY = bandY + bandHeight + 27;
  svg += text(left, sectionY, 'Projets actifs (10)', 18, '#43504d', 500);
  svg += text(left, sectionY + 23, 'Fais défiler cette page pour voir tous les projets et les archives.', 10, '#87928d');

  const gridY = sectionY + 43;
  const rowsToDraw = panelVisible ? 4 : 6;
  for (let index = 0; index < rowsToDraw; index += 1) {
    const row = Math.floor(index / columns);
    const column = index % columns;
    const project = projects[index];
    const x = left + column * (cardWidth + gap);
    const y = gridY + row * (166 + gap);
    svg += card(project, x, y, cardWidth, syncSucceeded);
  }

  svg += rect(0, height, width, footerHeight, '#fafbf8', '#d4dbd3');
  svg += text(12, height + 22, 'APERÇU STATIQUE DU PATCH · Layout dérivé du code; capture d’un binaire recompilé encore en attente.', 11, '#58635e', 500);
  svg += '</svg>';

  const output = path.join(outDir, outputName);
  await sharp(Buffer.from(svg)).png().toFile(output);
  return output;
}

const outputs = await Promise.all([render(false), render(true)]);
console.log(outputs.join('\n'));
