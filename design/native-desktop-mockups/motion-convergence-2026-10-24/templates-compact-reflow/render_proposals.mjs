import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(here, "baseline");
const proposals = path.join(here, "proposal");
const sources = {
  top: path.join(baseline, "templates-docked-top-bundle-13ce.png"),
  settings: path.join(baseline, "templates-docked-settings-bundle-13ce.png"),
};

const colors = {
  page: "#f5f7ef",
  text: "#4b5856",
  heading: "#596a69",
  weak: "#77837f",
  border: "#cbd5ce",
  button: "#e6e9e5",
  selected: "#e5eed8",
  selectedBorder: "#b8cba1",
  selectedText: "#617c32",
  warning: "#a66718",
  error: "#c84242",
  white: "#ffffff",
};

const esc = (value) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const text = (x, y, value, size = 12, fill = colors.text, weight = 400) =>
  `<text x="${x}" y="${y}" fill="${fill}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}">${esc(value)}</text>`;
const rect = (x, y, w, h, fill, stroke = colors.border, rx = 3) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${fill}" stroke="${stroke}"/>`;
const input = (x, y, w, value = "", placeholder = false) =>
  `${rect(x, y, w, 25, colors.white)}${text(x + 7, y + 17, value, 11.5, placeholder ? "#9aa6a1" : colors.text)}`;
const button = (x, y, w, label, active = false, disabled = false) =>
  `${rect(x, y, w, 27, disabled ? "#eff0ed" : active ? colors.selected : colors.button, active ? colors.selectedBorder : colors.border)}${text(x + w / 2, y + 18, label, 10.8, disabled ? "#aab0ac" : active ? colors.selectedText : colors.text, 400).replace("<text", `<text text-anchor="middle"`)}`;
const collectionOption = (x, y, w, label, active = false) =>
  `${active ? rect(x, y, w, 27, colors.selected, colors.selectedBorder) : ""}${text(x + (active ? w / 2 : 0), y + 18, label, 10.8, active ? colors.selectedText : colors.text).replace("<text", active ? `<text text-anchor="middle"` : "<text")}`;
const combo = (x, y, w, label) =>
  `${rect(x, y, w, 27, colors.button)}${text(x + 8, y + 18, label, 11, colors.text)}<path d="M ${x + w - 17} ${y + 11} l 8 0 l -4 5 z" fill="#34413d"/>`;
const svg = (content) => Buffer.from(`<svg width="1280" height="820" xmlns="http://www.w3.org/2000/svg">${content}</svg>`);

function topProposal() {
  const p = [];
  p.push(`<rect x="76" y="169" width="420" height="651" fill="${colors.page}"/>`);
  p.push(`<rect x="494" y="169" width="2" height="651" fill="#d0d9d3"/>`);

  p.push(text(84, 191, "Qualité de rendu", 12));
  p.push(combo(190, 175, 150, "Aperçu · 540p"));

  p.push(text(84, 224, "Rechercher", 12));
  p.push(input(160, 207, 328, "nom, catégorie, usage, tags…", true));
  p.push(combo(84, 239, 404, "Toutes les catégories"));

  p.push(button(84, 274, 221, "Importer plusieurs images…"));
  p.push(button(311, 274, 177, "Vidéo de fond…"));
  p.push(button(84, 307, 404, "Audio / narration…"));

  p.push(collectionOption(84, 344, 221, "Templates Motion classiques · 121", true));
  p.push(collectionOption(84, 377, 177, "Chaînes multi-outils · 2"));
  p.push(collectionOption(277, 377, 100, "Tout · 123"));
  p.push(combo(84, 413, 404, "Récit chronologique · images manuelles"));

  p.push(text(84, 465, "Le template de départ pour raconter une histoire image par image", 11.5));
  p.push(text(84, 482, "avec une progression claire.", 11.5));
  p.push(text(84, 507, "Mouvement chapter-cascade · profil axe haut-droite", 9.5, colors.weak));
  p.push(text(84, 522, "respiration lente · énergie 84 % · transition chapter-fade", 9.5, colors.weak));
  p.push(text(84, 537, "effet story-contrast · disposition timeline", 9.5, colors.weak));

  p.push(rect(84, 546, 404, 266, colors.white, colors.border, 7));
  p.push(text(98, 568, "Automatisation · Storyboard piloté · direct", 12, colors.text, 600));
  p.push(text(98, 589, "Cadence, slots et mouvement calculés automatiquement", 10.2));
  p.push(text(98, 603, "à partir de la durée.", 10.2));
  p.push(text(98, 623, "Déclencheur : Changement de slot · série prête", 9.2, colors.weak));
  p.push(text(98, 636, "· 3 action(s) manuelle(s) estimée(s)", 9.2, colors.weak));
  p.push(text(98, 656, "Entrées", 10.5, colors.heading, 600));
  p.push(text(98, 672, "• Images du storyboard", 10.5));
  p.push(text(98, 692, "Sorties automatiques", 10.5, colors.heading, 600));
  p.push(text(98, 708, "• Preview", 10.5));
  p.push(text(98, 723, "• Manifeste", 10.5));
  p.push(text(98, 738, "• MP4 prêt pour CapCut", 10.5));
  p.push(text(98, 758, "Paramètres", 10.5, colors.heading, 600));
  p.push(text(98, 774, "• Durée", 10.5));
  p.push(text(98, 789, "• Cadence", 10.5));
  p.push(text(98, 804, "• Accent", 10.5));

  p.push(`<rect x="491" y="170" width="3" height="649" fill="#e3e7e2"/><rect x="491" y="248" width="3" height="258" rx="2" fill="#aab5ae"/>`);
  return svg(p.join(""));
}

function settingsAndStoryboardProposal() {
  const p = [];
  p.push(`<rect x="76" y="78" width="420" height="742" fill="${colors.page}"/>`);
  p.push(`<rect x="494" y="78" width="2" height="742" fill="#d0d9d3"/>`);
  p.push(rect(84, 88, 404, 421, colors.page, colors.border, 5));
  p.push(text(93, 111, "Réglages de production", 18, colors.heading, 400));

  p.push(text(92, 134, "Titre", 11, colors.weak));
  p.push(input(92, 141, 388, "Récit chronologique · images manuelles"));

  p.push(text(92, 184, "Durée · secondes", 11, colors.text));
  p.push(text(455, 184, "30", 11, colors.text, 600));
  p.push(`<rect x="92" y="193" width="370" height="5" rx="2.5" fill="#e3e8e4"/><rect x="92" y="193" width="53" height="5" rx="2.5" fill="#93a77a"/><circle cx="145" cy="195.5" r="7" fill="#ffffff" stroke="#7a8c65"/>`);

  p.push(combo(92, 211, 105, "9:16"));
  p.push(combo(205, 211, 275, "Storyboard · 2 images/s"));
  p.push(combo(92, 245, 388, "Série d’images"));

  p.push(`<rect x="93" y="283" width="13" height="13" rx="2" fill="#ffffff" stroke="#8d9b94"/><path d="M 96 289 l 3 3 l 5 -6" fill="none" stroke="#596a69" stroke-width="1.5"/>`);
  p.push(text(112, 294, "Afficher le sous-titre", 11));
  p.push(text(92, 319, "Sous-titre", 11, colors.weak));
  p.push(input(92, 325, 388));

  p.push(text(92, 367, "Accent", 11, colors.weak));
  p.push(input(133, 350, 115, "#ff426d"));
  p.push(text(261, 367, "Fond", 11, colors.weak));
  p.push(input(296, 350, 100, "#101828"));

  p.push(text(92, 399, "Texte d’automatisation", 11, colors.weak));
  p.push(input(92, 406, 388));
  p.push(text(92, 452, "Repère", 11, colors.weak));
  p.push(input(142, 439, 338));
  p.push(text(92, 484, "Variante", 11, colors.weak));
  p.push(`<rect x="150" y="474" width="265" height="5" rx="2.5" fill="#e3e8e4"/><rect x="150" y="474" width="132" height="5" rx="2.5" fill="#93a77a"/><circle cx="282" cy="476.5" r="7" fill="#ffffff" stroke="#7a8c65"/>`);
  p.push(text(423, 484, "1", 11, colors.text, 600));

  p.push(text(92, 536, "Storyboard · 60 emplacement(s)", 18, colors.heading, 400));
  p.push(text(92, 558, "60 images requises pour 30 s, à 2 images par seconde.", 10, colors.weak));

  const slot = (top, number, role) => {
    const group = [];
    group.push(`<line x1="92" y1="${top}" x2="480" y2="${top}" stroke="#d8dfd9"/>`);
    group.push(text(92, top + 21, `${number} · ${role}`, 11.5, colors.text, 600));
    group.push(text(276, top + 21, "image manquante", 10, colors.warning));
    group.push(button(92, top + 31, 134, "Choisir image"));
    group.push(button(233, top + 31, 30, "↑"));
    group.push(button(269, top + 31, 30, "↓"));
    group.push(combo(305, top + 31, 175, "cover"));
    group.push(input(92, top + 65, 388, "Légende de cette image", true));
    return group.join("");
  };
  p.push(slot(571, "001", "départ"));
  p.push(slot(667, "002", "étape 1"));
  p.push(`<rect x="491" y="79" width="3" height="740" fill="#e3e7e2"/><rect x="491" y="355" width="3" height="245" rx="2" fill="#aab5ae"/>`);
  return svg(p.join(""));
}

function providedImagesStressProposal() {
  const p = [];
  p.push(`<rect x="76" y="78" width="420" height="742" fill="${colors.page}"/>`);
  p.push(`<rect x="494" y="78" width="2" height="742" fill="#d0d9d3"/>`);
  p.push(text(92, 102, "Storyboard · 2 emplacement(s)", 17, colors.heading));
  p.push(text(92, 122, "Les images fournies sont réparties sur la durée.", 10.5, colors.weak));
  p.push(button(92, 133, 388, "Ajouter un emplacement image"));

  const slotHeader = (top, number, role, mediaLines, missing = false) => {
    const group = [];
    group.push(`<line x1="92" y1="${top}" x2="480" y2="${top}" stroke="#d8dfd9"/>`);
    group.push(text(92, top + 19, `${number} · ${role}`, 11, colors.text, 600));
    if (missing) {
      group.push(text(252, top + 19, "image manquante", 10, colors.warning));
    } else {
      mediaLines.forEach((line, index) => group.push(text(92, top + 36 + index * 14, line, 9.5, colors.weak)));
    }
    const actionY = top + (missing ? 26 : 62);
    group.push(button(92, actionY, 105, "Choisir image"));
    if (!missing) group.push(button(203, actionY, 126, "Enregistrer copie…"));
    group.push(button(missing ? 203 : 335, actionY, 30, "↑"));
    group.push(button(missing ? 239 : 371, actionY, 30, "↓"));
    const secondRowY = actionY + 31;
    group.push(button(92, secondRowY, 76, "Retirer"));
    group.push(combo(175, secondRowY, 305, "cover"));
    group.push(input(92, secondRowY + 33, 388, "Légende de cette image", true));
    return group.join("");
  };
  p.push(slotHeader(171, "001", "départ", [
    "motion-une-minute_chapitre-01-ouverture_en-lumiere",
    "du-matin_version-finale.png",
  ]));
  p.push(slotHeader(329, "002", "étape 1", [], true));

  p.push(rect(84, 455, 404, 132, colors.white, colors.border, 7));
  p.push(text(98, 478, "Précontrôle local · prêt", 12, colors.text, 600));
  p.push(text(98, 499, "1 image(s) fournie(s) · durée répartie · 30 s · 30 fps", 10.3));
  p.push(text(98, 519, "Le sous-titre est activé mais aucun texte n’est renseigné.", 9.5, colors.warning));
  p.push(text(98, 535, "1 emplacement(s) image vide(s) seront remplacés par", 9.5, colors.warning));
  p.push(text(98, 549, "le traitement du template.", 9.5, colors.warning));
  p.push(button(84, 598, 404, "Créer la demande v1 et précontrôler HyperFrames"));
  p.push(button(84, 633, 151, "Copier le manifeste"));
  p.push(button(241, 633, 247, "Enregistrer le manifeste dans les résultats"));
  p.push(button(84, 666, 404, "Copier la recette d’automatisation"));
  p.push(button(84, 699, 404, "Enregistrer la recette dans les résultats"));
  p.push(button(84, 732, 180, "Historique Motion >"));

  p.push(`<rect x="520" y="183" width="690" height="118" rx="8" fill="#fff8e9" stroke="#d5ad62"/>`);
  p.push(text(540, 211, "MAQUETTE SYNTHÉTIQUE · ÉTAT CONDITIONNEL", 13, "#795413", 600));
  p.push(text(540, 237, "Le nom de fichier représente une fixture longue pour vérifier le reflow;", 11, colors.text));
  p.push(text(540, 256, "le projet Une minute pour commencer et son brouillon n’ont pas été modifiés.", 11, colors.text));
  p.push(text(540, 276, "Le résumé « durée répartie » corrige la cible fixe de 60 incompatible avec ce mode.", 10, colors.weak));
  p.push(text(540, 291, "Les avertissements et commandes affichés restent ceux du code actuel.", 10, colors.weak));
  p.push(`<rect x="491" y="79" width="3" height="740" fill="#e3e7e2"/><rect x="491" y="285" width="3" height="325" rx="2" fill="#aab5ae"/>`);
  return svg(p.join(""));
}

async function render(name, sourcePath, overlaySvg) {
  const source = await readFile(sourcePath);
  const metadata = await sharp(source).metadata();
  if (metadata.width !== 1280 || metadata.height !== 820) throw new Error(`${name}: capture inattendue ${metadata.width}×${metadata.height}`);
  const outputPath = path.join(proposals, name);
  await sharp(source).composite([{ input: overlaySvg, left: 0, top: 0 }]).png().toFile(outputPath);
  const output = await readFile(outputPath);
  return {
    source: path.relative(here, sourcePath).replaceAll("\\", "/"),
    sourceSha256: createHash("sha256").update(source).digest("hex"),
    output: path.relative(here, outputPath).replaceAll("\\", "/"),
    outputSha256: createHash("sha256").update(output).digest("hex"),
    width: metadata.width,
    height: metadata.height,
  };
}

const images = [
  await render("templates-compact-top-proposal.png", sources.top, topProposal()),
  await render("templates-compact-editor-proposal.png", sources.settings, settingsAndStoryboardProposal()),
  await render("templates-compact-provided-images-stress-proposal.png", sources.settings, providedImagesStressProposal()),
];
await writeFile(path.join(here, "capture-metadata.json"), `${JSON.stringify({ date: "2026-10-24", viewport: { width: 1280, height: 820 }, logicalViewportPoints: { width: 1280, height: 820 }, pixelsPerPoint: 1, compactMotionPaneWidthPoints: 420, breakpoint: "available_width < 760 pt", bundleId: "13ce89bc961a52a14aedb2e7e0a74716b228d40c99e8ca01f7637c0e2b6a9073", executableSha256: "b0f8d1a202e38a359e699dd3d613c108b3146a947c6add8a6280172713e9d8b1", projectId: "projet-3f424433-6d23-4ac7-8b78-56d34be295d7", draftId: "94D1C057-99FA-46FE-BF50-E5D052FBC705", mode: "Templates vidéo · 123", selectedTemplate: "Récit chronologique · images manuelles", draftState: "30 s · 9:16 · Storyboard à 2 images/s · Série d’images · sous-titre actif et vide · 60 emplacements, 0 image reçue", baselineImages: images.map(({ source, sourceSha256, width, height }) => ({ source, sha256: sourceSha256, width, height })), proposalImages: images.map(({ output, outputSha256, width, height }) => ({ output, sha256: outputSha256, width, height })), limitations: ["Les captures source sont des snapshots natifs egui; le panneau CEF à droite est conservé mais ses pixels ne sont pas une preuve du rendu web.", "Les propositions sont des composites statiques à partir des captures live et ne prouvent ni les clics, ni le focus, ni le reflow réel.", "Aucun élément de brouillon ou média n’a été modifié."] }, null, 2)}\n`, "utf8");
process.stdout.write(`${JSON.stringify(images, null, 2)}\n`);
