import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const folder = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(folder, "baseline-user.png");
const output = path.join(folder, "proposal-integrated-border.png");
const width = 1919;
const height = 1034;

// Clean the user's red annotation locally, restoring the flat surfaces around
// the divider. The rest of the capture, including the dock, is preserved.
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

// The timeline's existing top border carries the full-width separator. Two
// low-contrast ticks replace the floating pill at its center.
const grip = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <path d="M634 750h12M634 752h12" stroke="#343434" stroke-width="1" stroke-linecap="round"/>
</svg>`);

await sharp(cleanCapture)
  .composite([{ input: grip, left: 0, top: 0 }])
  .png()
  .toFile(output);
console.log(output);
