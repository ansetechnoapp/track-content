import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const dir = path.dirname(fileURLToPath(import.meta.url));
const files = {
  beforeHidden: path.join(dir, "before-no-right-panel-live.png"),
  beforeShown: path.join(dir, "before-right-panel-live.png"),
  afterHidden: path.join(dir, "after-live-no-right-panel.png"),
  afterShown: path.join(dir, "after-live-right-panel.png"),
  board: path.join(dir, "before-after-postbuild-four-state.png"),
};

const width = 1920;
const height = 1490;
const cellWidth = 920;
const cellHeight = 590;
const positions = [
  [28, 174, files.beforeHidden],
  [976, 174, files.beforeShown],
  [28, 860, files.afterHidden],
  [976, 860, files.afterShown],
];

const title = Buffer.from(`
  <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
    <rect width="100%" height="100%" fill="#f2f3ee"/>
    <text x="28" y="48" fill="#263431" font-family="Segoe UI, Arial, sans-serif" font-size="32" font-weight="700">Pipeline audio Audacity · avant / après — captures natives</text>
    <text x="28" y="78" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="18">Même module, projet actif et fenêtre à 1280 × 820 · état des contrôles conservé</text>

    <text x="28" y="126" fill="#273730" font-family="Segoe UI, Arial, sans-serif" font-size="22" font-weight="700">AVANT — captures live du Desktop · 23 octobre 2026</text>
    <text x="28" y="160" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit masqué</text>
    <text x="976" y="160" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit affiché</text>

    <text x="28" y="812" fill="#416b22" font-family="Segoe UI, Arial, sans-serif" font-size="22" font-weight="700">APRÈS — binaire reconstruit et lancé · 23 octobre 2026</text>
    <text x="28" y="846" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit masqué</text>
    <text x="976" y="846" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="19" font-weight="600">Panneau droit affiché</text>

    <text x="28" y="1470" fill="#596661" font-family="Segoe UI, Arial, sans-serif" font-size="15">Captures natives agent-control (framebuffer egui); le contenu WebView2/CEF du dock n’est pas inclus. Le dock et sa géométrie sont visibles.</text>
  </svg>`);

const composites = [{ input: title, left: 0, top: 0 }];
for (const [left, top, imagePath] of positions) {
  const image = await sharp(imagePath)
    .resize(cellWidth, cellHeight, { fit: "fill", kernel: "lanczos3" })
    .png()
    .toBuffer();
  composites.push({ input: image, left, top });
}

await sharp({ create: { width, height, channels: 4, background: "#f2f3ee" } })
  .composite(composites)
  .png()
  .toFile(files.board);

console.log(JSON.stringify({ outputs: [path.basename(files.board)] }));
