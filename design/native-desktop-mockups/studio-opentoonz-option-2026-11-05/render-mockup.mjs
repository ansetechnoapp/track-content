import sharp from "sharp";
import { fileURLToPath } from "node:url";
import path from "node:path";

const directory = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(directory, "baseline", "montage-media-import-menu.png");
const output = path.join(directory, "mockup", "montage-opentoonz-import-menu.png");

const menu = Buffer.from(`
<svg width="1920" height="1028" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <filter id="shadow" x="-25%" y="-10%" width="160%" height="130%">
      <feDropShadow dx="0" dy="3" stdDeviation="3" flood-color="#000000" flood-opacity="0.24"/>
    </filter>
  </defs>
  <rect x="312" y="206" width="106" height="228" rx="6" fill="#f7f7f7" stroke="#d7dce0" filter="url(#shadow)"/>
  <g font-family="Segoe UI, Arial, sans-serif" font-size="13" fill="#3b4145">
    <text x="321" y="231">Image fixe…</text>
    <text x="321" y="269">Vidéo source…</text>
    <text x="321" y="307">OpenToonz…</text>
    <text x="321" y="345">Voix off…</text>
    <text x="321" y="383">Musique…</text>
    <text x="321" y="421">Effet sonore…</text>
  </g>
</svg>`);

await sharp(baseline)
  .composite([{ input: menu, top: 0, left: 0 }])
  .png()
  .toFile(output);

console.log(output);
