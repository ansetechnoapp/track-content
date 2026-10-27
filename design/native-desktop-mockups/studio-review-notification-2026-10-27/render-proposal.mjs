import path from "node:path";
import { fileURLToPath } from "node:url";

import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const baselinePath = path.join(directory, "baseline-user-screenshot.png");
const metadata = await sharp(baselinePath).metadata();
const width = metadata.width ?? 1518;
const height = metadata.height ?? 858;
const source = await sharp(baselinePath).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
const cleanPixels = Buffer.from(source.data);
const right = Math.round(width * 0.98);
const bottom = height - 16;
const toastHeight = 26;
const toastY = bottom - toastHeight;

function copyPixel(fromX, fromY, toX, toY) {
  const sourceIndex = (fromY * width + fromX) * source.info.channels;
  const targetIndex = (toY * width + toX) * source.info.channels;
  source.data.copy(cleanPixels, targetIndex, sourceIndex, sourceIndex + source.info.channels);
}

for (let x = 1336; x < width; x += 1) {
  for (let y = 810; y <= 816; y += 1) {
    if (x <= 1343) copyPixel(1345, 817, x, y);
    else if (x >= width - 7) copyPixel(width - 8, 817, x, y);
    else copyPixel(x, 817, x, y);
  }
  for (let y = height - 7; y < height; y += 1) {
    if (x <= 1343) copyPixel(1345, height - 9, x, y);
    else if (x >= width - 7) copyPixel(width - 8, height - 9, x, y);
    else copyPixel(x, height - 9, x, y);
  }
}
for (let y = 817; y < height - 7; y += 1) {
  for (let x = 1336; x <= 1343; x += 1) copyPixel(1345, y, x, y);
  for (let x = width - 7; x < width; x += 1) copyPixel(width - 8, y, x, y);
}

function overlay(state) {
  const pending = state === "pending";
  const stroke = pending ? "#55b7a5" : "#dc736c";
  const toastWidth = pending ? 124 : 138;
  const toastX = right - 4 - toastWidth;
  const action = pending
    ? `<circle cx="${toastX + 12}" cy="${toastY + 13}" r="4.5" fill="none" stroke="#7bd8c4" stroke-width="1.7" stroke-dasharray="12 16" stroke-linecap="round"/>`
    : `<rect x="${right - 4 - 73}" y="${toastY + 3}" width="69" height="20" rx="4" fill="#263839" stroke="#587172"/>
       <text x="${right - 4 - 38.5}" y="${toastY + 16}" text-anchor="middle" fill="#d7e7e3" font-family="Segoe UI, Arial, sans-serif" font-size="9">Réessayer</text>`;
  const text = pending ? "Actualisation…" : "Erreur";
  const messageX = pending ? toastX + 22 : toastX + 8;
  return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
    <!-- Masquer l’annotation jaune; le cadre rouge est remplacé par les pixels voisins. -->
    <rect x="0" y="124" width="146" height="30" fill="#0e1416"/>

    <rect x="${toastX}" y="${toastY}" width="${toastWidth}" height="${toastHeight}" rx="5" fill="#162426" stroke="${stroke}" stroke-width="1.2"/>
    ${action}
    <text x="${messageX}" y="${toastY + 17}" fill="${pending ? "#d9e4e2" : stroke}" font-family="Segoe UI, Arial, sans-serif" font-size="10">${text}</text>
  </svg>`);
}

await sharp(cleanPixels, {
  raw: { width, height, channels: source.info.channels },
})
  .composite([{ input: overlay("pending") }])
  .png()
  .toFile(path.join(directory, "proposal-pending.png"));

await sharp(cleanPixels, {
  raw: { width, height, channels: source.info.channels },
})
  .composite([{ input: overlay("error") }])
  .png()
  .toFile(path.join(directory, "proposal-error-synthetic.png"));
