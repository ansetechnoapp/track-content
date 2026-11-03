import sharp from "sharp";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { mkdir } from "node:fs/promises";

const directory = path.dirname(fileURLToPath(import.meta.url));
const baselinePath = path.join(
  directory,
  "..",
  "studio-dual-editors-2026-10-30",
  "implementation-5bcfb5ce",
  "timeline",
  "editing-studio-timeline.png",
);
const outputDirectory = path.join(directory, "mockup");
const boardHeight = 68;
const width = 1920;
const height = 1028 + boardHeight;

const colors = {
  panel: "#1B1B1F",
  header: "#222228",
  raised: "#24242A",
  line: "#2C2C34",
  muted: "#96969E",
  text: "#E4E8E8",
  accent: "#00C1CD",
  onAccent: "#06282B",
  video: "#182E33",
  textClip: "#1A3328",
  textHead: "#4FBF8F",
  audio: "#1A2B3D",
  audioHead: "#5B87A8",
  b: "#A08AFF",
};

function esc(value) {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function rect(x, y, w, h, fill, stroke = "none", radius = 0, strokeWidth = 1) {
  return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h +
    '" rx="' + radius + '" fill="' + fill + '" stroke="' + stroke +
    '" stroke-width="' + strokeWidth + '"/>';
}

function text(x, y, value, size = 12, fill = colors.text, weight = 400, anchor = "start") {
  return '<text x="' + x + '" y="' + y + '" font-family="Segoe UI, Arial, sans-serif" font-size="' +
    size + '" font-weight="' + weight + '" fill="' + fill + '" text-anchor="' + anchor +
    '">' + esc(value) + "</text>";
}

function button(x, y, w, label, primary = false, active = false) {
  const fill = primary ? colors.accent : active ? "#253337" : colors.raised;
  const stroke = primary ? colors.accent : active ? colors.accent : colors.line;
  const ink = primary ? colors.onAccent : colors.text;
  return rect(x, y, w, 28, fill, stroke, 5) +
    text(x + w / 2, y + 18, label, 11, ink, 600, "middle");
}

function clip(x, y, w, label, badge, options = {}) {
  const body = options.body || colors.video;
  const head = options.head || colors.accent;
  const stroke = options.stroke || colors.line;
  const badgeFill = badge === "B" ? colors.b : colors.accent;
  const badgeInk = badge === "B" ? "#241D3A" : colors.onAccent;
  const labelSize = w < 150 ? 8 : w < 230 ? 9 : 10;
  const badgeWidth = badge ? 20 : 0;
  let result = rect(x, y, w, 54, body, stroke, 4);
  result += rect(x, y, w, 4, head, "none", 2);
  if (badge) {
    result += rect(x + 7, y + 10, badgeWidth, 18, badgeFill, "none", 4);
    result += text(x + 17, y + 23, badge, 9, badgeInk, 700, "middle");
  }
  result += text(x + 8 + badgeWidth, y + 23, label, labelSize, colors.text, 600);
  return result;
}

function trackHeader(y, label, video = false) {
  const iconColor = video ? colors.accent : colors.muted;
  return rect(278, y, 1630, 57, "#1D1D22", colors.line, 0) +
    text(290, y + 21, "≡", 14, colors.muted, 500) +
    text(311, y + 21, "▣", 11, iconColor, 500) +
    text(334, y + 21, "◉", 11, colors.muted, 500) +
    text(356, y + 21, "◖", 11, colors.muted, 500) +
    text(380, y + 21, "⋮", 13, colors.muted, 600) +
    text(399, y + 21, label, 11, colors.text, 600);
}

function toolbar(state) {
  let out = rect(273, 626, 1638, 39, colors.header, colors.line, 0);
  out += button(280, 631, 29, "+", false);
  out += button(314, 631, 75, "＋ Calque", false);
  out += button(396, 631, 126, "Assembler A/B", state === "selection", state === "selection");
  out += text(536, 650, "↖", 17, colors.text, 400, "middle");
  out += text(574, 650, "↶", 16, colors.muted, 400, "middle");
  out += text(608, 650, "↷", 16, colors.muted, 400, "middle");
  out += text(654, 650, "✂", 14, colors.muted, 400, "middle");
  out += text(690, 650, "▤", 14, colors.muted, 400, "middle");
  out += text(731, 650, "⇥", 16, colors.muted, 400, "middle");
  out += rect(827, 634, 88, 24, colors.raised, colors.line, 4);
  out += text(871, 651, state === "result" ? "3.000 s" : "0.000 s", 11, colors.text, 500, "middle");
  out += text(1505, 650, "◫", 15, colors.muted, 400, "middle");
  out += text(1540, 650, "⌕", 17, colors.muted, 400, "middle");
  out += rect(1560, 642, 96, 5, "#3A3A42", "none", 2);
  out += rect(1601, 638, 12, 14, colors.text, "none", 4);
  out += text(1680, 650, "⊞", 15, colors.muted, 400, "middle");
  out += text(1730, 650, "⛶", 14, colors.muted, 400, "middle");
  out += text(1790, 650, "Sélection de passages", 10, colors.text, 500, "middle");
  return out;
}

function infoStrip(state) {
  let out = rect(279, 669, 1626, 39, "#202025", colors.line, 5);
  if (state === "selection") {
    out += text(292, 685, "SÉLECTION A/B", 9, colors.accent, 700);
    out += text(292, 699, "2 clips vidéo choisis", 10, colors.text, 500);
    out += rect(478, 675, 192, 27, "#182E33", colors.accent, 5);
    out += rect(485, 680, 18, 17, colors.accent, "none", 4);
    out += text(494, 693, "A", 9, colors.onAccent, 700, "middle");
    out += text(510, 693, "Rush A.mp4", 10, colors.text, 500);
    out += rect(681, 675, 198, 27, "#22212A", colors.b, 5);
    out += rect(688, 680, 18, 17, colors.b, "none", 4);
    out += text(697, 693, "B", 9, "#241D3A", 700, "middle");
    out += text(713, 693, "Produit B.mp4", 10, colors.text, 500);
    out += button(1640, 675, 204, "Créer le montage A/B", true);
    out += text(1887, 692, "×", 16, colors.muted, 400, "middle");
  } else {
    out += rect(291, 678, 18, 18, "#20352E", colors.textHead, 8);
    out += text(300, 691, "✓", 11, colors.textHead, 700, "middle");
    out += text(320, 686, "Montage A/B créé", 11, colors.text, 700);
    out += text(320, 700, "À lire dans Aperçu du montage · une vidéo à la fois", 10, colors.muted, 400);
    out += rect(1658, 676, 190, 24, "#253337", colors.accent, 12);
    out += text(1753, 692, "INSÉRÉ AU CURSEUR", 9, colors.accent, 700, "middle");
  }
  return out;
}

function ruler(state) {
  const y = 710;
  let out = rect(278, y, 1630, 32, "#19191D", colors.line, 0);
  out += rect(278, y, 147, 32, "#1B1B1F", colors.line, 0);
  for (let seconds = 0; seconds <= 16; seconds += 2) {
    const x = 425 + seconds * 92.5;
    out += '<line x1="' + x + '" y1="' + (y + 14) + '" x2="' + x + '" y2="' + (y + 32) +
      '" stroke="#3A3A42" stroke-width="1"/>';
    out += text(x + 3, y + 11, "00:" + String(seconds).padStart(2, "0"), 9, colors.muted, 400);
  }
  const playhead = state === "result" ? 3 : 0;
  const x = 425 + playhead * 92.5;
  out += '<line x1="' + x + '" y1="' + y + '" x2="' + x + '" y2="977" stroke="#FFFFFF" stroke-width="1.5"/>';
  out += rect(x - 4, y - 1, 8, 8, "#FFFFFF", "none", 1);
  return out;
}

function timeline(state) {
  let out = rect(272, 624, 1640, 392, colors.panel, colors.line, 9);
  out += toolbar(state);
  out += infoStrip(state);
  out += ruler(state);

  if (state === "selection") {
    out += trackHeader(744, "Plans", true);
    out += clip(425, 746, 555, "VIDÉO · Rush A.mp4", "A", {
      stroke: colors.accent,
    });
    out += clip(980, 746, 555, "VIDÉO · Produit B.mp4", "B", {
      stroke: colors.b,
    });
    out += trackHeader(802, "Habillage");
    out += clip(425, 804, 370, "TEXTE · Titre de séquence", "", {
      body: colors.textClip,
      head: colors.textHead,
    });
    out += trackHeader(860, "Audio");
    out += clip(1535, 862, 370, "AUDIO · Ambiance.wav", "", {
      body: colors.audio,
      head: colors.audioHead,
    });
  } else {
    out += trackHeader(744, "A/B", true);
    out += clip(425, 746, 278, "00–03 s", "A", { stroke: colors.accent });
    out += clip(703, 746, 278, "00–03 s", "B", { stroke: colors.b });
    out += clip(981, 746, 278, "03–06 s", "A", { stroke: colors.accent });
    out += clip(1259, 746, 278, "03–06 s", "B", { stroke: colors.b });
    out += trackHeader(802, "Plans", true);
    out += clip(425, 804, 555, "VIDÉO · Rush A.mp4", "A", {
      stroke: colors.accent,
    });
    out += clip(980, 804, 555, "VIDÉO · Produit B.mp4", "B", {
      stroke: colors.b,
    });
    out += trackHeader(860, "Habillage");
    out += clip(425, 862, 370, "TEXTE · Titre de séquence", "", {
      body: colors.textClip,
      head: colors.textHead,
    });
    out += trackHeader(918, "Audio");
    out += clip(1535, 920, 370, "AUDIO · Ambiance.wav", "", {
      body: colors.audio,
      head: colors.audioHead,
    });
  }
  return out;
}

function preview(state) {
  const letter = state === "result" ? "B" : "A";
  const line = state === "result" ? "SEGMENT B · 00:03–00:06" : "CLIP A · SÉLECTION";
  let out = rect(810, 232, 563, 317, "#0A0A0D", "#33333E", 2, 2);
  out += '<defs><linearGradient id="screen" x1="0" x2="1" y1="0" y2="1">' +
    '<stop offset="0" stop-color="#17242B"/><stop offset="1" stop-color="#30243F"/></linearGradient></defs>';
  out += rect(819, 241, 545, 299, "url(#screen)", "none", 0);
  out += '<circle cx="1091" cy="374" r="84" fill="#FFFFFF" opacity=".045"/>';
  out += '<circle cx="1091" cy="374" r="61" fill="none" stroke="#FFFFFF" stroke-opacity=".12" stroke-width="1"/>';
  out += text(1091, 402, letter, 96, "#F3F2F7", 700, "middle");
  out += rect(830, 252, 126, 22, "#0D1118", "none", 4);
  out += text(893, 267, "IMAGE FICTIVE", 9, "#B5C2C4", 700, "middle");
  out += rect(964, 493, 255, 28, "#0D1118", "#47414F", 5);
  out += text(1091, 511, line, 10, colors.text, 600, "middle");
  out += text(1091, 534, "Un seul clip visible à la fois dans l’aperçu.", 9, "#D4D4DA", 400, "middle");
  const time = state === "result" ? "00:03.000" : "00:00.000";
  out += rect(1031, 555, 198, 27, "#202025", "none", 4);
  out += text(1130, 574, time + " / 00:16.000", 10, colors.accent, 500, "middle");
  return out;
}

function overlay(state) {
  const title = state === "selection"
    ? "1. Choisir les vidéos dans Timeline"
    : "2. Lire le résultat dans l’aperçu";
  const subtitle = state === "selection"
    ? "La sélection A puis B se fait sur les clips déjà posés dans la composition."
    : "Le montage reste éditable dans la même composition et se relit dans le moniteur existant.";
  return '<svg width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + " " + height +
    '" xmlns="http://www.w3.org/2000/svg">' +
    rect(0, 0, width, boardHeight, "#141418", "#2C2C34", 0) +
    text(30, 29, title, 20, colors.text, 700) +
    text(30, 51, subtitle, 11, "#A7A7AF", 400) +
    rect(1596, 16, 294, 36, "#232329", "#46414F", 18) +
    text(1743, 39, "CONCEPT · CAPTURE DE RÉFÉRENCE 30/10", 9, "#D0C5F5", 700, "middle") +
    '<g transform="translate(0 ' + boardHeight + ')">' +
    // This header button was removed from the current source; the latest code puts Library in the panel menu.
    rect(1674, 130, 99, 28, "#303030") +
    preview(state) +
    timeline(state) +
    "</g></svg>";
}

const baseBuffer = await sharp(baselinePath)
  .extend({ top: boardHeight, bottom: 0, background: { r: 20, g: 20, b: 24, alpha: 1 } })
  .png()
  .toBuffer();

await mkdir(outputDirectory, { recursive: true });

for (const state of ["selection", "result"]) {
  const outputPath = path.join(outputDirectory, "timeline-" + state + ".png");
  await sharp(baseBuffer)
    .composite([{ input: Buffer.from(overlay(state)), left: 0, top: 0 }])
    .png()
    .toFile(outputPath);
  process.stdout.write(outputPath + "\n");
}
