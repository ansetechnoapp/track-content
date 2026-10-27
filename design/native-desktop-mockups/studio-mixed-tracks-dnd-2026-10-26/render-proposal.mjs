import { fileURLToPath } from 'node:url';
import path from 'node:path';
import sharp from 'sharp';

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(here, 'baseline', 'studio-user-capture.png');
const metadata = await sharp(baseline).metadata();
const width = metadata.width;
const height = metadata.height;
const timelineTop = height - 253;
const timelineWidth = width - 16;
const rowHeight = 50;
const rulerHeight = 26;
const rowsTop = 68;
const timelineLeft = 132;
const timelineRight = timelineWidth - 10;
const timelinePixels = timelineRight - timelineLeft;
const seconds = 20;
const pxPerSecond = timelinePixels / seconds;

const escape = (value) => String(value)
  .replaceAll('&', '&amp;')
  .replaceAll('<', '&lt;')
  .replaceAll('>', '&gt;')
  .replaceAll('"', '&quot;');

function clip({ row, start, end, type, label, ghost = false, source = false }) {
  const x = timelineLeft + start * pxPerSecond;
  const clipWidth = Math.max(18, (end - start) * pxPerSecond);
  const y = rowsTop + row * rowHeight + 4;
  const clipHeight = rowHeight - 8;
  const fills = {
    VIDEO: ['#343d3e', '#087f8d', '#80999a'],
    IMAGE: ['#3c3444', '#7b4ea3', '#bb9ad7'],
    TEXTE: ['#174734', '#17694e', '#2ca77b'],
    AUDIO: ['#34454e', '#335f72', '#64b6c7'],
  };
  const [body, header, detail] = fills[type];
  const stroke = ghost ? '#49e1ec' : source ? '#e9d870' : '#6a8b8e';
  const opacity = ghost ? 0.84 : source ? 0.44 : 1;
  const headerHeight = 14;
  const thumb = type === 'VIDEO'
    ? `<g opacity=".72"><path d="M${x + 5} ${y + 29}l13-11 10 9 10-12 17 14z" fill="#b6c3b2"/><circle cx="${x + 17}" cy="${y + 20}" r="3" fill="#efcc70"/></g>`
    : type === 'IMAGE'
      ? `<g><rect x="${x + 6}" y="${y + 18}" width="30" height="21" rx="2" fill="#74668d"/><circle cx="${x + 14}" cy="${y + 25}" r="3" fill="#f0d57d"/><path d="M${x + 8} ${y + 37}l10-9 7 6 5-4 5 7z" fill="#73ab87"/></g>`
      : type === 'AUDIO'
        ? Array.from({ length: Math.max(8, Math.floor(clipWidth / 9)) }, (_, index) => {
          const barX = x + 5 + index * 9;
          const barHeight = 4 + ((index * 11) % 13);
          return `<line x1="${barX}" y1="${y + 40}" x2="${barX}" y2="${y + 40 - barHeight}" stroke="${detail}" stroke-width="2"/>`;
        }).join('')
        : `<text x="${x + 7}" y="${y + 31}" fill="#b9d8c5" font-family="Segoe UI, Arial, sans-serif" font-size="10">Aa</text>`;
  return `<g opacity="${opacity}">
    <rect x="${x}" y="${y}" width="${clipWidth}" height="${clipHeight}" rx="2" fill="${body}" stroke="${stroke}" stroke-width="${ghost ? 2 : 1}" ${ghost ? 'stroke-dasharray="6 4"' : ''}/>
    <path d="M${x + 2} ${y + 2}h${clipWidth - 4}v${headerHeight - 2}h-${clipWidth - 4}z" fill="${header}"/>
    ${thumb}
    <text x="${x + 5}" y="${y + 11}" fill="#e7f1ef" font-family="Segoe UI, Arial, sans-serif" font-size="9" font-weight="600">${escape(label)}</text>
  </g>`;
}

function timelineSvg(state) {
  const rowCount = 3;
  const totalHeight = 253;
  const toolbar = `<g fill="none" stroke="#c7cfcd" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M15 20h13M21.5 13.5v13"/><path d="M52 11l10 9-5 1-3 5-2-8z" fill="#c7cfcd" stroke="none"/>
    <path d="M91 13a7 7 0 1 0 2 12M91 13v5h5M126 13a7 7 0 1 1-2 12M126 13v5h-5" stroke="#929b99"/>
    <path d="M157 13l16 14M173 13l-16 14"/><path d="M195 13h13v14h-13zM198 10h7"/>
    <path d="M236 13v14M232 17l4-4 4 4M229 27h14" stroke="#929b99"/>
    <path d="M274 13v14M270 17h8M270 23h8" stroke="#929b99"/>
    <path d="M310 13a7 7 0 1 0 2 12M310 13v5h5"/><path d="M348 13h14M355 9v18"/>
    <circle cx="430" cy="20" r="6"/><path d="M434 24l5 5M427 20h6"/>
  </g>
  <text x="470" y="24" fill="#b6c0bd" font-family="Segoe UI, Arial, sans-serif" font-size="11">Glisser un clip vers une autre piste pour le déplacer</text>
  <text x="${timelineWidth - 190}" y="24" fill="#929b99" font-family="Segoe UI, Arial, sans-serif" font-size="10">20 s · aimantation à l’image</text>`;
  const rows = Array.from({ length: rowCount }, (_, row) => {
    const y = rowsTop + row * rowHeight;
    const selected = state.targetRow === row;
    return `<g>
      <rect x="0" y="${y}" width="${timelineWidth}" height="${rowHeight}" fill="${row % 2 ? '#272727' : '#2b2b2b'}"/>
      ${selected ? `<rect x="0" y="${y}" width="${timelineWidth}" height="${rowHeight}" fill="#08aaba" opacity=".10"/><rect x="1" y="${y + 1}" width="${timelineWidth - 2}" height="${rowHeight - 2}" fill="none" stroke="#16c3d0" stroke-width="1.5"/>` : ''}
      <line x1="0" y1="${y + rowHeight}" x2="${timelineWidth}" y2="${y + rowHeight}" stroke="#3a3a3a"/>
      <rect x="13" y="${y + 18}" width="13" height="11" rx="1" fill="none" stroke="#aab2b0"/><rect x="17" y="${y + 15}" width="13" height="11" rx="1" fill="#2b2b2b" stroke="#aab2b0"/>
      <text x="35" y="${y + 27}" fill="${selected ? '#c7f9fc' : '#aeb7b5'}" font-family="Segoe UI, Arial, sans-serif" font-size="10">Piste ${row + 1}</text>
      <g fill="none" stroke="#929b99" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round">
        <rect x="82" y="${y + 21}" width="8" height="8" rx="1"/><path d="M84 ${y + 21}v-2a3 3 0 0 1 6 0v2"/>
        <path d="M98 ${y + 25}q5-6 10 0-5 6-10 0z"/><circle cx="103" cy="${y + 25}" r="1.5" fill="#929b99"/>
        <path d="M116 ${y + 23}h3l4-3v10l-4-3h-3zM126 ${y + 22}q3 3 0 6"/>
      </g>
      <circle cx="${timelineLeft - 13}" cy="${y + 18}" r="1.2" fill="#929b99"/><circle cx="${timelineLeft - 13}" cy="${y + 25}" r="1.2" fill="#929b99"/><circle cx="${timelineLeft - 13}" cy="${y + 32}" r="1.2" fill="#929b99"/>
    </g>`;
  }).join('');
  const ticks = Array.from({ length: seconds + 1 }, (_, second) => {
    const x = timelineLeft + second * pxPerSecond;
    const major = second % 2 === 0;
    const label = `${String(Math.floor(second / 60)).padStart(2, '0')}:${String(second % 60).padStart(2, '0')}.000`;
    return `<g><line x1="${x}" y1="42" x2="${x}" y2="${rowsTop + rowCount * rowHeight}" stroke="${major ? '#414141' : '#333'}" stroke-width="${major ? 1 : .7}"/><line x1="${x}" y1="42" x2="${x}" y2="${42 + (major ? 8 : 4)}" stroke="#656565"/><${major ? 'text' : 'g'} x="${x + 4}" y="60" fill="#8c9593" font-family="Segoe UI, Arial, sans-serif" font-size="9">${major ? label : ''}</${major ? 'text' : 'g'}></g>`;
  }).join('');
  const clips = [
    clip({ row: 0, start: 0, end: 3.6, type: 'VIDEO', label: 'VIDÉO · rush.mp4' }),
    clip({ row: 0, start: 3.8, end: 6.0, type: 'IMAGE', label: 'IMAGE · Illustration.png' }),
    clip({ row: 0, start: 6.2, end: 8.8, type: 'TEXTE', label: 'TEXTE · Votre texte' }),
    clip({ row: 0, start: 9.0, end: 12.2, type: 'AUDIO', label: 'AUDIO · Musique.wav' }),
    clip({ row: 1, start: 0.5, end: 3.0, type: 'TEXTE', label: 'TEXTE · Intro' }),
    clip({ row: 1, start: 4.0, end: 7.0, type: 'VIDEO', label: 'VIDÉO · plan-02.mp4' }),
    clip({ row: 1, start: 8.0, end: 10.5, type: 'AUDIO', label: 'AUDIO · Effet.wav' }),
    clip({ row: 2, start: 2.0, end: 7.0, type: 'IMAGE', label: 'IMAGE · Logo.png' }),
    clip({ row: 2, start: 8.0, end: 12.8, type: 'TEXTE', label: 'TEXTE · Carton final' }),
  ];

  if (state.kind === 'asset-drop') {
    clips.push(clip({ row: 1, start: 11.0, end: 13.8, type: 'IMAGE', label: 'IMAGE · Illustration.png', ghost: true }));
  }
  if (state.kind === 'track-drop') {
    clips.push(clip({ row: 0, start: 6.2, end: 8.8, type: 'TEXTE', label: 'TEXTE · Votre texte', source: true }));
    clips.push(clip({ row: 1, start: 6.2, end: 8.8, type: 'TEXTE', label: 'TEXTE · Votre texte', ghost: true }));
  }

  const playheadSecond = state.kind === 'asset-drop' ? 11 : state.kind === 'track-drop' ? 6.2 : 8;
  const playheadX = timelineLeft + playheadSecond * pxPerSecond;
  const thumb = `<path d="M${playheadX - 5} 43h10v8h-10z" fill="#f3f3f3"/>`;
  const dragPointer = state.kind === 'asset-drop'
    ? `<path d="M${playheadX + 15} ${rowsTop + rowHeight + 5}l1 17 4-4 4 8 4-2-4-8 6-1z" fill="#f6f6f6" stroke="#161616" stroke-width="1"/>`
    : state.kind === 'track-drop'
      ? `<path d="M${playheadX + 15} ${rowsTop + rowHeight + 5}l1 17 4-4 4 8 4-2-4-8 6-1z" fill="#f6f6f6" stroke="#161616" stroke-width="1"/>`
      : '';
  const footer = state.kind === 'asset-drop'
    ? 'Aperçu de dépôt : relâcher pour ajouter l’image sur Piste 2 à 11.000 s'
    : state.kind === 'track-drop'
      ? 'Aperçu de déplacement : relâcher pour transférer le texte vers Piste 2 à la même position'
      : 'Chaque piste accepte vidéo, image, texte et audio; les clips restent sélectionnables et rognables';
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${timelineWidth}" height="${totalHeight}" viewBox="0 0 ${timelineWidth} ${totalHeight}">
    <rect width="${timelineWidth}" height="${totalHeight}" fill="#262626"/><rect x=".5" y=".5" width="${timelineWidth - 1}" height="${totalHeight - 1}" fill="none" stroke="#3a3a3a"/>
    <rect x="0" y="0" width="${timelineWidth}" height="42" fill="#262626"/>${toolbar}<line x1="0" y1="41.5" x2="${timelineWidth}" y2="41.5" stroke="#3b3b3b"/>
    <rect x="0" y="42" width="${timelineWidth}" height="${rulerHeight}" fill="#242424"/><rect x="0" y="42" width="${timelineLeft}" height="${rulerHeight}" fill="#242424"/><line x1="${timelineLeft}" y1="42" x2="${timelineLeft}" y2="${rowsTop + rowCount * rowHeight}" stroke="#3a3a3a"/>
    ${rows}${ticks}${clips.join('')}
    <line x1="${playheadX}" y1="42" x2="${playheadX}" y2="${rowsTop + rowCount * rowHeight}" stroke="#f3f3f3" stroke-width="1.4"/>${thumb}${dragPointer}
    <rect x="0" y="${rowsTop + rowCount * rowHeight + 1}" width="${timelineWidth}" height="${totalHeight - rowsTop - rowCount * rowHeight - 1}" fill="#242424"/>
    <text x="9" y="${totalHeight - 7}" fill="#8a9391" font-family="Segoe UI, Arial, sans-serif" font-size="9">${escape(footer)}</text>
    <rect x="${timelineLeft}" y="${totalHeight - 12}" width="${timelinePixels}" height="5" rx="2.5" fill="#4a4a4a"/><rect x="${timelineLeft}" y="${totalHeight - 12}" width="${timelinePixels * .64}" height="5" rx="2.5" fill="#686868"/>
  </svg>`;
}

const imageCard = `<svg xmlns="http://www.w3.org/2000/svg" width="538" height="91" viewBox="0 0 538 91">
  <rect x=".5" y=".5" width="537" height="70" rx="6" fill="#151d1e" stroke="#3d5954"/>
  <rect x="8" y="8" width="72" height="54" rx="3" fill="#090f10"/>
  <rect x="16" y="17" width="56" height="37" rx="2" fill="#383449"/><circle cx="31" cy="29" r="6" fill="#f1d77c"/><path d="M18 49l16-15 11 10 7-7 17 15H18z" fill="#76a888"/>
  <text x="90" y="30" fill="#cbd6d4" font-family="Segoe UI, Arial, sans-serif" font-size="13">Illustration.png</text>
  <text x="90" y="48" fill="#82918e" font-family="Segoe UI, Arial, sans-serif" font-size="10">IMAGE · 1 080 × 1 920</text>
  <text x="0" y="88" fill="#82918e" font-family="Segoe UI, Arial, sans-serif" font-size="10">Glisse un média vers la piste voulue</text>
</svg>`;

const states = [
  { kind: 'mixed', filename: 'proposal-mixed-tracks.png' },
  { kind: 'asset-drop', targetRow: 1, filename: 'proposal-asset-drop.png' },
  { kind: 'track-drop', targetRow: 1, filename: 'proposal-track-drop.png' },
];

for (const state of states) {
  const layers = [
    { input: Buffer.from(imageCard), left: 32, top: 568 },
    { input: Buffer.from(timelineSvg(state)), left: 8, top: timelineTop },
  ];
  if (state.kind !== 'mixed') {
    const sourceX = state.kind === 'asset-drop' ? 320 : 645;
    const sourceY = state.kind === 'asset-drop' ? 617 : timelineTop + rowsTop + 24;
    const targetX = timelineLeft + (state.kind === 'asset-drop' ? 12.4 : 7.5) * pxPerSecond + 8;
    const targetY = timelineTop + rowsTop + rowHeight * (state.targetRow + .5);
    const dragSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><path d="M${sourceX} ${sourceY} C ${sourceX + 210} ${sourceY + 20}, ${targetX - 170} ${targetY - 120}, ${targetX} ${targetY}" fill="none" stroke="#36d2df" stroke-width="2" stroke-dasharray="7 6" opacity=".8"/><circle cx="${targetX}" cy="${targetY}" r="17" fill="#14adba" opacity=".12"/><circle cx="${targetX}" cy="${targetY}" r="4" fill="#e9fdff" stroke="#1ab7c3" stroke-width="3"/></svg>`;
    layers.push({ input: Buffer.from(dragSvg), left: 0, top: 0 });
  }
  await sharp(baseline)
    .composite(layers)
    .png()
    .toFile(path.join(here, state.filename));
}

console.log(`Rendered ${states.length} deterministic timeline interaction proposals at ${width}×${height}.`);
