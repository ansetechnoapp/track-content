import sharp from "sharp";
import { fileURLToPath } from "node:url";

const basePath = fileURLToPath(
  new URL(
    "../studio-montage-expert-2026-10-29-v3/01-montage-selection-1919x1031.png",
    import.meta.url,
  ),
);
const referencePath = fileURLToPath(new URL("mockup/target-panel-reference.png", import.meta.url));
const outputPath = fileURLToPath(new URL("mockup/page-context.png", import.meta.url));

const panel = { left: 12, top: 134, width: 420, height: 453 };
const referenceHeight = 400;
const base = sharp(basePath);
const reference = await sharp(referencePath)
  .resize(panel.width, referenceHeight, { fit: "fill" })
  .png()
  .toBuffer();
const extension = Buffer.from(
  `<svg width="${panel.width}" height="${panel.height - referenceHeight}" xmlns="http://www.w3.org/2000/svg"><rect width="100%" height="100%" fill="#262626"/></svg>`,
);
const bottomMask = Buffer.from(
  `<svg width="${panel.width}" height="4" xmlns="http://www.w3.org/2000/svg"><rect x="1" width="${panel.width - 2}" height="4" fill="#262626"/></svg>`,
);
const outline = Buffer.from(
  `<svg width="${panel.width}" height="${panel.height}" xmlns="http://www.w3.org/2000/svg"><rect x="0.5" y="0.5" width="${panel.width - 1}" height="${panel.height - 1}" rx="7" fill="none" stroke="#404040" stroke-width="1"/></svg>`,
);

await base
  .composite([
    {
      input: Buffer.from(
        `<svg width="${panel.width}" height="${panel.height}" xmlns="http://www.w3.org/2000/svg"><rect width="100%" height="100%" rx="7" fill="#262626"/></svg>`,
      ),
      left: panel.left,
      top: panel.top,
    },
    { input: reference, left: panel.left, top: panel.top },
    {
      input: bottomMask,
      left: panel.left,
      top: panel.top + referenceHeight - 4,
    },
    {
      input: extension,
      left: panel.left,
      top: panel.top + referenceHeight,
    },
    { input: outline, left: panel.left, top: panel.top },
  ])
  .png()
  .toFile(outputPath);
