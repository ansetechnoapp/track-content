import { createHash } from "node:crypto";
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const baselineDir = path.join(here, "baseline");
const userProfile = process.env.USERPROFILE;
if (!userProfile) throw new Error("USERPROFILE est requis pour retrouver les captures Desktop.");

const snapshotDir = path.join(userProfile, ".track-content", "TrackContent", "Desktop", "agent-snapshots");
const sources = {
  sequencesDocked: path.join(snapshotDir, "936d3f5b4661b7c8711db121219f71d692a68a6c566907e6c23a0adcd0e1e3a9.png"),
  templatesDocked: path.join(snapshotDir, "b9075c1e4fc7d7d571247b97f9a0e9b369b32586b322e5da07ac87d75aa5af7a.png"),
  templatesWide: path.join(snapshotDir, "f31f3d2321c8cfe424115de541ee1aa327488bedaeee6f66693f3ee90d24c3bd.png"),
};

const background = "#f5f7ef";
const titleColor = "#596a69";
const buttonText = "#4b5856";
const buttonBorder = "#cbd5ce";
const selectedFill = "#e5eed8";
const selectedBorder = "#b8cba1";
const selectedText = "#617c32";

function esc(value) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function navSvg({ active, panelWidth = 420, top = 78, headerHeight = 76, metadataLines = [], shift = 0 }) {
  const rowY = top + 7;
  const tabY = top + 7;
  const title = `<text x="84" y="${rowY + 21}" fill="${titleColor}" font-family="Segoe UI, Arial, sans-serif" font-size="18">Motion</text>`;
  const sequence = `
    ${active === "sequences" ? `<rect x="150" y="${tabY}" width="106" height="30" rx="4" fill="${selectedFill}" stroke="${selectedBorder}"/>` : ""}
    <text x="203" y="${tabY + 19}" fill="${active === "sequences" ? selectedText : buttonText}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="12">Séquences · 53</text>`;
  const templates = `
    ${active === "templates" ? `<rect x="263" y="${tabY}" width="156" height="30" rx="4" fill="${selectedFill}" stroke="${selectedBorder}"/>` : ""}
    <text x="341" y="${tabY + 19}" fill="${active === "templates" ? selectedText : buttonText}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="12">Templates vidéo · 123</text>`;
  const metadata = metadataLines.map((line, index) =>
    `<text x="84" y="${top + 55 + index * 17}" fill="#596866" font-family="Segoe UI, Arial, sans-serif" font-size="11.5">${esc(line)}</text>`
  ).join("");
  const divider = panelWidth < 500 ? `<rect x="494" y="${top}" width="2" height="820" fill="#d0d9d3"/>` : "";
  const bottomFill = shift > 0
    ? `<rect x="76" y="${820 - shift}" width="${panelWidth}" height="${shift}" fill="${background}"/>`
    : "";
  return Buffer.from(`<svg width="1280" height="820" xmlns="http://www.w3.org/2000/svg"><rect x="76" y="${top}" width="${panelWidth}" height="${headerHeight}" fill="${background}"/>${title}${sequence}${templates}${metadata}${divider}${bottomFill}</svg>`);
}

function compactToolbarSvg() {
  return Buffer.from(`<svg width="1280" height="820" xmlns="http://www.w3.org/2000/svg">
    <rect x="76" y="204" width="420" height="70" fill="${background}"/>
    <text x="84" y="224" fill="#4b5856" font-family="Segoe UI, Arial, sans-serif" font-size="12">Rechercher</text>
    <rect x="158" y="208" width="158" height="21" rx="3" fill="#ffffff" stroke="${buttonBorder}"/>
    <text x="164" y="222" fill="#9aa6a1" font-family="Segoe UI, Arial, sans-serif" font-size="11">nom, catégorie, usage, tags…</text>
    <rect x="324" y="207" width="163" height="25" rx="3" fill="#e6e9e5" stroke="${buttonBorder}"/>
    <text x="332" y="223" fill="${buttonText}" font-family="Segoe UI, Arial, sans-serif" font-size="11">Toutes les catégories</text>
    <path d="M475 217 l7 0 l-3.5 4 z" fill="#1f2937"/>
    <rect x="84" y="240" width="154" height="27" rx="3" fill="#e6e9e5" stroke="${buttonBorder}"/>
    <text x="161" y="257" fill="${buttonText}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="10.5">Importer plusieurs images…</text>
    <rect x="245" y="240" width="100" height="27" rx="3" fill="#e6e9e5" stroke="${buttonBorder}"/>
    <text x="295" y="257" fill="${buttonText}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="10.5">Vidéo de fond…</text>
    <rect x="352" y="240" width="135" height="27" rx="3" fill="#e6e9e5" stroke="${buttonBorder}"/>
    <text x="419.5" y="257" fill="${buttonText}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="10.5">Audio / narration…</text>
  </svg>`);
}

async function sampleBackground(filePath) {
  const { data } = await sharp(filePath).extract({ left: 480, top: 80, width: 1, height: 1 }).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  return `#${[...data].map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

async function compositeHeader(name, active, options = {}) {
  const inputPath = sources[name];
  const inputBuffer = await readFile(inputPath);
  const dims = await sharp(inputBuffer).metadata();
  if (dims.width !== 1280 || dims.height !== 820) throw new Error(`${name}: capture inattendue ${dims.width}×${dims.height}`);
  const exactBackground = await sampleBackground(inputPath);
  const metadataLines = options.metadataLines ?? [];
  const shift = options.shift ?? 0;
  const panelWidth = options.panelWidth ?? 420;
  const svg = navSvg({ active, panelWidth, headerHeight: options.headerHeight ?? 76, metadataLines, shift });
  const outputName = options.outputName;
  const composites = [{ input: svg, left: 0, top: 0 }];
  if (shift > 0) {
    const shifted = await sharp(inputBuffer)
      .extract({ left: 76, top: options.shiftFrom, width: panelWidth, height: 820 - options.shiftFrom })
      .png()
      .toBuffer();
    composites.push({ input: shifted, left: 76, top: options.shiftFrom - shift });
  }
  if (options.compactToolbar) composites.push({ input: compactToolbarSvg(), left: 0, top: 0 });
  await sharp(inputBuffer)
    .composite(composites)
    .png()
    .toFile(path.join(here, outputName));
  const outputBytes = await readFile(path.join(here, outputName));
  return { source: inputPath, sourceSha256: createHash("sha256").update(inputBuffer).digest("hex"), output: outputName, outputSha256: createHash("sha256").update(outputBytes).digest("hex"), width: dims.width, height: dims.height, background: exactBackground };
}

await mkdir(baselineDir, { recursive: true });
for (const [name, source] of Object.entries(sources)) {
  await copyFile(source, path.join(baselineDir, `${name}.png`));
}

// Compact proposals retain the real 1280×820 shell and dock. The two current
// screens share one mode bar; the existing catalog/draft controls stay below.
const results = [];
results.push(await compositeHeader("sequencesDocked", "sequences", {
  outputName: "motion-sequences-docked-proposal.png",
  headerHeight: 76,
  shiftFrom: 154,
  shift: 30,
}));
results.push(await compositeHeader("templatesDocked", "templates", {
  outputName: "motion-templates-docked-proposal.png",
  headerHeight: 133,
  metadataLines: [
    "123 templates · projectId",
    "projet-3f424433-6d23-4ac7-8b78-56d34be295d7",
    "draftId CapCut 94D1C057-99FA-46FE-BF50-E5D052FBC705",
  ],
  shiftFrom: 211,
  shift: 30,
  compactToolbar: true,
}));
results.push(await compositeHeader("templatesWide", "templates", {
  outputName: "motion-templates-wide-proposal.png",
  headerHeight: 43,
  panelWidth: 1204,
}));

const captureHashes = {};
for (const [name, source] of Object.entries(sources)) {
  const bytes = await readFile(source);
  captureHashes[name] = createHash("sha256").update(bytes).digest("hex");
}
let implementationScreenshot = null;
try {
  const screenshotPath = path.join(here, "post-build", "sequences-docked-bundle-13ce.png");
  const screenshot = await readFile(screenshotPath);
  const dims = await sharp(screenshot).metadata();
  implementationScreenshot = {
    path: "post-build/sequences-docked-bundle-13ce.png",
    sha256: createHash("sha256").update(screenshot).digest("hex"),
    width: dims.width,
    height: dims.height,
    sessionId: "05a193fe-792b-4641-be6e-4cc1ab8c1784",
    projectId: "projet-3f424433-6d23-4ac7-8b78-56d34be295d7",
    mode: "Séquences · 53",
    bundleId: "13ce89bc961a52a14aedb2e7e0a74716b228d40c99e8ca01f7637c0e2b6a9073",
  };
} catch (error) {
  if (error?.code !== "ENOENT") throw error;
}
const metadata = {
  date: "2026-10-24",
  viewport: { width: 1280, height: 820 },
  baselineExecutableSha256: "3F2CF4C4D1B9A29DB47F0EF10D5D6BBEB28FFF4BD78CA4A99C269885B725728D",
  implementedBundle: {
    id: "13ce89bc961a52a14aedb2e7e0a74716b228d40c99e8ca01f7637c0e2b6a9073",
    executableSha256: "b0f8d1a202e38a359e699dd3d613c108b3146a947c6add8a6280172713e9d8b1",
    diagnostics: true,
  },
  projectId: "projet-3f424433-6d23-4ac7-8b78-56d34be295d7",
  draftId: "94D1C057-99FA-46FE-BF50-E5D052FBC705",
  currentCaptureSha256: captureHashes,
  proposals: results,
  implementationScreenshot,
  limitations: [
    "Les captures dockées montrent le framebuffer egui; la surface CEF enfant n’y apparaît pas.",
    "La capture séquences représente l’état sélectionné Notification · YouTube avec dock visible.",
    "La capture post-build qualifie le mode Séquences; le mode Templates n’a pas de capture de l’implémentation finale.",
    "Les images sont des propositions composites statiques; elles ne prouvent aucun comportement.",
  ],
};
await writeFile(path.join(here, "capture-metadata.json"), `${JSON.stringify(metadata, null, 2)}\n`, "utf8");
process.stdout.write(`${JSON.stringify({ proposals: results.map((item) => item.output), captureHashes }, null, 2)}\n`);
