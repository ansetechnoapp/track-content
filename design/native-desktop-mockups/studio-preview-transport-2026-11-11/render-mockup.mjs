import sharp from "sharp";
import path from "node:path";
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.resolve(
  here,
  "../studio-workspace-strip-cleanup-2026-11-06/post-build-2026-11-11/montage-video-compact-1/editing-studio-montage-video.png",
);
const output = path.join(here, "mockup", "montage-video-preview-transport-980x780.png");
await mkdir(path.dirname(output), { recursive: true });
const metadata = await sharp(baseline).metadata();
if (metadata.width !== 980 || metadata.height !== 780) {
  throw new Error(`Capture de référence inattendue : ${metadata.width} × ${metadata.height}.`);
}

const fullscreenIcon = await sharp(baseline)
  .extract({ left: 720, top: 228, width: 36, height: 34 })
  .resize(28, 28, { fit: "fill" })
  .png()
  .toBuffer();

const overlay = Buffer.from(`
<svg width="980" height="780" viewBox="0 0 980 780" xmlns="http://www.w3.org/2000/svg">
  <!-- Replace only the overflowing portion of the playback row. -->
  <rect x="438" y="493" width="532" height="42" fill="#1b1b1f"/>
  <line x1="442" y1="513" x2="795" y2="513" stroke="#35353c" stroke-width="6" stroke-linecap="round"/>
  <line x1="442" y1="513" x2="641" y2="513" stroke="#00c1cd" stroke-width="2" stroke-linecap="round"/>
  <rect x="635" y="503" width="12" height="20" rx="4" fill="#29292f" stroke="#ededf0" stroke-width="1.2"/>
  <text x="805" y="517" font-family="Segoe UI, Arial, sans-serif" font-size="12" fill="#00c1cd">00:09.000 / </text>
  <text x="873" y="517" font-family="Segoe UI, Arial, sans-serif" font-size="12" fill="#e4e4e7">00:16.000</text>
</svg>`);

await sharp(baseline)
  .composite([
    { input: overlay, left: 0, top: 0 },
    { input: fullscreenIcon, left: 940, top: 499 },
  ])
  .png()
  .toFile(output);

process.stdout.write(`${output}\n`);
