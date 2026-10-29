import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const folder = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.resolve(folder, "..", "baseline-user.png");
const output = path.join(folder, "proposal-initial-full-width-divider.png");
const width = 1919;
const height = 1034;

// Archived first proposal. The current proposal uses the existing timeline
// border; this historical version keeps the earlier floating line and pill.
// Repaint only the marked separator area with its flat neighboring surfaces.
// Everything else, including the whole browser dock, remains untouched.
const cleanup = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <rect x="605" y="725" width="205" height="10" fill="#262626"/>
  <rect x="605" y="735" width="205" height="16" fill="#141414"/>
  <rect x="605" y="751" width="205" height="1" fill="#404040"/>
  <rect x="605" y="752" width="205" height="7" fill="#292929"/>
</svg>`);
const cleanCapture = await sharp(baseline)
  .composite([{ input: cleanup, left: 0, top: 0 }])
  .png()
  .toBuffer();

const divider = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <path d="M9 742H1273" stroke="#4b4b4d" stroke-width="1"/>
  <rect x="619" y="737" width="44" height="10" rx="5" fill="#242426" stroke="#4b4b4d"/>
  <path d="M631 740h20M631 744h20" stroke="#868688" stroke-width="1.2" stroke-linecap="round"/>
</svg>`);

await sharp(cleanCapture)
  .composite([{ input: divider, left: 0, top: 0 }])
  .png()
  .toFile(output);
console.log(output);
