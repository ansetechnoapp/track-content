import sharp from "sharp";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const outDir = dirname(fileURLToPath(import.meta.url));
const width = 1920;
const height = 1032;
const basePath = resolve(
  outDir,
  "../voice-narration-refonte-2026-10-22/references/baseline-current-top-1920x1032.png",
);
const outputPath = resolve(outDir, "proposed-workbench-1920x1032.png");

const c = {
  page: "#f5f7ef",
  card: "#fffffd",
  border: "#cfd9d2",
  borderStrong: "#c4d0c8",
  text: "#364546",
  heading: "#506665",
  body: "#627572",
  muted: "#80908c",
  accent: "#648832",
  accentFill: "#e7efdc",
  warning: "#a96800",
  disabledFill: "#eef1ed",
  disabledText: "#a2aaa6",
  field: "#ffffff",
  shellLine: "#d7ded8",
};
const font = "Segoe UI, Arial, sans-serif";
const esc = (value) => String(value)
  .replaceAll("&", "&amp;")
  .replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;")
  .replaceAll('"', "&quot;");

function rect(x, y, w, h, fill, radius = 0, stroke = "none", sw = 1) {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}"/>`;
}

function line(x1, y1, x2, y2, stroke = c.border, sw = 1) {
  return `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${stroke}" stroke-width="${sw}"/>`;
}

function text(x, y, value, options = {}) {
  return `<text x="${x}" y="${y}" font-family="${font}" font-size="${options.size ?? 13}" font-weight="${options.weight ?? 400}" fill="${options.fill ?? c.text}" text-anchor="${options.anchor ?? "start"}" letter-spacing="${options.spacing ?? 0}">${esc(value)}</text>`;
}

function panel(x, y, w, h, options = {}) {
  return rect(x, y, w, h, options.fill ?? c.card, options.radius ?? 8, options.stroke ?? c.border, options.sw ?? 1);
}

function button(x, y, w, h, label, state = "normal", options = {}) {
  const style = state === "disabled"
    ? { fill: c.disabledFill, stroke: "#e0e5e1", text: c.disabledText, weight: 400 }
    : state === "primary"
      ? { fill: c.accentFill, stroke: c.accent, text: "#4c6b28", weight: 550 }
      : { fill: "#e7e9e7", stroke: c.border, text: c.text, weight: 400 };
  let out = rect(x, y, w, h, style.fill, 4, style.stroke, 1);
  if (options.play) {
    out += `<path d="M${x + 12} ${y + 7}v12l9-6z" fill="${style.text}"/>`;
    out += text(x + 28, y + h / 2 + 4.4, label, { size: options.size ?? 12, fill: style.text, weight: style.weight });
  } else {
    out += text(x + w / 2, y + h / 2 + 4.4, label, { size: options.size ?? 12, fill: style.text, weight: style.weight, anchor: "middle" });
  }
  return out;
}

function checkbox(x, y, label, checked, options = {}) {
  const fill = options.disabled ? c.disabledFill : c.card;
  const stroke = checked ? c.accent : c.borderStrong;
  let out = rect(x, y, 13, 13, fill, 1, stroke, 1);
  if (checked) {
    out += `<path d="M${x + 2.5} ${y + 6.7}l2.6 2.5 5.2-6" fill="none" stroke="${c.accent}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`;
  }
  out += text(x + 20, y + 11, label, { size: options.size ?? 12.5, fill: options.disabled ? c.disabledText : c.text });
  return out;
}

function selectField(x, y, w, label, value) {
  let out = text(x, y, label, { size: 11.5, fill: c.body });
  out += rect(x, y + 5, w, 27, "#e7e9e7", 4, c.border, 1);
  out += text(x + 9, y + 23, value, { size: 12.5, fill: c.text });
  out += `<path d="M${x + w - 17} ${y + 15}l5 5 5-5" fill="none" stroke="#465450" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>`;
  return out;
}

function numericControl(x, y, label, value, suffix, labelWidth = 123) {
  let out = text(x, y + 17, `${label} · ${value} ${suffix}`, { size: 11.5, fill: c.body });
  const controlX = x + labelWidth;
  out += rect(controlX, y, 42, 24, "#e7e9e7", 2, c.border, 1);
  out += text(controlX + 17, y + 16, String(value), { size: 12, fill: c.text, anchor: "middle" });
  out += `<path d="M${controlX + 31} ${y + 8}l3 3 3-3 M${controlX + 31} ${y + 17}l3-3 3 3" fill="none" stroke="#5e6e68" stroke-width="1" stroke-linecap="round" stroke-linejoin="round"/>`;
  return out;
}

function selectable(x, y, w, label, active = false) {
  let out = rect(x, y, w, 26, active ? c.accentFill : c.card, 4, active ? c.accent : c.border, 1);
  out += text(x + w / 2, y + 17, label, { size: 12, fill: active ? "#4c6b28" : c.text, weight: active ? 550 : 400, anchor: "middle" });
  return out;
}

let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">`;
// Preserve the actual native shell from the matched baseline capture.
svg += rect(76, 78, 1844, 954, c.page);
svg += line(76, 78, 1910, 78, c.shellLine, 1);

// Page title and project context remain in the global toolbar only.
svg += text(98, 105, "Voix · Nettoyage et narration", { size: 20, fill: c.heading });
svg += text(98, 127, "Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée.", { size: 12.5, fill: c.body });

// Pending review: one compact, full-width decision lane.
svg += panel(84, 140, 1825, 170);
svg += text(99, 165, "À écouter et valider", { size: 18, fill: c.heading });
svg += button(1818, 149, 76, 24, "Actualiser", "normal", { size: 11.5 });
svg += text(99, 186, "Cet espace natif et l’espace Outils web partagent le même registre de décisions. Une validation dans l’un apparaît automatiquement dans l’autre.", { size: 11.5, fill: c.body });
svg += panel(98, 197, 1797, 91, { fill: "#fffef9", stroke: c.border });
svg += rect(99, 205, 3, 75, c.warning);
svg += text(113, 219, "Narration complète · Voix féminine · Vivienne", { size: 12.5, weight: 600 });
svg += text(113, 239, "L’agent attend votre choix.", { size: 11.5, fill: c.warning, weight: 550 });
svg += text(113, 263, "Narration complète · Voix féminine · Vivienne · v1.mp3", { size: 11.5, fill: c.body });
svg += text(387, 263, "61.92 s", { size: 11.5, fill: c.body });
svg += button(444, 247, 153, 25, "Écouter dans Desktop", "normal", { size: 11.5, play: true });
svg += button(1576, 247, 139, 25, "Valider ce choix", "normal", { size: 11.5 });
svg += button(1722, 247, 164, 25, "Écarter ce choix", "normal", { size: 11.5 });
svg += text(113, 282, "189 repères mot par mot pour 191 mots selon l’audit canonique. Le compteur de mots du service Edge TTS (192) diffère de l’audit canonique (191); l’empreinte, le nombre de caractères et les paragraphes correspondent exactement au texte source. Ne pas utiliser le SRT provisoire dans le montage.", { size: 10.2, fill: c.warning });
svg += text(96, 331, "›  Décisions synchronisées (3)", { size: 12, fill: c.text });

// Primary workbench: text area and settings are peers in one full-width task.
svg += panel(84, 342, 1825, 326);
svg += text(100, 369, "Narration Edge TTS", { size: 19, fill: c.heading });
svg += text(100, 390, "Le texte reste local jusqu’à la génération confirmée; prépare une demande, vérifie les dépendances puis lance un profil à la fois.", { size: 11.5, fill: c.body });
svg += text(100, 415, "Étape", { size: 12, fill: c.body });
svg += selectable(146, 397, 122, "Audition courte", true);
svg += selectable(274, 397, 146, "Narration complète", false);
svg += checkbox(444, 404, "Comparer les quatre profils en une seule audition batch", false, { size: 11.5 });

// Left: text composition receives the largest area.
svg += text(100, 449, "Texte d’audition représentatif", { size: 12.5, weight: 600 });
svg += text(100, 466, "Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix avant de préparer la narration complète.", { size: 10.5, fill: c.body });
svg += rect(100, 475, 1090, 114, c.field, 3, c.border, 1);
svg += text(109, 496, "Ouverture + passage chiffré à écouter…", { size: 12, fill: "#99a6a2" });
svg += text(100, 606, "0 / 1500 caractères · 0 mots · le texte est conservé dans la demande Desktop locale.", { size: 10, fill: c.body });

// Right: selectors, six real numeric fields, and state-accurate disabled actions.
svg += panel(1210, 429, 684, 181, { fill: "#fcfdf9", stroke: c.border });
svg += selectField(1225, 440, 188, "Langue", "auto");
svg += selectField(1435, 440, 188, "Voix", "female");
svg += selectField(1645, 440, 232, "Profil", "natural");
svg += text(1225, 495, "Réglages vocaux", { size: 12, weight: 550 });
svg += numericControl(1225, 503, "Cadence", 2, "%", 109);
svg += numericControl(1535, 503, "Tonalité", 0, "Hz", 109);
svg += numericControl(1225, 532, "Volume", 0, "%", 109);
svg += numericControl(1535, 532, "Graves", 0, "dB", 109);
svg += numericControl(1225, 561, "Présence", 0, "dB", 109);
svg += numericControl(1535, 561, "Brillance", 0, "dB", 109);
svg += button(100, 624, 270, 27, "Préparer l’audition et le précontrôle", "disabled", { size: 11 });
svg += button(380, 624, 269, 27, "Passer à la génération Edge TTS >", "disabled", { size: 11 });

// Secondary workbench: local recording tools now occupy their own full-width row.
svg += text(98, 694, "Traitement d’un enregistrement local", { size: 16, fill: c.heading, weight: 550 });
svg += panel(84, 704, 899, 160);
svg += text(100, 728, "Créer deux versions de ma voix", { size: 15, fill: c.heading, weight: 550 });
svg += text(100, 747, "Choisis ta prise : Desktop crée les deux MP3 et garde l’original intact. Les réglages sont déjà prêts à partir des exemples que tu as validés.", { size: 10.5, fill: c.body });
svg += checkbox(100, 761, "Voix plus grave", true, { size: 11.5 });
svg += checkbox(220, 761, "Voix plus claire", true, { size: 11.5 });
svg += button(100, 784, 186, 25, "Choisir un enregistrement…", "normal", { size: 11 });
svg += button(296, 784, 185, 25, "Choisir le dossier de sortie…", "disabled", { size: 10.5 });
svg += text(100, 829, "Aucun enregistrement sélectionné.", { size: 11, fill: c.body });
svg += text(100, 845, "MP3 · 192 kbit/s · pauses et vitesse conservées · aucun fichier existant remplacé.", { size: 9.5, fill: c.muted });
svg += button(780, 826, 186, 26, "Créer les deux versions", "disabled", { size: 11 });

svg += panel(997, 704, 912, 43);
svg += text(1014, 730, "›  Nettoyer un enregistrement sans changer le timbre · outil avancé", { size: 12.5, fill: c.text });
svg += panel(997, 755, 912, 109);
svg += text(1014, 780, "Actions natives déjà raccordées", { size: 12.5, fill: c.heading, weight: 550 });
svg += text(1014, 797, "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.", { size: 10, fill: c.body });
svg += button(1014, 811, 878, 37, "Nettoyer un fichier audio local", "normal", { size: 12 });

// Conditional profile result and audition panels are absent in the verified empty state.
svg += panel(84, 876, 1825, 145);
svg += text(100, 900, "Historique et comparaison simultanée", { size: 15, fill: c.heading, weight: 550 });
svg += text(100, 918, "Sélectionne de deux à quatre auditions Edge TTS déjà enregistrées dans ce projet. Le comparatif reprend leurs fichiers vérifiés et ne lance aucune nouvelle synthèse.", { size: 10, fill: c.body });
svg += text(100, 945, "Aucune audition enregistrée n’est disponible pour ce projet.", { size: 11, fill: c.body });
svg += text(100, 987, "0 audition(s) sélectionnée(s)", { size: 10.5, fill: c.body });
svg += button(276, 968, 167, 27, "Préparer le comparatif", "disabled", { size: 10.5 });
svg += button(451, 968, 187, 27, "Tout écouter en même temps", "disabled", { size: 10.5 });
svg += button(646, 968, 100, 27, "Arrêter tout", "disabled", { size: 10.5 });
svg += button(754, 968, 150, 27, "Fermer les lecteurs", "disabled", { size: 10.5 });

// Scroll thumb indicates the full page remains vertically scrollable.
svg += rect(1910, 82, 8, 946, "#eef1eb", 2);
svg += rect(1912, 85, 4, 690, "#bdc8c0", 2);
svg += `</svg>`;

const base = await sharp(basePath).png().toBuffer();
await sharp(base)
  .composite([{ input: Buffer.from(svg), left: 0, top: 0 }])
  .png()
  .toFile(outputPath);

process.stdout.write(`${outputPath}\n`);
