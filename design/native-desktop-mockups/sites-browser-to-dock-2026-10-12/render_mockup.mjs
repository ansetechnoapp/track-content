import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import sharp from "sharp";

const root = path.resolve(import.meta.dirname, "../../..");
const folder = path.join(root, "design/native-desktop-mockups/sites-browser-to-dock-2026-10-12");
const baseline = await readFile(path.join(folder, "baseline/sites-library-closed.png"));
const encoded = baseline.toString("base64");
const W = 1920;
const H = 1058;
const C = {
  bg: "#f5f7ef",
  panel: "#fbfcf7",
  inset: "#ecf1e8",
  line: "#cbd8ca",
  text: "#2b3b3a",
  muted: "#7b8b89",
  accent: "#5b811d",
  accentFill: "#e3efce",
  disabled: "#eef0ed",
};

function text(x, y, value, size = 14, color = C.text, weight = 400) {
  return `<text x="${x}" y="${y}" font-family="Segoe UI,Arial,sans-serif" font-size="${size}" font-weight="${weight}" fill="${color}">${value}</text>`;
}
function rect(x, y, w, h, fill = C.panel, stroke = C.line, radius = 7) {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}" stroke="${stroke}"/>`;
}
function button(x, y, w, label, active = false, disabled = false) {
  const fill = disabled ? C.disabled : active ? C.accentFill : C.bg;
  const color = disabled ? "#9da7a2" : active ? C.accent : C.text;
  return `${rect(x, y, w, 34, fill, C.line, 5)}${text(x + 12, y + 22, label, 13, color, active ? 600 : 400)}`;
}
function card(x, y, w, h, title, body) {
  return `${rect(x, y, w, h)}${text(x + 20, y + 32, title, 18, C.text, 600)}<line x1="${x + 20}" y1="${y + 50}" x2="${x + w - 20}" y2="${y + 50}" stroke="${C.line}"/>${body}`;
}
function mediaCard(x, y, w) {
  const fieldW = Math.max(160, w - 138);
  let s = text(x + 20, y + 82, "Fournisseur d’agent", 13, C.muted);
  s += `${rect(x + 174, y + 61, 146, 34, C.bg)}${text(x + 188, y + 83, "Pexels  ▾", 13)}`;
  s += text(x + 20, y + 127, "clé API absente", 12, C.muted);
  s += `${rect(x + 20, y + 143, fieldW, 34, "#ffffff")}${text(x + 31, y + 165, "clé API", 13, "#a0aaa6")}`;
  s += button(x + 28 + fieldW, y + 143, 85, "Enregistrer");
  s += button(x + 20, y + 189, 220, "Supprimer la clé enregistrée");
  s += `<line x1="${x + 20}" y1="${y + 242}" x2="${x + w - 20}" y2="${y + 242}" stroke="${C.line}"/>`;
  s += text(x + 20, y + 273, "Recherche média par API officielle", 14, C.text, 600);
  s += `${rect(x + 20, y + 290, 120, 34, C.bg)}${text(x + 34, y + 312, "Vidéos  ▾", 13)}`;
  s += `${rect(x + 20, y + 339, w - 40, 36, "#ffffff")}${text(x + 32, y + 362, "termes de recherche", 13, "#a0aaa6")}`;
  s += button(x + 20, y + 391, 190, "Rechercher via l’API", false, true);
  s += text(x + 20, y + 455, "Les recherches apparaissent dans « Tâches ».", 12, C.muted);
  return card(x, y, w, 515, "Recherche de médias", s);
}
function tasksCard(x, y, w) {
  const body = text(x + 20, y + 83, "Aucune tâche pour ce projet.", 13, C.muted)
    + text(x + 20, y + 125, "Les recherches et téléchargements apparaîtront ici.", 13, C.muted);
  return card(x, y, w, 515, "Tâches", body);
}
function browserDock(x, y, w, h) {
  let s = `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${C.bg}" stroke="${C.line}"/>`;
  s += `${rect(x + 10, y + 7, 88, 34, C.bg)}${text(x + 28, y + 29, "Accueil", 13, C.muted)}`;
  s += `${rect(x + 106, y + 7, 122, 34, C.accentFill, C.accent)}${text(x + 121, y + 29, "Navigateur  ×", 13, C.accent, 600)}`;
  s += button(x + w - 119, y + 7, 32, "+");
  s += text(x + 20, y + 77, "Navigateur intégré", 18, C.text, 600);
  s += text(x + 20, y + 100, "Ouvre un favori ou saisis une adresse HTTP/HTTPS.", 11, C.muted);
  s += text(x + 20, y + 133, "Favoris", 12, C.muted);
  s += `${rect(x + 76, y + 116, 96, 32, C.bg)}${text(x + 87, y + 137, "Meta AI ▾", 12)}`;
  s += button(x + 180, y + 116, 35, "☆");
  s += button(x + 222, y + 116, 64, "Gérer");
  s += button(x + 293, y + 116, 74, "Ouvrir");
  s += button(x + 374, y + 116, 30, "←");
  s += button(x + 409, y + 116, 30, "→");
  s += button(x + 444, y + 116, 30, "↻");
  s += `${rect(x + 20, y + 158, w - 100, 36, "#ffffff")}${text(x + 31, y + 181, "Adresse de destination · https://exemple.com", 12, "#a0aaa6")}`;
  s += button(x + w - 70, y + 158, 50, "Aller");
  s += text(x + 20, y + 214, "Navigation sur tous les domaines en HTTP ou HTTPS.", 11, C.muted);
  s += rect(x + 12, y + 230, w - 24, h - 242, C.inset, C.line, 5);
  s += `<text x="${x + w / 2}" y="${y + h / 2 + 12}" text-anchor="middle" font-family="Segoe UI,Arial,sans-serif" font-size="14" fill="${C.muted}">Choisis un favori ou saisis une adresse Web.</text>`;
  return s;
}

async function render(outFile, dockOpen) {
  const dockW = dockOpen ? 480 : 0;
  const right = W - dockW;
  const mainX = 96;
  const contentW = right - mainX - 24;
  const gap = 18;
  const colW = (contentW - gap) / 2;
  let body = `<image href="data:image/png;base64,${encoded}" width="${W}" height="${H}"/>`;
  body += `<rect x="75" y="40" width="${W - 75}" height="${H - 40}" fill="${C.bg}"/>`;
  body += text(84, 66, "Sites et médias", 21, C.text, 500);
  body += text(84, 91, "Recherche de vidéos et d’images pour le projet actif.", 13, C.muted);
  body += `${rect(84, 103, contentW + 12, 30, C.accentFill, "#d0dfb5", 5)}${text(97, 123, "Navigateur, favoris et sélection Flow : panneau droit → Navigateur (dans « + » s’il est fermé).", 12, C.accent, 500)}`;
  body += mediaCard(mainX, 148, colW);
  body += tasksCard(mainX + colW + gap, 148, colW);
  if (dockOpen) body += browserDock(right, 40, dockW, H - 40);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${body}</svg>`;
  const svgPath = path.join(folder, dockOpen ? "proposed-sites-browser-docked.svg" : "proposed-sites-media-workspace.svg");
  await writeFile(svgPath, svg, "utf8");
  await sharp(Buffer.from(svg)).png().toFile(path.join(folder, outFile));
}

await render("proposed-sites-media-workspace.png", false);
await render("proposed-sites-browser-docked.png", true);
console.log(JSON.stringify({ width: W, height: H, output: folder, states: ["dock-closed", "dock-browser-open"] }));
