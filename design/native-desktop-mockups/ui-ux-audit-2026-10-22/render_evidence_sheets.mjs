import sharp from "sharp";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const outDir = dirname(fileURLToPath(import.meta.url));
const root = resolve(outDir, "../../..");
const diagnostic = resolve(
  root,
  "design/native-desktop-mockups/refonte-2026-10-08/observations/build-current",
);
const readable = resolve(root, "native/track-content-desktop/gui-diagnostics-20261002-readable");

const moduleEvidence = [
  ["Capture vidéo source", "Capture diagnostique · proposition v5.3 seulement", resolve(diagnostic, "module-captures-current-v52.png")],
  ["Texte dynamique", "Capture diagnostique · proposition v5.4 seulement", resolve(diagnostic, "module-dynamic-text-current-v53.png")],
  ["Paroles et transcription", "Capture diagnostique · proposition v5.5 seulement", resolve(diagnostic, "module-speech-current-v54.png")],
  ["Pipeline audio Audacity", "Capture diagnostique · proposition v5.6 seulement", resolve(diagnostic, "module-audio-current-v56.png")],
  ["Transitions CapCut", "Capture diagnostique · proposition v5.7 seulement", resolve(diagnostic, "module-capcut-current-v57.png")],
  ["Quiz vidéo", "Capture diagnostique vide · proposition v5.8 seulement", resolve(diagnostic, "module-quiz-video-current-v58-empty.png")],
  ["Animation des captures CapCut", "Capture diagnostique vide · proposition v5.9 seulement", resolve(diagnostic, "module-frame-animation-current-v59-empty.png")],
  ["Convertir les légendes CapCut", "Capture diagnostique vide · proposition v5.10 seulement", resolve(diagnostic, "module-reuse-current-v510-empty.png")],
  ["Assembler Vidéo A + Vidéo B", "Capture diagnostique vide · proposition v5.11 seulement", resolve(diagnostic, "module-comparison-current-v511-empty.png")],
  ["Motion", "Capture diagnostique vide · proposition v5.12 seulement", resolve(diagnostic, "module-motion-current-v512-empty.png")],
  ["Motion · bibliothèque de modèles", "Capture diagnostique · proposition v5.13 seulement", resolve(diagnostic, "module-motion-templates-current-v513-empty.png")],
  ["HyperFrames · module de production", "Capture diagnostique · refonte appliquée non établie", resolve(diagnostic, "module-hyperframes-current-fixture.png")],
  ["Variations visuelles", "Capture diagnostique vide · proposition v5.15 seulement", resolve(diagnostic, "module-visual-variation-current-v515-empty.png")],
  ["Classification des médias", "Capture diagnostique vide · proposition v5.16 seulement", resolve(diagnostic, "module-media-current-v516-empty.png")],
  ["Dossiers et prompts", "Capture diagnostique vide · proposition v5.17 seulement", resolve(diagnostic, "module-dossiers-current-v517-projectless-clean.png")],
];

const primaryEvidence = [
  ["Projets", "Capture diagnostique du 08/10 · la proposition v5.19 n’est pas implémentée", resolve(diagnostic, "projects-current-v519-active.png")],
  ["Importer les projets", "Capture diagnostique du 02/10 · proposition v5.19 non implémentée", resolve(readable, "import.png")],
  ["Ressource Stickman · test mouvement", "Capture diagnostique du 02/10 · aucune refonte de page retrouvée", resolve(readable, "stickman-mocap.png")],
  ["Ressource Stickman · modèle de scène", "Capture diagnostique du 02/10 · aucune refonte de page retrouvée", resolve(readable, "stickman-template.png")],
];

const partialEvidence = [
  ["Compilation rapide", "Réorganisation partielle · après rapport reste à reprendre", resolve(diagnostic, "module-compilation-current-v525-active-final.png")],
  ["Sites et médias", "Favoris et navigation revus par touches · pas de refonte complète", resolve(root, "design/native-desktop-mockups/sites-favorites-management-2026-10-20/post-build-synthetic-routed/sites-favorites-1919x1018.png")],
  ["Studio de montage", "En-tête et composition Texte/Audio revus · refonte globale non établie", resolve(root, "design/native-desktop-mockups/studio-panel-dock-2026-10-13/post-build-1920x1080/editing-studio.png")],
  ["HyperFrames Studio", "Studio intégré et commandes natives revus · contenu web non refondu", resolve(root, "design/native-desktop-mockups/hyperframes-studio-controls-2026-10-22/references/post-build-before-ascii-fix-1280x820.png")],
];

const width = 1600;
const margin = 24;
const gap = 18;
const cardWidth = Math.floor((width - 2 * margin - 2 * gap) / 3);
const cardHeight = 358;
const headerHeight = 108;
const imageWidth = cardWidth - 20;
const imageHeight = 274;

function svgText(x, y, value, size, fill, weight = 400) {
  const escaped = value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
  return `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}">${escaped}</text>`;
}

async function renderSheet(filename, title, subtitle, items) {
  const rows = Math.ceil(items.length / 3);
  const height = headerHeight + rows * cardHeight + (rows - 1) * gap + margin;
  const shapes = [`<rect width="100%" height="100%" fill="#eef2ec"/>`];
  shapes.push(svgText(margin, 40, title, 23, "#263c38", 650));
  shapes.push(svgText(margin, 70, subtitle, 13, "#526762"));
  const cardInputs = [];

  for (let i = 0; i < items.length; i++) {
    const [label, note, path] = items[i];
    const col = i % 3;
    const row = Math.floor(i / 3);
    const x = margin + col * (cardWidth + gap);
    const y = headerHeight + row * (cardHeight + gap);
    const imageX = x + 10;
    const imageY = y + 70;
    shapes.push(`<rect x="${x}" y="${y}" width="${cardWidth}" height="${cardHeight}" rx="9" fill="#fff" stroke="#c9d5cd"/>`);
    shapes.push(svgText(x + 12, y + 25, label, 15, "#2f4540", 650));
    shapes.push(svgText(x + 12, y + 48, note, 11.5, "#647671"));
    const image = await sharp(path)
      .resize(imageWidth, imageHeight, { fit: "contain", background: "#f8f9f7" })
      .png()
      .toBuffer();
    cardInputs.push({ input: image, left: imageX, top: imageY });
  }

  const svg = Buffer.from(`<svg width="${width}" height="${height}" xmlns="http://www.w3.org/2000/svg">${shapes.join("")}</svg>`);
  await sharp({
    create: { width, height, channels: 3, background: "#eef2ec" },
  })
    .composite([{ input: svg }, ...cardInputs])
    .png()
    .toFile(resolve(outDir, filename));
}

await renderSheet(
  "modules-no-redesign-1-2026-10-22.png",
  "ÉCRANS SANS REFONTE APPLIQUÉE · MODULES 1/2",
  "Captures diagnostiques du 08/10/2026 · état avant la proposition · chaque proposition de page est restée non implémentée.",
  moduleEvidence.slice(0, 7),
);
await renderSheet(
  "modules-no-redesign-2-2026-10-22.png",
  "ÉCRANS SANS REFONTE APPLIQUÉE · MODULES 2/2",
  "Captures diagnostiques du 08/10/2026 · HyperFrames module est distinct de l’écran HyperFrames Studio.",
  moduleEvidence.slice(7),
);
await renderSheet(
  "primary-screens-no-redesign-2026-10-22.png",
  "ÉCRANS PRINCIPAUX SANS REFONTE APPLIQUÉE",
  "Projets : fixture diagnostique du 08/10 · autres vues : diagnostic du 02/10 · preuves historiques, pas captures d’un build du 22/10.",
  primaryEvidence,
);
await renderSheet(
  "partially-redesigned-screens-2026-10-22.png",
  "ÉCRANS AVEC REPRISES CIBLÉES, MAIS REFONTE INCOMPLÈTE",
  "Captures post-build archivées · elles attestent les touches réalisées et les limites de périmètre listées dans le rapport.",
  partialEvidence,
);

console.log(`Rendered evidence sheets into ${outDir}`);
