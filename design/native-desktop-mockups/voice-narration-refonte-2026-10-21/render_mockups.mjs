import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import sharp from "sharp";

const outDir = dirname(fileURLToPath(import.meta.url));
const W = 1920;
const H = 1080;
const font = "Segoe UI, Arial, sans-serif";

const esc = (value) => String(value)
  .replaceAll("&", "&amp;")
  .replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;")
  .replaceAll('"', "&quot;");

function rect(x, y, w, h, fill, radius = 0, stroke = "none", sw = 1, extra = "") {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}" ${extra}/>`;
}

function line(x1, y1, x2, y2, stroke, sw = 1, extra = "") {
  return `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${stroke}" stroke-width="${sw}" ${extra}/>`;
}

function text(x, y, value, { size = 13, fill = "#172126", weight = 400, anchor = "start", extra = "" } = {}) {
  return `<text x="${x}" y="${y}" font-family="${font}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}" ${extra}>${esc(value)}</text>`;
}

function textLines(x, y, values, options = {}) {
  const step = options.step ?? (options.size ?? 13) * 1.35;
  return values.map((value, index) => text(x, y + index * step, value, options)).join("");
}

function button(x, y, w, h, label, kind = "secondary", icon = "") {
  const styles = {
    primary: ["#4E7437", "#4E7437", "#FFFFFF", 600],
    secondary: ["#FBFCF8", "#C8D0CA", "#263238", 500],
    dark: ["#243334", "#546466", "#F5F7F1", 500],
    disabled: ["#E9ECE8", "#D7DDD8", "#A0AAA6", 450],
    selected: ["#E2EFCF", "#B4C69E", "#3B5B2E", 600],
  };
  const [fill, stroke, color, weight] = styles[kind];
  const prefix = icon ? `${text(x + 15, y + h / 2 + 4, icon, { size: 13, fill: color, weight: 600 })}` : "";
  const labelX = icon ? x + 32 : x + w / 2;
  return rect(x, y, w, h, fill, 7, stroke, 1) + prefix + text(labelX, y + h / 2 + 4, label, { size: 12.5, fill: color, weight, anchor: icon ? "start" : "middle" });
}

function checkbox(x, y, label, checked = false) {
  const box = rect(x, y, 15, 15, checked ? "#4E7437" : "#FBFCF8", 3, checked ? "#4E7437" : "#A8B2AC", 1);
  const mark = checked ? `<path d="M${x + 3.2} ${y + 7.8}l3.1 3.1 5.7-6.5" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>` : "";
  return box + mark + text(x + 23, y + 12, label, { size: 12.5, fill: "#273438" });
}

function field(x, y, w, label, value, kind = "select") {
  const h = 34;
  let result = text(x, y - 7, label, { size: 11.5, fill: "#67777A" });
  result += rect(x, y, w, h, "#FFFFFF", 6, "#D2DAD4", 1);
  result += text(x + 12, y + 22, value, { size: 13, fill: "#1B292E", weight: 500 });
  if (kind === "select") {
    result += `<path d="M${x + w - 19} ${y + 14}l7 7 7-7" fill="none" stroke="#718080" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>`;
  } else {
    result += `<path d="M${x + w - 18} ${y + 9}l4 4 4-4M${x + w - 18} ${y + 25}l4-4 4 4" fill="none" stroke="#718080" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>`;
  }
  return result;
}

function numberField(x, labelY, inputY, w, label, value) {
  return text(x, labelY, label, { size: 11.5, fill: "#657478" }) + field(x, inputY, w, "", value, "number");
}

function tab(x, w, label, active = false, icon = "") {
  const y = active ? 39 : 42;
  const h = active ? 36 : 30;
  const bg = active ? "#E7EFD9" : "#FFFFFF";
  const stroke = active ? "#678B3B" : "#E0E5E1";
  const labelColor = active ? "#3F5A2B" : "#526568";
  let result = rect(x, y, w, h, bg, active ? 8 : 4, stroke, active ? 1.2 : 0.7);
  if (icon) result += text(x + 12, y + 22, icon, { size: 13, fill: active ? "#5A7D34" : "#6E7F7D", weight: 600 });
  result += text(x + (icon ? 34 : 12), y + 21, label, { size: 12.5, fill: labelColor, weight: active ? 650 : 450 });
  if (active) result += text(x + w - 18, y + 21, "×", { size: 13, fill: "#536864" });
  return result;
}

function shell() {
  let s = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">`;
  s += `<defs>
    <filter id="shadow" x="-15%" y="-20%" width="130%" height="150%"><feDropShadow dx="0" dy="4" stdDeviation="10" flood-color="#172321" flood-opacity="0.11"/></filter>
    <style>text { font-family: ${font}; }</style>
  </defs>`;
  s += rect(0, 0, W, H, "#F1F0E9");
  s += rect(0, 0, W, 34, "#202223");
  s += rect(8, 6, 18, 21, "#2A2D2D", 4);
  s += text(17, 22, "e", { size: 14, fill: "#F3F5F3", weight: 650, anchor: "middle" });
  s += text(51, 21, "Fichier", { size: 13, fill: "#C7CDCA" });
  s += text(116, 21, "Modifier", { size: 13, fill: "#C7CDCA" });
  s += text(191, 21, "Affichage", { size: 13, fill: "#C7CDCA" });
  s += text(276, 21, "Aide", { size: 13, fill: "#C7CDCA" });
  s += `<g fill="#B8BFBD"><rect x="1658" y="12" width="13" height="10" rx="2"/><rect x="1661" y="9" width="7" height="3" rx="1"/><rect x="1695" y="11" width="11" height="12" rx="2"/><rect x="1718" y="11" width="15" height="12" rx="2"/><rect x="1753" y="11" width="15" height="12" rx="2"/></g>`;
  s += `<path d="M1789 23h12M1838 10h12v12h-12zM1891 10h12v12h-12z" stroke="#C7CDCB" stroke-width="1" fill="none"/>`;
  s += rect(0, 34, W, 44, "#FFFFFF");
  s += line(0, 77.5, W, 77.5, "#D8DFDA");
  s += rect(14, 41, 158, 28, "#E6EFD9", 4, "#CFDDC1");
  s += text(24, 59, "Espace", { size: 13, fill: "#5E7B37" });
  s += `<path d="M151 52l6 6 6-6" fill="#617D39"/>`;
  s += rect(196, 40, 270, 29, "#FFFFFF", 4, "#CBD3CE");
  s += text(207, 59, "Une minute pour commencer", { size: 12.5, fill: "#45565A" });
  s += `<path d="M444 51l6 6 6-6" fill="#66787A"/>`;
  s += rect(478, 42, 28, 26, "#F6F7F5", 4, "#D7DED9") + text(492, 61, "+", { size: 16, fill: "#607174", anchor: "middle" });
  s += line(522, 38, 522, 74, "#E2E6E3");
  s += text(541, 60, "▶", { size: 13, fill: "#596C6E" });
  s += tab(561, 184, "Studio de montage", false, "▸");
  s += tab(746, 180, "Accueil agents", false, "⌂");
  s += tab(927, 181, "Navigateur", false, "▦");
  s += tab(1109, 204, "Nettoyage voix off", true, "≋");
  s += tab(1318, 160, "Outils web", false, "▤");
  s += rect(0, 78, 76, H - 78, "#F3F6F1");
  s += line(75.5, 78, 75.5, H, "#D6DED8");
  s += `<g stroke="#52676A" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round">
    <rect x="31" y="110" width="13" height="12" rx="1"/><path d="M35 110v12M31 116h13"/>
    <path d="M30 190l8-7 8 7v8h-6v-5h-4v5h-6z"/>
    <path d="M30 250h16v12H30zM30 250l4-4h8l4 4"/>
    <path d="M38 300v16m-5-5 5 5 5-5M30 320h16"/>
    <path d="M30 369h16v10H30zM33 369l3-5h4l3 5M37 370l-2 5 4-2 2 4"/>
    <circle cx="38" cy="436" r="7"/><path d="M38 431v5l4 2"/>
    <circle cx="38" cy="511" r="5"/><path d="M38 501v3m0 14v3m-10-10h3m14 0h3m-17-7 2 2m12 10 2 2m0-14-2 2m-12 10-2 2"/>
    <circle cx="38" cy="584" r="8"/><path d="M30 584h16M38 576c-4 4-4 12 0 16m0-16c4 4 4 12 0 16"/>
  </g>`;
  s += rect(76, 78, W - 76, H - 78, "#F1F0E9");
  return s;
}

function pageHeader() {
  let s = text(102, 115, "Voix · Nettoyage et narration", { size: 29, fill: "#172326", weight: 650 });
  s += text(103, 142, "Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée.", { size: 13, fill: "#627174" });
  s += rect(1218, 91, 672, 71, "#FFFEFA", 12, "#D0D8D2", 1, `filter="url(#shadow)"`);
  s += text(1240, 116, "Contexte Desktop", { size: 13, fill: "#263338", weight: 650 });
  s += text(1240, 138, "projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7", { size: 11.7, fill: "#657578" });
  s += text(1240, 154, "draftId : aucune liaison", { size: 11.7, fill: "#657578" });
  s += button(1686, 107, 182, 34, "Changer le projet actif…", "secondary");
  return s;
}

const sessionError = "Session Desktop locale indisponible : error sending request for url (http://127.0.0.1:3100/api/desktop/session)";

function reviewCenter(hasError) {
  const top = 174;
  const h = hasError ? 330 : 280;
  const itemY = hasError ? 310 : 252;
  let s = rect(98, top, 1792, h, "#172525", 15, "#30403F", 1, `filter="url(#shadow)"`);
  s += text(123, 207, "À écouter et valider", { size: 20, fill: "#F7F7F1", weight: 650 });
  s += button(342, 187, 104, 30, "Actualiser", "dark", "↻");
  s += text(123, 232, "Cet espace natif et l’espace Outils web partagent le même registre de décisions. Une validation dans l’un apparaît automatiquement dans l’autre.", { size: 12.3, fill: "#B9C4C1" });
  if (hasError) {
    s += `<circle cx="130" cy="255" r="6" fill="none" stroke="#D8E1DE" stroke-width="1.6" stroke-dasharray="18 10"/>`;
    s += text(145, 259, "Lecture des demandes partagées…", { size: 12, fill: "#D4DEDB" });
    s += rect(120, 269, 1746, 28, "#422425", 6, "#9B514A", 1);
    s += `<circle cx="137" cy="283" r="7" fill="none" stroke="#F58A80" stroke-width="1.6"/><path d="M134 280l6 6m0-6-6 6" stroke="#F58A80" stroke-width="1.5"/>`;
    s += text(151, 287, sessionError, { size: 11.9, fill: "#FFD0C9" });
  }
  const cardH = 158;
  s += rect(120, itemY, 1748, cardH, "#223334", 10, "#3B4A48", 1);
  s += rect(120, itemY, 5, cardH, "#E3AA53", 2);
  s += text(145, itemY + 26, "Narration complète · Narration complète · Voix féminine · Vivienne", { size: 14, fill: "#F4F6F0", weight: 650 });
  s += `<circle cx="148" cy="${itemY + 47}" r="3.5" fill="#F0B65D"/>`;
  s += text(160, itemY + 51, "L’agent attend votre choix.", { size: 12.8, fill: "#F2BF6C", weight: 600 });
  s += text(145, itemY + 74, "Narration complète · Voix féminine · Vivienne · v1.mp3", { size: 12.6, fill: "#C7D0CC" });
  s += text(495, itemY + 74, "61.92 s", { size: 12.2, fill: "#C7D0CC" });
  s += button(564, itemY + 56, 161, 31, "Écouter dans Desktop", "secondary", "▶");
  s += rect(144, itemY + 83, 1698, 37, "#362D1E", 6, "#8F6A32", 1);
  s += `<path d="M159 ${itemY + 93}l8 15h-16z" fill="#E0A642"/><text x="159" y="${itemY + 105}" font-family="${font}" font-size="9" font-weight="700" fill="#362D1E" text-anchor="middle">!</text>`;
  const warningFirst = "189 repères mot par mot pour 191 mots selon l’audit canonique. Le compteur de mots du service Edge TTS (192) diffère de l’audit canonique (191);";
  const warningSecond = "l’empreinte, le nombre de caractères et les paragraphes correspondent exactement au texte source. Ne pas utiliser le SRT provisoire dans le montage.";
  s += textLines(179, itemY + 99, [warningFirst, warningSecond], { size: 11.2, fill: "#F3CB84", step: 14 });
  s += button(144, itemY + 128, 183, 31, "Valider ce choix", "primary", "✓");
  s += button(337, itemY + 128, 184, 31, "Écarter ce choix", "dark", "×");
  s += `<path d="M124 ${top + h - 23}l6 6 6-6" fill="#B9C4C1"/>`;
  s += text(145, top + h - 14, "Décisions synchronisées (3)", { size: 12.2, fill: "#CDD6D1" });
  return s;
}

function workbench(top) {
  const leftX = 98;
  const leftW = 536;
  const gap = 22;
  const rightX = leftX + leftW + gap;
  const rightW = 1792 - leftW - gap;
  const height = H - 24 - top;
  let s = rect(leftX, top, leftW, 310, "#FFFEFA", 14, "#CED7D0", 1, `filter="url(#shadow)"`);
  s += rect(leftX, top, 536, 5, "#86AA62", 2);
  s += text(leftX + 26, top + 34, "Créer deux versions de ma voix", { size: 18, fill: "#1E2D30", weight: 650 });
  s += textLines(leftX + 26, top + 57, [
    "Choisis ta prise : Desktop crée les deux MP3 et garde l’original intact.",
    "Les réglages sont déjà prêts à partir des exemples que tu as validés.",
  ], { size: 11.7, fill: "#6A797B", step: 15 });
  s += checkbox(leftX + 26, top + 94, "Voix plus grave", true);
  s += checkbox(leftX + 190, top + 94, "Voix plus claire", true);
  s += button(leftX + 26, top + 125, 225, 36, "Choisir un enregistrement…", "secondary");
  s += button(leftX + 260, top + 125, 246, 36, "Choisir le dossier de sortie…", "disabled");
  s += `<path d="M${leftX + 252} ${top + 134}v18" stroke="#E1E5E0" stroke-width="1"/>`;
  s += `<path d="M${leftX + 257} ${top + 133}v20" stroke="#E1E5E0" stroke-width="1"/>`;
  s += text(leftX + 26, top + 188, "Aucun enregistrement sélectionné.", { size: 12.8, fill: "#39474A" });
  s += text(leftX + 26, top + 211, "MP3 · 192 kbit/s · pauses et vitesse conservées · aucun fichier existant remplacé.", { size: 10.8, fill: "#82908D" });
  s += button(leftX + 26, top + 235, 212, 34, "Créer les deux versions", "disabled");

  s += rect(leftX, top + 322, leftW, 54, "#F8F8F3", 10, "#D5DDD7", 1);
  s += `<path d="M${leftX + 19} ${top + 344}l6 6 6-6" fill="#56696B"/>`;
  s += text(leftX + 43, top + 351, "Nettoyer un enregistrement sans changer le timbre · outil avancé", { size: 12.2, fill: "#415256", weight: 550 });

  s += rect(rightX, top, rightW, height, "#FBFCF8", 14, "#CBD6CE", 1, `filter="url(#shadow)"`);
  s += rect(rightX, top, 5, height, "#52763B", 2);
  const x = rightX + 27;
  s += text(x, top + 34, "Narration Edge TTS", { size: 19, fill: "#1D2B2E", weight: 650 });
  s += text(x, top + 56, "Le texte reste local jusqu’à la génération confirmée; prépare une demande, vérifie les dépendances puis lance un profil à la fois.", { size: 11.6, fill: "#6A797B" });
  s += text(x, top + 87, "Étape", { size: 12, fill: "#68777A" });
  s += button(x + 52, top + 69, 164, 34, "Audition courte", "selected");
  s += button(x + 224, top + 69, 188, 34, "Narration complète", "secondary");
  s += line(x + 61, top + 101, x + 208, top + 101, "#638E3C", 2.5);
  s += checkbox(x + 439, top + 79, "Comparer les quatre profils en une seule audition batch", false);
  s += text(x, top + 129, "Texte d’audition représentatif", { size: 12.5, fill: "#26363A", weight: 650 });
  s += textLines(x, top + 148, [
    "Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix",
    "avant de préparer la narration complète.",
  ], { size: 10.7, fill: "#738184", step: 14 });
  s += rect(x, top + 177, rightW - 55, 60, "#FFFFFF", 6, "#CED8D1", 1);
  s += text(x + 14, top + 199, "Ouverture + passage chiffré à écouter…", { size: 12.6, fill: "#A0ABA7" });
  s += text(x, top + 254, "0 / 1 500 caractères · 0 mots · le texte est conservé dans la demande Desktop locale.", { size: 10.8, fill: "#748184" });
  const fieldGap = 18;
  const fieldW = (rightW - 55 - fieldGap * 2) / 3;
  s += field(x, top + 285, fieldW, "Langue", "auto");
  s += field(x + fieldW + fieldGap, top + 285, fieldW, "Voix", "female");
  s += field(x + (fieldW + fieldGap) * 2, top + 285, fieldW, "Profil", "natural");
  s += text(x, top + 344, "Réglages vocaux", { size: 12.7, fill: "#26363A", weight: 650 });
  const settingGap = 18;
  const settingW = (rightW - 55 - settingGap * 2) / 3;
  const y1 = top + 381;
  const y2 = top + 437;
  for (const [index, item] of [
    ["Cadence · 2 %", "2"],
    ["Tonalité · 0 Hz", "0"],
    ["Volume · 0 %", "0"],
    ["Graves · 0 dB", "0"],
    ["Présence · 0 dB", "0"],
    ["Brillance · 0 dB", "0"],
  ].entries()) {
    const row = index < 3 ? 0 : 1;
    const col = index % 3;
    const baseY = row === 0 ? y1 : y2;
    const fx = x + col * (settingW + settingGap);
    s += numberField(fx, baseY, baseY + 6, settingW, item[0], item[1]);
  }
  s += button(x, top + 493, 316, 34, "Préparer l’audition et le précontrôle", "disabled");
  s += button(x + 327, top + 493, 323, 34, "Passer à la génération Edge TTS >", "disabled");
  return s;
}

function mainPage(hasError) {
  const top = hasError ? 516 : 466;
  let s = shell();
  s += pageHeader();
  s += reviewCenter(hasError);
  s += workbench(top);
  s += rect(1911, 91, 4, 931, "#E1E5DE", 2);
  s += rect(1911, 98, 4, 318, "#9BA9A0", 2);
  s += `</svg>`;
  return s;
}

function lowerPage() {
  let s = shell();
  s += rect(98, 98, 1792, 145, "#FFFEFA", 14, "#CED7D0", 1, `filter="url(#shadow)"`);
  s += rect(98, 98, 5, 145, "#52763B", 2);
  s += text(124, 130, "Actions natives déjà raccordées", { size: 18, fill: "#1E2D30", weight: 650 });
  s += text(124, 153, "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.", { size: 11.8, fill: "#6A797B" });
  s += button(124, 170, 1740, 37, "Nettoyer un fichier audio local", "secondary");
  s += text(101, 266, "Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.", { size: 11.5, fill: "#778583" });

  s += rect(98, 291, 1792, 230, "#FFFEFA", 14, "#CED7D0", 1, `filter="url(#shadow)"`);
  s += rect(98, 291, 5, 230, "#748E56", 2);
  s += text(124, 326, "Historique et comparaison simultanée", { size: 18, fill: "#1E2D30", weight: 650 });
  s += textLines(124, 350, [
    "Sélectionne de deux à quatre auditions Edge TTS déjà enregistrées dans ce projet. Le comparatif reprend leurs fichiers vérifiés",
    "et ne lance aucune nouvelle synthèse.",
  ], { size: 11.8, fill: "#6A797B", step: 15 });
  s += line(124, 382, 1863, 382, "#E3E7E1", 1);
  s += text(124, 422, "Aucune audition enregistrée n’est disponible pour ce projet.", { size: 13, fill: "#68797B" });
  s += text(124, 472, "0 audition(s) sélectionnée(s)", { size: 12.5, fill: "#6D7C7D" });
  s += button(297, 448, 195, 36, "Préparer le comparatif", "disabled");
  s += button(502, 448, 223, 36, "Tout écouter en même temps", "disabled");
  s += button(735, 448, 145, 36, "Arrêter tout", "disabled");
  s += button(890, 448, 181, 36, "Fermer les lecteurs", "disabled");
  s += rect(1911, 91, 4, 931, "#E1E5DE", 2);
  s += rect(1911, 587, 4, 410, "#9BA9A0", 2);
  s += `</svg>`;
  return s;
}

const outputs = [
  ["proposal-main-loaded", mainPage(false)],
  ["proposal-main-session-error", mainPage(true)],
  ["proposal-lower-scroll", lowerPage()],
];

for (const [name, svg] of outputs) {
  const svgPath = resolve(outDir, `${name}.svg`);
  const pngPath = resolve(outDir, `${name}.png`);
  await sharp(Buffer.from(svg)).png().toFile(pngPath);
  await import("node:fs/promises").then(({ writeFile }) => writeFile(svgPath, svg, "utf8"));
}

console.log(`Rendered ${outputs.length} deterministic mockups in ${outDir}`);
