import sharp from "sharp";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const dir = path.dirname(fileURLToPath(import.meta.url));
const W = 1280;
const H = 820;
const BODY_Y = 78;
const C = {
  bg: "#f7f8f4",
  card: "#ffffff",
  line: "#d2dcd6",
  text: "#435256",
  muted: "#738083",
  faint: "#a0aaab",
  accent: "#c9f467",
  stage: "#1b1b1b",
  screen: "#080c0e",
  blue: "#078bc7",
  track: "#0d2937",
};

const esc = (value) => String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
const rect = (x, y, w, h, fill, stroke = "none", r = 0, sw = 1) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}"/>`;
const line = (x1, y1, x2, y2, color = C.line, sw = 1) => `<path d="M${x1} ${y1}H${x2}" stroke="${color}" stroke-width="${sw}"/>`;
const text = (x, y, value, size = 12, fill = C.text, weight = 400, anchor = "start", family = "Segoe UI, Arial, sans-serif") => `<text x="${x}" y="${y}" font-family="${family}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}">${esc(value)}</text>`;
const card = (x, y, w, h, label, title = "") => `${rect(x, y, w, h, C.card, C.line, 10)}${label ? text(x + 16, y + 19, label.toUpperCase(), 8, C.muted, 600) : ""}${title ? text(x + 16, y + 43, title, 15, C.text, 600) : ""}`;
const field = (x, y, w, label, value, size = 11) => `${text(x, y, label, 9, C.muted, 500)}${rect(x, y + 7, w, 29, "#fff", C.line, 4)}${text(x + 9, y + 26, value, size, C.text, 400)}`;
const button = (x, y, w, h, label, disabled = false, size = 9) => `${rect(x, y, w, h, disabled ? "#f0f2ef" : "#f4f6f3", disabled ? "#e2e7e3" : C.line, 5)}${text(x + w / 2, y + h / 2 + 3, label, size, disabled ? "#9ca6a5" : C.text, 500, "middle")}`;
const multiButton = (x, y, w, h, lines, size = 7) => `${rect(x, y, w, h, "#f4f6f3", C.line, 5)}${lines.map((value, i) => text(x + w / 2, y + h / 2 + (i - (lines.length - 1) / 2) * (size + 1) + 3, value, size, C.text, 500, "middle")).join("")}`;
const wrap = (x, y, lines, size = 9, fill = C.muted, leading = 13, weight = 400) => lines.map((value, i) => text(x, y + i * leading, value, size, fill, weight)).join("");

function wideBody() {
  const p = [];
  p.push(rect(0, 0, 1205, 742, C.bg));
  p.push(text(15, 27, "Texte dynamique", 23, C.text, 600));
  p.push(text(15, 48, "Cues synchronisés, vérification de la zone sûre, sous-titres SRT et manifeste JSON.", 10, C.muted));
  p.push(rect(635, 6, 556, 72, C.card, C.line, 8));
  p.push(text(649, 24, "CONTEXTE DU PROJET", 8, C.muted, 600));
  p.push(text(649, 40, "Une minute pour commencer · révision 1 · source d1", 10, C.text, 500));
  p.push(text(649, 55, "projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7", 8, C.muted, 400, "start", "Consolas, monospace"));
  p.push(text(649, 69, "draftId CapCut : 94D1C057-99FA-46BF-B50E-E5D052FBC705", 8, C.muted, 400, "start", "Consolas, monospace"));
  p.push(button(1062, 13, 116, 26, "Changer le projet actif…", false, 7));

  const y = 88, h = 588;
  p.push(card(10, y, 320, h, "Édition", "Réglages du titre et du texte"));
  p.push(text(26, 148, "Qualité du MP4", 9, C.muted, 500));
  p.push(rect(26, 157, 288, 30, "#fff", C.line, 4));
  p.push(text(37, 176, "Aperçu · 540 × 960", 10));
  p.push(text(308, 176, "▾", 11, C.muted, 600, "end"));
  p.push(text(27, 202, "30 fps · 9:16", 9, C.muted));
  p.push(text(26, 231, "Template", 9, C.muted, 500));
  p.push(rect(26, 240, 170, 30, "#fff", C.line, 4));
  p.push(text(36, 259, "Sous-titre propre", 10));
  p.push(text(307, 259, "▾", 11, C.muted, 600, "end"));
  p.push(text(26, 284, "Lecture stable, contraste élevé et mouvement discret.", 8, C.muted));
  p.push(field(26, 311, 288, "Titre du résultat", "Sous-titre propre"));
  p.push(text(26, 370, "Texte à animer (maximum 5 000 caractères; jusqu’à 400 cues)", 8, C.muted, 500));
  p.push(rect(26, 380, 288, 91, "#fff", C.line, 4));
  p.push(text(36, 400, "Voici une idée claire à retenir", 10));
  p.push(text(303, 485, "31 / 5 000 caractères", 8, C.muted, 400, "end"));
  p.push(text(26, 514, "Durée (secondes)", 9, C.muted, 500));
  p.push(rect(26, 523, 288, 6, "#e2e7e3", "none", 3));
  p.push(rect(26, 523, 43, 6, C.accent, "none", 3));
  p.push(rect(62, 519, 14, 14, C.accent, "#91ba39", 7));
  p.push(text(314, 535, "30 s", 10, C.text, 600, "end"));
  p.push(rect(26, 553, 13, 13, C.accent, "#91ba39", 2));
  p.push(text(47, 564, "Afficher la barre de progression", 9));
  p.push(line(26, 584, 314));
  p.push(text(26, 606, "Couleur accent", 9, C.muted, 500));
  p.push(rect(117, 592, 22, 22, C.accent, C.line, 3));
  p.push(text(147, 607, "#c9f467", 9, C.text, 500, "start", "Consolas, monospace"));
  p.push(text(26, 634, "Zone sûre : lower", 9, C.text));
  p.push(text(314, 634, "Maximum 2 ligne(s)", 9, C.muted, 400, "end"));

  p.push(card(342, y, 414, h, "Scène", "Aperçu natif · 9:16"));
  p.push(rect(355, 138, 388, 1, C.line));
  p.push(rect(436, 153, 226, 402, C.screen, "#414649", 18, 1));
  p.push(text(549, 320, "Sous-titre propre", 12, C.accent, 600, "middle"));
  p.push(text(549, 357, "Voici", 13, "#ffffff", 500, "middle"));
  p.push(rect(476, 392, 146, 15, C.track, "none", 8));
  p.push(rect(476, 392, 51, 15, C.blue, "none", 8));
  p.push(text(549, 403, "Aperçu de progression", 8, "#cfefff", 500, "middle"));
  p.push(text(549, 579, "Aperçu statique des réglages; le MP4 apparaît", 9, C.muted, 400, "middle"));
  p.push(text(549, 593, "après le rendu confirmé.", 9, C.muted, 400, "middle"));
  p.push(line(356, 620, 742));
  p.push(text(356, 645, "Sous-titre propre · CapCut éditable", 9, C.text, 500));
  p.push(text(742, 645, "30 fps", 9, C.muted, 400, "end"));

  p.push(card(768, y, 427, h, "Contrôle et sorties", "Précontrôle prêt"));
  p.push(rect(1111, 100, 66, 22, "#edf7d8", "none", 11));
  p.push(text(1144, 115, "PRÊT", 8, "#527b18", 700, "middle"));
  p.push(text(786, 157, "6 mot(s)", 10, C.text, 600));
  p.push(text(920, 157, "environ 1 ligne", 10, C.text, 500));
  p.push(text(1178, 157, "30 seconde(s)", 10, C.text, 500, "end"));
  p.push(text(786, 180, "Le domaine garde la limite de durée et la distribution des mots du module web.", 8, C.muted));
  p.push(line(786, 197, 1177));
  p.push(text(786, 222, "Cues synchronisés · 6 mot(s)", 10, C.text, 600));
  p.push(text(1174, 222, "›", 16, C.muted, 400, "end"));
  p.push(line(786, 237, 1177));
  p.push(text(786, 260, "Exports", 8, C.muted, 600));
  p.push(text(786, 282, "Sous-titres et manifeste", 14, C.text, 600));
  p.push(button(786, 294, 177, 30, "Copier le SRT"));
  p.push(button(972, 294, 205, 30, "Copier le manifeste JSON"));
  p.push(button(786, 332, 391, 31, "Enregistrer SRT + manifeste dans les résultats", false, 8));
  p.push(button(786, 371, 391, 38, "Créer la demande et préparer le précontrôle du MP4", false, 8));
  p.push(line(786, 426, 1177));
  p.push(text(786, 451, "Rendu MP4", 14, C.text, 600));
  p.push(wrap(786, 474, ["La demande de rendu sera créée depuis le draft courant", "et son projectId natif."], 8, C.muted, 12));
  p.push(wrap(786, 518, ["Le rendu final demande une confirmation Desktop et le bail", "partagé heavy-render. Les seuils de disque et de ressources", "sont des estimations; aucun pic matériel n’est encore mesuré."], 8, C.muted, 12));
  p.push(text(786, 584, "Les états de demande, précontrôle moteur, confirmation et rendu", 8, C.faint));
  p.push(text(786, 597, "s’affichent dans cette zone quand ils existent.", 8, C.faint));
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1205" height="742" viewBox="0 0 1205 742">${p.join("")}</svg>`;
}

function narrowBody() {
  const p = [];
  p.push(rect(0, 0, 421, 742, C.bg));
  p.push(text(9, 23, "Texte dynamique", 20, C.text, 600));
  p.push(text(9, 41, "Cues, zone sûre, SRT et manifeste JSON.", 9, C.muted));
  p.push(rect(8, 51, 397, 68, C.card, C.line, 8));
  p.push(text(18, 67, "CONTEXTE DU PROJET", 7, C.muted, 600));
  p.push(text(18, 83, "Une minute pour commencer · révision 1 · source d1", 9, C.text, 500));
  p.push(text(18, 97, "projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7", 7, C.muted, 400, "start", "Consolas, monospace"));
  p.push(text(18, 111, "draftId CapCut : 94D1C057-99FA-46BF-B50E-E5D052FBC705", 6.5, C.muted, 400, "start", "Consolas, monospace"));
  p.push(button(268, 57, 126, 24, "Changer le projet actif…", false, 7));

  p.push(card(8, 126, 226, 326, "Édition", "Réglages"));
  p.push(text(18, 182, "Qualité du MP4", 8, C.muted, 500));
  p.push(rect(18, 189, 206, 25, "#fff", C.line, 4));
  p.push(text(26, 206, "Aperçu · 540 × 960", 9));
  p.push(text(18, 228, "Template", 8, C.muted, 500));
  p.push(rect(18, 235, 206, 25, "#fff", C.line, 4));
  p.push(text(26, 252, "Sous-titre propre", 9));
  p.push(wrap(18, 273, ["Lecture stable, contraste élevé", "et mouvement discret."], 7, C.muted, 10));
  p.push(text(18, 301, "Titre du résultat", 8, C.muted, 500));
  p.push(rect(18, 308, 206, 25, "#fff", C.line, 4));
  p.push(text(26, 325, "Sous-titre propre", 9));
  p.push(wrap(18, 348, ["Texte à animer (maximum 5 000", "caractères; jusqu’à 400 cues)"], 6.5, C.muted, 9));
  p.push(rect(18, 367, 206, 53, "#fff", C.line, 4));
  p.push(wrap(25, 384, ["Voici une idée claire", "à retenir"], 8, C.text, 12));
  p.push(text(216, 438, "31 / 5 000 caractères", 6.5, C.muted, 400, "end"));

  p.push(card(242, 126, 163, 326, "Scène", "Aperçu natif"));
  p.push(text(323, 183, "9:16 · 30 fps", 8, C.muted, 400, "middle"));
  p.push(rect(266, 195, 116, 207, C.screen, "#414649", 13));
  p.push(text(324, 280, "Sous-titre", 8, C.accent, 600, "middle"));
  p.push(text(324, 300, "propre", 8, C.accent, 600, "middle"));
  p.push(text(324, 323, "Voici", 9, "#fff", 500, "middle"));
  p.push(rect(280, 342, 88, 12, C.track, "none", 6));
  p.push(rect(280, 342, 31, 12, C.blue, "none", 6));
  p.push(text(324, 351, "Aperçu progression", 6, "#e8f8ff", 400, "middle"));
  p.push(text(323, 414, "Aperçu statique des réglages;", 7, C.muted, 400, "middle"));
  p.push(text(323, 423, "le MP4 apparaît après le rendu", 7, C.muted, 400, "middle"));
  p.push(text(323, 432, "confirmé.", 7, C.muted, 400, "middle"));

  p.push(card(8, 460, 397, 91, "Rythme et apparence", ""));
  p.push(text(18, 489, "Durée (secondes)", 8, C.muted, 500));
  p.push(text(112, 489, "30", 9, C.text, 600));
  p.push(rect(18, 497, 133, 4, "#e2e7e3", "none", 2));
  p.push(rect(18, 497, 24, 4, C.accent, "none", 2));
  p.push(rect(18, 512, 11, 11, C.accent, "#91ba39", 2));
  p.push(text(35, 521, "Afficher la barre de progression", 7, C.text));
  p.push(rect(252, 489, 17, 17, C.accent, C.line, 3));
  p.push(text(278, 502, "#c9f467 · lower", 8, C.text));
  p.push(text(252, 522, "Maximum 2 ligne(s)", 7, C.muted));

  p.push(card(8, 559, 397, 176, "Contrôle et sorties", "Précontrôle prêt"));
  p.push(text(20, 617, "6 mot(s) · environ 1 ligne · 30 seconde(s)", 8, C.text, 500));
  p.push(text(20, 635, "Cues synchronisés · 6 mot(s)  ›", 8, C.text, 600));
  p.push(line(20, 645, 393));
  p.push(button(20, 653, 173, 25, "Copier le SRT", false, 8));
  p.push(button(201, 653, 192, 25, "Copier le manifeste JSON", false, 8));
  p.push(multiButton(20, 684, 173, 31, ["Enregistrer SRT + manifeste", "dans les résultats"], 8));
  p.push(multiButton(201, 684, 192, 31, ["Créer la demande et préparer", "le précontrôle du MP4"], 8));
  p.push(text(20, 724, "Rendu MP4", 7, C.muted, 600));
  p.push(rect(411, 126, 3, 608, "#e4e9e5", "none", 2));
  p.push(rect(411, 126, 3, 236, "#9ba8a3", "none", 2));
  return `<svg xmlns="http://www.w3.org/2000/svg" width="421" height="742" viewBox="0 0 421 742">${p.join("")}</svg>`;
}

async function makeAfter(baseName, svg, outName, left, width) {
  const base = await readFile(path.join(dir, baseName));
  await sharp(base)
    .composite([{ input: Buffer.from(svg), left, top: BODY_Y }])
    .png()
    .toFile(path.join(dir, outName));
}

await makeAfter("baseline-live-panel-hidden.png", wideBody(), "after-panel-hidden.png", 75, 1205);
await makeAfter("baseline-live-panel-open.png", narrowBody(), "after-panel-open.png", 75, 421);

const cells = [
  ["baseline-live-panel-hidden.png", "AVANT · capture live · panneau masqué"],
  ["after-panel-hidden.png", "APRÈS · maquette proposée · panneau masqué"],
  ["baseline-live-panel-open.png", "AVANT · capture live · panneau ouvert"],
  ["after-panel-open.png", "APRÈS · maquette proposée · panneau ouvert"],
];
const boardW = 2576, cellW = 1264, cellH = 810, headH = 42, gutter = 16, pad = 8;
const boardH = 2 * (cellH + headH) + gutter + 24;
const parts = [];
parts.push({ input: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${boardW}" height="${boardH}"><rect width="100%" height="100%" fill="#e8ece8"/></svg>`), left: 0, top: 0 });
for (let i = 0; i < cells.length; i++) {
  const row = Math.floor(i / 2), col = i % 2;
  const x = 8 + col * (cellW + gutter);
  const y = 8 + row * (cellH + headH + gutter);
  const label = cells[i][1];
  parts.push({ input: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${cellW}" height="${headH}"><rect width="100%" height="100%" rx="6" fill="#fff"/><text x="16" y="27" font-family="Segoe UI,Arial" font-size="16" font-weight="600" fill="#435256">${esc(label)}</text></svg>`), left: x, top: y });
  parts.push({ input: await sharp(path.join(dir, cells[i][0])).resize(cellW, cellH, { fit: "fill" }).png().toBuffer(), left: x, top: y + headH + pad });
}
await sharp({ create: { width: boardW, height: boardH, channels: 4, background: "#e8ece8" } })
  .composite(parts)
  .png()
  .toFile(path.join(dir, "before-after-four-states.png"));

console.log(JSON.stringify({ output: dir, files: ["after-panel-hidden.png", "after-panel-open.png", "before-after-four-states.png"] }));
