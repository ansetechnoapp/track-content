import { mkdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const darkSource = path.join(directory, "baseline-dark-studio-user.png");
const lightSource = path.join(directory, "baseline-light-settings-user.png");
const width = 508;

await mkdir(directory, { recursive: true });

const palettes = {
  dark: {
    page: "#111315",
    panel: "#111315",
    surface: "#1b1e22",
    raised: "#23272c",
    border: "#363c43",
    text: "#e5e9ed",
    muted: "#a0a9b2",
    quiet: "#87919a",
    accent: "#08c2cd",
    accentSoft: "#15393d",
    accentText: "#8be5e9",
    disabled: "#5e6069",
    window: "#202023",
  },
  light: {
    page: "#f6f7f9",
    panel: "#f8f9fb",
    surface: "#ffffff",
    raised: "#f3f5f7",
    border: "#d8dce1",
    text: "#1f2328",
    muted: "#555d66",
    quiet: "#78818b",
    accent: "#0e7490",
    accentSoft: "#d9eef3",
    accentText: "#0e7490",
    disabled: "#a2a8af",
    window: "#202023",
  },
};

function escapeXml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function rect(x, y, w, h, fill, stroke = "none", radius = 0, extra = "") {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${radius}" fill="${fill}" stroke="${stroke}" ${extra}/>`;
}

function line(x1, y1, x2, y2, color, width = 1) {
  return `<path d="M${x1} ${y1}H${x2}" fill="none" stroke="${color}" stroke-width="${width}"/>`;
}

function text(x, y, value, color, size = 13, weight = 400, extra = "") {
  return `<text x="${x}" y="${y}" fill="${color}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}px" font-weight="${weight}" ${extra}>${escapeXml(value)}</text>`;
}

function panelSvg(mode, height) {
  const p = palettes[mode];
  const margin = 18;
  const inner = width - margin * 2;
  const pieces = [
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">`,
    rect(0, 0, width, height, p.panel),
    rect(0, 0, 16, height, p.page),
    rect(15, 0, 1, height, p.border),
    text(26, 22, "v", p.muted, 11, 500),
    text(42, 24, "Scripts agents", p.text, 13, 500),
    line(16, 36, width, 36, p.border),
  ];

  const stepY = 47;
  const gap = 4;
  const stepWidth = (inner - gap * 3) / 4;
  const steps = ["Catalogue", "Précontrôle", "Confirmation", "Résultats"];
  for (let index = 0; index < steps.length; index += 1) {
    const x = margin + index * (stepWidth + gap);
    const selected = index === 0;
    const fill = selected ? p.accentSoft : p.panel;
    const stroke = selected ? p.accent : p.border;
    const color = selected ? p.accentText : p.disabled;
    pieces.push(rect(x, stepY, stepWidth, 36, fill, stroke, 4));
    pieces.push(text(x + 9, stepY + 23, `0${index + 1}`, color, 11, 700));
    pieces.push(text(x + 29, stepY + 23, steps[index], color, 11, selected ? 600 : 400));
  }
  pieces.push(line(margin, 94, width - margin, 94, p.border));

  pieces.push(text(margin, 116, "Rechercher une action", p.muted, 11, 500));
  const buttonWidth = 88;
  const searchWidth = inner - buttonWidth - 8;
  pieces.push(rect(margin, 124, searchWidth, 36, p.surface, p.border, 4));
  pieces.push(text(margin + 11, 147, "Nom, famille ou identifiant…", p.quiet, 12));
  pieces.push(rect(margin + searchWidth + 8, 124, buttonWidth, 36, p.surface, p.border, 4));
  pieces.push(text(margin + searchWidth + 20, 147, "Actualiser", p.text, 11, 500));

  pieces.push(rect(margin, 169, 147, 31, p.surface, p.border, 4));
  pieces.push(text(margin + 11, 189, "Famille · Tout  v", p.text, 11, 500));
  pieces.push(text(margin + 159, 189, "101 actions · 101 résultats", p.muted, 11));

  const listY = 211;
  const listHeight = 204;
  pieces.push(rect(margin, listY, inner, listHeight, p.surface, p.border, 8));
  pieces.push(text(margin + 14, listY + 24, "Actions", p.text, 15, 600));
  pieces.push(line(margin + 14, listY + 36, width - margin - 14, listY + 36, p.border));
  pieces.push(text(margin + 16, listY + 59, "Rendre la recréation Canvas/WebCodecs", p.text, 12, 500));
  pieces.push(text(margin + 16, listY + 78, "Animation · risque write", p.muted, 10));
  pieces.push(text(margin + 16, listY + 95, "video.canvas-webcodecs-styleframe", p.quiet, 10));
  pieces.push(line(margin + 14, listY + 108, width - margin - 14, listY + 108, p.border));
  pieces.push(text(margin + 16, listY + 132, "Précontrôle legacy HyperFrames ·", p.text, 12, 500));
  pieces.push(text(margin + 16, listY + 149, "compositions existantes", p.text, 12, 500));
  pieces.push(text(margin + 16, listY + 169, "Animation · risque read · hyperframes.preflight", p.muted, 10));

  const detailY = 427;
  const detailHeight = 389;
  pieces.push(rect(margin, detailY, inner, detailHeight, p.surface, p.border, 8));
  pieces.push(text(margin + 15, detailY + 23, "ACTION SÉLECTIONNÉE · Diagnostic", p.quiet, 9, 600, 'letter-spacing="0.3"'));
  pieces.push(text(margin + 15, detailY + 52, "Vérifier Node.js", p.text, 20, 500));
  pieces.push(text(margin + 15, detailY + 76, "Confirme que le runtime Node.js attendu par les scripts", p.muted, 12));
  pieces.push(text(margin + 15, detailY + 94, "est disponible.", p.muted, 12));
  pieces.push(rect(width - margin - 91, detailY + 35, 76, 24, p.accentSoft, "none", 12));
  pieces.push(text(width - margin - 53, detailY + 51, "Diagnostic", p.accentText, 10, 600, 'text-anchor="middle"'));
  pieces.push(text(margin + 15, detailY + 122, "node · risque read · durée estimée 2 s · réversible", p.muted, 10));
  pieces.push(text(margin + 15, detailY + 144, "Ressources demandées · 1 thread CPU · 256 Mio · profil light", p.quiet, 10));
  pieces.push(line(margin + 15, detailY + 161, width - margin - 15, detailY + 161, p.border));
  pieces.push(text(margin + 15, detailY + 187, "Paramètres de l’action", p.text, 13, 600));
  pieces.push(text(margin + 15, detailY + 211, "Aucun paramètre à renseigner.", p.muted, 11));
  pieces.push(line(margin + 15, detailY + 231, width - margin - 15, detailY + 231, p.border));
  pieces.push(text(margin + 15, detailY + 257, "Résultats prévus", p.text, 13, 600));
  pieces.push(rect(margin + 15, detailY + 274, 5, 5, p.accent, "none", 2));
  pieces.push(text(margin + 29, detailY + 282, "Version Node.js dans le journal", p.muted, 11));
  pieces.push(rect(margin + 15, detailY + 314, inner - 30, 36, p.accentSoft, p.accent, 4));
  pieces.push(text(width / 2, detailY + 337, "Précontrôler cette action", p.accentText, 12, 600, 'text-anchor="middle"'));
  pieces.push(`</svg>`);
  return pieces.join("");
}

function darkTitlebarSvg() {
  return Buffer.from(`
    <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="38" viewBox="0 0 ${width} 38">
      ${rect(0, 0, width, 38, "#202023")}
      ${line(0, 37, width, 37, "#35353a")}
      ${text(61, 24, "Exporter la timeline", "#888a93", 11)}
      ${text(238, 24, "O  +  |  []", "#c4c5cc", 12)}
      ${line(415, 0, 415, 38, "#38383f")}
      ${text(435, 25, "−", "#dedee2", 17, 400, 'text-anchor="middle"')}
      ${rect(455, 11, 12, 12, "none", "#dedee2", 1)}
      ${text(492, 25, "×", "#dedee2", 18, 400, 'text-anchor="middle"')}
    </svg>`);
}

const darkOutput = path.join(directory, "proposition-sombre-studio.png");
const lightOutput = path.join(directory, "proposition-claire-parametres.png");

const darkPanel = await sharp(Buffer.from(panelSvg("dark", 990))).png().toBuffer();
const darkTitlebar = darkTitlebarSvg();
await sharp(darkSource)
  .composite([
    { input: darkTitlebar, left: 1412, top: 0 },
    { input: darkPanel, left: 1412, top: 38 },
  ])
  .png()
  .toFile(darkOutput);

const lightPanel = await sharp(Buffer.from(panelSvg("light", 958))).png().toBuffer();
await sharp(lightSource)
  .composite([{ input: lightPanel, left: 1412, top: 70 }])
  .png()
  .toFile(lightOutput);

console.log(JSON.stringify({ darkOutput, lightOutput, width: 1920, height: 1028 }));
