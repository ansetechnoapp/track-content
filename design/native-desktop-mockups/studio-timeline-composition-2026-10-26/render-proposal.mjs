import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';
import { writeFile } from 'node:fs/promises';

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.resolve(here, '../studio-capcut-timeline-2026-10-26/baseline/native-live-current-988b2fd8.png');
const proposal = path.join(here, 'proposal.png');
const svgPath = path.join(here, 'proposal.svg');
const width = 1280;
const height = 800;
const rulerLeft = 168;
const rulerRight = 1262;
const rulerWidth = rulerRight - rulerLeft;
const x = (seconds) => rulerLeft + rulerWidth * seconds / 20;
const diamond = (cx, cy, fill) => `<path d="M ${cx} ${cy - 5} L ${cx + 5} ${cy} L ${cx} ${cy + 5} L ${cx - 5} ${cy} Z" fill="${fill}" stroke="#d9ffff" stroke-width="0.8"/>`;
const marks = (seconds, y, fill) => seconds.map((time) => diamond(x(time), y, fill)).join('');
const ticks = Array.from({ length: 11 }, (_, index) => {
  const t = index * 2;
  const xpos = x(t);
  return `<line x1="${xpos}" y1="620" x2="${xpos}" y2="786" stroke="#3a4243"/><text x="${xpos + 4}" y="617" fill="#8c9998" font-size="8">00:${String(t).padStart(2, '0')}.000</text>`;
}).join('');

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
<defs><linearGradient id="video" x2="0" y2="1"><stop stop-color="#128c98"/><stop offset="1" stop-color="#115e67"/></linearGradient><clipPath id="clip"><rect x="${rulerLeft}" y="635" width="${rulerWidth}" height="35" rx="2"/></clipPath></defs>
<rect x="7" y="239" width="268" height="32" fill="#0f1415"/><text x="8" y="258" fill="#d4dcda" font-size="15">Timeline de composition</text><text x="8" y="270" fill="#7f8c8b" font-size="7">Calques · images clés · courbes</text>
<!-- Proposed selected-clip inspector, replacing the empty-state inspector in the baseline. -->
<rect x="914" y="295" width="349" height="261" fill="#182223" stroke="#344547" rx="5"/>
<text x="927" y="315" fill="#00b4a0" font-size="8" letter-spacing=".4">INSPECTEUR · CALQUE 2</text>
<line x1="927" y1="326" x2="1250" y2="326" stroke="#344547"/>
<text x="927" y="344" fill="#c9d2d0" font-size="11">Titre · “Mirinda, pleine de goût.”</text>
<text x="927" y="365" fill="#8e9b9a" font-size="9">Début</text><rect x="970" y="351" width="72" height="22" rx="3" fill="#2d3435"/><text x="980" y="366" fill="#d3dad9" font-size="10">2,00 s</text>
<text x="1053" y="365" fill="#8e9b9a" font-size="9">Durée</text><rect x="1095" y="351" width="68" height="22" rx="3" fill="#2d3435"/><text x="1105" y="366" fill="#d3dad9" font-size="10">6,00 s</text>
<text x="927" y="393" fill="#cbd5d3" font-size="10">Propriété animée</text><rect x="1045" y="378" width="205" height="24" rx="3" fill="#101617" stroke="#465253"/><text x="1055" y="394" fill="#dce5e3" font-size="10">Opacité ▾</text>
<text x="927" y="425" fill="#cbd5d3" font-size="10">Valeur au curseur</text><rect x="1037" y="410" width="74" height="23" rx="3" fill="#101617" stroke="#465253"/><text x="1047" y="426" fill="#dce5e3" font-size="10">100 %</text>
<rect x="1120" y="410" width="130" height="23" rx="3" fill="#14534e" stroke="#198e81"/><text x="1131" y="426" fill="#d9f4ef" font-size="9">◇ Clé au curseur</text>
<text x="927" y="454" fill="#cbd5d3" font-size="10">Courbe vers la clé suivante</text><text x="1117" y="454" fill="#8e9b9a" font-size="9">Bézier</text>
<rect x="927" y="463" width="323" height="67" fill="#111819" stroke="#354344" rx="3"/>
<line x1="950" y1="516" x2="1228" y2="516" stroke="#455353"/><line x1="950" y1="472" x2="950" y2="516" stroke="#455353"/>
<line x1="950" y1="494" x2="1228" y2="494" stroke="#263233" stroke-dasharray="3 3"/><line x1="1089" y1="472" x2="1089" y2="516" stroke="#263233" stroke-dasharray="3 3"/>
<path d="M 950 516 C 975 514 1003 489 1047 487 C 1095 485 1177 477 1228 472" fill="none" stroke="#3ec4bb" stroke-width="2.3"/>
<circle cx="975" cy="514" r="3.2" fill="#f5f7f7"/><line x1="950" y1="516" x2="975" y2="514" stroke="#b9c7c5"/><circle cx="1177" cy="477" r="3.2" fill="#f5f7f7"/><line x1="1228" y1="472" x2="1177" y2="477" stroke="#b9c7c5"/>
<text x="958" y="526" fill="#7c8888" font-size="7">0</text><text x="1206" y="526" fill="#7c8888" font-size="7">100 %</text>
<text x="927" y="545" fill="#859291" font-size="8">Poignées réglables · Clés 60, 150, 240</text>

<!-- Proposed composition timeline, same 1280×800 viewport as baseline. -->
<rect x="8" y="572" width="1264" height="224" fill="#242424" stroke="#3b4142"/>
<rect x="9" y="573" width="1262" height="42" fill="#292929"/>
<rect x="18" y="581" width="89" height="25" rx="2" fill="#165b56"/><text x="31" y="598" fill="#e2f0ed" font-size="10">+ Calque</text>
<text x="119" y="598" fill="#b0b8b7" font-size="12">↖</text><text x="153" y="598" fill="#b0b8b7" font-size="13">↶</text><text x="182" y="598" fill="#b0b8b7" font-size="13">↷</text><text x="217" y="598" fill="#b0b8b7" font-size="12">✂</text><text x="246" y="598" fill="#b0b8b7" font-size="12">▣</text>
<line x1="280" y1="581" x2="280" y2="606" stroke="#424849"/><text x="295" y="598" fill="#b0b8b7" font-size="10">−1 image</text><text x="355" y="598" fill="#b0b8b7" font-size="10">+1 image</text>
<text x="468" y="598" fill="#aab4b2" font-size="10">00:02:00</text><text x="1058" y="598" fill="#8f9b99" font-size="9">Zoom</text><text x="1113" y="598" fill="#b8c2c0" font-size="10">−</text><rect x="1131" y="586" width="78" height="13" rx="6" fill="#4a5152"/><circle cx="1156" cy="592.5" r="7" fill="#8b9695"/><text x="1223" y="598" fill="#b8c2c0" font-size="10">⊡</text>
<rect x="9" y="615" width="1262" height="18" fill="#202020"/>
<rect x="9" y="633" width="1262" height="39" fill="#272727"/><rect x="9" y="672" width="1262" height="77" fill="#303030"/><rect x="9" y="749" width="1262" height="39" fill="#272727"/>
<rect x="9" y="672" width="158" height="77" fill="#252c2d"/>
<line x1="167" y1="615" x2="167" y2="788" stroke="#414849"/>
${ticks}
<text x="25" y="650" fill="#54c4c0" font-size="9">▣</text><text x="47" y="650" fill="#d8dfdd" font-size="10">Calque 1 · Vidéo</text><text x="25" y="689" fill="#5fd2cb" font-size="9">T</text><text x="47" y="689" fill="#e5ecea" font-size="10">Calque 2 · Titre</text><text x="25" y="766" fill="#99a9a7" font-size="9">♫</text><text x="47" y="766" fill="#d8dfdd" font-size="10">Calque 3 · Audio</text>
<text x="25" y="661" fill="#71807f" font-size="8">▣  ◉  ⋮</text><text x="25" y="700" fill="#71807f" font-size="8">▣  ◉  ⋮</text><text x="25" y="777" fill="#71807f" font-size="8">▣  ◉  ⋮</text>
<rect x="${x(0)}" y="637" width="${x(20)-x(0)}" height="31" fill="url(#video)" stroke="#0cc4d0" stroke-width="1" rx="2"/>
<g clip-path="url(#clip)"><text x="${x(0)+8}" y="650" fill="#e5ffff" font-size="9">Mirinda · vidéo principale</text><path d="M ${x(0)} 657 H ${x(20)}" stroke="#50c8c5" stroke-width="1" stroke-dasharray="5 3"/></g>
<rect x="${x(2)}" y="675" width="${x(10)-x(2)}" height="24" fill="#175b52" stroke="#31b1a3" rx="2"/><text x="${x(2)+7}" y="691" fill="#dbf8f1" font-size="9">Titre · Mirinda, pleine de goût.</text>
<text x="176" y="714" fill="#a6b1af" font-size="8">Position X</text><line x1="235" y1="711" x2="${rulerRight}" y2="711" stroke="#495253"/>${marks([2,5,8],711,'#58c3c0')}
<text x="176" y="735" fill="#a6b1af" font-size="8">Opacité</text><line x1="235" y1="732" x2="${rulerRight}" y2="732" stroke="#495253"/>${marks([2,5,8],732,'#e9bf69')}
<rect x="${x(0)}" y="753" width="${x(20)-x(0)}" height="30" fill="#4b3d27" stroke="#b89045" rx="2"/><text x="${x(0)+8}" y="772" fill="#f2e2bd" font-size="9">Ambiance · musique</text>
<line x1="${x(2)}" y1="615" x2="${x(2)}" y2="788" stroke="#f5f6f6" stroke-width="1.3"/><path d="M ${x(2)-4} 615 H ${x(2)+4} L ${x(2)} 622 Z" fill="#f5f6f6"/>
<text x="927" y="646" fill="#83908f" font-size="0"></text>
</svg>`;

await writeFile(svgPath, svg, 'utf8');
await sharp(baseline).composite([{ input: Buffer.from(svg), left: 0, top: 0 }]).png().toFile(proposal);
console.log(`Wrote ${proposal}`);
