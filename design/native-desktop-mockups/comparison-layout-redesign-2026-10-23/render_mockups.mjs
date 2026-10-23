import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.dirname(fileURLToPath(import.meta.url));
const projectId = "projet-3f424433-6d23-4ac7-8b78-56d34be295d7";
const draftId = "94D1C057-99FA-46BF-50E5-D052FBC705";
const escapeXml = (value) => String(value)
  .replaceAll("&", "&amp;")
  .replaceAll("<", "&lt;")
  .replaceAll(">", "&gt;")
  .replaceAll('"', "&quot;");

const rect = (x, y, w, h, fill, stroke = "none", rx = 0, extra = "") =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${fill}" stroke="${stroke}" ${extra}/>`;
const text = (x, y, value, size = 12, color = "#34423E", weight = 400, extra = "") =>
  `<text x="${x}" y="${y}" font-family="Segoe UI,Arial,sans-serif" font-size="${size}" font-weight="${weight}" fill="${color}" ${extra}>${escapeXml(value)}</text>`;
const line = (x1, y1, x2, y2, color = "#D9E1DA", width = 1) =>
  `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="${width}"/>`;
const button = (x, y, w, h, label, opts = {}) => {
  const { fill = "#F8FAF7", stroke = "#CBD6CE", color = "#35433F", size = 11, weight = 500, disabled = false, lines = [label] } = opts;
  const textColor = disabled ? "#89958F" : color;
  const lineHeight = size + 2;
  const firstY = y + h / 2 - ((lines.length - 1) * lineHeight) / 2 + size * 0.34;
  return rect(x, y, w, h, fill, stroke, 5) + lines.map((lineText, index) => text(x + w / 2, firstY + index * lineHeight, lineText, size, textColor, weight, 'text-anchor="middle"')).join("");
};
const badge = (x, y, label, opts = {}) => {
  const { fill = "#E8F1E8", color = "#2C6655", w = Math.max(54, label.length * 6.2 + 18) } = opts;
  return rect(x, y, w, 22, fill, "none", 11) + text(x + w / 2, y + 15, label, 10, color, 600, 'text-anchor="middle"');
};

function shell(panelOpen) {
  const contentRight = panelOpen ? 496 : 1280;
  // This SVG is a transparent overlay. The renderer composites it over the matching live capture.
  const s = rect(75, 78, contentRight - 75, 742, "#F7F9F5");
  return { s, contentRight };
}

function stepItem(x, y, w, number, label, active, detail = "") {
  let s = rect(x, y, w, 62, active ? "#EAF2E8" : "#FFFFFF", active ? "#89A891" : "#D9E1D9", 7, active ? 'stroke-width="1.5"' : "");
  s += badge(x + 10, y + 11, number, active ? { w: 31, fill: "#316A55", color: "#FFFFFF" } : { w: 31, fill: "#F0F3EF", color: "#687A73" });
  s += text(x + 50, y + 25, label, 12, active ? "#244E3E" : "#53645D", active ? 650 : 500);
  if (detail) s += text(x + 50, y + 44, detail, 9.5, "#7B8982", 400);
  return s;
}

function stepTile(x, y, w, number, label, active) {
  const labelLines = label === "Données & récit" ? ["Données &", "récit"] : label === "CapCut & résultats" ? ["CapCut &", "résultats"] : [label];
  let s = rect(x, y, w, 35, active ? "#EAF2E8" : "#FFFFFF", active ? "#89A891" : "#D9E1D9", 6, active ? 'stroke-width="1.4"' : "");
  s += text(x + 10, y + 22, number, 10, active ? "#2C6655" : "#78847E", 650);
  s += labelLines.map((lineText, i) => text(x + 34, y + 15 + i * 12, lineText, 10.5, active ? "#244E3E" : "#53645D", active ? 650 : 500)).join("");
  return s;
}

function sourceCard(x, y, w, role, compact) {
  const title = `Source ${role}`;
  const choose = `Choisir la vidéo ${role}…`;
  const importLabel = `Importer ${role} dans Desktop…`;
  const measure = `Mesurer ${role} avec FFprobe`;
  let s = rect(x, y, w, compact ? 171 : 322, "#FFFFFF", "#D5DFD6", 9);
  s += text(x + 14, y + 24, title, compact ? 13 : 15, "#253B34", 650);
  s += badge(x + w - 94, y + 10, role === "A" ? "VIDÉO A" : "VIDÉO B", { w: 78, fill: "#EEF3EB", color: "#466450" });
  s += text(x + 14, y + (compact ? 42 : 48), "Aucune vidéo correspondante dans le registre.", compact ? 9.5 : 10, "#697972", 400);
  s += rect(x + 12, y + (compact ? 50 : 59), w - 24, 30, "#FFFFFF", "#CFD9D0", 5);
  s += text(x + 22, y + (compact ? 69 : 79), `Choisir la source ${role} du registre…`, compact ? 10.5 : 11, "#55675F", 500);
  s += text(x + 12, y + (compact ? 93 : 105), "Tu peux aussi choisir un fichier Windows ci-dessous.", compact ? 9 : 9.5, "#7B8881", 400);
  if (compact) {
    const gap = 6, bw = (w - 24 - gap) / 2;
    s += button(x + 12, y + 103, bw, 29, choose, { size: 9.2 });
    s += button(x + 12 + bw + gap, y + 103, bw, 29, importLabel, { size: 9 });
    s += button(x + 12, y + 137, w - 24, 27, measure, { size: 9.6 });
  } else {
    const gap = 8, bw = (w - 24 - gap) / 2;
    s += button(x + 12, y + 116, bw, 35, choose, { size: 10.2 });
    s += button(x + 12 + bw + gap, y + 116, bw, 35, importLabel, { size: 10.2 });
    s += button(x + 12, y + 159, w - 24, 34, measure, { size: 10.5 });
    s += line(x + 12, y + 207, x + w - 12, y + 207, "#E6EBE6");
    s += text(x + 12, y + 225, "Détails de la source", 10, "#53655E", 600);
    s += text(x + 12, y + 243, "Libellé · Chemin local · Nom de fichier · URL canonique", 9.2, "#6D7C75", 400);
    s += text(x + 12, y + 259, "Identifiant vidéo · Créateur · Titre source · SHA-256", 9.2, "#6D7C75", 400);
    s += text(x + 12, y + 275, "Plateforme · Position · Statut · Durée source (s) · Largeur · Hauteur", 8.7, "#6D7C75", 400);
    s += text(x + 12, y + 294, "Notes de la source", 9.2, "#6D7C75", 400);
  }
  return s;
}

function makeMockup(panelOpen) {
  const { s: shellSvg, contentRight } = shell(panelOpen);
  let s = shellSvg;
  const mainX = 75, pageX = panelOpen ? 84 : 94, pageRight = contentRight - (panelOpen ? 10 : 16);
  const pageW = pageRight - pageX;
  const isWide = pageW >= 900;
  s += text(pageX, 104, "Comparaison vidéo A + vidéo B", isWide ? 25 : 20, "#283B34", 650);
  if (isWide) {
    s += text(pageX, 126, "Prépare la timeline comparative. Le précontrôle et l’ajout CapCut sont des actions séparées : seules les sources déjà présentes dans le brouillon lié peuvent être réutilisées, sans importer de nouveaux médias vidéo.", 10.6, "#64756E", 400);
  } else {
    s += text(pageX, 124, "Prépare la timeline comparative. Le précontrôle et l’ajout CapCut sont des", 9.7, "#64756E", 400);
    s += text(pageX, 138, "actions séparées : seules les sources déjà présentes dans le brouillon lié", 9.7, "#64756E", 400);
    s += text(pageX, 152, "peuvent être réutilisées, sans importer de nouveaux médias vidéo.", 9.7, "#64756E", 400);
  }

  const contextY = isWide ? 156 : 166;
  const contextH = isWide ? 58 : 85;
  s += rect(pageX, contextY, pageW, contextH, "#FFFFFF", "#D6DFD7", 7);
  s += text(pageX + 12, contextY + 18, "Une minute pour commencer", isWide ? 13 : 11.3, "#2F4039", 650);
  if (isWide) {
    s += text(pageX + 12, contextY + 36, `projectId : ${projectId} · révision comparaison : 1`, 9.4, "#697872", 400);
    s += text(pageX + 12, contextY + 51, `draftId CapCut lié : ${draftId}`, 9.2, "#697872", 400);
    s += button(pageRight - 176, contextY + 13, 163, 32, "Changer de projet actif…", { size: 10.5 });
  } else {
    s += button(pageRight - 127, contextY + 6, 115, 26, "Changer de projet actif…", { size: 7.8, lines: ["Changer de projet", "actif…"] });
    s += text(pageX + 12, contextY + 39, `projectId : ${projectId}`, 9, "#697872", 400);
    s += text(pageX + 12, contextY + 55, "révision comparaison : 1", 9, "#697872", 400);
    s += text(pageX + 12, contextY + 72, `draftId CapCut lié : ${draftId}`, 9, "#697872", 400);
  }

  const actionY = contextY + contextH + 8;
  if (isWide) {
    s += button(pageX, actionY, 233, 34, "Enregistrer le brouillon dans le projet", { size: 10, disabled: true, fill: "#EEF1EE" });
    s += button(pageX + 241, actionY, 183, 34, "Exporter manifeste et plan", { size: 10.2 });
    s += button(pageX + 432, actionY, 231, 34, "Recharger explicitement le projet actif", { size: 9.8 });
    s += badge(pageX + 675, actionY + 6, "Fiche enregistrée · révision 1", { w: 177, fill: "#E8F1E8", color: "#2C6655" });
    s += text(pageX, actionY + 50, "Fiche chargée depuis la révision 1.", 10, "#39835F", 500);
  } else {
    const gap = 4, bw = (pageW - 2 * gap) / 3;
    s += button(pageX, actionY, bw, 38, "Enregistrer le brouillon dans le projet", { size: 7.7, disabled: true, fill: "#EEF1EE", lines: ["Enregistrer le brouillon", "dans le projet"] });
    s += button(pageX + bw + gap, actionY, bw, 38, "Exporter manifeste et plan", { size: 7.9, lines: ["Exporter manifeste", "et plan"] });
    s += button(pageX + (bw + gap) * 2, actionY, bw, 38, "Recharger explicitement le projet actif", { size: 7.5, lines: ["Recharger explicitement", "le projet actif"] });
    s += text(pageX, actionY + 51, "Fiche enregistrée · révision 1", 9, "#377354", 500);
    s += text(pageX, actionY + 65, "Fiche chargée depuis la révision 1.", 9, "#39835F", 500);
  }

  const workY = actionY + (isWide ? 66 : 78);
  if (isWide) {
    const railX = pageX, railW = 176, contentX = railX + railW + 16, contentW = pageRight - contentX;
    s += rect(railX, workY, railW, 394, "#F1F5EF", "#D8E1D8", 9);
    s += text(railX + 13, workY + 23, "PARCOURS", 9, "#77867D", 700, 'letter-spacing="1.1"');
    s += stepItem(railX + 9, workY + 35, railW - 18, "01", "Sources", true, "Associer les vidéos A et B");
    s += stepItem(railX + 9, workY + 104, railW - 18, "02", "Séquence", false, "Modèle et timeline");
    s += stepItem(railX + 9, workY + 173, railW - 18, "03", "Données & récit", false, "Prix, textes et son");
    s += stepItem(railX + 9, workY + 242, railW - 18, "04", "CapCut & résultats", false, "Précontrôle et exports");
    s += text(contentX, workY + 22, "Sources", 18, "#294339", 650);
    s += text(contentX, workY + 41, "Sélectionne A et B dans le registre du projet ou choisis un fichier Windows.", 10.2, "#6B7A73", 400);
    const gap = 12, cardW = (contentW - gap) / 2, cardY = workY + 54;
    s += sourceCard(contentX, cardY, cardW, "A", false);
    s += sourceCard(contentX + cardW + gap, cardY, cardW, "B", false);
    s += rect(contentX, workY + 386, contentW, 70, "#FFFFFF", "#D8E1D8", 8);
    s += text(contentX + 13, workY + 406, "ÉTAPE SUIVANTE · SÉQUENCE", 8.7, "#77867D", 700, 'letter-spacing="0.7"');
    s += text(contentX + 13, workY + 429, "Plein écran puis comparaison", 12, "#33483D", 600);
    s += text(contentX + 300, workY + 429, "1080 × 1920 · 30 i/s · comparateur actif", 10, "#66766E", 500);
    s += text(contentX + 13, workY + 447, "Réglages et plan complet dans l’étape Séquence.", 9, "#7A877F", 400);
  } else {
    const gap = 6, tileW = (pageW - gap) / 2;
    s += stepTile(pageX, workY, tileW, "01", "Sources", true);
    s += stepTile(pageX + tileW + gap, workY, tileW, "02", "Séquence", false);
    s += stepTile(pageX, workY + 40, tileW, "03", "Données & récit", false);
    s += stepTile(pageX + tileW + gap, workY + 40, tileW, "04", "CapCut & résultats", false);
    const cardsY = workY + 88;
    s += sourceCard(pageX, cardsY, pageW, "A", true);
    s += sourceCard(pageX, cardsY + 177, pageW, "B", true);
  }
  return `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="820" viewBox="0 0 1280 820">${s}</svg>`;
}

await mkdir(root, { recursive: true });
await writeFile(path.join(root, "after-panel-hidden.svg"), makeMockup(false), "utf8");
await writeFile(path.join(root, "after-panel-visible.svg"), makeMockup(true), "utf8");
process.stdout.write("Generated after-panel-hidden.svg and after-panel-visible.svg\n");
