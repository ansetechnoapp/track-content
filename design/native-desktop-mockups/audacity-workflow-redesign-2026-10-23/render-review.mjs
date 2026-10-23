import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const dir = path.dirname(fileURLToPath(import.meta.url));
const files = {
  beforeWide: path.join(dir, "before-no-right-panel-live.png"),
  beforeDock: path.join(dir, "before-right-panel-live.png"),
  conceptWide: path.join(dir, "after-wide-imagegen-source.png"),
  conceptDock: path.join(dir, "after-right-panel-imagegen-source.png"),
  afterWide: path.join(dir, "after-no-right-panel-proposal.png"),
  afterDock: path.join(dir, "after-right-panel-proposal.png"),
  board: path.join(dir, "before-after-four-state.png"),
};

const screenshot = { width: 1280, height: 820 };
const shell = { leftRail: 75, contentTop: 76 };

async function contentFrom(imagePath, crop, width, height, correction = false) {
  let content = await sharp(imagePath)
    .extract(crop)
    .resize(width, height, { fit: "fill", kernel: "lanczos3" })
    .png()
    .toBuffer();

  if (correction) {
    // ImageGen misspelled this one piece of help text. Overlay the exact source string.
    const correctionSvg = Buffer.from(`
      <svg xmlns="http://www.w3.org/2000/svg" width="421" height="744">
        <rect x="13" y="414" width="400" height="19" fill="#ffffff"/>
        <text x="20" y="428" fill="#78827d" font-family="Segoe UI, Arial, sans-serif" font-size="10.5">
          Choisis le .aup3 exact à surveiller. Le fichier ne sera ni déplacé ni renommé.
        </text>
      </svg>`);
    content = await sharp(content).composite([{ input: correctionSvg }]).png().toBuffer();
  }
  return content;
}

// Keep the exact live shell. Replace only the work area below the toolbar with the proposal.
const wideContent = await contentFrom(
  files.conceptWide,
  { left: 92, top: 94, width: 1474, height: 910 },
  screenshot.width - shell.leftRail,
  screenshot.height - shell.contentTop,
);
await sharp(files.beforeWide)
  .composite([{ input: wideContent, left: shell.leftRail, top: shell.contentTop }])
  .png()
  .toFile(files.afterWide);

// The live right dock begins at x=496. The proposed work area fills its actual 421 px width.
const dockContent = await contentFrom(
  files.conceptDock,
  { left: 92, top: 94, width: 530, height: 910 },
  421,
  screenshot.height - shell.contentTop,
  true,
);
await sharp(files.beforeDock)
  .composite([{ input: dockContent, left: shell.leftRail, top: shell.contentTop }])
  .png()
  .toFile(files.afterDock);

const board = Buffer.from(`
  <svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1490">
    <rect width="1920" height="1490" fill="#f2f3ee"/>
    <text x="28" y="48" fill="#263431" font-family="Segoe UI, Arial, sans-serif" font-size="32" font-weight="700">Pipeline audio Audacity · avant / après proposé</text>
    <text x="28" y="78" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="18">Même projet actif et même fenêtre native à 1280 × 820 · état des contrôles conservé</text>

    <text x="28" y="126" fill="#273730" font-family="Segoe UI, Arial, sans-serif" font-size="22" font-weight="700">AVANT — captures live du Desktop · 23 octobre 2026</text>
    <text x="28" y="160" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit masqué</text>
    <text x="976" y="160" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit affiché</text>

    <text x="28" y="812" fill="#416b22" font-family="Segoe UI, Arial, sans-serif" font-size="22" font-weight="700">APRÈS — proposition de structure · maquettes non implémentées</text>
    <text x="28" y="846" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit masqué</text>
    <text x="976" y="846" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit affiché</text>

    <text x="28" y="1470" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="15">Preuve live = framebuffer egui. Le contenu CEF du dock n’est pas inclus dans ces captures; sa zone reste donc neutre.</text>
  </svg>`);

const cellWidth = 920;
const cellHeight = 590;
const positions = [
  [28, 174, files.beforeWide],
  [976, 174, files.beforeDock],
  [28, 860, files.afterWide],
  [976, 860, files.afterDock],
];
const composites = [{ input: board, left: 0, top: 0 }];
for (const [left, top, imagePath] of positions) {
  const thumb = await sharp(imagePath)
    .resize(cellWidth, cellHeight, { fit: "fill" })
    .png()
    .toBuffer();
  composites.push({ input: thumb, left, top });
}
await sharp({ create: { width: 1920, height: 1490, channels: 4, background: "#f2f3ee" } })
  .composite(composites)
  .png()
  .toFile(files.board);

console.log(JSON.stringify({ outputs: Object.values(files).map((file) => path.basename(file)) }));
