import { writeFileSync, unlinkSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = dirname(fileURLToPath(import.meta.url));
const projectId = "projet-3f424433-6d23-4ac7-8b78-56d34be295d7";
const draftId = "94D1C057-99FA-46FE-BF50-E5D052FBC705";
const palette = {
  canvas: "#f5f7f1",
  card: "#ffffff",
  border: "#d0d9d0",
  text: "#394845",
  muted: "#687773",
  faint: "#86928e",
  accent: "#688a55",
  accentBg: "#edf3e7",
  disabled: "#edf0ec",
  disabledText: "#98a19e",
  error: "#cf3434",
  errorBg: "#fff1ef",
};

function esc(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function rect(x, y, w, h, fill = palette.card, stroke = palette.border, rx = 10, extra = "") {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${fill}" stroke="${stroke}" stroke-width="1" ${extra}/>`;
}

function text(x, y, value, size = 12, color = palette.text, weight = 400, extra = "") {
  return `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}px" font-weight="${weight}" fill="${color}" ${extra}>${esc(value)}</text>`;
}

function lines(x, y, values, size = 11, color = palette.muted, lineHeight = 14, weight = 400) {
  return values.map((value, index) => text(x, y + index * lineHeight, value, size, color, weight)).join("");
}

function button(x, y, w, h, label, { disabled = false, font = 11, fill, border } = {}) {
  const bg = fill ?? (disabled ? palette.disabled : palette.card);
  const edge = border ?? palette.border;
  const fg = disabled ? palette.disabledText : palette.text;
  return rect(x, y, w, h, bg, edge, 3) + text(x + w / 2, y + h / 2 + font * 0.35, label, font, fg, 400, `text-anchor="middle"`);
}

function combo(x, y, w, h, label) {
  return rect(x, y, w, h, "#f4f5f2", "#cbd3cb", 3)
    + text(x + 11, y + h / 2 + 4, label, 11, palette.text)
    + `<path d="M ${x + w - 18} ${y + h / 2 - 2} l 5 6 l 5 -6" fill="none" stroke="#56645f" stroke-width="1.5"/>`;
}

function stage(x, y, label, title, width) {
  return `<circle cx="${x + 23}" cy="${y + 24}" r="14" fill="${palette.accentBg}" stroke="#c8d7bf"/>`
    + text(x + 23, y + 28, label.slice(0, 2), 9, palette.accent, 700, `text-anchor="middle"`)
    + text(x + 46, y + 20, label.slice(4), 9, palette.accent, 700, `letter-spacing=".7"`)
    + text(x + 20, y + 51, title, 14, palette.text, 600);
}

function workspaceOverlay(workspaceWidth) {
  return `<rect x="76" y="78" width="${workspaceWidth}" height="742" fill="${palette.canvas}"/>`;
}

function afterWide() {
  let body = workspaceOverlay(1204);
  body += text(96, 103, "Captures vidéo", 18, palette.text, 400);
  body += text(96, 126, "Crée des planches JPEG, une timeline et un brief éditorial depuis une vidéo du brouillon CapCut lié.", 12, palette.muted);

  body += rect(88, 142, 1164, 42, palette.errorBg, "#f0cfca", 5);
  body += text(106, 168, "Le pont des scripts agents ne répond plus.", 11, palette.error, 500);
  body += button(1026, 150, 208, 27, "Actualiser l’historique", { font: 10 });

  const y = 196;
  body += rect(88, y, 1164, 326, palette.card, palette.border, 12);
  body += `<path d="M 476 ${y + 18} V ${y + 308} M 864 ${y + 18} V ${y + 308}" stroke="${palette.border}" stroke-width="1"/>`;
  const x1 = 112, x2 = 500, x3 = 888;
  body += stage(x1, y + 8, "01 · SOURCE", "Contexte du projet", 340);
  body += text(x1, y + 80, "projectId ·", 10, palette.muted, 500);
  body += text(x1, y + 99, projectId, 9.5, palette.text, 500);
  body += text(x1, y + 126, "draftId CapCut ·", 10, palette.muted, 500);
  body += text(x1, y + 145, draftId, 9.5, palette.text, 500);
  body += button(x1, y + 176, 336, 34, "Actualiser les vidéos CapCut");
  body += lines(x1, y + 240, ["La source est toujours résolue depuis le brouillon lié;", "aucun chemin de fichier n’est accepté."], 9, palette.muted, 13);

  body += stage(x2, y + 8, "02 · RÉGLAGES", "Paramètres de capture", 340);
  body += text(x2, y + 82, "Sélection", 10, palette.muted, 500);
  body += combo(x2 + 76, y + 63, 280, 30, "Intervalle régulier");
  body += text(x2, y + 123, "Secondes entre les captures", 9.5, palette.muted, 500);
  body += rect(x2 + 260, y + 102, 76, 30, "#f4f5f2", "#cbd3cb", 3);
  body += text(x2 + 298, y + 122, "2.0", 11, palette.text, 400, `text-anchor="middle"`);
  body += text(x2, y + 164, "Captures par planche", 10, palette.muted, 500);
  body += combo(x2 + 154, y + 145, 86, 30, "6");
  body += lines(x2, y + 205, [
    "Le précontrôle valide la vidéo CapCut sélectionnée, les paramètres",
    "et la commande allowlistée. Le moteur revérifie le fichier, le",
    "décodage et FFmpeg avant l’extraction; un bail de rendu partagé",
    "est réservé pour toute la tâche.",
  ], 8.5, palette.muted, 13);

  body += stage(x3, y + 8, "03 · LANCEMENT", "Valider et démarrer", 340);
  body += button(x3, y + 79, 336, 34, "Valider les paramètres", { disabled: true });
  body += rect(x3, y + 133, 14, 14, palette.card, "#c7d0c8", 2);
  body += text(x3 + 23, y + 145, "Confirmer le rendu local", 10, palette.text);
  body += button(x3, y + 164, 336, 36, "Démarrer les captures", { disabled: true });

  body += rect(88, 540, 1164, 142, palette.card, palette.border, 12);
  body += text(108, 566, "OUTILS LOCAUX", 10, palette.accent, 700, `letter-spacing=".45"`);
  body += text(108, 590, "Contrôles vidéo disponibles", 14, palette.text, 500);
  body += button(108, 605, 250, 30, "Vérifier les outils vidéo");
  body += button(108, 644, 250, 30, "Ouvrir le préflight vidéo");
  body += `<path d="M 466 554 V 668" stroke="${palette.border}" stroke-width="1"/>`;
  body += text(492, 566, "Actions natives déjà raccordées", 14, palette.text, 500);
  body += lines(492, 584, ["Les formulaires utilisent les entrées et précontrôles du registre partagé;", "les écritures et rendus nécessitent une confirmation Desktop."], 8, palette.muted, 12);
  body += button(492, 610, 736, 27, "video.tools-check", { font: 9.5 });
  body += button(492, 645, 736, 27, "video.preflight", { font: 9.5 });
  body += text(88, 708, "Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.", 9, palette.faint);
  return svg(body);
}

function afterNarrow() {
  let body = workspaceOverlay(420);
  body += text(84, 100, "Captures vidéo", 18, palette.text, 400);
  body += text(84, 122, "Crée des planches JPEG, une timeline et un brief éditorial", 11, palette.muted);
  body += text(84, 136, "depuis une vidéo du brouillon CapCut lié.", 11, palette.muted);
  const x = 84, w = 400, right = x + w;
  body += rect(x, 145, w, 42, palette.errorBg, "#f0cfca", 5);
  body += text(x + 14, 171, "Le pont des scripts agents ne répond plus.", 10, palette.error, 500);
  body += button(x + 257, 152, 129, 27, "Actualiser l’historique", { font: 8.2 });

  body += rect(x, 197, w, 503, palette.card, palette.border, 12);
  body += `<path d="M ${x + 18} 368 H ${right - 18} M ${x + 18} 579 H ${right - 18}" stroke="${palette.border}" stroke-width="1"/>`;

  body += stage(x + 20, 201, "01 · SOURCE", "Contexte du projet", w - 40);
  body += text(x + 20, 278, `projectId · ${projectId}`, 8.7, palette.text, 500);
  body += text(x + 20, 296, `draftId CapCut · ${draftId}`, 8.7, palette.text, 500);
  body += button(x + 20, 306, 360, 28, "Actualiser les vidéos CapCut", { font: 9 });
  body += lines(x + 20, 350, ["La source est toujours résolue depuis le brouillon lié;", "aucun chemin de fichier n’est accepté."], 8.3, palette.muted, 11);

  body += stage(x + 20, 370, "02 · RÉGLAGES", "Paramètres de capture", w - 40);
  body += text(x + 20, 448, "Sélection", 9.5, palette.muted, 500);
  body += combo(x + 94, 428, 286, 30, "Intervalle régulier");
  body += text(x + 20, 488, "Secondes entre les captures", 8.8, palette.muted, 500);
  body += rect(x + 258, 468, 72, 30, "#f4f5f2", "#cbd3cb", 3);
  body += text(x + 294, 488, "2.0", 10.5, palette.text, 400, `text-anchor="middle"`);
  body += text(x + 20, 529, "Captures par planche", 9.5, palette.muted, 500);
  body += combo(x + 171, 510, 86, 30, "6");
  body += lines(x + 20, 546, [
    "Le précontrôle valide la vidéo CapCut sélectionnée,",
    "les paramètres et la commande allowlistée. Le moteur",
    "revérifie le fichier, le décodage et FFmpeg avant l’extraction;",
    "un bail de rendu partagé est réservé pour toute la tâche.",
  ], 7.5, palette.muted, 7.2);

  body += stage(x + 20, 582, "03 · LANCEMENT", "Valider et démarrer", w - 40);
  body += rect(x + 20, 645, 13, 13, palette.card, "#c7d0c8", 2);
  body += text(x + 42, 656, "Confirmer le rendu local", 9, palette.text);
  body += button(x + 20, 667, 170, 27, "Valider les paramètres", { disabled: true, font: 8.4 });
  body += button(x + 210, 667, 170, 27, "Démarrer les captures", { disabled: true, font: 8.4 });

  body += rect(x, 708, w, 112, palette.card, palette.border, 12);
  body += text(x + 18, 731, "OUTILS LOCAUX", 9, palette.accent, 700, `letter-spacing=".4"`);
  body += `<path d="M ${x + 200} 739 V 809" stroke="${palette.border}" stroke-width="1"/>`;
  body += text(x + 18, 751, "Contrôles vidéo disponibles", 8.8, palette.text, 600);
  body += button(x + 18, 760, 170, 24, "Vérifier les outils vidéo", { font: 8.3 });
  body += button(x + 18, 790, 170, 24, "Ouvrir le préflight vidéo", { font: 8.1 });
  body += text(x + 212, 751, "Actions natives déjà raccordées", 8.3, palette.text, 600);
  body += button(x + 212, 760, 170, 24, "video.tools-check", { font: 8.3 });
  body += button(x + 212, 790, 170, 24, "video.preflight", { font: 8.3 });
  return svg(body);
}

function svg(body) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="820" viewBox="0 0 1280 820">${body}</svg>`;
}

function render(name, backgroundPath, content) {
  const svgPath = join(dir, `${name}.svg`);
  const pngPath = join(dir, `${name}.png`);
  writeFileSync(svgPath, content, "utf8");
  const overlayPath = join(dir, `${name}-overlay.png`);
  execFileSync("magick", ["-background", "none", svgPath, "-define", "png:color-type=6", overlayPath]);
  execFileSync("magick", [backgroundPath, overlayPath, "-compose", "over", "-composite", pngPath]);
  unlinkSync(overlayPath);
}

render("after-proposal-panel-hidden-1280x820", join(dir, "before-panel-hidden-live-1280x820.png"), afterWide());
render("after-proposal-panel-visible-1280x820", join(dir, "before-panel-visible-live-1280x820.png"), afterNarrow());
