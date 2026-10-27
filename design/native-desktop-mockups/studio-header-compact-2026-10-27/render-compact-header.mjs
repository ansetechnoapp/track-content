import fs from "node:fs/promises";
import path from "node:path";
import sharp from "sharp";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.resolve(
  here,
  "../studio-view-visibility-2026-10-27/post-build/frame-manually-enabled-1920x1032.png",
);
const proposalDir = path.join(here, "proposal");
const output = path.join(proposalDir, "compact-header-detail-1920x252.png");
const width = 1920;
const baselineHeight = 1032;
const detailHeight = 252;
const compactHeaderHeight = 42;
const baselineHeaderBottom = 150;
const canvas = "#0e1416";

const metadata = await sharp(baseline).metadata();
if (metadata.width !== width || metadata.height !== baselineHeight) {
  throw new Error(`Viewport baseline inattendu : ${metadata.width} × ${metadata.height}.`);
}

await fs.mkdir(proposalDir, { recursive: true });

const background = await sharp({
  create: { width, height: baselineHeaderBottom - 78, channels: 4, background: canvas },
}).png().toBuffer();

const headerSvg = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${baselineHeaderBottom - 78}" viewBox="0 0 ${width} ${baselineHeaderBottom - 78}">
  <rect width="${width}" height="${compactHeaderHeight}" fill="${canvas}"/>
  <path d="M10 ${compactHeaderHeight}H${width - 10}" stroke="#2d3a3c" stroke-width="1"/>
  <text x="22" y="29" font-family="Segoe UI, sans-serif" font-size="18" font-weight="500" fill="#a4acab">Studio de montage</text>
  <text x="201" y="28" font-family="Segoe UI, sans-serif" font-size="12" font-weight="400" fill="#899492">Montage vidéo · pistes texte et audio</text>
</svg>`);

const topContext = await sharp(baseline)
  .extract({ left: 0, top: baselineHeaderBottom, width, height: 132 })
  .png()
  .toBuffer();

const actionStrip = await sharp(baseline)
  .extract({ left: 1474, top: 88, width: 438, height: 40 })
  .png()
  .toBuffer();

await sharp(baseline)
  .composite([
    { input: background, left: 0, top: 78 },
    { input: headerSvg, left: 0, top: 78 },
    { input: actionStrip, left: 1474, top: 80 },
    { input: topContext, left: 0, top: 78 + compactHeaderHeight },
  ])
  .extract({ left: 0, top: 0, width, height: detailHeight })
  .png()
  .toFile(output);

process.stdout.write(`${output}\n`);
