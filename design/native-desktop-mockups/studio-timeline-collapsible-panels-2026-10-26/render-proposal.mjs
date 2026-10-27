import fs from 'node:fs/promises';
import path from 'node:path';
import sharp from 'sharp';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..');
const baseline = path.join(root, 'studio-capcut-timeline-2026-10-26', 'baseline');
const source = path.join(baseline, 'native-live-current-988b2fd8.png');
const playerFrame = path.join(baseline, 'player-frame-current.png');
const width = 1280;
const height = 820;

const esc = (value) => String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;');
const rect = (x, y, w, h, fill, stroke = 'none', radius = 0) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}"${stroke === 'none' ? '' : ` stroke="${stroke}"`}/>`;
const text = (x, y, value, size = 12, fill = '#e1ebe8', weight = 400, anchor = 'middle') =>
  `<text x="${x}" y="${y}" font-family="Segoe UI, sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}">${esc(value)}</text>`;

function panelCommands({ media = false, sequences = false, inspector = false } = {}) {
  const labels = [
    ['Médias', media],
    ['Séquences', sequences],
    ['Inspecteur', inspector],
  ];
  let svg = rect(584, 246, 82, 29, '#202a2c', '#3a4b4d', 5);
  svg += text(625, 265, '＋ Piste', 12, '#e1ebe8');
  let x = 674;
  for (const [label, active] of labels) {
    const w = label === 'Inspecteur' ? 91 : 83;
    const fill = active ? '#1b4b40' : '#202a2c';
    const stroke = active ? '#42c9a2' : '#3a4b4d';
    svg += rect(x, 246, w, 29, fill, stroke, 5);
    svg += text(x + w / 2, 265, label, 12, '#e1ebe8', active ? 600 : 400);
    x += w + 7;
  }
  return svg;
}

function collapsedPreview() {
  let svg = '';
  svg += rect(8, 300, 1264, 257, '#141f21', '#344547', 9);
  svg += rect(20, 312, 1240, 233, '#192426', '#344547', 7);
  svg += text(32, 326, 'APERÇU DU MONTAGE', 9, '#42c9a2', 600, 'start');
  svg += text(1165, 326, '576 × 1024', 9, '#9eb1ad', 400, 'end');
  svg += rect(1174, 307, 73, 19, '#3b3b3b', '#454545', 4);
  svg += text(1210, 321, 'Agrandir', 11, '#d8d8d8');
  svg += rect(609, 340, 62, 174, '#0a0f11', '#2e4143', 2);
  svg += rect(601, 522, 66, 25, '#3b3b3b', 'none', 3);
  svg += text(619, 539, '▶', 12, '#e1ebe8');
  svg += text(649, 539, '■', 10, '#e1ebe8');
  svg += rect(674, 531, 74, 6, '#454545', 'none', 3);
  svg += rect(674, 529, 8, 10, '#c9d2d0', 'none', 2);
  svg += text(969, 540, '00:02.000 / 00:20.000', 8, '#8b9694');
  return svg;
}

async function save(name, { collapsed = false, media = false, sequences = false, inspector = false } = {}) {
  const overlays = [{ input: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${panelCommands({ media, sequences, inspector })}${collapsed ? collapsedPreview() : ''}</svg>`), left: 0, top: 0 }];
  if (collapsed) {
    overlays.push({
      input: await sharp(playerFrame).resize(62, 174, { fit: 'contain' }).png().toBuffer(),
      left: 609,
      top: 340,
    });
  }
  await sharp(source).composite(overlays).png().toFile(path.join(here, name));
}

await fs.access(source);
await save('proposal-panels-collapsed.png', { collapsed: true });
await save('proposal-media-inspector-open.png', { media: true, inspector: true });
await save('proposal-sequences-inspector-open.png', { sequences: true, inspector: true });
