import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const folder = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.resolve(
  folder,
  "../studio-capcut-visual-2026-10-28/baseline/timeline/editing-studio-timeline.png",
);
const output = path.join(folder, "selection-de-passages-1920x1028.png");
const width = 1920;
const height = 1028;

const strip = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <rect x="8" y="679" width="1904" height="45" fill="#292929"/>
  <path d="M8 679H1912M8 723H1912" stroke="#404040"/>
</svg>`);
const translatedTimeline = await sharp(baseline)
  .extract({ left: 0, top: 688, width, height: 288 })
  .png()
  .toBuffer();
const bottomStatus = await sharp(baseline)
  .extract({ left: 0, top: 976, width, height: 52 })
  .png()
  .toBuffer();
const arranged = await sharp(baseline)
  .composite([
    { input: strip, left: 0, top: 0 },
    { input: translatedTimeline, left: 0, top: 726 },
    { input: bottomStatus, left: 0, top: 976 },
  ])
  .png()
  .toBuffer();

const overlay = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <g font-family="Segoe UI, Arial, sans-serif">
    <rect x="700" y="646" width="198" height="27" rx="4" fill="#163b3e" stroke="#00c1cd"/>
    <circle cx="715" cy="659.5" r="4" fill="#00c1cd"/>
    <text x="727" y="664" font-size="12" fill="#e0e5e5">Sélection de passages</text>

    <text x="18" y="707" font-size="10" font-weight="600" letter-spacing=".5" fill="#9c9c9c">À PARTAGER</text>
    <g>
      <rect x="108" y="686" width="477" height="30" rx="4" fill="#303030" stroke="#00c1cd"/>
      <rect x="114" y="690" width="23" height="22" rx="3" fill="#00c1cd"/>
      <text x="122" y="705" font-size="12" font-weight="700" fill="#06282b">A</text>
      <text x="145" y="705" font-size="11" fill="#e0e5e5">00:02.000–00:04.800</text>
      <text x="327" y="705" font-size="10" fill="#9c9c9c">Pistes : toutes ▾</text>
      <text x="565" y="705" font-size="17" fill="#c9c9c9">×</text>
    </g>
    <g>
      <rect x="594" y="686" width="477" height="30" rx="4" fill="#303030" stroke="#00c1cd"/>
      <rect x="600" y="690" width="23" height="22" rx="3" fill="#00c1cd"/>
      <text x="608" y="705" font-size="12" font-weight="700" fill="#06282b">B</text>
      <text x="631" y="705" font-size="11" fill="#e0e5e5">00:08.200–00:10.000</text>
      <text x="813" y="705" font-size="10" fill="#9c9c9c">Pistes : toutes ▾</text>
      <text x="1051" y="705" font-size="17" fill="#c9c9c9">×</text>
    </g>
    <g>
      <rect x="1080" y="686" width="505" height="30" rx="4" fill="#303030" stroke="#4fbf8f"/>
      <rect x="1086" y="690" width="23" height="22" rx="3" fill="#4fbf8f"/>
      <text x="1094" y="705" font-size="12" font-weight="700" fill="#10291e">C</text>
      <text x="1117" y="705" font-size="10" fill="#e0e5e5">Clip texte · Titre sur la même piste</text>
      <text x="1565" y="705" font-size="17" fill="#c9c9c9">×</text>
    </g>
    <rect x="1700" y="687" width="112" height="28" rx="4" fill="#3b3b3b" stroke="#404040"/>
    <text x="1714" y="705" font-size="10" fill="#e0e5e5">Tout effacer</text>

    <rect x="405" y="767" width="323" height="82" fill="#00c1cd" fill-opacity=".18" stroke="#00c1cd" stroke-width="1.5"/>
    <rect x="1119" y="767" width="208" height="82" fill="#00c1cd" fill-opacity=".18" stroke="#00c1cd" stroke-width="1.5"/>
    <rect x="1038" y="766" width="434" height="84" fill="none" stroke="#4fbf8f" stroke-width="2"/>
    <rect x="411" y="770" width="18" height="17" rx="2" fill="#00c1cd"/>
    <text x="417" y="782" font-size="10" font-weight="700" fill="#06282b">A</text>
    <rect x="1125" y="770" width="18" height="17" rx="2" fill="#00c1cd"/>
    <text x="1131" y="782" font-size="10" font-weight="700" fill="#06282b">B</text>
    <rect x="1044" y="789" width="18" height="17" rx="2" fill="#4fbf8f"/>
    <text x="1050" y="801" font-size="10" font-weight="700" fill="#10291e">C</text>
  </g>
</svg>`);

await sharp(arranged).composite([{ input: overlay, left: 0, top: 0 }]).png().toFile(output);
console.log(output);
