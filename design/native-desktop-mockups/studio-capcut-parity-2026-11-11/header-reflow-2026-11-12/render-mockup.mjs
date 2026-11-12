import sharp from "sharp";
import path from "node:path";
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const referenceDir = path.resolve(here, "..");
const baseline = path.join(
  referenceDir,
  "post-build-shift-scroll-capcut-viewport/editing-studio-montage-video.png",
);
const wide = path.join(
  referenceDir,
  "post-build-shift-scroll-wide/editing-studio-montage-video.png",
);
const output = path.join(here, "mockup-1280x720-header.png");

const baselineImage = sharp(baseline);
const wideImage = sharp(wide);
const [baselineInfo, wideInfo] = await Promise.all([
  baselineImage.metadata(),
  wideImage.metadata(),
]);
if (baselineInfo.width !== 1280 || baselineInfo.height !== 720) {
  throw new Error(
    `Capture de départ inattendue: ${baselineInfo.width} × ${baselineInfo.height}`,
  );
}
if (wideInfo.width !== 1920 || wideInfo.height !== 1028) {
  throw new Error(`Capture large inattendue: ${wideInfo.width} × ${wideInfo.height}`);
}

const crop = async (image, rectangle) =>
  image.extract(rectangle).png().toBuffer();
const [menu, navigation, composition, saveStatus, actions, workspaceStart] =
  await Promise.all([
    crop(baselineImage.clone(), { left: 0, top: 0, width: 1280, height: 44 }),
    crop(baselineImage.clone(), { left: 0, top: 44, width: 875, height: 40 }),
    crop(baselineImage.clone(), { left: 873, top: 44, width: 120, height: 32 }),
    crop(wideImage.clone(), { left: 991, top: 44, width: 163, height: 32 }),
    crop(wideImage.clone(), { left: 1732, top: 44, width: 180, height: 32 }),
    crop(baselineImage.clone(), { left: 0, top: 84, width: 1280, height: 56 }),
  ]);

const canvas = await sharp({
  create: {
    width: 1280,
    height: 172,
    channels: 4,
    background: { r: 20, g: 20, b: 20, alpha: 1 },
  },
})
  .png()
  .toBuffer();
const headerBands = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="172"><rect x="0" y="44" width="1280" height="72" fill="#303030"/></svg>',
);
const headerDividers = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="172"><path d="M0 83.5H1280M0 115.5H1280" stroke="#404040" stroke-width="1"/></svg>',
);

await mkdir(here, { recursive: true });
await sharp(canvas)
  .composite([
    { input: headerBands, left: 0, top: 0 },
    { input: menu, left: 0, top: 0 },
    { input: navigation, left: 0, top: 44 },
    { input: composition, left: 12, top: 84 },
    { input: saveStatus, left: 148, top: 84 },
    { input: actions, left: 1088, top: 84 },
    { input: workspaceStart, left: 0, top: 116 },
    { input: headerDividers, left: 0, top: 0 },
  ])
  .png()
  .toFile(output);

process.stdout.write(`${output}\n`);
