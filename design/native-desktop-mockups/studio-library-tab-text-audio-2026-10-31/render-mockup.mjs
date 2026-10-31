import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(here, "baseline", "user-reference.png");
const destination = path.join(here, "mockup", "moved-library-tab-text-audio.png");

const image = sharp(baseline);
const { width, height } = await image.metadata();
const raw = await image.raw().toBuffer({ resolveWithObject: true });
const channels = raw.info.channels;
const pixel = (x, y) => {
  const index = (y * width + x) * channels;
  return [raw.data[index], raw.data[index + 1], raw.data[index + 2]];
};
const bbox = (x0, x1, y0, y1, test) => {
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (let y = y0; y < y1; y += 1) {
    for (let x = x0; x < x1; x += 1) {
      const [r, g, b] = pixel(x, y);
      if (test(r, g, b)) {
        left = Math.min(left, x);
        top = Math.min(top, y);
        right = Math.max(right, x);
        bottom = Math.max(bottom, y);
      }
    }
  }
  if (right < 0) throw new Error("Aucun pixel détecté dans la zone analysée.");
  return { left, top, right: right + 1, bottom: bottom + 1 };
};

const yellow = bbox(10, 390, 70, 120, (r, g, b) => r > 200 && g > 140 && b < 100);
const arrow = bbox(1500, width - 4, 35, 300, (r, g, b) => r > 170 && g < 90 && b < 90);
const scriptSource = bbox(10, 390, 70, 120, (r, g, b) => g > 140 && b > 120 && r < 120);
const exportButton = bbox(1700, width - 4, 30, 80, (r, g, b) => b > 190 && g > 140 && r < 110);

const fillRows = (x0, x1, y0, y1, sampleX) => {
  for (let y = y0; y < y1; y += 1) {
    const [r, g, b] = pixel(sampleX, y);
    for (let x = x0; x < x1; x += 1) {
      const index = (y * width + x) * channels;
      raw.data[index] = r;
      raw.data[index + 1] = g;
      raw.data[index + 2] = b;
    }
  }
};

// Efface le cadre jaune, la flèche rouge et l'ancien bouton supérieur avec le fond de leur rangée.
fillRows(yellow.left - 2, yellow.right + 2, yellow.top - 2, yellow.bottom + 2, yellow.left - 8);
fillRows(arrow.left - 2, arrow.right + 2, arrow.top - 2, arrow.bottom + 2, arrow.left - 10);
const buttonLeft = exportButton.left - 96;
const buttonRight = exportButton.left - 10;
fillRows(buttonLeft, buttonRight, 42, 74, buttonLeft - 8);

const rowBottom = yellow.bottom + 1;
const [accentR, accentG, accentB] = pixel(scriptSource.left + 4, scriptSource.top + 4);
const accent = `rgb(${accentR},${accentG},${accentB})`;
const svg = Buffer.from(`<svg width="${width}" height="${height}">
  <text x="${yellow.left + 2}" y="${yellow.bottom - 4}" font-family="Segoe UI, DejaVu Sans, sans-serif" font-size="12" fill="#c9d1d4">Bibliothèque</text>
  <rect x="${scriptSource.left}" y="${rowBottom - 2}" width="${scriptSource.right - scriptSource.left}" height="2" fill="${accent}"/>
  <rect x="12" y="${rowBottom + 2}" width="374" height="1" fill="#2a3033"/>
</svg>`);

await sharp(raw.data, { raw: { width, height, channels } })
  .composite([{ input: svg, blend: "over" }])
  .png()
  .toFile(destination);

console.log(JSON.stringify({ width, height, yellow, arrow, scriptSource, exportButton, destination }));
