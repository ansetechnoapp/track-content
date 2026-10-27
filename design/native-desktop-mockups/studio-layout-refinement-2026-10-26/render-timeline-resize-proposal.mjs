import fs from "node:fs/promises";
import path from "node:path";
import sharp from "sharp";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const sourcePath = path.join(here, "baseline", "timeline-resize-user-2026-10-26.png");
const outputPath = path.join(here, "proposal-timeline-resize.png");
const source = await fs.readFile(sourcePath);
const { width, height } = await sharp(source).metadata();
if (width !== 1919 || height !== 1010) {
  throw new Error(`Capture inattendue : ${width} × ${height}; attendu 1919 × 1010.`);
}

const timelineTop = height - 236;
const gripCenterX = Math.round(width / 2);
const gripCenterY = timelineTop - 6;
const grip = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <rect x="${gripCenterX - 22}" y="${gripCenterY - 5}" width="44" height="10" rx="4"
        fill="#273233" stroke="#526460" stroke-width="1"/>
  <path d="M ${gripCenterX - 10} ${gripCenterY - 1.5} H ${gripCenterX + 10}
           M ${gripCenterX - 10} ${gripCenterY + 2} H ${gripCenterX + 10}"
        fill="none" stroke="#8da5a1" stroke-width="1.4" stroke-linecap="round"/>
</svg>`);

await sharp(source)
  .composite([{ input: grip, left: 0, top: 0 }])
  .png()
  .toFile(outputPath);
console.log(`Proposition enregistrée : ${outputPath}`);
