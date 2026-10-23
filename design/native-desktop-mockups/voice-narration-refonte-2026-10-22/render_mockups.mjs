import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import sharp from "sharp";

const outDir = dirname(fileURLToPath(import.meta.url));
const W = 1920;
const H = 1032;
const font = "Segoe UI, Arial, sans-serif";
const c = {
  shell: "#1c1d1c",
  toolbar: "#f7f8f4",
  shellLine: "#d7ded8",
  rail: "#f1f4ef",
  railIcon: "#536966",
  page: "#111a19",
  surface: "#182321",
  surfaceRaised: "#1d2a27",
  surfaceInset: "#121c1a",
  border: "#344541",
  borderSoft: "#293a36",
  text: "#f0f1e8",
  body: "#c3cec7",
  muted: "#93a49c",
  faint: "#788981",
  lime: "#d2ed7a",
  limeDark: "#202a16",
  amber: "#e6b666",
  coral: "#e28170",
  disabledFill: "#24302d",
  disabledText: "#788781",
};

const esc = (value) => String(value)
  .replaceAll("&", "&amp;")
  .replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;")
  .replaceAll('"', "&quot;");

function rect(x, y, w, h, fill, radius = 0, stroke = "none", sw = 1) {
  return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h +
    '" rx="' + radius + '" fill="' + fill + '" stroke="' + stroke +
    '" stroke-width="' + sw + '"/>';
}

function line(x1, y1, x2, y2, stroke, sw = 1, extra = "") {
  return '<line x1="' + x1 + '" y1="' + y1 + '" x2="' + x2 + '" y2="' +
    y2 + '" stroke="' + stroke + '" stroke-width="' + sw + '" ' + extra + '/>';
}

function text(x, y, value, options = {}) {
  const size = options.size ?? 14;
  const fill = options.fill ?? c.text;
  const weight = options.weight ?? 400;
  const anchor = options.anchor ?? "start";
  const spacing = options.spacing ?? 0;
  const opacity = options.opacity ?? 1;
  return '<text x="' + x + '" y="' + y + '" font-family="' + font +
    '" font-size="' + size + '" font-weight="' + weight + '" fill="' + fill +
    '" text-anchor="' + anchor + '" letter-spacing="' + spacing +
    '" opacity="' + opacity + '">' + esc(value) + '</text>';
}

function textLines(x, y, lines, options = {}) {
  const step = options.step ?? 20;
  return lines.map((value, index) => text(x, y + index * step, value, options)).join("");
}

function panel(x, y, w, h, fill = c.surface, stroke = c.border, radius = 12) {
  return rect(x, y, w, h, fill, radius, stroke, 1);
}

function button(x, y, w, h, label, kind = "secondary", options = {}) {
  const styles = {
    primary: { fill: c.lime, stroke: c.lime, text: c.limeDark, weight: 650 },
    secondary: { fill: c.surfaceRaised, stroke: "#52635d", text: c.text, weight: 550 },
    quiet: { fill: c.surface, stroke: c.border, text: c.body, weight: 500 },
    disabled: { fill: c.disabledFill, stroke: c.borderSoft, text: c.disabledText, weight: 450 },
    toolbar: { fill: "#e9eeea", stroke: "#cbd4ce", text: "#374640", weight: 500 },
    selectedTab: { fill: "#e5efd8", stroke: "#668b3b", text: "#405b2a", weight: 600 },
  };
  const style = styles[kind];
  const icon = options.icon ?? "";
  let out = rect(x, y, w, h, style.fill, options.radius ?? 7, style.stroke, 1);
  if (icon === "play") {
    out += '<path d="M' + (x + 15) + " " + (y + 11) + "l0 14 11-7z\" fill=\"" + style.text + '"/>';
  } else if (icon === "check") {
    out += '<path d="M' + (x + 14) + " " + (y + 18) + "l5 5 10-11\" fill=\"none\" stroke=\"" + style.text + '" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>';
  } else if (icon === "cross") {
    out += line(x + 15, y + 13, x + 25, y + 23, style.text, 1.7, 'stroke-linecap="round"');
    out += line(x + 25, y + 13, x + 15, y + 23, style.text, 1.7, 'stroke-linecap="round"');
  }
  const tx = icon ? x + 36 : x + w / 2;
  out += text(tx, y + h / 2 + 5, label, {
    size: options.size ?? 13.5,
    fill: style.text,
    weight: style.weight,
    anchor: icon ? "start" : "middle",
  });
  return out;
}

function checkbox(x, y, label, checked, disabled = false) {
  const boxFill = disabled ? c.disabledFill : checked ? c.lime : c.surfaceInset;
  const boxStroke = checked ? c.lime : "#687870";
  const mark = checked
    ? '<path d="M' + (x + 3) + " " + (y + 8) + "l3 3 6-7\" fill=\"none\" stroke=\"" +
      (disabled ? c.disabledText : c.limeDark) + '" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>'
    : "";
  return rect(x, y, 16, 16, boxFill, 3, boxStroke, 1) + mark +
    text(x + 25, y + 13, label, { size: 14, fill: disabled ? c.disabledText : c.body });
}

function selectField(x, y, label, value, width) {
  let out = text(x, y + 22, label, { size: 13, fill: c.muted });
  const fieldX = x + 72;
  out += rect(fieldX, y, width, 34, c.surfaceInset, 6, "#52635d", 1);
  out += text(fieldX + 12, y + 22, value, { size: 14, fill: c.text, weight: 500 });
  out += '<path d="M' + (fieldX + width - 20) + " " + (y + 13) + "l6 6 6-6\" fill=\"none\" stroke=\"" +
    c.muted + '" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>';
  return out;
}

function numericControl(x, y, label, value, suffix) {
  let out = text(x, y + 22, label + " · " + value + " " + suffix, { size: 13.5, fill: c.body });
  out += rect(x + 165, y, 54, 30, c.surfaceInset, 5, "#52635d", 1);
  out += text(x + 192, y + 20, String(value), { size: 14, fill: c.text, anchor: "middle" });
  out += '<path d="M' + (x + 208) + " " + (y + 9) + "l4 4 4-4 M" + (x + 208) + " " + (y + 22) +
    "l4-4 4 4\" fill=\"none\" stroke=\"" + c.muted + '" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>';
  return out;
}

function tab(x, w, label, active = false, icon = "") {
  const y = active ? 40 : 43;
  const h = active ? 34 : 28;
  let out = rect(x, y, w, h, active ? "#e6eedb" : c.toolbar, active ? 8 : 4,
    active ? "#668b3b" : c.toolbar, active ? 1 : 0.5);
  if (icon) {
    out += rect(x + 10, y + 11, 13, 11, active ? "#638238" : "#6a7a77", 2);
    out += rect(x + 13, y + 14, 7, 5, active ? "#e6eedb" : c.toolbar, 1);
  }
  out += text(x + (icon ? 34 : 12), y + 21, label, {
    size: 12.5,
    fill: active ? "#435c2f" : "#50625e",
    weight: active ? 600 : 450,
  });
  if (active) out += text(x + w - 15, y + 21, "×", { size: 13, fill: "#52665b" });
  else out += text(x + w - 15, y + 21, "×", { size: 12, fill: "#62716e" });
  return out;
}

function shell() {
  let out = rect(0, 0, W, H, c.toolbar);
  out += rect(0, 0, W, 38, c.shell);
  out += rect(9, 5, 18, 18, "#232526", 4, "#303536", 1);
  out += text(18, 19, "e", { size: 13, fill: "#f2f3ee", weight: 700, anchor: "middle" });
  out += text(51, 23, "Fichier", { size: 13, fill: "#bec4c4" });
  out += text(115, 23, "Modifier", { size: 13, fill: "#bec4c4" });
  out += text(192, 23, "Affichage", { size: 13, fill: "#bec4c4" });
  out += text(274, 23, "Aide", { size: 13, fill: "#bec4c4" });
  out += text(1658, 23, "▦", { size: 15, fill: "#aeb9b7" });
  out += text(1692, 23, "◧", { size: 14, fill: "#aeb9b7" });
  out += text(1728, 23, "▱", { size: 15, fill: "#aeb9b7" });
  out += text(1760, 23, "▭", { size: 14, fill: "#aeb9b7" });
  out += line(1800, 0, 1800, 38, "#303333", 1);
  out += line(1836, 21, 1848, 21, "#c4c9c9", 1.2);
  out += rect(1874, 8, 13, 13, "none", 1, "#c4c9c9", 1);
  out += rect(1901, 8, 13, 13, "none", 1, "#c4c9c9", 1);
  out += line(1901, 8, 1914, 21, "#c4c9c9", 1);
  out += line(1914, 8, 1901, 21, "#c4c9c9", 1);

  out += rect(0, 38, W, 40, c.toolbar);
  out += line(0, 77, W, 77, c.shellLine, 1);
  out += button(14, 41, 157, 27, "Espace", "toolbar", { size: 12.5 });
  out += text(154, 59, "▼", { size: 10, fill: "#587c34" });
  out += line(184, 42, 184, 69, "#d4dbd5", 1);
  out += button(196, 41, 270, 27, "Une minute pour commencer", "toolbar", { size: 12.5 });
  out += text(447, 59, "▼", { size: 9, fill: "#44544e" });
  out += button(478, 41, 28, 27, "+", "toolbar", { size: 18 });
  out += text(536, 61, "▶", { size: 13, fill: "#526763" });
  out += tab(558, 158, "Studio de montage");
  out += tab(727, 250, "Assembler Vidéo A + Vidéo B");
  out += tab(989, 146, "Navigateur", false, "browser");
  out += tab(1146, 211, "Nettoyage voix off", true, "voice");

  out += rect(0, 78, 76, H - 78, c.rail);
  out += line(75, 78, 75, H, "#ccd6cf", 1);
  const iconStroke = c.railIcon;
  // Navigation icons mirror the current desktop rail; they are shell chrome.
  out += rect(32, 109, 11, 13, "none", 2, iconStroke, 1.5);
  out += line(36, 112, 36, 119, iconStroke, 1.4);
  out += '<path d="M29 193l8-7 8 7 M31 192v8h5v-5h3v5h5v-8\" fill=\"none\" stroke="' + iconStroke + '" stroke-width="1.5" stroke-linejoin="round"/>';
  out += '<path d="M30 248h7l2 3h8v10H30z M30 248v-2h7l2 2\" fill="none" stroke="' + iconStroke + '" stroke-width="1.5" stroke-linejoin="round"/>';
  out += '<path d="M37 303v12 M33 311l4 4 4-4 M30 319h14\" fill="none" stroke="' + iconStroke + '" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>';
  out += '<path d="M31 369h13l-2 11H29z M31 369l3-4h12l-2 4 M36 370v9 M41 370v9\" fill="none" stroke="' + iconStroke + '" stroke-width="1.5" stroke-linejoin="round"/>';
  out += '<circle cx="37" cy="436" r="8" fill="none" stroke="' + iconStroke + '" stroke-width="1.6"/><path d="M37 431v5l4 2\" fill="none" stroke="' + iconStroke + '" stroke-width="1.6" stroke-linecap="round"/>';
  out += line(0, 477, 75, 477, "#cdd7cf", 1);
  out += '<circle cx="37" cy="513" r="7" fill="none" stroke="' + iconStroke + '" stroke-width="1.5"/><path d="M37 502v3 M37 521v3 M26 513h3 M45 513h3 M29 505l2 2 M43 519l2 2 M45 505l-2 2 M31 519l-2 2\" fill="none" stroke="' + iconStroke + '" stroke-width="1.5"/>';
  out += line(0, 549, 75, 549, "#cdd7cf", 1);
  out += '<circle cx="37" cy="584" r="8" fill="none" stroke="' + iconStroke + '" stroke-width="1.5"/><path d="M29 584h16 M37 576c-5 5-5 11 0 16 M37 576c5 5 5 11 0 16 M31 579l12 10 M43 579l-12 10\" fill="none" stroke="' + iconStroke + '" stroke-width="1.2"/>';

  out += rect(76, 78, W - 76, H - 78, c.page);
  return out;
}

function contextCard() {
  let out = panel(1195, 94, 701, 115, c.surface, c.border);
  out += text(1218, 122, "Contexte Desktop", { size: 15, fill: c.text, weight: 600 });
  out += text(1218, 147, "projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7", { size: 13, fill: c.body });
  out += text(1218, 169, "draftId : aucune liaison", { size: 13, fill: c.muted });
  out += button(1218, 177, 203, 29, "Changer le projet actif…", "secondary", { size: 12.5 });
  return out;
}

function header() {
  let out = text(98, 126, "Voix · Nettoyage et narration", { size: 28, fill: c.text, weight: 600 });
  out += text(98, 153, "Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée.", {
    size: 14,
    fill: c.body,
  });
  out += contextCard();
  return out;
}

function reviewBlock() {
  let out = panel(84, 216, 1812, 70, c.surface, c.border);
  out += text(105, 248, "À écouter et valider", { size: 20, fill: c.text, weight: 620 });
  out += button(1784, 229, 91, 30, "Actualiser", "quiet", { size: 12.5 });
  out += text(105, 274, "Cet espace natif et l’espace Outils web partagent le même registre de décisions. Une validation dans l’un apparaît automatiquement dans l’autre.", {
    size: 13,
    fill: c.muted,
  });
  out += panel(84, 294, 1812, 194, c.surfaceRaised, "#455650", 10);
  out += rect(84, 294, 4, 194, c.amber, 2);
  out += text(106, 320, "Narration complète · Narration complète · Voix féminine · Vivienne", {
    size: 15,
    fill: c.text,
    weight: 600,
  });
  out += rect(106, 329, 239, 28, "#332c20", 14, "#6a5633", 1);
  out += '<circle cx="122" cy="343" r="4" fill="' + c.amber + '"/>';
  out += text(135, 348, "L’agent attend votre choix.", { size: 13.5, fill: c.amber, weight: 600 });
  out += text(106, 378, "Narration complète · Voix féminine · Vivienne · v1.mp3", { size: 14, fill: c.body });
  out += text(474, 378, "61.92 s", { size: 13.5, fill: c.muted });
  out += button(550, 359, 185, 34, "Écouter dans Desktop", "secondary", { icon: "play", size: 13 });
  out += textLines(106, 420, [
    "189 repères mot par mot pour 191 mots selon l’audit canonique. Le compteur de mots du service Edge TTS (192) diffère de l’audit",
    "canonique (191); l’empreinte, le nombre de caractères et les paragraphes correspondent exactement au texte source. Ne pas utiliser le SRT provisoire dans le montage.",
  ], { size: 13.2, fill: c.amber, step: 18 });
  out += button(106, 449, 176, 32, "Valider ce choix", "primary", { icon: "check", size: 13 });
  out += button(294, 449, 172, 32, "Écarter ce choix", "secondary", { icon: "cross", size: 13 });
  out += text(105, 510, "›", { size: 18, fill: c.body, weight: 600 });
  out += text(124, 509, "Décisions synchronisées (3)", { size: 13.5, fill: c.body, weight: 500 });
  return out;
}

function profilesCard(x, y, width, compact = false) {
  const height = compact ? 254 : 270;
  let out = panel(x, y, width, height, c.surface, c.border);
  out += text(x + 22, y + 34, "Créer deux versions de ma voix", { size: 18, fill: c.text, weight: 600 });
  out += textLines(x + 22, y + 57, [
    "Choisis ta prise : Desktop crée les deux MP3 et garde l’original intact.",
    "Les réglages sont déjà prêts à partir des exemples que tu as validés.",
  ], { size: 12.5, fill: c.muted, step: 17 });
  out += checkbox(x + 22, y + 91, "Voix plus grave", true);
  out += checkbox(x + 181, y + 91, "Voix plus claire", true);
  out += button(x + 22, y + 122, 235, 34, "Choisir un enregistrement…", "secondary", { size: 12.5 });
  out += button(x + 270, y + 122, width - 292, 34, "Choisir le dossier de sortie…", "disabled", { size: 12.5 });
  out += text(x + 22, y + 178, "Aucun enregistrement sélectionné.", { size: 13.5, fill: c.body });
  out += text(x + 22, y + 200, "MP3 · 192 kbit/s · pauses et vitesse conservées · aucun fichier existant remplacé.", {
    size: 11.5,
    fill: c.muted,
  });
  out += button(x + 22, y + 215, 221, 34, "Créer les deux versions", "disabled", { size: 12.5 });
  return out;
}

function advancedAccordion(x, y, width) {
  let out = panel(x, y, width, 49, c.surface, c.border, 8);
  out += text(x + 18, y + 31, "›", { size: 19, fill: c.body, weight: 600 });
  out += text(x + 40, y + 30, "Nettoyer un enregistrement sans changer le timbre · outil avancé", {
    size: 13.5,
    fill: c.body,
    weight: 500,
  });
  return out;
}

function ttsPanel(x, y, width, mode = "top") {
  const top = mode === "top";
  const height = top ? 610 : 658;
  let out = panel(x, y, width, height, c.surface, c.border);
  out += text(x + 22, y + 35, "Narration Edge TTS", { size: 20, fill: c.text, weight: 600 });
  out += text(x + 22, y + 61, "Le texte reste local jusqu’à la génération confirmée; prépare une demande, vérifie les dépendances puis lance un profil à la fois.", {
    size: 13.3,
    fill: c.muted,
  });
  out += text(x + 22, y + 83, "Étape", { size: 13, fill: c.muted });
  out += rect(x + 66, y + 65, 142, 34, c.surfaceRaised, 6, "#52635d", 1);
  out += rect(x + 67, y + 66, 140, 32, "#24352d", 5);
  out += text(x + 137, y + 87, "Audition courte", { size: 13.5, fill: c.lime, weight: 600, anchor: "middle" });
  out += rect(x + 211, y + 65, 166, 34, c.surface, 6, c.border, 1);
  out += text(x + 294, y + 87, "Narration complète", { size: 13.5, fill: c.body, anchor: "middle" });
  out += rect(x + 67, y + 96, 140, 2, c.lime, 1);
  out += checkbox(x + 22, y + 117, "Comparer les quatre profils en une seule audition batch", false);
  out += text(x + 22, y + 152, "Texte d’audition représentatif", { size: 14, fill: c.text, weight: 550 });
  out += text(x + 22, y + 172, "Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix avant de préparer la narration complète.", {
    size: 11.5,
    fill: c.muted,
  });
  out += rect(x + 22, y + 185, width - 44, 124, c.surfaceInset, 6, "#465a54", 1);
  out += text(x + 36, y + 210, "Ouverture + passage chiffré à écouter…", { size: 13.5, fill: c.faint });
  out += text(x + 22, y + 320, "0 / 1 500 caractères · 0 mots · le texte est conservé dans la demande Desktop locale.", {
    size: 11.5,
    fill: c.muted,
  });
  out += selectField(x + 22, y + 335, "Langue", "auto", 108);
  out += selectField(x + 236, y + 335, "Voix", "female", 128);
  out += selectField(x + 465, y + 335, "Profil", "natural", 136);
  out += text(x + 22, y + 382, "Réglages vocaux", { size: 14, fill: c.text, weight: 550 });
  const settingRows = [
    ["Cadence", 2, "%"],
    ["Tonalité", 0, "Hz"],
    ["Volume", 0, "%"],
    ["Graves", 0, "dB"],
    ["Présence", 0, "dB"],
    ["Brillance", 0, "dB"],
  ];
  const rowsY = y + 393;
  const rowGap = 36;
  settingRows.forEach((entry, index) => {
    const rowY = rowsY + index * rowGap;
    out += numericControl(x + 22, rowY, entry[0], entry[1], entry[2]);
  });
  const actionY = rowsY + settingRows.length * rowGap + 13;
  out += button(x + 22, actionY, 286, 33, "Préparer l’audition et le précontrôle", "disabled", { size: 12.5 });
  out += button(x + 321, actionY, 274, 33, "Passer à la génération Edge TTS >", "disabled", { size: 12.5 });
  return out;
}

function mainLoaded() {
  let out = shell();
  out += header();
  out += reviewBlock();
  out += profilesCard(84, 522, 575);
  out += advancedAccordion(84, 805, 575);
  out += ttsPanel(675, 522, 1221, "top");
  // The scrollbar thumb marks the page-top position.
  out += rect(1910, 90, 5, 660, "#24332f", 3);
  out += rect(1910, 90, 5, 296, "#61746c", 3);
  return out;
}

function lowerScroll() {
  let out = shell();
  out += profilesCard(84, 94, 575, true);
  out += advancedAccordion(84, 362, 575);
  out += ttsPanel(675, 94, 1221, "lower");

  out += panel(84, 772, 1812, 105, c.surface, c.border);
  out += text(105, 800, "Actions natives déjà raccordées", { size: 16, fill: c.text, weight: 550 });
  out += text(105, 819, "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.", {
    size: 11.5,
    fill: c.muted,
  });
  out += button(105, 828, 1770, 34, "Nettoyer un fichier audio local", "quiet", { size: 13 });
  out += text(84, 895, "Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.", {
    size: 10.5,
    fill: c.muted,
  });

  out += panel(84, 914, 1812, 108, c.surface, c.border);
  out += text(105, 942, "Historique et comparaison simultanée", { size: 16, fill: c.text, weight: 550 });
  out += text(105, 963, "Sélectionne de deux à quatre auditions Edge TTS déjà enregistrées dans ce projet. Le comparatif reprend leurs fichiers vérifiés et ne lance aucune nouvelle synthèse.", {
    size: 11.5,
    fill: c.muted,
  });
  out += text(105, 985, "Aucune audition enregistrée n’est disponible pour ce projet.", { size: 13, fill: c.body });
  out += text(105, 1011, "0 audition(s) sélectionnée(s)", { size: 12.5, fill: c.body });
  out += button(306, 990, 181, 28, "Préparer le comparatif", "disabled", { size: 11.5 });
  out += button(496, 990, 195, 28, "Tout écouter en même temps", "disabled", { size: 11.5 });
  out += button(700, 990, 123, 28, "Arrêter tout", "disabled", { size: 11.5 });
  out += button(832, 990, 150, 28, "Fermer les lecteurs", "disabled", { size: 11.5 });
  // The lower position shows the same vertical content scrolled past its header.
  out += rect(1910, 90, 5, 660, "#24332f", 3);
  out += rect(1910, 334, 5, 296, "#61746c", 3);
  return out;
}

async function render(name, content) {
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + W + '" height="' + H +
    '" viewBox="0 0 ' + W + " " + H + '">' +
    '<title>Track Content Desktop — Voix · Nettoyage et narration</title>' +
    '<defs><clipPath id="page"><rect x="76" y="78" width="1844" height="954"/></clipPath></defs>' +
    content +
    "</svg>";
  await sharp(Buffer.from(svg)).png().toFile(resolve(outDir, name + ".png"));
  await sharp(Buffer.from(svg)).toFile(resolve(outDir, name + ".svg"));
}

await render("proposal-main-loaded", mainLoaded());
await render("proposal-lower-scroll", lowerScroll());
console.log("Rendered two exact-text mockups at 1920x1032.");
