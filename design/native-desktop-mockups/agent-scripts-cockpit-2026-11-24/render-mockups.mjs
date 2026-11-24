import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(directory, "../../..");
const outputNames = [
  "cockpit-large-dark-approval.png",
  "cockpit-large-light-catalogue.png",
  "cockpit-compact-dark-approval.png",
  "cockpit-large-dark-console-dry-run.png",
];

const palettes = {
  dark: {
    canvas: "#18181c",
    sidebar: "#141618",
    titlebar: "#1f1f1f",
    tabbar: "#202124",
    surface: "#202024",
    raised: "#28282e",
    input: "#16171a",
    border: "#303238",
    borderStrong: "#454850",
    text: "#f0f0f5",
    muted: "#b0b0ba",
    quiet: "#858992",
    accent: "#00c1cd",
    accentSoft: "#20373a",
    onAccent: "#06282b",
    success: "#66d19e",
    successSoft: "#20362d",
    warning: "#edbd67",
    warningSoft: "#3a3020",
    error: "#f08a87",
    errorSoft: "#3a2527",
    disabled: "#686b72",
  },
  light: {
    canvas: "#f6f7f9",
    sidebar: "#f8f9fb",
    titlebar: "#eef1f4",
    tabbar: "#ffffff",
    surface: "#ffffff",
    raised: "#f3f5f7",
    input: "#ffffff",
    border: "#d8dce1",
    borderStrong: "#a0a8b2",
    text: "#1f2328",
    muted: "#555d66",
    quiet: "#78818b",
    accent: "#0e7490",
    accentSoft: "#d9eef3",
    onAccent: "#ffffff",
    success: "#167449",
    successSoft: "#e3f3e9",
    warning: "#8a5a08",
    warningSoft: "#fff3d5",
    error: "#b42318",
    errorSoft: "#ffebe9",
    disabled: "#9aa1a8",
  },
};

function escapeXml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function rect(x, y, width, height, fill, stroke = "none", radius = 0, extra = "") {
  return `<rect x="${x}" y="${y}" width="${width}" height="${height}" rx="${radius}" fill="${fill}" stroke="${stroke}" ${extra}/>`;
}

function line(x1, y1, x2, y2, color, width = 1) {
  return `<path d="M${x1} ${y1}H${x2}" fill="none" stroke="${color}" stroke-width="${width}"/>`;
}

function text(x, y, value, color, size = 12, weight = 400, extra = "") {
  return `<text x="${x}" y="${y}" fill="${color}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}px" font-weight="${weight}" ${extra}>${escapeXml(value)}</text>`;
}

function boxText(x, y, value, color, size = 12, weight = 400, anchor = "start") {
  return text(x, y, value, color, size, weight, `text-anchor="${anchor}"`);
}

function button(x, y, width, label, p, { primary = false, disabled = false, height = 32 } = {}) {
  const fill = primary ? p.accentSoft : p.raised;
  const stroke = primary ? p.accent : p.border;
  const foreground = disabled ? p.disabled : primary ? p.accent : p.text;
  return [
    rect(x, y, width, height, fill, stroke, 5),
    boxText(x + width / 2, y + height / 2 + 4, label, foreground, 11, 600, "middle"),
  ].join("");
}

function pill(x, y, width, label, p, tone = "neutral", height = 23) {
  const toneMap = {
    neutral: [p.raised, p.border, p.muted],
    accent: [p.accentSoft, p.accent, p.accent],
    success: [p.successSoft, p.success, p.success],
    warning: [p.warningSoft, p.warning, p.warning],
    error: [p.errorSoft, p.error, p.error],
  };
  const [fill, stroke, foreground] = toneMap[tone];
  return [
    rect(x, y, width, height, fill, stroke, Math.floor(height / 2)),
    boxText(x + width / 2, y + height / 2 + 4, label, foreground, 10, 600, "middle"),
  ].join("");
}

function icon(x, y, name, p, selected = false) {
  const color = selected ? p.accent : p.muted;
  if (name === "home") {
    return `<path d="M${x + 1} ${y + 7}L${x + 7} ${y + 2}L${x + 13} ${y + 7}M${x + 3} ${y + 6}V${y + 13}H${x + 11}V${y + 6}M${x + 6} ${y + 13}V${y + 9}H${x + 8}V${y + 13}" fill="none" stroke="${color}" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>`;
  }
  if (name === "agents") {
    return `<path d="M${x + 3} ${y + 4}L${x + 7} ${y + 7}L${x + 11} ${y + 4}M${x + 7} ${y + 7}V${y + 12}" fill="none" stroke="${color}" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="${x + 3}" cy="${y + 4}" r="1.6" fill="${p.sidebar}" stroke="${color}" stroke-width="1.2"/><circle cx="${x + 11}" cy="${y + 4}" r="1.6" fill="${p.sidebar}" stroke="${color}" stroke-width="1.2"/><circle cx="${x + 7}" cy="${y + 7}" r="1.6" fill="${p.sidebar}" stroke="${color}" stroke-width="1.2"/><circle cx="${x + 7}" cy="${y + 12}" r="1.6" fill="${p.sidebar}" stroke="${color}" stroke-width="1.2"/>`;
  }
  if (name === "production") {
    return `<path d="M${x + 7} ${y + 1}V${y + 13}M${x + 1} ${y + 7}H${x + 13}" fill="none" stroke="${color}" stroke-width="1.7" stroke-linecap="round"/><circle cx="${x + 7}" cy="${y + 7}" r="5.5" fill="none" stroke="${color}" stroke-width="1"/>`;
  }
  if (name === "settings") {
    return `<circle cx="${x + 7}" cy="${y + 7}" r="5.2" fill="none" stroke="${color}" stroke-width="1.25"/><circle cx="${x + 7}" cy="${y + 7}" r="1.5" fill="none" stroke="${color}" stroke-width="1.25"/>`;
  }
  return `<rect x="${x + 2}" y="${y + 1}" width="10" height="12" rx="1.5" fill="none" stroke="${color}" stroke-width="1.2"/><path d="M${x + 4} ${y + 5}H${x + 10}M${x + 4} ${y + 8}H${x + 10}M${x + 4} ${y + 11}H${x + 8}" stroke="${color}" stroke-width="1"/>`;
}

function destination(x, y, label, name, p, selected = false) {
  const w = 248;
  const h = 30;
  const fill = selected ? p.accentSoft : "none";
  const stroke = selected ? p.accent : "none";
  return [
    rect(x, y, w, h, fill, stroke, 5),
    icon(x + 12, y + 8, name, p, selected),
    text(x + 36, y + 20, label, selected ? p.accent : p.text, 11, selected ? 600 : 400),
  ].join("");
}

function studioView(x, y, label, p, selected = false) {
  return [
    rect(x, y, 248, 24, selected ? p.accentSoft : "none", "none", 4),
    text(x + 25, y + 16, "·", selected ? p.accent : p.quiet, 12, 600),
    text(x + 40, y + 16, label, selected ? p.accent : p.muted, 10, 400),
  ].join("");
}

function drawShell(parts, p, width, height) {
  const sidebarWidth = 270;
  parts.push(rect(0, 0, width, height, p.canvas));
  parts.push(rect(0, 0, width, 38, p.titlebar));
  parts.push(line(0, 37, width, 37, p.border));
  parts.push(rect(12, 10, 16, 16, p.accentSoft, p.accent, 3));
  parts.push(text(16, 22, "T", p.accent, 10, 700));
  parts.push(text(38, 23, "Fichier", p.muted, 11));
  parts.push(text(95, 23, "Modifier", p.muted, 11));
  parts.push(text(166, 23, "Affichage", p.muted, 11));
  parts.push(text(242, 23, "Aide", p.muted, 11));
  parts.push(rect(570, 5, 230, 27, p.raised, p.border, 5));
  parts.push(text(586, 23, "⌕  Aucun projet actif", p.muted, 11, 500));
  parts.push(pill(width - 456, 7, 76, "Copilote", p, "neutral", 24));
  parts.push(pill(width - 371, 7, 112, "Aucun montage", p, "neutral", 24));
  parts.push(text(width - 116, 23, "＋   ◉   ▣", p.muted, 12, 500));
  parts.push(text(width - 61, 23, "−    □    ×", p.muted, 14, 400));

  const tabsY = 38;
  parts.push(rect(0, tabsY, width, 30, p.tabbar));
  parts.push(line(0, tabsY + 29, width, tabsY + 29, p.border));
  const tabItems = [
    ["Studio de montage", 172, false],
    ["Accueil agents", 144, false],
    ["Scripts agents", 150, true],
  ];
  let tabX = 10;
  for (const [label, tabWidth, active] of tabItems) {
    parts.push(rect(tabX, tabsY + 3, tabWidth, 24, active ? p.accentSoft : p.tabbar, active ? p.accent : p.border, 4));
    parts.push(text(tabX + 12, tabsY + 19, label, active ? p.accent : p.muted, 10, active ? 600 : 400));
    if (active) parts.push(text(tabX + tabWidth - 15, tabsY + 19, "×", p.accent, 12));
    tabX += tabWidth + 7;
  }
  parts.push(text(tabX + 2, tabsY + 20, "+", p.muted, 15));
  parts.push(line(sidebarWidth, tabsY + 30, sidebarWidth, height, p.border));
  parts.push(rect(0, tabsY + 30, sidebarWidth, height - tabsY - 30, p.sidebar));

  parts.push(text(22, 91, "Track Content", p.text, 12, 600));
  parts.push(text(219, 91, "⌄   ⚙   ⌕", p.muted, 11));
  parts.push(rect(10, 102, sidebarWidth - 20, 34, p.raised, p.border, 5));
  parts.push(text(24, 124, "+  Nouveau projet / montage", p.text, 10, 600));

  let y = 146;
  for (const [label, name, selected] of [
    ["Accueil agents", "home", false],
    ["Scripts agents", "agents", true],
    ["Nouvelle production", "production", false],
    ["Paramètres", "settings", false],
  ]) {
    parts.push(destination(10, y, label, name, p, selected));
    y += 32;
  }
  y += 8;
  parts.push(line(12, y, sidebarWidth - 12, y, p.border));
  y += 17;
  parts.push(text(16, y, "VUES DU STUDIO", p.quiet, 9, 600, 'letter-spacing="0.5"'));
  y += 7;
  for (const label of ["Montage vidéo", "Timeline", "Texte", "Audio", "Visuels", "Rythme", "Code & Artefacts", "Frame sélectionnée", "Lecteur vidéo"]) {
    parts.push(studioView(10, y, label, p));
    y += 24;
  }
  y += 6;
  parts.push(line(12, y, sidebarWidth - 12, y, p.border));
  y += 19;
  parts.push(text(16, y, "›  Projets", p.text, 11, 500));
  parts.push(boxText(sidebarWidth - 16, y, "15 projets", p.quiet, 9, 400, "end"));
  parts.push(text(16, y + 24, "›  Projets archivés", p.muted, 10));
}

function drawChip(parts, x, y, width, label, p, selected = false) {
  const fill = selected ? p.accentSoft : p.surface;
  const stroke = selected ? p.accent : p.border;
  const foreground = selected ? p.accent : p.muted;
  parts.push(rect(x, y, width, 24, fill, stroke, 4));
  parts.push(boxText(x + width / 2, y + 16, label, foreground, 9, selected ? 600 : 400, "middle"));
}

function drawKpis(parts, p, x, y, contentWidth, compact = false, active = 0) {
  const gap = 10;
  const cardWidth = (contentWidth - gap * 3) / 4;
  const cardHeight = compact ? 61 : 72;
  const entries = [
    ["SCRIPTS DÉCLARÉS", "101", "88 tâches · 10 utilitaires"],
    ["WORKFLOWS & MODÈLES", "2 · 1", "workflows · template"],
    ["EXÉCUTIONS ACTIVES", String(active), "2 runs récents · desktop-global"],
    ["BUDGET PARTAGÉ", "11,5 Gio libres", "CPU réservé · 2 / 4 threads"],
  ];
  for (let index = 0; index < entries.length; index += 1) {
    const cardX = x + index * (cardWidth + gap);
    const [label, value, hint] = entries[index];
    parts.push(rect(cardX, y, cardWidth, cardHeight, p.surface, p.border, 6));
    parts.push(text(cardX + 13, y + 17, label, p.quiet, 8, 600, 'letter-spacing="0.35"'));
    parts.push(text(cardX + 13, y + (compact ? 39 : 43), value, index === 2 && active > 0 ? p.accent : p.text, compact ? 16 : 19, 600));
    if (!compact) parts.push(text(cardX + 13, y + 60, hint, p.muted, 9));
  }
}

function drawRuntimeHealth(parts, p, x, y, compact = false) {
  const labelWidth = compact ? 62 : 88;
  parts.push(text(x, y + 16, "RUNTIMES", p.quiet, 8, 600, 'letter-spacing="0.35"'));
  const items = ["Node.js", "Python", "FFmpeg", "Outils vidéo"];
  let cursor = x + labelWidth;
  for (const item of items) {
    const pillWidth = item === "Outils vidéo" ? 145 : 124;
    parts.push(rect(cursor, y, pillWidth, 25, p.surface, p.border, 13));
    parts.push(rect(cursor + 9, y + 9, 7, 7, p.disabled, "none", 4));
    parts.push(text(cursor + 23, y + 16, `${item}  ·  Non vérifié`, p.muted, 9));
    cursor += pillWidth + 8;
  }
}

function drawExplorer(parts, p, x, y, width, height, { mode = "catalog", selected = "publish" } = {}) {
  const modes = [
    ["Catalogue", mode === "catalog", 100],
    ["Actifs (0)", mode === "active", 92],
    ["Historique (2)", mode === "history", 112],
  ];
  let cursor = x + 12;
  for (const [label, chosen, chipWidth] of modes) {
    parts.push(rect(cursor, y + 12, chipWidth, 28, chosen ? p.accentSoft : p.raised, chosen ? p.accent : p.border, 5));
    parts.push(boxText(cursor + chipWidth / 2, y + 30, label, chosen ? p.accent : p.muted, 9, chosen ? 600 : 400, "middle"));
    cursor += chipWidth + 4;
  }
  const innerX = x + 12;
  const innerWidth = width - 24;
  let rowY = y + 49;
  if (mode === "catalog") {
    parts.push(text(innerX, rowY + 10, "RECHERCHER", p.quiet, 8, 600));
    rowY += 14;
    parts.push(rect(innerX, rowY, innerWidth, 29, p.input, p.border, 4));
    parts.push(text(innerX + 9, rowY + 19, "Nom, identifiant, description…", p.quiet, 9));
    rowY += 37;
    parts.push(text(innerX, rowY + 8, "TYPE", p.quiet, 8, 600));
    rowY += 12;
    let chipX = innerX;
    for (const [label, chipWidth] of [["Tous", 40], ["Tâche", 49], ["Workflow", 61], ["Utilitaire", 64], ["Template", 58]]) {
      drawChip(parts, chipX, rowY, chipWidth, label, p, label === "Tous");
      chipX += chipWidth + 4;
    }
    rowY += 31;
    parts.push(text(innerX, rowY + 8, "RISQUE", p.quiet, 8, 600));
    rowY += 12;
    chipX = innerX;
    for (const [label, chipWidth] of [["Tous", 38], ["Lecture", 54], ["Écriture", 58], ["Rendu", 49], ["★ Favoris", 70]]) {
      drawChip(parts, chipX, rowY, chipWidth, label, p, label === "Tous");
      chipX += chipWidth + 4;
    }
    rowY += 31;
    parts.push(rect(innerX, rowY, innerWidth, 28, p.input, p.border, 4));
    parts.push(text(innerX + 8, rowY + 18, "Famille · Toutes les 30 familles  ⌄", p.muted, 9));
    rowY += 35;
    parts.push(text(innerX, rowY + 9, "101 scripts · 101 résultats", p.muted, 9));
    rowY += 16;
    const listHeight = Math.max(120, y + height - rowY - 12);
    parts.push(rect(innerX, rowY, innerWidth, listHeight, p.surface, p.border, 6));
    parts.push(text(innerX + 12, rowY + 21, "CATALOGUE", p.quiet, 8, 600, 'letter-spacing="0.4"'));
    parts.push(line(innerX + 11, rowY + 30, innerX + innerWidth - 11, rowY + 30, p.border));
    const rows = selected === "publish"
      ? [
          ["Déposer les propositions dans le Studio de montage", "Studio · Revue", "video.studio-review-publish", "Écriture", "warning", true],
          ["Rendre une composition Canvas/WebCodecs", "Animation · Canvas/WebCodecs", "video.canvas-webcodecs-manifest-render", "Rendu", "accent", false],
          ["Vérifier Node.js", "Diagnostic", "runtime.node-version", "Lecture", "success", false],
        ]
      : [
          ["Vérifier Node.js", "Diagnostic", "runtime.node-version", "Lecture", "success", true],
          ["Vérifier Python", "Diagnostic", "runtime.python-version", "Lecture", "success", false],
          ["Auditer la parité des projets", "Dossiers de production", "project.registry-audit", "Lecture", "success", false],
        ];
    let itemY = rowY + 37;
    for (const [name, family, id, risk, tone, active] of rows) {
      const rowHeight = name.length > 40 ? 77 : 64;
      if (itemY + rowHeight > rowY + listHeight - 8) break;
      if (active) parts.push(rect(innerX + 6, itemY, innerWidth - 12, rowHeight - 2, p.accentSoft, p.accent, 4));
      parts.push(text(innerX + 16, itemY + 20, active ? "★" : "☆", active ? p.accent : p.quiet, 12, 500));
      parts.push(text(innerX + 34, itemY + 18, name, active ? p.text : p.text, 10, active ? 600 : 500));
      parts.push(text(innerX + 34, itemY + 36, `${family}  ·  ${risk}`, p.muted, 8));
      parts.push(text(innerX + 34, itemY + 51, id, p.quiet, 8));
      parts.push(line(innerX + 10, itemY + rowHeight - 1, innerX + innerWidth - 10, itemY + rowHeight - 1, p.border));
      itemY += rowHeight;
    }
    parts.push(text(innerX + innerWidth - 18, rowY + listHeight - 12, "Défilement", p.quiet, 8, 400, 'text-anchor="end"'));
  } else {
    const searchLabel = mode === "active" ? "FILTRER LES EXÉCUTIONS" : "RECHERCHER DANS L’HISTORIQUE";
    parts.push(text(innerX, rowY + 10, searchLabel, p.quiet, 8, 600));
    rowY += 16;
    parts.push(rect(innerX, rowY, innerWidth, 29, p.input, p.border, 4));
    parts.push(text(innerX + 9, rowY + 19, "Script, projet ou identifiant…", p.quiet, 9));
    rowY += 38;
    parts.push(rect(innerX, rowY, innerWidth, 29, p.input, p.border, 4));
    parts.push(text(innerX + 9, rowY + 19, "Statut · Tous  ⌄", p.muted, 9));
    rowY += 38;
    const listHeight = y + height - rowY - 12;
    parts.push(rect(innerX, rowY, innerWidth, listHeight, p.surface, p.border, 6));
    parts.push(text(innerX + 12, rowY + 22, mode === "active" ? "EXÉCUTIONS ACTIVES" : "HISTORIQUE MULTI-PROJETS", p.quiet, 8, 600));
    parts.push(line(innerX + 11, rowY + 31, innerX + innerWidth - 11, rowY + 31, p.border));
    const entries = mode === "active"
      ? [["Aucune exécution active", "Les commandes en attente ou en cours apparaîtront ici."]]
      : [["project.registry-sync", "completed · desktop-global · 00:07 UTC"], ["project.registry-sync", "completed · desktop-global · 00:06 UTC"]];
    let itemY = rowY + 45;
    for (const [name, details] of entries) {
      parts.push(rect(innerX + 8, itemY, innerWidth - 16, 57, p.raised, p.border, 4));
      parts.push(text(innerX + 18, itemY + 22, name, p.text, 10, 600));
      parts.push(text(innerX + 18, itemY + 41, details, p.muted, 8));
      itemY += 64;
    }
  }
}

function drawMetadata(parts, p, x, y, width, entries) {
  const gap = 8;
  const itemWidth = (width - gap * (entries.length - 1)) / entries.length;
  entries.forEach(([label, value], index) => {
    const itemX = x + index * (itemWidth + gap);
    parts.push(rect(itemX, y, itemWidth, 48, p.raised, p.border, 4));
    parts.push(text(itemX + 9, y + 16, label.toUpperCase(), p.quiet, 7, 600));
    parts.push(text(itemX + 9, y + 34, value, p.text, 9, 500));
  });
}

function drawInspector(parts, p, x, y, width, height, { approval = false, compact = false } = {}) {
  const pad = compact ? 14 : 18;
  parts.push(rect(x, y, width, height, p.surface, p.border, 7));
  if (compact && approval) {
    const title = "Déposer les propositions dans le Studio de montage";
    parts.push(text(x + pad, y + 24, title, p.text, 16, 600));
    parts.push(pill(x + width - pad - 82, y + 8, 82, "ÉCRITURE", p, "warning", 22));
    parts.push(text(x + pad, y + 44, "Dépose les propositions et leurs reçus dans le Studio ouvert. La validation finale reste dans le Studio.", p.muted, 9));
    parts.push(pill(x + pad, y + 57, 171, "FIXTURE SYNTHÉTIQUE", p, "accent", 22));
    parts.push(text(x + pad + 180, y + 72, "aucun run réel · aucun fichier créé", p.quiet, 9));
    drawMetadata(parts, p, x + pad, y + 87, width - pad * 2, [
      ["Rôle agent", "Publication de revue"],
      ["Durée estimée", "≈ 15 min"],
      ["Ressources", "1,5 Gio · 2 threads"],
      ["Verrous", "Studio · publication"],
    ]);
    parts.push(line(x + pad, y + 144, x + width - pad, y + 144, p.border));
    parts.push(text(x + pad, y + 162, "PARAMÈTRES D’ENTRÉE", p.quiet, 8, 600, 'letter-spacing="0.35"'));
    const fieldsWidth = width - pad * 2 - 14;
    const projectWidth = Math.round(fieldsWidth * 0.36);
    const manifestX = x + pad + projectWidth + 14;
    const manifestWidth = fieldsWidth - projectWidth - 14;
    parts.push(text(x + pad, y + 181, "Projet Desktop", p.muted, 9, 500));
    parts.push(rect(x + pad, y + 188, projectWidth, 29, p.raised, p.border, 4));
    parts.push(text(x + pad + 9, y + 207, "gui-fixture · projet de diagnostic", p.text, 9));
    parts.push(text(manifestX, y + 181, "Manifeste de revue du Studio · requis", p.muted, 9, 500));
    const manifestFieldWidth = manifestWidth - 104;
    parts.push(rect(manifestX, y + 188, manifestFieldWidth, 29, p.input, p.border, 4));
    parts.push(text(manifestX + 9, y + 207, "work/gui-fixture/review.json", p.text, 9));
    parts.push(rect(manifestX + manifestFieldWidth + 7, y + 188, 97, 29, p.raised, p.border, 4));
    parts.push(boxText(manifestX + manifestFieldWidth + 55, y + 207, "Parcourir…", p.text, 9, 500, "middle"));
    parts.push(line(x + pad, y + 230, x + width - pad, y + 230, p.border));
    parts.push(text(x + pad, y + 248, "SORTIES DÉCLARÉES", p.quiet, 8, 600, 'letter-spacing="0.35"'));
    const outputWidth = (width - pad * 2) / 3;
    ["12 frames distinctes par scène", "MP4 en bibliothèque et lecteur", "Reçu de dépôt et planche"].forEach((label, index) => {
      parts.push(text(x + pad + index * outputWidth + 4, y + 268, `•  ${label}`, p.muted, 8));
    });
    parts.push(rect(x + pad, y + 286, width - pad * 2, 132, p.warningSoft, p.warning, 5));
    parts.push(text(x + pad + 12, y + 306, "PLAN RÉSOLU · APPROBATION HUMAINE REQUISE", p.warning, 8, 700));
    parts.push(text(x + pad + 12, y + 324, "Projet gui-fixture · écriture dans le Studio", p.text, 9, 500));
    parts.push(text(x + pad + 12, y + 340, "Commande allowlistée : node tools/studio-review-publish.mjs", p.muted, 8));
    parts.push(rect(x + pad + 11, y + 350, 13, 13, "none", p.borderStrong, 2));
    parts.push(text(x + pad + 31, y + 361, "J’autorise cette écriture dans Track Content Desktop", p.text, 8));
    parts.push(button(x + pad + 11, y + 372, 145, "Simuler (Dry-run)", p, { height: 28 }));
    parts.push(text(x + pad + 164, y + 390, "aucune commande enfant · run journalisé", p.quiet, 8));
    parts.push(button(x + width - pad - 182, y + 372, 170, "Confirmer et exécuter", p, { primary: true, disabled: true, height: 28 }));
    parts.push(text(x + pad, y + 439, "L’exécution réelle attend l’accord explicite; la simulation ne lance pas le script.", p.muted, 8));
    return;
  }
  const tabsY = y + 10;
  parts.push(rect(x + pad, tabsY, 186, 29, p.accentSoft, p.accent, 4));
  parts.push(boxText(x + pad + 93, tabsY + 19, compact ? "Inspecteur & lancement" : "Configuration & Plan", p.accent, 9, 600, "middle"));
  parts.push(rect(x + pad + 192, tabsY, 135, 29, p.raised, p.border, 4));
  parts.push(boxText(x + pad + 259, tabsY + 19, "Console Live", p.muted, 9, 400, "middle"));
  if (!compact) parts.push(text(x + width - 52, tabsY + 19, "⌕", p.muted, 12));

  let cursorY = tabsY + 42;
  const title = approval
    ? "Déposer les propositions dans le Studio de montage"
    : "Vérifier Node.js";
  const description = approval
    ? "Dépose les propositions et leurs reçus dans le Studio ouvert. La validation finale reste dans le Studio."
    : "Confirme que le runtime Node.js attendu par les scripts est disponible.";
  parts.push(text(x + pad, cursorY + 11, approval ? "TÂCHE · STUDIO · REVUE · video.studio-review-publish" : "UTILITAIRE · DIAGNOSTIC · runtime.node-version", p.quiet, 8, 600));
  cursorY += 19;
  if (approval) {
    parts.push(text(x + pad, cursorY + 22, title, p.text, compact ? 16 : 18, 600));
    parts.push(pill(x + width - pad - 82, cursorY + 1, 82, "ÉCRITURE", p, "warning", 22));
    cursorY += 31;
    parts.push(text(x + pad, cursorY + 16, description, p.muted, 10));
    cursorY += 26;
    parts.push(pill(x + pad, cursorY, 171, "FIXTURE SYNTHÉTIQUE", p, "accent", 22));
    parts.push(text(x + pad + 180, cursorY + 15, "aucun run réel · aucun fichier créé", p.quiet, 9));
    cursorY += 30;
    drawMetadata(parts, p, x + pad, cursorY, width - pad * 2, [
      ["Rôle agent", "Publication de revue"],
      ["Durée estimée", "≈ 15 min"],
      ["Ressources", "1,5 Gio · 2 threads"],
      ["Verrous", "Studio · publication"],
    ]);
    cursorY += 58;
    parts.push(line(x + pad, cursorY, x + width - pad, cursorY, p.border));
    cursorY += 16;
    parts.push(text(x + pad, cursorY + 12, "PARAMÈTRES D’ENTRÉE", p.quiet, 8, 600, 'letter-spacing="0.35"'));
    cursorY += 18;
    parts.push(text(x + pad, cursorY + 11, "Projet Desktop", p.muted, 9, 500));
    parts.push(rect(x + pad, cursorY + 17, Math.min(250, width - pad * 2), 28, p.raised, p.border, 4));
    parts.push(text(x + pad + 9, cursorY + 36, "gui-fixture · projet de diagnostic", p.text, 9));
    cursorY += 53;
    parts.push(text(x + pad, cursorY + 11, "Manifeste de revue du Studio · requis", p.muted, 9, 500));
    const fieldWidth = width - pad * 2 - 104;
    parts.push(rect(x + pad, cursorY + 17, fieldWidth, 29, p.input, p.border, 4));
    parts.push(text(x + pad + 9, cursorY + 36, "work/gui-fixture/review.json", p.text, 9));
    parts.push(rect(x + pad + fieldWidth + 7, cursorY + 17, 97, 29, p.raised, p.border, 4));
    parts.push(boxText(x + pad + fieldWidth + 55, cursorY + 36, "Parcourir…", p.text, 9, 500, "middle"));
    cursorY += 58;
    parts.push(line(x + pad, cursorY, x + width - pad, cursorY, p.border));
    cursorY += 15;
    parts.push(text(x + pad, cursorY + 12, "SORTIES DÉCLARÉES", p.quiet, 8, 600, 'letter-spacing="0.35"'));
    cursorY += 20;
    parts.push(text(x + pad + 4, cursorY + 11, "•  Scènes avec douze frames distinctes chacune", p.muted, 9));
    parts.push(text(x + pad + 4, cursorY + 26, "•  Versions MP4 dans la bibliothèque et le lecteur", p.muted, 9));
    parts.push(text(x + pad + 4, cursorY + 41, "•  Reçu de dépôt et affichage de la planche", p.muted, 9));
    cursorY += 50;
    if (compact) cursorY += 2;
    parts.push(rect(x + pad, cursorY, width - pad * 2, approval ? (compact ? 110 : 122) : 94, p.warningSoft, p.warning, 5));
    parts.push(text(x + pad + 12, cursorY + 19, "PLAN RÉSOLU · APPROBATION HUMAINE REQUISE", p.warning, 8, 700));
    parts.push(text(x + pad + 12, cursorY + 38, "Projet gui-fixture · écriture dans le Studio", p.text, 9, 500));
    parts.push(text(x + pad + 12, cursorY + 54, "Commande allowlistée : node tools/studio-review-publish.mjs", p.muted, 8));
    parts.push(rect(x + pad + 11, cursorY + 65, 13, 13, "none", p.borderStrong, 2));
    parts.push(text(x + pad + 31, cursorY + 76, "J’autorise cette écriture dans Track Content Desktop", p.text, 8));
    parts.push(button(x + width - pad - 182, cursorY + 68, 170, "Confirmer et exécuter", p, { primary: true, disabled: true, height: 30 }));
    parts.push(button(x + pad + 11, cursorY + 86, compact ? 145 : 155, "Simuler (Dry-run)", p, { height: 28 }));
    parts.push(text(x + pad + (compact ? 163 : 173), cursorY + 104, "aucune commande enfant · run journalisé", p.quiet, 8));
  } else {
    parts.push(text(x + pad, cursorY + 22, title, p.text, compact ? 18 : 22, 600));
    parts.push(pill(x + width - pad - 70, cursorY + 1, 70, "LECTURE", p, "success", 22));
    cursorY += 32;
    parts.push(text(x + pad, cursorY + 15, description, p.muted, 10));
    cursorY += 29;
    drawMetadata(parts, p, x + pad, cursorY, width - pad * 2, [
      ["Rôle agent", "Diagnostic runtime"],
      ["Durée estimée", "2 s"],
      ["Ressources", "256 Mio · 1 thread"],
      ["Portée", "desktop-global"],
    ]);
    cursorY += 60;
    parts.push(line(x + pad, cursorY, x + width - pad, cursorY, p.border));
    cursorY += 18;
    parts.push(text(x + pad, cursorY + 11, "PARAMÈTRES D’ENTRÉE", p.quiet, 8, 600, 'letter-spacing="0.35"'));
    cursorY += 20;
    parts.push(text(x + pad, cursorY + 14, "Aucun paramètre à renseigner.", p.muted, 10));
    cursorY += 27;
    parts.push(line(x + pad, cursorY, x + width - pad, cursorY, p.border));
    cursorY += 18;
    parts.push(text(x + pad, cursorY + 11, "SORTIES DÉCLARÉES", p.quiet, 8, 600, 'letter-spacing="0.35"'));
    cursorY += 21;
    parts.push(text(x + pad + 4, cursorY + 13, "•  Version Node.js dans le journal", p.muted, 10));
    cursorY += 31;
    parts.push(rect(x + pad, cursorY, width - pad * 2, 74, p.raised, p.border, 5));
    parts.push(text(x + pad + 12, cursorY + 19, "PRÉCONTRÔLE ET SIMULATION", p.quiet, 8, 600));
    parts.push(button(x + pad + 12, cursorY + 30, 157, "Précontrôler le plan", p, { primary: true, height: 30 }));
    parts.push(button(x + pad + 177, cursorY + 30, 145, "Simuler (Dry-run)", p, { height: 30 }));
    parts.push(text(x + pad + 333, cursorY + 49, "Le dry-run n’exécute pas node --version; le run reste journalisé.", p.muted, 9));
  }
}

function drawConsole(parts, p, x, y, width, height) {
  const pad = 18;
  parts.push(rect(x, y, width, height, p.surface, p.border, 7));
  parts.push(rect(x + pad, y + 10, 147, 29, p.raised, p.border, 4));
  parts.push(boxText(x + pad + 73, y + 29, "Configuration & Plan", p.muted, 9, 400, "middle"));
  parts.push(rect(x + pad + 153, y + 10, 132, 29, p.accentSoft, p.accent, 4));
  parts.push(boxText(x + pad + 219, y + 29, "Console Live", p.accent, 9, 600, "middle"));
  parts.push(pill(x + width - 202, y + 12, 184, "APERÇU SYNTHÉTIQUE", p, "accent", 23));
  let cursorY = y + 56;
  parts.push(text(x + pad, cursorY + 15, "Vérifier Node.js", p.text, 18, 600));
  parts.push(pill(x + width - pad - 94, cursorY, 94, "TERMINÉ", p, "success", 22));
  parts.push(pill(x + width - pad - 244, cursorY, 138, "DRY-RUN · SIMULATION", p, "neutral", 22));
  cursorY += 26;
  parts.push(text(x + pad, cursorY + 13, "runtime.node-version  ·  runId fixture-run-001  ·  desktop-global", p.muted, 9));
  cursorY += 22;
  parts.push(text(x + pad, cursorY + 12, "Créé 00:00 UTC   ·   Durée simulée 2 s   ·   aucun processus enfant lancé", p.quiet, 8));
  cursorY += 21;
  parts.push(line(x + pad, cursorY, x + width - pad, cursorY, p.border));
  cursorY += 16;
  parts.push(button(x + pad, cursorY, 150, "Voir la configuration", p, { height: 29 }));
  parts.push(button(x + pad + 158, cursorY, 146, "Relancer (mêmes paramètres)", p, { height: 29 }));
  parts.push(button(x + pad + 312, cursorY, 132, "Copier le journal", p, { height: 29 }));
  cursorY += 43;
  parts.push(text(x + pad, cursorY + 10, "JOURNAL · tous les flux", p.quiet, 8, 600, 'letter-spacing="0.35"'));
  cursorY += 16;
  const logY = cursorY;
  const logHeight = Math.min(330, y + height - logY - 92);
  parts.push(rect(x + pad, logY, width - pad * 2, logHeight, p.input, p.border, 5));
  const rows = [
    ["SYS", "Mode dry-run sélectionné. Aucune commande du script ne sera exécutée."],
    ["SYS", "Entrées validées et ressources estimées pour runtime.node-version."],
    ["SYS", "Exécution simulée terminée; le journal conserve ce run."],
  ];
  let rowY = logY + 24;
  for (const [stream, message] of rows) {
    parts.push(text(x + pad + 13, rowY, "00:00", p.quiet, 8, 500));
    parts.push(pill(x + pad + 54, rowY - 13, 34, stream, p, "accent", 19));
    parts.push(text(x + pad + 98, rowY, message, p.text, 9));
    rowY += 29;
  }
  parts.push(text(x + pad + 13, logY + logHeight - 15, "Exemple de conception uniquement · aucun run réel n’a été créé.", p.warning, 8));
  const outputsY = logY + logHeight + 14;
  parts.push(text(x + pad, outputsY + 10, "SORTIES ET ARTEFACTS", p.quiet, 8, 600, 'letter-spacing="0.35"'));
  parts.push(text(x + pad, outputsY + 31, "Aucun artefact déclaré pour cette simulation.", p.muted, 9));
}

function render({ width, height, theme, variant }) {
  const p = palettes[theme];
  const parts = [`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">`];
  drawShell(parts, p, width, height);
  const mainX = 270;
  const mainPad = width < 1400 ? 22 : 30;
  const contentX = mainX + mainPad;
  const contentWidth = width - mainX - mainPad * 2;

  const compact = width < 1400;
  const activeRuns = variant === "console" ? 1 : 0;
  if (compact) {
    parts.push(text(contentX, 96, "Scripts agents", p.text, 22, 650));
    parts.push(text(contentX, 116, "Catalogue · exécutions · console", p.muted, 10));
    parts.push(button(width - 22 - 105, 83, 105, "Actualiser", p, { height: 30 }));
    drawKpis(parts, p, contentX, 132, contentWidth, true, activeRuns);
    drawRuntimeHealth(parts, p, contentX, 199, true);
    const tabsY = 232;
    const labels = ["Catalogue", "Inspecteur & lancement", "Console Live", "Historique"];
    let tabX = contentX;
    const widths = [130, 230, 155, 140];
    labels.forEach((label, index) => {
      const selected = variant === "console" ? index === 2 : index === 1;
      parts.push(rect(tabX, tabsY, widths[index], 31, selected ? p.accentSoft : p.surface, selected ? p.accent : p.border, 5));
      parts.push(boxText(tabX + widths[index] / 2, tabsY + 20, label, selected ? p.accent : p.muted, 9, selected ? 600 : 400, "middle"));
      tabX += widths[index] + 6;
    });
    const bodyY = 274;
    const bodyH = height - bodyY - 16;
    if (variant === "console") drawConsole(parts, p, contentX, bodyY, contentWidth, bodyH);
    else drawInspector(parts, p, contentX, bodyY, contentWidth, bodyH, { approval: true, compact: true });
  } else {
    parts.push(text(contentX, 99, "Scripts agents", p.text, 26, 650));
    parts.push(text(contentX, 122, "REGISTRE LOCAL  ·  AGENTS VIDÉO  ·  ORCHESTRATION 0 €", p.muted, 9, 600, 'letter-spacing="0.45"'));
    const controlsX = width - 30 - 554;
    parts.push(text(controlsX, 98, "PORTÉE", p.quiet, 8, 600));
    parts.push(rect(controlsX, 105, 172, 29, p.surface, p.border, 4));
    parts.push(text(controlsX + 10, 124, variant === "light" ? "Projet actif  ⌄" : "Tous les projets  ⌄", p.text, 9, 500));
    parts.push(button(controlsX + 180, 105, 100, "Actualiser", p, { height: 29 }));
    parts.push(button(controlsX + 289, 105, 235, "Diagnostiquer l’environnement", p, { height: 29 }));
    if (variant === "approval") parts.push(pill(contentX + 468, 102, 176, "PROJET FIXTURE · gui-fixture", p, "accent", 23));

    drawKpis(parts, p, contentX, 143, contentWidth, false, activeRuns);
    drawRuntimeHealth(parts, p, contentX, 225, false);
    if (variant === "approval") parts.push(text(width - 30, 242, "Scheduler · 1 verrou actif · native:rust-build", p.quiet, 8, 400, 'text-anchor="end"'));

    const bodyY = 263;
    const bodyH = height - bodyY - 18;
    const explorerWidth = 360;
    const gap = 14;
    const inspectorX = contentX + explorerWidth + gap;
    const inspectorWidth = contentWidth - explorerWidth - gap;
    drawExplorer(parts, p, contentX, bodyY, explorerWidth, bodyH, { mode: "catalog", selected: variant === "light" ? "runtime" : "publish" });
    if (variant === "console") drawConsole(parts, p, inspectorX, bodyY, inspectorWidth, bodyH);
    else drawInspector(parts, p, inspectorX, bodyY, inspectorWidth, bodyH, { approval: variant === "approval" });
  }
  parts.push("</svg>");
  return Buffer.from(parts.join(""));
}

await mkdir(directory, { recursive: true });
const renders = [
  { name: outputNames[0], width: 1920, height: 1028, theme: "dark", variant: "approval" },
  { name: outputNames[1], width: 1920, height: 1028, theme: "light", variant: "light" },
  { name: outputNames[2], width: 1280, height: 820, theme: "dark", variant: "approval" },
  { name: outputNames[3], width: 1920, height: 1028, theme: "dark", variant: "console" },
];
for (const item of renders) {
  await sharp(render(item), { density: 72 }).png().toFile(path.join(directory, item.name));
}
await writeFile(path.join(directory, "mockup-metadata.json"), `${JSON.stringify({
  renderedAt: "2026-11-24",
  renderer: "deterministic SVG + sharp",
  viewportUnit: "egui points, pixels_per_point 1 in reviewed captures",
  visibleScripts: 101,
  enabledTypeCounts: { task: 88, utility: 10, workflow: 2, template: 1 },
  historyCountAtCapture: 2,
  schedulerAtCapture: { availableMemoryMiB: 11744, cpuReserved: 2, cpuLimit: 4, activeLocks: ["native:rust-build"] },
  images: renders.map(({ name, width, height, theme, variant }) => ({ name, width, height, theme, variant })),
}, null, 2)}\n`, "utf8");
console.log(`Maquettes écrites : ${outputNames.join(", ")}`);
