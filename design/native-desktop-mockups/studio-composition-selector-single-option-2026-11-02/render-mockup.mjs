import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const output = path.join(directory, "mockup");
await mkdir(output, { recursive: true });

const width = 1920;
const height = 116;
const escapeXml = (value) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const text = (x, y, value, size = 12, fill = "#d2d2d5", extra = "") =>
  `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" fill="${fill}" ${extra}>${escapeXml(value)}</text>`;

function render({ multiple }) {
  const composition = multiple
    ? `<rect x="545" y="81" width="150" height="26" rx="5" fill="#2b2b30" stroke="#37373e"/>
       ${text(557, 98, "Montage des rushs", 12)}
       <path d="M679 91l5 5 5-5" fill="none" stroke="#b7b7bc" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`
    : `${text(557, 98, "Montage des rushs", 12, "#a6a6ac")}`;
  const saveX = multiple ? 707 : 672;
  const savedX = multiple ? 792 : 757;

  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
  <rect width="1920" height="116" fill="#151518"/>
  <rect x="0" y="0" width="1920" height="37" fill="#2a2a2d"/>
  <rect x="15" y="8" width="19" height="19" rx="3" fill="#dcebd6"/>
  <path d="M21 13v9l8-4.5z" fill="#42663c"/>
  ${text(52, 23, "Fichier", 12, "#b5b5ba")}
  ${text(116, 23, "Modifier", 12, "#b5b5ba")}
  ${text(191, 23, "Affichage", 12, "#b5b5ba")}
  ${text(275, 23, "Aide", 12, "#b5b5ba")}
  <path d="M1797 18h12m22 0h12m22 0h12" stroke="#b5b5ba" stroke-width="1"/>
  <path d="M1865 13v10h13V13z" fill="none" stroke="#b5b5ba" stroke-width="1"/>
  <path d="M1904 13l8 8m0-8l-8 8" stroke="#b5b5ba" stroke-width="1"/>

  <rect x="0" y="38" width="1920" height="34" fill="#252529"/>
  <rect x="14" y="41" width="158" height="25" rx="6" fill="#eaf1e8" stroke="#75a85b"/>
  <path d="M27 48v10l8-5z" fill="#63824e"/>
  ${text(41, 58, "Studio de montage", 12, "#496045")}
  <path d="M154 47l7 7-7 7" fill="none" stroke="#859184" stroke-width="1"/>
  <rect x="178" y="41" width="132" height="25" rx="6" fill="#eaf1e8" stroke="#cad5c8"/>
  <path d="M190 49h10v10h-10z" fill="none" stroke="#758771" stroke-width="1"/>
  ${text(205, 58, "Accueil agents", 12, "#647262")}
  <rect x="313" y="41" width="112" height="25" rx="6" fill="#eaf1e8" stroke="#cad5c8"/>
  <circle cx="326" cy="53" r="4" fill="#768a78"/>
  ${text(336, 58, "Navigateur", 12, "#647262")}

  <rect x="0" y="76" width="1920" height="40" fill="#1c1c20"/>
  ${text(14, 100, "Expérience avec une bouteille Mirinda", 13, "#dedee0")}
  <line x1="264" y1="79" x2="264" y2="112" stroke="#35353b"/>
  ${text(281, 100, "Montage vidéo", 13, "#d6d6d9")}
  <rect x="281" y="108" width="87" height="2" fill="#00c1cd"/>
  ${text(384, 100, "Timeline", 13, "#a1a1a7")}
  ${text(452, 100, "Texte & audio", 13, "#a1a1a7")}
  <line x1="536" y1="82" x2="536" y2="107" stroke="#35353b"/>
  ${composition}
  <rect x="${saveX}" y="81" width="78" height="26" rx="5" fill="#27272c"/>
  ${text(saveX + 13, 98, "Enregistrer", 12, "#77777e")}
  ${text(savedX, 98, "Enregistré", 12, "#8f8f95")}
  <g fill="none" stroke="#c8c8cc" stroke-width="1.3" stroke-linecap="round">
    <path d="M1738 87h13m-13 5h13m-13 5h13m-13 5h13"/>
    <circle cx="1734" cy="88" r="1" fill="#c8c8cc"/><circle cx="1734" cy="93" r="1" fill="#c8c8cc"/>
    <circle cx="1734" cy="98" r="1" fill="#c8c8cc"/><circle cx="1734" cy="103" r="1" fill="#c8c8cc"/>
    <path d="M1767 86v17m-4-4 4 4 4-4m-4-13 4 4"/>
  </g>
  <rect x="1781" y="81" width="129" height="26" rx="5" fill="#00c1cd"/>
  <path d="M1793 89h9v9h-9zm2-3h5v3h-5" fill="none" stroke="#103437" stroke-width="1"/>
  ${text(1807, 98, "Exporter la timeline", 11, "#103437", 'font-weight="600"')}
  <line x1="0" y1="115.5" x2="1920" y2="115.5" stroke="#070708"/>
</svg>`;
}

for (const [name, multiple] of [["single-composition", false], ["multiple-compositions", true]]) {
  const svg = Buffer.from(render({ multiple }));
  await writeFile(path.join(output, `${name}.svg`), svg);
  await sharp(svg).png().toFile(path.join(output, `${name}.png`));
}

console.log("Rendered single and multiple composition selector states.");
