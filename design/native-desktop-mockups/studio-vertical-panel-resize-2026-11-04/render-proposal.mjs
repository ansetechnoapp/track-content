import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";
import sharp from "sharp";

const folder = path.dirname(fileURLToPath(import.meta.url));
const source = path.join(folder, "baseline-user-capture.png");
const output = path.join(folder, "proposal-wide-hover.png");
const metadata = await sharp(source).metadata();
const width = metadata.width ?? 1919;
const height = metadata.height ?? 1030;

// These are hover-state grips, placed in the two user-highlighted separators.
// The source capture remains intact so all labels and project content stay exact.
const handles = [
  { x: 441, y: 375 },
  { x: 1340, y: 367 },
];
const groups = handles
  .map(
    ({ x, y }) => `
      <g transform="translate(${x} ${y})">
        <rect x="-10" y="-24" width="20" height="48" rx="7" fill="#191b20" fill-opacity="0.96" stroke="#18c9d4" stroke-width="1.5"/>
        <path d="M-6 0H6 M-6 0l3.5-3.5 M-6 0l3.5 3.5 M6 0L2.5-3.5 M6 0L2.5 3.5" fill="none" stroke="#63edf2" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
      </g>`,
  )
  .join("");
const svg = Buffer.from(
  `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${groups}</svg>`,
);

await sharp(await readFile(source))
  .composite([{ input: svg, blend: "over" }])
  .png()
  .toFile(output);
console.log(output);
