import sharp from "sharp";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.join(here, "proposal");
const C = {
  shell: "#202020", bar: "#f4f5ef", canvas: "#0d1517", panel: "#141f21",
  alt: "#192426", line: "#344547", text: "#e1ebe8", muted: "#9eb1ad",
  accent: "#42c9a2", selected: "#1b4b40", clip: "#1f6c53", wave: "#57b4a7",
  amber: "#d9ae5b", violet: "#a78bd4", red: "#d7826f",
};
const esc = (s) => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const rect = (x, y, w, h, fill = C.panel, stroke = "none", r = 5) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}"${stroke === "none" ? "" : ` stroke="${stroke}" stroke-width="1"`}/>`;
const line = (x1, y1, x2, y2, color = C.line, width = 1) =>
  `<path d="M${x1} ${y1}L${x2} ${y2}" stroke="${color}" stroke-width="${width}"/>`;
const text = (x, y, s, size = 13, color = C.text, weight = 400, anchor = "start") =>
  `<text x="${x}" y="${y}" text-anchor="${anchor}" font-family="Segoe UI,Arial,sans-serif" font-size="${size}" font-weight="${weight}" fill="${color}">${esc(s)}</text>`;
const badge = (x, y, label, color = C.accent) => rect(x, y, Math.max(42, label.length * 6.5 + 16), 22, "#202b2c", color, 11) + text(x + 9, y + 15, label, 10, color, 600);
const button = (x, y, w, label, active = false, primary = false, h = 30) =>
  rect(x, y, w, h, primary || active ? C.selected : "#202a2c", primary || active ? C.accent : "#3a4b4d", 5)
  + text(x + w / 2, y + h / 2 + 4, label, 11, C.text, active || primary ? 600 : 400, "middle");
const panel = (x, y, w, h, title) => rect(x, y, w, h, C.panel, C.line, 8)
  + text(x + 14, y + 24, title, 10, C.accent, 600);

function shell(w, h, compact = false) {
  let s = rect(0, 0, w, h, C.canvas);
  s += rect(0, 0, w, 38, C.shell) + text(18, 25, "e", 15, "#d9e5e1", 600)
    + text(51, 25, "Fichier     Modifier     Affichage     Aide", 12, "#c5cecb");
  s += rect(0, 38, w, 40, C.bar) + rect(14, 43, 210, 29, "#e8ede4", "#c5d0c4", 4)
    + text(24, 62, compact ? "Espace : Studio" : "Espace : Studio de montage", 12, "#3c5148", 600)
    + rect(248, 44, compact ? 214 : 270, 28, "#e6e9e1", "#ccd1ca", 4)
    + text(260, 62, compact ? "Projet actif" : "Expérience avec une bouteille Mirinda", 12, "#47564f")
    + text(compact ? 480 : 535, 63, "+", 18, "#41514a", 600)
    + rect(compact ? 520 : 575, 42, compact ? 183 : 210, 32, "#e7efe5", "#729f73", 5)
    + text(compact ? 534 : 594, 63, "▶  Studio de montage", 11, "#455c4d", 600)
    + text(compact ? 714 : 811, 63, "⌂", 16, "#495950")
    + text(compact ? 743 : 844, 63, compact ? "Agents" : "Accueil agents", 12, "#4b5a53");
  if (!compact) s += text(1013, 63, "Navigateur", 12, "#4b5a53");
  s += rect(0, 78, w, 70, C.canvas) + text(22, 105, "Studio de montage", 19, C.text, 500)
    + text(22, 128, "Comprendre le texte · chorégraphier · écouter", 11, C.muted)
    + button(w - 400, 93, 132, "Importer des médias") + button(w - 258, 93, 92, "Bibliothèque")
    + button(w - 158, 93, 142, "Exporter la timeline") + line(8, 149, w - 8, C.line);
  s += text(22, 175, "Enregistré", 10, C.muted);
  const tabs = compact
    ? [["Montage", 80], ["Frame", 63], ["Lecteur", 78], ["Timeline", 82], ["Texte & audio", 125]]
    : [["Montage vidéo", 166], ["Frame sélectionnée", 184], ["Lecteur vidéo", 156], ["Timeline", 112], ["Texte & audio", 166]];
  let x = 8, y = 190;
  for (const [label, width] of tabs) {
    if (!compact && x + width > w - 8) { x = 8; y += 39; }
    s += button(x, y, width, label, label === "Texte & audio", false, 32);
    x += width + 7;
  }
  return { svg: s, nextY: y + 45 };
}

function wide() {
  const w = 1920, h = 1032;
  const base = shell(w, h);
  let s = base.svg;
  const y = base.nextY + 4;
  s += text(18, y + 3, "ATELIER TEXTE & AUDIO", 13, C.text, 600)
    + text(213, y + 3, "· même composition · curseur partagé", 11, C.muted)
    + badge(w - 185, y - 14, "EXEMPLE SYNTHÉTIQUE", C.amber);
  const top = y + 17, workH = 473;
  const leftX = 8, leftW = 352, previewX = 372, previewW = 982, inspectorX = 1366, inspectorW = 546;
  s += panel(leftX, top, leftW, workH, "SCRIPT · 3 PASSAGES")
    + text(leftX + 15, top + 50, "Récit Mirinda — texte de démonstration", 13, C.text, 600)
    + text(leftX + 15, top + 70, "Source liée à la voix · 00:00–00:20", 10, C.muted)
    + line(leftX + 13, top + 82, leftX + leftW - 13);
  const passages = [
    ["00:02.10–00:04.80", "Tout semblait normal.", "Revu", C.accent],
    ["00:05.00–00:08.20", "Puis le signal a changé.", "À revoir", C.amber],
    ["00:08.30–00:11.40", "La bouteille garde son secret.", "À préparer", C.muted],
  ];
  let py = top + 101;
  for (let i = 0; i < passages.length; i++) {
    const [time, phrase, status, color] = passages[i];
    const selected = i === 1;
    s += rect(leftX + 10, py, leftW - 20, 86, selected ? "#1b3532" : C.alt, selected ? C.accent : C.line, 6)
      + text(leftX + 23, py + 21, time, 10, C.muted, 500)
      + text(leftX + 23, py + 45, phrase, 13, C.text, 500)
      + badge(leftX + 22, py + 54, status, color);
    py += 95;
  }
  s += panel(previewX, top, previewW, workH, "APERÇU · 576 × 1024 · IMAGE 00:06.13")
    + button(previewX + previewW - 146, top + 9, 128, "Image précédente")
    + rect(previewX + 272, top + 43, 432, 383, "#070b0d", "#263436", 3)
    + text(previewX + previewW / 2, top + 70, "PLAN · DÉTAIL BOUTEILLE", 9, C.muted, 500, "middle")
    + rect(previewX + 327, top + 132, 322, 225, "#152426", "#2b4140", 12)
    + text(previewX + previewW / 2, top + 213, "LE SIGNAL", 31, "#f3f4e9", 700, "middle")
    + rect(previewX + 456, top + 233, 66, 2, C.accent)
    + text(previewX + previewW / 2, top + 275, "a changé.", 26, "#f3f4e9", 600, "middle")
    + text(previewX + previewW / 2, top + 395, "Cadre stable · entrée groupée · accent sur « changé »", 10, C.muted, 400, "middle")
    + button(previewX + 14, top + 437, 70, "▶  Lire", false, true, 26)
    + button(previewX + 92, top + 437, 90, "Boucle passage")
    + text(previewX + previewW - 18, top + 455, "00:06.13 / 00:20.00", 10, C.muted, 400, "end");
  s += panel(inspectorX, top, inspectorW, workH, "INSPECTEUR · PASSAGE 02")
    + button(inspectorX + 12, top + 35, 107, "Compréhension", false, false, 28)
    + button(inspectorX + 125, top + 35, 153, "Texte & mouvement", true, false, 28)
    + button(inspectorX + 284, top + 35, 65, "Son", false, false, 28)
    + button(inspectorX + 355, top + 35, 78, "Revue", false, false, 28)
    + text(inspectorX + 16, top + 91, "TEXTE GRAPHIQUE", 9, C.accent, 600)
    + text(inspectorX + 16, top + 119, "Puis le signal a changé.", 14, C.text, 600)
    + text(inspectorX + 16, top + 143, "Groupes liés à la phrase source · 3,2 s", 10, C.muted)
    + line(inspectorX + 14, top + 157, inspectorX + inspectorW - 14)
    + text(inspectorX + 16, top + 181, "INTENTION", 9, C.muted, 600)
    + rect(inspectorX + 14, top + 191, inspectorW - 28, 46, C.alt, C.line, 5)
    + text(inspectorX + 25, top + 211, "Faire sentir la rupture sans précipiter la lecture.", 11, C.text)
    + text(inspectorX + 16, top + 262, "RECETTE AJUSTABLE", 9, C.muted, 600)
    + button(inspectorX + 14, top + 273, 168, "Apparition par groupes", true, false, 28)
    + text(inspectorX + 16, top + 326, "Entrée  240 ms     Écart  110 ms", 11, C.text)
    + text(inspectorX + 16, top + 349, "Maintien lisible  1,3 s", 11, C.text)
    + text(inspectorX + 16, top + 382, "POSITION", 9, C.muted, 600)
    + button(inspectorX + 14, top + 392, 110, "Zone centrale")
    + button(inspectorX + 132, top + 392, 132, "Cadre attaché", true)
    + text(inspectorX + 16, top + 442, "Revue : À revoir · 1 remarque ouverte", 10, C.amber, 500);
  const ty = top + workH + 8, th = h - ty - 8;
  s += rect(8, ty, w - 16, th, "#171d1f", "#344547", 7)
    + text(20, ty + 20, "PARTITION TEMPORELLE", 10, C.accent, 600)
    + text(w - 20, ty + 20, "Composition partagée · 30 i/s · 00:20", 10, C.muted, 400, "end");
  const gx = 240, gw = w - gx - 26, ruler = ty + 28, rowY = ty + 48, rh = 37;
  for (let sec = 0; sec <= 20; sec += 2) {
    const x = gx + gw * sec / 20;
    s += line(x, ruler, x, ty + th - 8, "#334144", 1) + text(x + 3, ruler + 10, `00:${String(sec).padStart(2, "0")}`, 9, C.muted);
  }
  const rows = [
    ["VOIX", "#223c3a", "« Puis le signal a changé »"],
    ["SOUS-TITRES", "#26383a", "Puis le signal a changé."],
    ["TEXTE / MOTS", "#1f392f", "Puis   /   le signal   /   a changé"],
    ["MUSIQUE", "#312a40", "Musique · atténuation sous la voix"],
    ["EFFETS", "#3d3326", "Accent sonore · ancré sur « changé »"],
  ];
  rows.forEach(([label, fill, caption], i) => {
    const yrow = rowY + i * rh;
    s += rect(10, yrow, w - 20, rh, i % 2 ? "#1a2021" : "#1e2526", "#2c3839", 0)
      + text(22, yrow + 20, label, 9, C.muted, 600);
    const from = gx + gw * [0.25, 0.248, 0.29, 0.34, 0.39][i];
    const ww = gw * [0.16, 0.18, 0.19, 0.17, 0.16][i];
    s += rect(from, yrow + 5, ww, rh - 10, fill, i === 4 ? C.amber : i === 3 ? C.violet : C.accent, 4)
      + text(from + 8, yrow + 22, caption, 9, C.text);
  });
  const playX = gx + gw * 6.13 / 20;
  s += `<path d="M${playX} ${ruler}V${ty + th - 7}" stroke="#ffffff" stroke-width="1.5"/><path d="M${playX - 5} ${ruler}h10l-5 7z" fill="#fff"/>`;
  return svgDocument(w, h, s);
}

function compact() {
  const w = 980, h = 680;
  const base = shell(w, h, true);
  let s = base.svg;
  const y = 233;
  s += text(14, y, "ATELIER TEXTE & AUDIO", 12, C.text, 600) + badge(w - 169, y - 17, "EXEMPLE SYNTHÉTIQUE", C.amber)
    + button(14, y + 10, 77, "Script", false) + button(98, y + 10, 104, "Inspecteur", true);
  const top = y + 49, previewW = 600, inspectorX = 626, inspectorW = 340, workH = 235;
  s += panel(10, top, previewW, workH, "APERÇU · 00:06.13")
    + rect(190, top + 39, 205, 169, "#070b0d", "#263436", 3)
    + rect(212, top + 66, 160, 117, "#152426", "#2b4140", 9)
    + text(292, top + 113, "LE SIGNAL", 16, "#f3f4e9", 700, "middle")
    + text(292, top + 143, "a changé.", 14, "#f3f4e9", 600, "middle")
    + text(20, top + 222, "Image 00:06.13  ·  Passage 02 / 03", 9, C.muted)
    + panel(inspectorX, top, inspectorW, workH, "PASSAGE 02 · INSPECTEUR")
    + button(inspectorX + 8, top + 32, 76, "Comprendre")
    + button(inspectorX + 89, top + 32, 105, "Texte & mouvement", true)
    + button(inspectorX + 200, top + 32, 48, "Son")
    + button(inspectorX + 254, top + 32, 68, "Revue")
    + text(inspectorX + 12, top + 84, "Puis le signal a changé.", 12, C.text, 600)
    + text(inspectorX + 12, top + 109, "Apparition par groupes · 110 ms", 10, C.muted)
    + button(inspectorX + 10, top + 128, 142, "Cadre attaché", true)
    + text(inspectorX + 12, top + 176, "État de revue : À revoir", 10, C.amber)
    + text(18, top + workH + 23, "SCRIPT MASQUÉ", 9, C.muted, 600)
    + text(18, top + workH + 42, "Ouvre Script pour retrouver les 3 passages et leurs intentions.", 10, C.muted);
  const ty = top + workH + 53, th = h - ty - 8;
  s += rect(8, ty, w - 16, th, "#171d1f", "#344547", 7)
    + text(18, ty + 18, "PARTITION", 9, C.accent, 600)
    + text(w - 18, ty + 18, "00:06 / 00:20", 9, C.muted, 400, "end");
  const gx = 128, gw = w - gx - 22, topR = ty + 25;
  for (let sec = 0; sec <= 20; sec += 5) {
    const x = gx + gw * sec / 20;
    s += line(x, topR, x, ty + th - 8, "#334144", 1) + text(x + 2, topR + 10, `00:${String(sec).padStart(2, "0")}`, 8, C.muted);
  }
  ["VOIX", "MOTS", "SON"].forEach((label, i) => {
    const yy = topR + 17 + i * 27;
    const from = gx + gw * 0.24;
    s += rect(10, yy, w - 20, 25, i % 2 ? "#1a2021" : "#1e2526", "#2c3839", 0)
      + text(18, yy + 16, label, 8, C.muted, 600)
      + rect(from, yy + 4, gw * 0.35, 17, i === 2 ? "#312a40" : "#1f392f", i === 2 ? C.violet : C.accent, 4)
      + text(from + 6, yy + 16, ["« Puis le signal a changé »", "Puis  /  le signal  /  a changé", "Accent synchronisé · atténuation musique"][i], 8, C.text);
  });
  return svgDocument(w, h, s);
}

function empty() {
  const w = 1280, h = 820;
  const base = shell(w, h);
  let s = base.svg;
  const y = base.nextY + 14;
  s += text(18, y, "ATELIER TEXTE & AUDIO", 13, C.text, 600)
    + panel(8, y + 18, w - 16, h - y - 26, "AUCUNE COMPOSITION OUVERTE")
    + text(w / 2, y + 158, "Prépare le récit avant de le mettre en mouvement", 22, C.text, 600, "middle")
    + text(w / 2, y + 192, "Ouvre une composition pour relier le script, les textes, la voix et les effets sonores.", 13, C.muted, 400, "middle")
    + text(w / 2, y + 219, "Les changements sont enregistrés dans le projet actif et restent accessibles à l’agent.", 12, C.muted, 400, "middle")
    + button(w / 2 - 212, y + 267, 205, "＋ Nouvelle composition vide", true, true, 38)
    + button(w / 2 + 8, y + 267, 174, "＋ Importer une vidéo…", false, false, 38)
    + text(w / 2, y + 340, "Après ouverture : choisis un passage, écris son intention, puis compose et vérifie le résultat.", 11, C.muted, 400, "middle")
    + badge(w / 2 - 91, y + 383, "AUCUN TEXTE INVENTÉ", C.accent);
  return svgDocument(w, h, s);
}

function svgDocument(width, height, body) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>`;
}

await sharp(Buffer.from(wide())).png().toFile(path.join(out, "wide-1920x1032.png"));
await sharp(Buffer.from(compact())).png().toFile(path.join(out, "compact-980x680.png"));
await sharp(Buffer.from(empty())).png().toFile(path.join(out, "empty-1280x820.png"));
console.log("Rendered three deterministic Text & Audio mockups.");
