import sharp from "sharp";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const dir = dirname(fileURLToPath(import.meta.url));
const beforePath = resolve(
  dir,
  "../voice-narration-refonte-2026-10-22/references/baseline-current-top-1920x1032.png",
);
const afterPath = resolve(dir, "proposed-workbench-1920x1032.png");
const outputPath = resolve(dir, "before-after-proof-1920x660.png");

const canvas = { width: 1920, height: 660, channels: 3, background: "#f2f4ee" };
const margin = 32;
const gap = 24;
const cardWidth = (canvas.width - margin * 2 - gap) / 2;
const imageTop = 126;
const imageWidth = Math.floor(cardWidth - 24);
const imageHeight = Math.round((1032 / 1920) * imageWidth);
const left = margin + 12;
const right = margin + cardWidth + gap + 12;

const svg = Buffer.from(`<svg width="${canvas.width}" height="${canvas.height}" xmlns="http://www.w3.org/2000/svg">
  <rect width="100%" height="100%" fill="${canvas.background}"/>
  <text x="32" y="44" font-family="Segoe UI, Arial" font-size="23" font-weight="650" fill="#263a39">VOIX · PREUVE DE RÉORGANISATION</text>
  <text x="32" y="72" font-family="Segoe UI, Arial" font-size="13" fill="#5a6e69">Même écran 1920 × 1032 · thème conservé · structure et ordre des tâches comparés</text>
  <rect x="${margin}" y="91" width="${cardWidth}" height="${imageTop + imageHeight - 91 + 12}" rx="10" fill="#fff" stroke="#cad5cd"/>
  <rect x="${margin + cardWidth + gap}" y="91" width="${cardWidth}" height="${imageTop + imageHeight - 91 + 12}" rx="10" fill="#fff" stroke="#cad5cd"/>
  <text x="${left}" y="115" font-family="Segoe UI, Arial" font-size="15" font-weight="650" fill="#354946">AVANT · capture native réelle</text>
  <text x="${right}" y="115" font-family="Segoe UI, Arial" font-size="15" font-weight="650" fill="#354946">APRÈS · maquette de la disposition source</text>
  <text x="32" y="648" font-family="Segoe UI, Arial" font-size="12" fill="#586a66">Après : maquette déterministe sur le shell natif, pas une capture du binaire recompilé.</text>
</svg>`);

await sharp({ create: canvas })
  .composite([
    { input: svg },
    {
      input: await sharp(beforePath).resize(imageWidth, imageHeight).png().toBuffer(),
      left,
      top: imageTop,
    },
    {
      input: await sharp(afterPath).resize(imageWidth, imageHeight).png().toBuffer(),
      left: right,
      top: imageTop,
    },
  ])
  .png()
  .toFile(outputPath);

console.log(outputPath);
