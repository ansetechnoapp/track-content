import { fileURLToPath } from 'node:url';
import path from 'node:path';
import sharp from 'sharp';

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(here, 'baseline', 'native-1920x1032.png');
const playerFrame = path.join(here, 'baseline', 'player-frame-current.png');
const output = path.join(here, 'proposal.png');

const panelWidth = 1100;
const panelHeight = 294;
const timelineLeft = 118;
const timelineRight = 1092;
const timelineWidth = timelineRight - timelineLeft;
const rulerTop = 34;
const tracksTop = 61;
const rowHeight = 61;
const playheadSeconds = 18.367;
const durationSeconds = 20;
const playheadX = timelineLeft + timelineWidth * playheadSeconds / durationSeconds;
const thumb = await sharp(playerFrame)
  .resize(68, 30, { fit: 'cover', position: 'centre' })
  .png()
  .toBuffer();
const frameTiles = Array.from({ length: 15 }, (_, index) => {
  const x = timelineLeft + 2 + index * 68;
  return `<image x="${x}" y="${tracksTop + 18}" width="68" height="30" href="data:image/png;base64,${thumb.toString('base64')}" preserveAspectRatio="xMidYMid slice"/>`;
}).join('\n');

const lines = [];
for (let second = 0; second <= durationSeconds; second += 1) {
  const x = timelineLeft + timelineWidth * second / durationSeconds;
  const major = second % 2 === 0;
  lines.push(`<line x1="${x}" y1="${rulerTop + (major ? 2 : 12)}" x2="${x}" y2="${tracksTop + rowHeight * 3}" stroke="${major ? '#3b3b3b' : '#303030'}" stroke-width="${major ? 1 : 0.7}"/>`);
  if (major) {
    const label = `${String(Math.floor(second / 60)).padStart(2, '0')}:${String(second % 60).padStart(2, '0')}`;
    lines.push(`<text x="${x + 4}" y="${rulerTop + 18}" fill="#858585" font-family="Segoe UI, Arial, sans-serif" font-size="10">${label}</text>`);
  }
  lines.push(`<line x1="${x}" y1="${rulerTop + 2}" x2="${x}" y2="${rulerTop + (major ? 8 : 5)}" stroke="#5a5a5a" stroke-width="1"/>`);
}

const trackControls = [];
for (let row = 0; row < 3; row += 1) {
  const y = tracksTop + rowHeight * row;
  const center = y + rowHeight / 2;
  const typeIcon = row === 0
    ? `<rect x="15" y="${center - 7}" width="15" height="12" rx="1"/><path d="M21 ${center - 5}l6 4-6 4z" fill="#9c9c9c" stroke="none"/>`
    : row === 1
      ? `<path d="M17 ${center - 7}h11v14H17zM20 ${center - 4}h5M20 ${center - 1}h5M20 ${center + 2}h4"/>`
      : `<path d="M16 ${center - 2}h3l5-4v12l-5-4h-3zM27 ${center - 3}q5 3 0 6"/>`;
  trackControls.push(`<g fill="none" stroke="#aaa" stroke-width="1.15" stroke-linecap="round" stroke-linejoin="round">${typeIcon}</g>`);
  trackControls.push(`<g fill="none" stroke="#aaa" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"><rect x="45" y="${center - 4}" width="9" height="8" rx="1"/><path d="M47 ${center - 4}v-2a3 3 0 016 0v2"/><path d="M68 ${center}q5-6 10 0-5 6-10 0z"/><circle cx="73" cy="${center}" r="1.5" fill="#aaa"/><path d="M91 ${center - 3}h2l4-3v12l-4-3h-2zM99 ${center - 2}q3 2 0 4"/><circle cx="112" cy="${center - 4}" r="1" fill="#aaa"/><circle cx="112" cy="${center}" r="1" fill="#aaa"/><circle cx="112" cy="${center + 4}" r="1" fill="#aaa"/></g>`);
}

const toolbar = `
  <g fill="none" stroke="#c9c9c9" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M16 17h12M22 11v12"/>
    <path d="M52 10l10 9-5 1-3 5-2-8z" fill="#c9c9c9" stroke="none"/>
    <path d="M92 12a7 7 0 10 2 12M92 12v5h5" stroke="#777"/>
    <path d="M128 12a7 7 0 11-2 12M128 12v5h-5" stroke="#777"/>
    <path d="M158 11v14M163 11v14M169 11v14M174 11v14"/>
    <path d="M196 11v14M201 11v14M207 11v14M212 11v14"/>
    <path d="M239 12h14v13h-14zM242 9h8M242 16h8"/>
    <path d="M277 12v13M272 17l5-5 5 5M271 25h12" stroke="#777"/>
    <path d="M310 11v14M306 15h8M306 21h8" stroke="#777"/>
    <path d="M730 12v7M726 16a4 4 0 108 0M723 12l3 3M737 12l-3 3"/>
    <rect x="770" y="11" width="18" height="15" rx="3" stroke="#00c4d2"/><path d="M775 18h8M779 14v8" stroke="#00c4d2"/>
    <path d="M809 15l5-4 5 4-5 4zM819 21l5-4" stroke="#00c4d2"/>
    <path d="M849 12h12v12h-12zM853 15l4 3-4 3z" stroke="#888"/>
    <path d="M915 12v13M909 18h12"/>
    <circle cx="954" cy="18" r="6"/><path d="M958 23l5 5M952 18h4M954 16v4"/>
    <path d="M1013 13h42M1013 18h42M1013 23h42" stroke="#777"/>
    <circle cx="1027" cy="13" r="2" fill="#c9c9c9"/><circle cx="1042" cy="18" r="2" fill="#c9c9c9"/><circle cx="1034" cy="23" r="2" fill="#c9c9c9"/>
  </g>
  <text x="764" y="19" fill="#858585" font-family="Segoe UI, Arial, sans-serif" font-size="10">↕</text>
  <text x="885" y="21" fill="#858585" font-family="Segoe UI, Arial, sans-serif" font-size="10">▤</text>
`;

const svg = `
<svg xmlns="http://www.w3.org/2000/svg" width="${panelWidth}" height="${panelHeight}" viewBox="0 0 ${panelWidth} ${panelHeight}">
  <rect width="${panelWidth}" height="${panelHeight}" fill="#262626"/>
  <rect x="0.5" y="0.5" width="${panelWidth - 1}" height="${panelHeight - 1}" fill="none" stroke="#3a3a3a"/>
  <rect x="0" y="0" width="${panelWidth}" height="34" fill="#262626"/>
  ${toolbar}
  <line x1="0" y1="33.5" x2="${panelWidth}" y2="33.5" stroke="#353535"/>
  <rect x="0" y="${rulerTop}" width="${panelWidth}" height="27" fill="#242424"/>
  <rect x="0" y="${rulerTop}" width="${timelineLeft}" height="27" fill="#242424"/>
  <line x1="${timelineLeft}" y1="${rulerTop}" x2="${timelineLeft}" y2="${tracksTop + rowHeight * 3}" stroke="#3a3a3a"/>
  ${[0, 1, 2].map((row) => `<rect x="0" y="${tracksTop + row * rowHeight}" width="${panelWidth}" height="${rowHeight}" fill="${row === 0 ? '#2b2b2b' : '#272727'}" opacity="0.72"/><rect x="0" y="${tracksTop + row * rowHeight}" width="${timelineLeft}" height="${rowHeight}" fill="#252525"/><line x1="0" y1="${tracksTop + row * rowHeight}" x2="${panelWidth}" y2="${tracksTop + row * rowHeight}" stroke="#383838"/>`).join('\n')}
  ${lines.join('\n')}
  ${trackControls.join('\n')}
  <line x1="0" y1="${tracksTop + rowHeight * 3}" x2="${panelWidth}" y2="${tracksTop + rowHeight * 3}" stroke="#3c3c3c"/>
  <rect x="${timelineLeft + 1}" y="${tracksTop + 3}" width="${timelineWidth - 5}" height="${rowHeight - 6}" rx="2" fill="#343434" stroke="#4a4a4a"/>
  <rect x="${timelineLeft + 1}" y="${tracksTop + 3}" width="${timelineWidth - 5}" height="15" rx="2" fill="#087e8c"/>
  ${frameTiles}
  <text x="${timelineLeft + 6}" y="${tracksTop + 14}" fill="#e6f7f7" font-family="Segoe UI, Arial, sans-serif" font-size="10">snaptik_7688080020069240086_v3.mp4</text>
  <rect x="${timelineLeft + 1}" y="${tracksTop + rowHeight - 10}" width="${timelineWidth - 5}" height="7" fill="#087e8c"/>
  ${Array.from({ length: 150 }, (_, index) => {
    const x = timelineLeft + 3 + index * (timelineWidth - 9) / 150;
    const h = 2 + ((index * 17) % 5);
    return `<line x1="${x}" y1="${tracksTop + rowHeight - 3}" x2="${x}" y2="${tracksTop + rowHeight - 3 - h}" stroke="#21c5d1" stroke-width="1"/>`;
  }).join('')}
  <line x1="${playheadX}" y1="${rulerTop + 1}" x2="${playheadX}" y2="${tracksTop + rowHeight * 3}" stroke="#efefef" stroke-width="1.5"/>
  <path d="M${playheadX - 5} ${rulerTop + 1}h10v8h-10z" fill="#f4f4f4"/>
  <rect x="0" y="${tracksTop + rowHeight * 3 + 1}" width="${panelWidth}" height="${panelHeight - (tracksTop + rowHeight * 3) - 1}" fill="#242424"/>
  <rect x="${timelineLeft}" y="${panelHeight - 8}" width="${timelineWidth}" height="5" rx="2.5" fill="#494949"/>
  <rect x="${timelineLeft}" y="${panelHeight - 8}" width="${Math.round(timelineWidth * 0.67)}" height="5" rx="2.5" fill="#676767"/>
</svg>`;

const headingActions = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="540" height="40" viewBox="0 0 540 40">
  <rect width="540" height="40" fill="#0e1416"/>
  <rect x="12" y="5" width="84" height="28" rx="3" fill="#3c3c3c"/>
  <text x="23" y="23" fill="#c8c8c8" font-family="Segoe UI, Arial, sans-serif" font-size="12">Enregistrer</text>
  <rect x="106" y="5" width="126" height="28" rx="3" fill="#3c3c3c"/>
  <text x="118" y="23" fill="#c8c8c8" font-family="Segoe UI, Arial, sans-serif" font-size="12">▶ Rendre la vidéo</text>
  <text x="242" y="23" fill="#93a19f" font-family="Segoe UI, Arial, sans-serif" font-size="10">Enregistré</text>
</svg>`);

await sharp(baseline)
  .composite([
    { input: headingActions, left: 276, top: 272 },
    { input: Buffer.from(svg), left: 8, top: 729 },
  ])
  .png()
  .toFile(output);
console.log(`Wrote ${output}`);
