import sharp from "sharp";
import path from "node:path";
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const base = path.resolve(
  here,
  "../studio-preview-transport-2026-11-11/post-build-final",
);
const output = path.join(here, "mockup");

const palette = new Map([
  ["19,19,22", [20, 20, 20]],
  ["40,40,48", [48, 48, 48]],
  ["27,27,31", [38, 38, 38]],
  ["34,34,40", [48, 48, 48]],
  ["36,36,42", [59, 59, 59]],
  ["10,10,13", [41, 41, 41]],
  ["30,30,36", [42, 42, 42]],
  ["37,37,44", [45, 45, 45]],
  ["44,44,52", [64, 64, 64]],
  ["48,48,56", [58, 58, 58]],
  ["56,56,66", [64, 64, 64]],
  ["22,22,26", [28, 28, 28]],
  ["228,232,232", [224, 229, 229]],
  ["150,150,158", [156, 156, 156]],
  ["100,100,108", [110, 110, 110]],
  ["196,200,200", [201, 201, 201]],
]);

async function remap(target, size, blackRect, isCompact) {
  const input = path.join(base, size, "editing-studio-montage-video.png");
  const { data, info } = await sharp(input).raw().toBuffer({ resolveWithObject: true });
  if (info.width !== (isCompact ? 980 : 1920) || info.height !== (isCompact ? 780 : 1028)) {
    throw new Error(`Capture inattendue pour ${size}: ${info.width} × ${info.height}`);
  }
  for (let i = 0; i < data.length; i += info.channels) {
    const key = `${data[i]},${data[i + 1]},${data[i + 2]}`;
    const color = palette.get(key);
    if (color) [data[i], data[i + 1], data[i + 2]] = color;
  }

  const iconX = isCompact ? 940 : 1410;
  const iconY = isCompact ? 500 : 565;
  const icon = isCompact
    ? `<rect x="${iconX + 4}" y="${iconY + 6}" width="16" height="12" rx="1.5" fill="none" stroke="#C9C9C9" stroke-width="1.5"/><path d="M${iconX + 8} ${iconY + 5}L${iconX + 4} ${iconY + 1}M${iconX + 4} ${iconY + 1}H${iconX + 8}M${iconX + 4} ${iconY + 1}V${iconY + 5}M${iconX + 16} ${iconY + 5}L${iconX + 20} ${iconY + 1}M${iconX + 20} ${iconY + 1}H${iconX + 16}M${iconX + 20} ${iconY + 1}V${iconY + 5}M${iconX + 8} ${iconY + 19}L${iconX + 4} ${iconY + 23}M${iconX + 4} ${iconY + 23}H${iconX + 8}M${iconX + 4} ${iconY + 23}V${iconY + 19}M${iconX + 16} ${iconY + 19}L${iconX + 20} ${iconY + 23}M${iconX + 20} ${iconY + 23}H${iconX + 16}M${iconX + 20} ${iconY + 23}V${iconY + 19}" fill="none" stroke="#C9C9C9" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>`
    : `<rect x="${iconX + 4}" y="${iconY + 6}" width="16" height="12" rx="1.5" fill="none" stroke="#C9C9C9" stroke-width="1.5"/><path d="M${iconX + 8} ${iconY + 5}L${iconX + 4} ${iconY + 1}M${iconX + 4} ${iconY + 1}H${iconX + 8}M${iconX + 4} ${iconY + 1}V${iconY + 5}M${iconX + 16} ${iconY + 5}L${iconX + 20} ${iconY + 1}M${iconX + 20} ${iconY + 1}H${iconX + 16}M${iconX + 20} ${iconY + 1}V${iconY + 5}M${iconX + 8} ${iconY + 19}L${iconX + 4} ${iconY + 23}M${iconX + 4} ${iconY + 23}H${iconX + 8}M${iconX + 4} ${iconY + 23}V${iconY + 19}M${iconX + 16} ${iconY + 19}L${iconX + 20} ${iconY + 23}M${iconX + 20} ${iconY + 23}H${iconX + 16}M${iconX + 20} ${iconY + 23}V${iconY + 19}" fill="none" stroke="#C9C9C9" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>`;

  const timecode = isCompact
    ? `<rect x="810" y="495" width="124" height="34" fill="#262626"/><text x="820" y="517" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#00C1CD">00:09.000 / </text><text x="886" y="517" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#E0E5E5">00:16.000</text>`
    : "";
  const overlay = Buffer.from(
    `<svg width="${info.width}" height="${info.height}" xmlns="http://www.w3.org/2000/svg"><rect x="${blackRect.x}" y="${blackRect.y}" width="${blackRect.width}" height="${blackRect.height}" fill="#000000"/>${timecode}${icon}</svg>`,
  );
  await mkdir(path.dirname(target), { recursive: true });
  await sharp(data, { raw: info })
    .composite([{ input: overlay, left: 0, top: 0 }])
    .png()
    .toFile(target);
  process.stdout.write(`${target}\n`);
}

await remap(
  path.join(output, "capcut-parity-980x780.png"),
  "980x780",
  { x: 428, y: 271, width: 388, height: 217 },
  true,
);
await remap(
  path.join(output, "capcut-parity-1920x1028.png"),
  "1920x1028",
  { x: 814, y: 174, width: 620, height: 348 },
  false,
);
