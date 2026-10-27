import { fileURLToPath } from 'node:url';
import path from 'node:path';
import sharp from 'sharp';
import { writeFile } from 'node:fs/promises';

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(here, 'baseline', 'native-1920x1032.png');
const playerFrame = path.join(here, 'baseline', 'player-frame-current.png');
const output = path.join(here, 'proposal-mixed-tracks.png');
const svgOutput = path.join(here, 'proposal-mixed-tracks-timeline.svg');

const width = 1100;
const height = 294;
const left = 118;
const right = 1092;
const timelineWidth = right - left;
const rulerTop = 34;
const tracksTop = 61;
const rowHeight = 61;
const duration = 20;
const playheadSeconds = 18.367;
const playheadX = left + timelineWidth * playheadSeconds / duration;
const thumbnail = await sharp(playerFrame)
  .resize(68, 30, { fit: 'cover', position: 'centre' })
  .png()
  .toBuffer();
const thumbnailData = 'data:image/png;base64,' + thumbnail.toString('base64');

const clips = [
  { row: 0, start: 0, end: 4.7, kind: 'VIDÉO', label: 'snaptik_7688080020069240086_v3.mp4', color: '#087e8c', thumbnail: true },
  { row: 0, start: 4.85, end: 7.65, kind: 'IMAGE', label: 'bouteille.png', color: '#168676', thumbnail: true },
  { row: 0, start: 7.8, end: 10.65, kind: 'TEXTE', label: 'Votre texte', color: '#17694f' },
  { row: 0, start: 10.8, end: 18.4, kind: 'AUDIO', label: 'Voix off · intro.wav', color: '#345779', waveform: true },
  { row: 1, start: 0.3, end: 3.45, kind: 'TEXTE', label: 'Ouverture', color: '#17694f' },
  { row: 1, start: 3.6, end: 7.1, kind: 'AUDIO', label: 'Musique · fond.mp3', color: '#345779', waveform: true },
  { row: 1, start: 7.25, end: 11.7, kind: 'VIDÉO', label: 'plan_02.mp4', color: '#087e8c', thumbnail: true },
  { row: 1, start: 11.85, end: 15.2, kind: 'IMAGE', label: 'produit-detail.webp', color: '#168676', thumbnail: true },
  { row: 2, start: 1.1, end: 4.4, kind: 'AUDIO', label: 'Effet · whoosh.wav', color: '#345779', waveform: true },
  { row: 2, start: 4.55, end: 9.7, kind: 'IMAGE', label: 'fond-clair.jpg', color: '#168676', thumbnail: true },
  { row: 2, start: 9.85, end: 13.6, kind: 'TEXTE', label: '« Goûtez la fraîcheur »', color: '#17694f' },
  { row: 2, start: 13.75, end: 18.2, kind: 'VIDÉO', label: 'fin.mp4', color: '#087e8c', thumbnail: true },
];

const grid = [];
for (let second = 0; second <= duration; second += 1) {
  const x = left + timelineWidth * second / duration;
  const major = second % 2 === 0;
  grid.push('<line x1="' + x + '" y1="' + rulerTop + '" x2="' + x + '" y2="' + (tracksTop + rowHeight * 3) + '" stroke="' + (major ? '#3b3b3b' : '#303030') + '" stroke-width="' + (major ? '1' : '0.7') + '"/>');
  grid.push('<line x1="' + x + '" y1="' + rulerTop + '" x2="' + x + '" y2="' + (rulerTop + (major ? 8 : 5)) + '" stroke="#5a5a5a"/>');
  if (major) {
    const label = '00:' + String(second).padStart(2, '0');
    grid.push('<text x="' + (x + 4) + '" y="' + (rulerTop + 18) + '" fill="#858585" font-family="Segoe UI, Arial, sans-serif" font-size="10">' + label + '</text>');
  }
}

function clipSvg(clip) {
  const x = left + timelineWidth * clip.start / duration + 1;
  const w = Math.max(24, timelineWidth * (clip.end - clip.start) / duration - 2);
  const y = tracksTop + clip.row * rowHeight + 3;
  const h = rowHeight - 6;
  const headerHeight = 15;
  const image = clip.thumbnail
    ? '<image x="' + (x + 1) + '" y="' + (y + headerHeight) + '" width="' + (w - 2) + '" height="' + (h - headerHeight - 1) + '" href="' + thumbnailData + '" preserveAspectRatio="xMidYMid slice" opacity="0.92"/>'
    : '';
  let waveform = '';
  if (clip.waveform) {
    const count = Math.max(8, Math.floor(w / 6));
    waveform = Array.from({ length: count }, (_, index) => {
      const px = x + 4 + index * (w - 8) / count;
      const amplitude = 2 + ((index * 11 + clip.row * 5) % 10);
      const center = y + headerHeight + (h - headerHeight) / 2;
      return '<line x1="' + px + '" y1="' + (center - amplitude / 2) + '" x2="' + px + '" y2="' + (center + amplitude / 2) + '" stroke="#83c6d2" stroke-width="1"/>';
    }).join('');
  }
  const textX = x + 5;
  const label = clip.label.length > Math.floor(w / 6) ? clip.label.slice(0, Math.max(8, Math.floor(w / 6) - 1)) + '…' : clip.label;
  return '<g>' +
    '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="2" fill="' + clip.color + '" stroke="#00b6c3"/>' +
    '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + headerHeight + '" rx="2" fill="' + clip.color + '"/>' +
    '<text x="' + textX + '" y="' + (y + 11) + '" fill="#e6f7f7" font-family="Segoe UI, Arial, sans-serif" font-size="9" font-weight="600">' + clip.kind + ' · ' + label + '</text>' +
    image + waveform + '</g>';
}

const rows = [];
for (let row = 0; row < 3; row += 1) {
  const y = tracksTop + rowHeight * row;
  const center = y + rowHeight / 2;
  const selected = row === 0;
  rows.push(
    '<rect x="0" y="' + y + '" width="' + width + '" height="' + rowHeight + '" fill="' + (row % 2 === 0 ? '#2b2b2b' : '#272727') + '" opacity="0.72"/>' +
    '<rect x="0" y="' + y + '" width="' + left + '" height="' + rowHeight + '" fill="' + (selected ? '#252d2e' : '#252525') + '"/>' +
    '<line x1="0" y1="' + y + '" x2="' + width + '" y2="' + y + '" stroke="#383838"/>' +
    '<line x1="11" y1="' + (center - 6) + '" x2="23" y2="' + (center - 6) + '" stroke="#9c9c9c"/>' +
    '<line x1="11" y1="' + center + '" x2="23" y2="' + center + '" stroke="#9c9c9c"/>' +
    '<line x1="11" y1="' + (center + 6) + '" x2="23" y2="' + (center + 6) + '" stroke="#9c9c9c"/>' +
    '<text x="29" y="' + (center + 4) + '" fill="' + (selected ? '#27c5ce' : '#c6cfcd') + '" font-family="Segoe UI, Arial, sans-serif" font-size="11" font-weight="600">Piste ' + (row + 1) + '</text>' +
    '<g fill="none" stroke="#aaa" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round">' +
      '<rect x="78" y="' + (center - 4) + '" width="8" height="8" rx="1"/><path d="M80 ' + (center - 4) + 'v-2a2.5 2.5 0 015 0v2"/>' +
      '<path d="M91 ' + center + 'q4-5 8 0-4 5-8 0z"/><circle cx="95" cy="' + center + '" r="1.2" fill="#aaa"/>' +
      '<circle cx="108" cy="' + (center - 4) + '" r="1"/><circle cx="108" cy="' + center + '" r="1"/><circle cx="108" cy="' + (center + 4) + '" r="1"/>' +
    '</g>'
  );
}

const toolbar = [
  '<g fill="none" stroke="#d0d0d0" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">',
  '<path d="M16 17h12M22 11v12"/>',
  '<rect x="40" y="8" width="72" height="21" rx="3" stroke="#4c7779"/><path d="M48 18h10M53 13v10" stroke="#27c5ce"/>',
  '<path d="M132 10l10 9-5 1-3 5-2-8z" fill="#d0d0d0" stroke="none"/>',
  '<path d="M174 12a7 7 0 102 12M174 12v5h5" stroke="#777"/>',
  '<path d="M211 12a7 7 0 11-2 12M211 12v5h-5" stroke="#777"/>',
  '<path d="M250 10v15M255 10v15M261 10v15M266 10v15"/>',
  '<path d="M296 10v15M301 10v15M307 10v15M312 10v15"/>',
  '<path d="M344 11h14v14h-14zM347 16h8M347 20h8"/>',
  '<path d="M392 11v14M387 16l5-5 5 5M386 25h12" stroke="#777"/>',
  '<path d="M429 10v15M425 14h8M425 20h8"/>',
  '<circle cx="930" cy="17" r="6"/><path d="M934 22l5 5M928 17h4M930 15v4"/>',
  '<path d="M987 12h42M987 18h42M987 24h42" stroke="#777"/><circle cx="1001" cy="12" r="2" fill="#d0d0d0"/><circle cx="1016" cy="18" r="2" fill="#d0d0d0"/><circle cx="1008" cy="24" r="2" fill="#d0d0d0"/>',
  '</g>',
  '<text x="63" y="22" fill="#c7e8e7" font-family="Segoe UI, Arial, sans-serif" font-size="9">Piste</text>',
].join('');

const svg = [
  '<svg xmlns="http://www.w3.org/2000/svg" width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + ' ' + height + '">',
  '<rect width="' + width + '" height="' + height + '" fill="#262626"/><rect x="0.5" y="0.5" width="' + (width - 1) + '" height="' + (height - 1) + '" fill="none" stroke="#3a3a3a"/>',
  '<rect x="0" y="0" width="' + width + '" height="34" fill="#262626"/>', toolbar,
  '<line x1="0" y1="33.5" x2="' + width + '" y2="33.5" stroke="#353535"/>',
  '<rect x="0" y="' + rulerTop + '" width="' + width + '" height="27" fill="#242424"/>',
  '<rect x="0" y="' + tracksTop + '" width="' + width + '" height="' + (rowHeight * 3) + '" fill="#242424"/>',
  rows.join(''), grid.join(''),
  '<line x1="' + left + '" y1="' + rulerTop + '" x2="' + left + '" y2="' + (tracksTop + rowHeight * 3) + '" stroke="#3a3a3a"/>',
  clips.map(clipSvg).join(''),
  '<line x1="' + playheadX + '" y1="' + (rulerTop + 1) + '" x2="' + playheadX + '" y2="' + (tracksTop + rowHeight * 3) + '" stroke="#efefef" stroke-width="1.5"/><path d="M' + (playheadX - 5) + ' ' + (rulerTop + 1) + 'h10v8h-10z" fill="#f4f4f4"/>',
  '<line x1="0" y1="' + (tracksTop + rowHeight * 3) + '" x2="' + width + '" y2="' + (tracksTop + rowHeight * 3) + '" stroke="#3c3c3c"/>',
  '<rect x="0" y="' + (tracksTop + rowHeight * 3 + 1) + '" width="' + width + '" height="' + (height - tracksTop - rowHeight * 3 - 1) + '" fill="#242424"/>',
  '<text x="10" y="255" fill="#8c8c8c" font-family="Segoe UI, Arial, sans-serif" font-size="8">Ctrl + molette : zoom · molette : défilement · Ctrl + B : couper · Suppr : supprimer</text>',
  '<text x="10" y="279" fill="#8c8c8c" font-family="Segoe UI, Arial, sans-serif" font-size="8">Déplacer un clip change sa position; le glisser verticalement change de piste.</text>',
  '<rect x="' + left + '" y="' + (height - 8) + '" width="' + timelineWidth + '" height="5" rx="2.5" fill="#494949"/><rect x="' + left + '" y="' + (height - 8) + '" width="' + Math.round(timelineWidth * 0.67) + '" height="5" rx="2.5" fill="#676767"/>',
  '</svg>',
].join('\\n');

await writeFile(svgOutput, svg, 'utf8');
const headingActions = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="540" height="40" viewBox="0 0 540 40">' +
  '<rect width="540" height="40" fill="#0e1416"/>' +
  '<rect x="12" y="5" width="84" height="28" rx="3" fill="#3c3c3c"/><text x="23" y="23" fill="#c8c8c8" font-family="Segoe UI, Arial, sans-serif" font-size="12">Enregistrer</text>' +
  '<rect x="106" y="5" width="126" height="28" rx="3" fill="#3c3c3c"/><text x="118" y="23" fill="#c8c8c8" font-family="Segoe UI, Arial, sans-serif" font-size="12">▶ Rendre la vidéo</text>' +
  '<text x="242" y="23" fill="#93a19f" font-family="Segoe UI, Arial, sans-serif" font-size="10">Enregistré</text></svg>'
);
await sharp(baseline)
  .composite([
    { input: headingActions, left: 276, top: 272 },
    { input: Buffer.from(svg), left: 8, top: 729 },
  ])
  .png()
  .toFile(output);
console.log('Wrote ' + output);
