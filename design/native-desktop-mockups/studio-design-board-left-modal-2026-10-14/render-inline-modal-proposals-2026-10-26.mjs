import path from "node:path";
import sharp from "sharp";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const frameBaseline = path.join(here, "baseline-frame-selected-live-2026-10-26.png");
const boardBaseline = path.join(here, "baseline-board-modal-user-2026-10-26.png");
const frameCrop = await sharp(frameBaseline)
  .extract({ left: 334, top: 368, width: 725, height: 408 })
  .png()
  .toBuffer();

const cardBounds = [
  { left: 44, top: 555, width: 177, height: 208 },
  { left: 228, top: 555, width: 177, height: 208 },
  { left: 413, top: 555, width: 177, height: 208 },
  { left: 44, top: 771, width: 177, height: 199 },
  { left: 228, top: 771, width: 177, height: 199 },
  { left: 413, top: 771, width: 177, height: 199 },
];
const boardCards = await Promise.all(
  cardBounds.map((bounds) => sharp(boardBaseline).extract(bounds).png().toBuffer()),
);
const boardThumbnails = await Promise.all(
  [54, 239, 424, 54, 239, 424].map((left, index) =>
    sharp(boardBaseline)
      .extract({ left, top: index < 3 ? 565 : 781, width: 157, height: 86 })
      .png()
      .toBuffer(),
  ),
);

const C = {
  panel: "#141f21",
  panelAlt: "#192426",
  edge: "#344547",
  text: "#e1ebe8",
  muted: "#9eb1ad",
  accent: "#10a080",
  selected: "#1b4b40",
  shell: "#1b1b1b",
  lightShell: "#eef0ea",
  canvas: "#0d1517",
};

const esc = (value) => String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const rect = (x, y, w, h, fill, stroke = "none", radius = 0, opacity = 1) =>
  "<rect x=\"" + x + "\" y=\"" + y + "\" width=\"" + w + "\" height=\"" + h + "\" rx=\"" + radius + "\" fill=\"" + fill + "\" fill-opacity=\"" + opacity + "\"" + (stroke === "none" ? "" : " stroke=\"" + stroke + "\"") + "/>";
const line = (x1, y1, x2, y2, stroke = C.edge, width = 1) =>
  "<path d=\"M" + x1 + " " + y1 + "H" + x2 + "V" + y2 + "\" fill=\"none\" stroke=\"" + stroke + "\" stroke-width=\"" + width + "\"/>";
const txt = (x, y, value, size = 13, fill = C.text, weight = 400, anchor = "start") =>
  "<text x=\"" + x + "\" y=\"" + y + "\" font-family=\"Segoe UI, sans-serif\" font-size=\"" + size + "\" font-weight=\"" + weight + "\" fill=\"" + fill + "\" text-anchor=\"" + anchor + "\">" + esc(value) + "</text>";
const button = (x, y, w, label, active = false, small = false) => {
  const h = small ? 27 : 32;
  return rect(x, y, w, h, active ? C.selected : "#202a2c", active ? C.accent : "#3a4b4d", 5) +
    txt(x + w / 2, y + (small ? 18 : 21), label, small ? 11 : 12, C.text, active ? 600 : 400, "middle");
};
const image = (data, x, y, w, h, preserve = "xMidYMid meet") =>
  "<image href=\"data:image/png;base64," + data.toString("base64") + "\" x=\"" + x + "\" y=\"" + y + "\" width=\"" + w + "\" height=\"" + h + "\" preserveAspectRatio=\"" + preserve + "\"/>";
const svgStart = (width, height) => "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"" + width + "\" height=\"" + height + "\" viewBox=\"0 0 " + width + " " + height + "\">";

async function saveOver(basePath, outputName, width, height, overlay) {
  const svg = Buffer.from(svgStart(width, height) + overlay + "</svg>");
  await sharp(basePath)
    .composite([{ input: svg }])
    .png()
    .toFile(path.join(here, outputName));
}

function desktopInline() {
  let s = "";
  s += rect(8, 246, 1376, 721, C.panel, C.edge, 10);
  s += txt(25, 278, "FRAME DE CONCEPTION", 10, C.muted, 600);
  s += txt(1068, 278, "1672 × 941 · v1", 10, C.muted, 400);
  s += button(1275, 263, 91, "⟳ Actualiser", false, true);
  s += txt(25, 321, "APERÇU", 10, C.muted, 600);
  s += line(59, 306, 59, 324, "#526062", 1);
  s += txt(69, 321, "La fournée interrompue — 24 secondes · scène 1 · v1", 12, C.muted);
  s += txt(1185, 321, "94 %", 12, C.muted);
  s += button(1221, 306, 75, "Ajuster", false, true);
  s += button(1301, 306, 32, "□", false, true);
  s += button(1338, 306, 28, "−", false, true);

  s += rect(25, 343, 800, 459, "#11191b", C.edge, 7);
  s += image(frameCrop, 62, 368, 725, 408);

  s += rect(837, 343, 530, 459, C.panelAlt, C.edge, 8);
  s += txt(855, 371, "Frames de conception", 15, C.text, 600);
  s += button(1241, 355, 110, "⛶ Agrandir", true, true);
  s += txt(855, 394, "Planche validée · révision 13", 11, C.accent, 600);
  s += line(855, 406, 1349, 406, C.edge, 1);
  s += txt(855, 426, "SCÈNE 01", 9, C.accent, 600);
  s += txt(917, 426, "La fournée interrompue · 24 secondes", 11, C.text, 500);
  s += txt(1348, 426, "12 / 12", 10, C.accent, 500, "end");
  s += txt(855, 442, "Rangs 7–12", 9, C.muted);

  const inlineX = [855, 1021, 1187, 855, 1021, 1187];
  const inlineY = [447, 447, 447, 628, 628, 628];
  for (let i = 0; i < boardCards.length; i += 1) {
    const h = i < 3 ? 174 : 165;
    s += image(boardCards[i], inlineX[i], inlineY[i], 153, h);
  }
  s += rect(1358, 447, 3, 347, "#263638", "none", 2);
  s += rect(1358, 548, 3, 120, C.accent, "none", 2);

  s += rect(24, 812, 1344, 145, C.panel, "none", 0);
  s += txt(25, 823, "INTENTION", 9, C.accent, 600);
  s += txt(25, 845, "Beat 01 — Situer le lieu, le travail et le point de vue fictif. Texte proposé : « POV : tu aides à la boulangerie. (repère : Pompéi · 79 apr. J.-C.) »", 12, C.muted);
  s += txt(25, 869, "CHOIX VISUELS", 9, C.accent, 600);
  s += txt(25, 891, "La meule, le four et l’apprentie sont réunis dans un plan d’ensemble; le repère temporel reste prudent.", 12, C.muted);
  s += txt(25, 915, "MOUVEMENT & RACCORD", 9, C.accent, 600);
  s += txt(25, 937, "00:00–00:02 : rapprochement lent de 2 % vers la meule; le carton se stabilise tôt et reste immobile.", 12, C.muted);
  return s;
}

function modalContents(x, y, w, compact) {
  let s = "";
  const right = x + w;
  s += rect(x, y, w, compact ? 544 : 770, C.panel, C.accent, 10);
  s += txt(x + 16, y + 30, "Frames de conception", 19, C.text, 500);
  s += button(right - 86, y + 12, 70, "Fermer", false, true);
  s += line(x + 15, y + 46, right - 15, y + 46, C.edge, 1);
  s += txt(x + 15, y + 75, "Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi", 13, C.text, 500);
  s += txt(x + 15, y + 96, "PLANCHE · RÉVISION 13", 9, C.muted, 500);

  const firstRowY = y + (compact ? 122 : 118);
  s += txt(x + 15, firstRowY + 17, "Planche validée · révision 13", 12, C.accent, 600);
  s += button(x + 207, firstRowY, 143, "Actualiser la planche", false, true);
  s += txt(x + 365, firstRowY + 17, "12 frames distinctes par scène", 11, C.accent, 500);
  if (compact) {
    s += txt(right - 253, firstRowY + 47, "Cartes par ligne", 10, C.muted);
    s += button(right - 162, firstRowY + 30, 34, "1", false, true);
    s += button(right - 122, firstRowY + 30, 34, "6", true, true);
    s += button(right - 82, firstRowY + 30, 34, "12", false, true);
  } else {
    s += txt(right - 333, firstRowY + 17, "Cartes par ligne", 10, C.muted);
    s += button(right - 224, firstRowY, 36, "1", false, true);
    s += button(right - 182, firstRowY, 36, "6", true, true);
    s += button(right - 140, firstRowY, 40, "12", false, true);
  }

  const statusY = y + (compact ? 181 : 153);
  s += txt(x + 15, statusY, "✓ Validée pour cette révision", 11, C.accent, 500);
  const nextY = y + (compact ? 194 : 170);
  const nextH = compact ? 61 : 72;
  s += rect(x + 15, nextY, w - 30, nextH, "#152f2b", C.accent, 8);
  s += txt(x + 28, nextY + 17, "ÉTAPE SUIVANTE", 8, C.accent, 600);
  s += txt(x + 28, nextY + 37, "La planche r13 est validée.", 12, C.text, 500);
  s += txt(x + 28, nextY + 53, "Dans Agents, demande la préparation de l’animation. Le rendu ne démarre pas automatiquement.", 10, C.muted);
  s += button(right - 207, nextY + 16, 178, "Ouvrir la conversation Agents", false, true);

  const sceneY = nextY + nextH + (compact ? 23 : 28);
  s += txt(x + 15, sceneY, "SCÈNE 01", 9, C.accent, 600);
  s += txt(x + 76, sceneY, "La fournée interrompue — 24 secondes", 13, C.text, 500);
  s += txt(right - 20, sceneY, "12 / 12 frames", 10, C.accent, 500, "end");
  s += txt(x + 15, sceneY + 18, "Rangs 7–12 · v1 · Ouvert", 9, C.muted);

  const cardsTop = sceneY + 27;
  const margin = 16;
  const gap = compact ? 8 : 12;
  const available = w - margin * 2 - gap * 5 - 14;
  const cardW = available / 6;
  const cardH = cardW * (208 / 177);
  for (let i = 0; i < boardCards.length; i += 1) {
    s += image(boardCards[i], x + margin + i * (cardW + gap), cardsTop, cardW, cardH);
  }
  const scrollHeight = compact ? Math.max(190, y + 544 - cardsTop - 14) : Math.max(330, y + 770 - cardsTop - 18);
  const thumbHeight = Math.min(compact ? 58 : 116, scrollHeight * 0.42);
  const thumbTop = cardsTop + (scrollHeight - thumbHeight) * 0.55;
  s += rect(right - 10, cardsTop, 3, scrollHeight, "#263638", "none", 2);
  s += rect(right - 10, thumbTop, 3, thumbHeight, C.accent, "none", 2);
  return s;
}

function compactShell() {
  const width = 1280;
  const height = 800;
  let s = rect(0, 0, width, height, C.canvas);
  s += rect(0, 0, width, 38, C.shell);
  s += txt(10, 24, "e", 14, C.text, 600);
  s += txt(51, 24, "Fichier     Modifier     Affichage     Aide", 12, "#c5cecb");
  s += rect(0, 38, width, 40, C.lightShell);
  s += button(14, 43, 204, "Espace : Studio de montage", false, true);
  s += button(248, 43, 377, "Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi", false, true);
  s += button(642, 43, 34, "+", false, true);
  s += button(690, 42, 190, "▶  Studio de montage", true, true);
  s += txt(901, 64, "Accueil agents     Navigateur", 12, "#4b5a53");

  s += rect(0, 78, width, 72, C.canvas);
  s += txt(22, 105, "Studio de montage", 19, C.text, 500);
  s += txt(22, 127, "Espace de travail · aucun rendu sélectionné", 12, C.muted);
  s += button(892, 94, 139, "Importer des médias", false, true);
  s += button(1039, 94, 101, "Bibliothèque", false, true);
  s += button(1148, 94, 124, "Exporter la timeline", false, true);
  s += line(8, 149, 1272, 149, "#2d3a3c", 1);

  s += button(32, 194, 142, "Montage vidéo", false, true);
  s += button(182, 194, 178, "Frame sélectionnée", true, true);
  s += button(368, 194, 138, "Lecteur vidéo", false, true);
  s += button(514, 194, 105, "Timeline", false, true);
  s += line(8, 238, 1272, 238, "#2d3a3c", 1);

  s += rect(8, 246, 736, 534, C.panel, C.edge, 9);
  s += rect(764, 246, 508, 434, C.panelAlt, C.edge, 9);
  s += txt(779, 278, "Commentaires", 17, C.text, 500);
  s += txt(1032, 278, "FACULTATIF", 8, C.accent, 600);
  s += txt(1247, 278, "0", 11, C.accent, 500, "end");
  s += button(778, 303, 77, "Corriger", true, true);
  s += txt(865, 323, "Refaire      Remarque", 11, C.muted);
  s += txt(779, 358, "Aucune remarque sur cette version.", 11, C.muted);
  s += rect(778, 378, 476, 48, "#142f2b", "#2d6758", 6);
  s += txt(788, 398, "Aucun retour n’est nécessaire pour continuer.", 10, C.text);
  s += line(778, 442, 1257, 442, C.edge, 1);
  s += txt(779, 462, "NOUVELLE REMARQUE · VERSION CIBLÉE", 8, C.muted, 600);
  s += txt(779, 482, "v1 · La fournée interrompue — 24 secondes · scène 1", 8, C.muted);
  s += button(778, 495, 51, "Texte", true, true);
  s += txt(838, 513, "Point     Zone", 10, C.muted);
  s += rect(778, 526, 476, 58, "#0a0c0d", "none", 2);
  s += txt(787, 545, "Décris précisément ce qui fonctionne ou ce qui doit changer…", 9, "#686868");
  s += txt(779, 604, "Brouillon sauvegardé sur cet ordinateur", 8, C.muted);
  s += button(778, 627, 476, "Ouvrir la conversation Agents", false, true);

  s += txt(25, 278, "FRAME DE CONCEPTION", 9, C.muted, 600);
  s += txt(548, 278, "1672 × 941 · v1", 9, C.muted);
  s += button(631, 263, 97, "⟳ Actualiser", false, true);
  s += txt(25, 321, "APERÇU", 9, C.muted, 600);
  s += line(59, 306, 59, 324, "#526062", 1);
  s += txt(69, 321, "La fournée interrompue · scène 1 · v1", 10, C.muted);
  s += rect(25, 343, 411, 270, "#11191b", C.edge, 7);
  s += image(frameCrop, 37, 355, 387, 246);
  s += rect(448, 343, 280, 270, C.panelAlt, C.edge, 7);
  s += txt(460, 369, "Frames de conception", 11, C.text, 600);
  s += button(615, 353, 101, "⛶ Agrandir", true, true);
  s += txt(460, 391, "Planche validée · révision 13", 8, C.accent, 600);
  s += line(460, 402, 716, 402, C.edge, 1);
  s += txt(460, 421, "SCÈNE 01 · La fournée interrompue", 8, C.text, 500);
  s += txt(716, 421, "12 / 12", 8, C.accent, 500, "end");
  s += image(boardThumbnails[0], 460, 430, 256, 140);
  s += txt(460, 590, "7 · v1", 10, C.text, 600);
  s += txt(716, 590, "Ouvert", 9, C.accent, 500, "end");
  s += txt(460, 606, "La fournée interrompue — 24 secondes", 8, C.muted);
  s += rect(718, 430, 2, 177, "#263638", "none", 1);
  s += rect(718, 466, 2, 62, C.accent, "none", 1);

  s += rect(24, 623, 704, 146, C.panel, "none", 0);
  s += txt(25, 635, "INTENTION", 8, C.accent, 600);
  s += txt(25, 654, "Beat 01 — Situer le lieu, le travail et le point de vue fictif.", 10, C.muted);
  s += txt(25, 675, "CHOIX VISUELS", 8, C.accent, 600);
  s += txt(25, 694, "La meule, le four et l’apprentie sont réunis dans un plan d’ensemble.", 10, C.muted);
  s += txt(25, 715, "MOUVEMENT & RACCORD", 8, C.accent, 600);
  s += txt(25, 734, "00:00–00:02 : rapprochement lent de 2 % vers la meule.", 10, C.muted);
  return s;
}

async function renderCompact(outputName, modal = false) {
  let overlay = compactShell();
  if (modal) {
    overlay += rect(8, 78, 1264, 702, "#000000", "none", 0, 0.64);
    overlay += modalContents(16, 246, 1248, true);
  }
  const svg = Buffer.from(svgStart(1280, 800) + overlay + "</svg>");
  await sharp({ create: { width: 1280, height: 800, channels: 4, background: C.canvas } })
    .composite([{ input: svg }])
    .png()
    .toFile(path.join(here, outputName));
}

await saveOver(frameBaseline, "proposal-inline-board-2026-10-26.png", 1920, 1032, desktopInline());

let wideModal = rect(8, 78, 1904, 954, "#000000", "none", 0, 0.64);
wideModal += modalContents(16, 246, 1888, false);
await saveOver(frameBaseline, "proposal-expanded-board-2026-10-26.png", 1920, 1032, wideModal);

await renderCompact("proposal-inline-board-compact-2026-10-26.png");
await renderCompact("proposal-expanded-board-compact-2026-10-26.png", true);

console.log("Rendered four Frame sélectionnée proposals from the supplied screenshots and the verified live capture.");
