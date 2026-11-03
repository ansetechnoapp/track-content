import sharp from "sharp";
import path from "node:path";
import { fileURLToPath } from "node:url";

const directory = path.dirname(fileURLToPath(import.meta.url));
const outputDirectory = path.join(directory, "mockup");
const sourcePath = path.resolve(
  directory,
  "../studio-ab-montage-video-replacement-2026-11-02/postbuild-native-2026-11-02/editing-studio-montage-video.png",
);
const source = sharp(sourcePath);
const metadata = await source.metadata();
if (metadata.width !== 1920 || metadata.height !== 1080) {
  throw new Error(`Expected a 1920 × 1080 reference, received ${metadata.width} × ${metadata.height}.`);
}

const image = await source.png().toBuffer();
const width = metadata.width;
const height = metadata.height;
const toolbarTop = 666;
const rowTop = 709;
const rulerTop = 747;
const timelineLeft = 272;
const timelineWidth = 1636;
const timelineBottom = 1014;
const shiftedToolbar = await sharp(image)
  .extract({ left: 1498, top: toolbarTop, width: 250, height: 40 })
  .png()
  .toBuffer();

const svg = (body) => Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${body}</svg>`);
const buttonSvg = svg(`
  <rect x="1651" y="673" width="102" height="25" rx="4" fill="#00c1cd" />
  <text x="1702" y="689.5" text-anchor="middle" dominant-baseline="middle"
    fill="#06282b" font-family="Segoe UI, Arial, sans-serif" font-size="11" font-weight="600">Assembler A/B</text>
`);
const toolbarFillSvg = svg(`
  <rect x="1398" y="666" width="365" height="40" fill="#1c1c21" />
  <line x1="1761" y1="674" x2="1761" y2="698" stroke="#3a3a43" />
`);
async function makeCanvas({ activePanel = false }) {
  const shiftedTop = rowTop + (activePanel ? 70 : 0);
  const clearTimeline = svg(
    `<rect x="${timelineLeft}" y="${rowTop}" width="${timelineWidth}" height="${timelineBottom - rowTop}" fill="#1c1c21" />`,
  );
  const sourceTimeline = await sharp(image)
    .extract({
      left: timelineLeft,
      top: rulerTop,
      width: timelineWidth,
      height: timelineBottom - rulerTop,
    })
    .png()
    .toBuffer();
  const overlays = [
    { input: toolbarFillSvg },
    { input: shiftedToolbar, left: 1398, top: toolbarTop },
    { input: buttonSvg },
    { input: clearTimeline },
    { input: sourceTimeline, left: timelineLeft, top: shiftedTop },
  ];

  if (activePanel) overlays.push({ input: activePanelSvg });

  return sharp(image).composite(overlays).png().toBuffer();
}

const activePanelSvg = svg(`
  <rect x="278" y="710" width="1628" height="65" rx="5" fill="#1c1c21" stroke="#3a3a43" />
  <text x="290" y="735" fill="#00c1cd" font-family="Segoe UI, Arial, sans-serif" font-size="10" font-weight="700">ASSEMBLER A/B</text>

  <rect x="402" y="716" width="318" height="52" rx="4" fill="#192f33" stroke="#00c1cd" />
  <text x="412" y="736" fill="#00c1cd" font-family="Segoe UI, Arial, sans-serif" font-size="12" font-weight="700">A</text>
  <text x="433" y="736" fill="#e2e7e8" font-family="Segoe UI, Arial, sans-serif" font-size="12">Choisir dans la timeline</text>
  <text x="412" y="755" fill="#9ea0a9" font-family="Segoe UI, Arial, sans-serif" font-size="9.5">Le premier clip choisi remplit A; le second remplit B.</text>

  <rect x="726" y="716" width="318" height="52" rx="4" fill="#2b2737" stroke="#a08aff" />
  <text x="736" y="736" fill="#a08aff" font-family="Segoe UI, Arial, sans-serif" font-size="12" font-weight="700">B</text>
  <text x="757" y="736" fill="#e2e7e8" font-family="Segoe UI, Arial, sans-serif" font-size="12">Choisir dans la timeline</text>
  <text x="736" y="755" fill="#9ea0a9" font-family="Segoe UI, Arial, sans-serif" font-size="9.5">Le premier clip choisi remplit A; le second remplit B.</text>

  <rect x="1056" y="731" width="100" height="27" rx="4" fill="#25252b" stroke="#3a3a43" />
  <text x="1106" y="744.5" text-anchor="middle" dominant-baseline="middle" fill="#747680" font-family="Segoe UI, Arial, sans-serif" font-size="11">Inverser A/B</text>
  <text x="1170" y="744" fill="#9ea0a9" font-family="Segoe UI, Arial, sans-serif" font-size="10">Choisis A, puis le clip suivant B dans la timeline.</text>
  <rect x="1577" y="731" width="142" height="27" rx="4" fill="#25252b" stroke="#3a3a43" />
  <text x="1648" y="744.5" text-anchor="middle" dominant-baseline="middle" fill="#747680" font-family="Segoe UI, Arial, sans-serif" font-size="11">Créer l’alternance</text>
  <rect x="1727" y="731" width="70" height="27" rx="4" fill="#25252b" stroke="#3a3a43" />
  <text x="1762" y="744.5" text-anchor="middle" dominant-baseline="middle" fill="#e2e7e8" font-family="Segoe UI, Arial, sans-serif" font-size="11">Annuler</text>
`);

const entry = await makeCanvas({});
const active = await makeCanvas({ activePanel: true });
await sharp(entry).toFile(path.join(outputDirectory, "entry-state.png"));
await sharp(active).toFile(path.join(outputDirectory, "active-state.png"));
console.log(`Rendered entry and active states from ${path.basename(sourcePath)}.`);
