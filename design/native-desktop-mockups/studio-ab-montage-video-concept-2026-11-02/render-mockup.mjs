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
  "montage-video",
  "editing-studio-montage-video.png",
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
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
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
  let out = rect(x, y, w, 54, body, stroke, 4);
  out += rect(x, y, w, 4, head, "none", 2);
  if (badge) {
    out += rect(x + 7, y + 10, 20, 18, badgeFill, "none", 4);
    out += text(x + 17, y + 23, badge, 9, badgeInk, 700, "middle");
  }
  out += text(x + 33, y + 23, label, labelSize, colors.text, 600);
  return out;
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

function timelineToolbar(state) {
  let out = rect(273, 640, 1638, 39, colors.header, colors.line, 0);
  out += button(280, 645, 29, "+", false);
  out += button(314, 645, 75, "＋ Piste", false);
  out += button(396, 645, 126, "Assembler A/B", state === "selection", state === "selection");
  out += text(536, 664, "↖", 17, colors.text, 400, "middle");
  out += text(574, 664, "↶", 16, colors.muted, 400, "middle");
  out += text(608, 664, "↷", 16, colors.muted, 400, "middle");
  out += text(654, 664, "✂", 14, colors.muted, 400, "middle");
  out += text(690, 664, "▤", 14, colors.muted, 400, "middle");
  out += text(731, 664, "⇥", 16, colors.muted, 400, "middle");
  out += rect(827, 648, 88, 24, colors.raised, colors.line, 4);
  out += text(871, 665, state === "result" ? "3.000 s" : "6.000 s", 11, colors.text, 500, "middle");
  out += text(1505, 664, "◫", 15, colors.muted, 400, "middle");
  out += text(1540, 664, "⌕", 17, colors.muted, 400, "middle");
  out += rect(1560, 656, 96, 5, "#3A3A42", "none", 2);
  out += rect(1601, 652, 12, 14, colors.text, "none", 4);
  out += text(1680, 664, "⊞", 15, colors.muted, 400, "middle");
  out += text(1730, 664, "⛶", 14, colors.muted, 400, "middle");
  out += text(1790, 664, "Sélection de passages", 10, colors.text, 500, "middle");
  return out;
}

function timelineInfo(state) {
  let out = rect(279, 682, 1626, 38, "#202025", colors.line, 5);
  if (state === "selection") {
    out += text(292, 697, "SÉLECTION A/B", 9, colors.accent, 700);
    out += text(292, 711, "2 clips vidéo choisis", 10, colors.text, 500);
    out += rect(478, 687, 190, 27, "#182E33", colors.accent, 5);
    out += rect(485, 692, 18, 17, colors.accent, "none", 4);
    out += text(494, 705, "A", 9, colors.onAccent, 700, "middle");
    out += text(510, 705, "Rush A.mp4", 10, colors.text, 500);
    out += rect(679, 687, 198, 27, "#22212A", colors.b, 5);
    out += rect(686, 692, 18, 17, colors.b, "none", 4);
    out += text(695, 705, "B", 9, "#241D3A", 700, "middle");
    out += text(711, 705, "Produit B.mp4", 10, colors.text, 500);
    out += button(1638, 687, 207, "Créer la séquence A/B", true);
    out += text(1887, 704, "×", 16, colors.muted, 400, "middle");
  } else {
    out += rect(291, 692, 18, 18, "#20352E", colors.textHead, 8);
    out += text(300, 705, "✓", 11, colors.textHead, 700, "middle");
    out += text(320, 700, "Séquence A/B créée", 11, colors.text, 700);
    out += text(320, 714, "Elle apparaît dans Séquences et se lit dans Aperçu du montage.", 10, colors.muted, 400);
  }
  return out;
}

function ruler(state) {
  const y = 722;
  let out = rect(278, y, 1630, 28, "#19191D", colors.line, 0);
  out += rect(278, y, 147, 28, "#1B1B1F", colors.line, 0);
  for (let seconds = 0; seconds <= 16; seconds += 2) {
    const x = 425 + seconds * 92.5;
    out += '<line x1="' + x + '" y1="' + (y + 12) + '" x2="' + x + '" y2="' + (y + 28) +
      '" stroke="#3A3A42" stroke-width="1"/>';
    out += text(x + 3, y + 10, "00:" + String(seconds).padStart(2, "0"), 9, colors.muted, 400);
  }
  const playhead = state === "result" ? 3 : 6;
  const x = 425 + playhead * 92.5;
  out += '<line x1="' + x + '" y1="' + y + '" x2="' + x + '" y2="924" stroke="#FFFFFF" stroke-width="1.5"/>';
  out += rect(x - 4, y - 1, 8, 8, "#FFFFFF", "none", 1);
  return out;
}

function timeline(state) {
  let out = rect(272, 638, 1640, 378, colors.panel, colors.line, 9);
  out += timelineToolbar(state);
  out += timelineInfo(state);
  out += ruler(state);

  if (state === "selection") {
    out += trackHeader(751, "Plans", true);
    out += clip(425, 753, 555, "VIDÉO · Rush A.mp4", "A", { stroke: colors.accent });
    out += clip(980, 753, 555, "VIDÉO · Produit B.mp4", "B", { stroke: colors.b });
  } else {
    out += trackHeader(751, "Plans", true);
    out += clip(425, 753, 278, "00–03 s", "A", { stroke: colors.accent });
    out += clip(703, 753, 278, "00–03 s", "B", { stroke: colors.b });
    out += clip(981, 753, 278, "03–06 s", "A", { stroke: colors.accent });
    out += clip(1259, 753, 278, "03–06 s", "B", { stroke: colors.b });
  }
  out += trackHeader(809, "Habillage");
  out += clip(425, 811, 370, "TEXTE · Titre de la séquence", "", {
    body: colors.textClip,
    head: colors.textHead,
  });
  out += trackHeader(867, "Audio");
  out += clip(1535, 869, 370, "AUDIO · Ambiance.wav", "", {
    body: colors.audio,
    head: colors.audioHead,
  });
  return out;
}

function sequencePanel(state) {
  let out = rect(286, 179, 376, 430, colors.panel);
  out += text(292, 199, "ORDRE NARRATIF", 11, colors.accent, 700);
  out += text(292, 219, "Réordonne ici : les liens suivent leur plan;", 9, colors.muted);
  out += text(292, 231, "les calques libres restent en place.", 9, colors.muted);
  out += text(292, 256, "Séquence principale · 2 éléments", 10, colors.text, 700);
  out += rect(292, 267, 354, 36, "#222228", state === "selection" ? colors.accent : colors.line, 4);
  out += text(302, 282, "01  VIDÉO · Rush A.mp4", 10, colors.text, 600);
  out += text(302, 296, "0.00 s · 6.00 s", 9, colors.muted);
  out += rect(292, 307, 354, 36, "#222228", colors.line, 4);
  out += text(302, 322, "02  VIDÉO · Produit B.mp4", 10, colors.text, 600);
  out += text(302, 336, "6.00 s · 6.00 s", 9, colors.muted);
  if (state === "selection") {
    out += button(292, 356, 246, "Ajouter le clip sélectionné à la séquence");
    out += text(292, 397, "A et B sont choisis dans la piste du bas.", 9, colors.muted);
  } else {
    out += rect(292, 354, 354, 28, "#253337", colors.accent, 4);
    out += text(302, 372, "Comparaison A/B · 4 éléments", 10, colors.accent, 700);
    for (const row of [
      ["01", "A · 00–03 s"],
      ["02", "B · 00–03 s"],
      ["03", "A · 03–06 s"],
      ["04", "B · 03–06 s"],
    ]) {
      const index = ["01", "02", "03", "04"].indexOf(row[0]);
      const y = 389 + index * 32;
      out += rect(292, y, 354, 28, "#222228", colors.line, 4);
      out += text(302, y + 18, row[0], 9, colors.accent, 700);
      out += text(332, y + 18, row[1], 10, colors.text, 500);
    }
  }
  return out;
}

function inspector(state) {
  const position = state === "result" ? "3.000 s" : "6.000 s";
  const duration = state === "result" ? "3.000 s" : "6.000 s";
  let out = rect(1376, 174, 477, 432, colors.panel);
  out += button(1385, 185, 166, "Partager cette sélection");
  out += rect(1385, 222, 458, 54, colors.raised, colors.line, 6);
  out += text(1397, 243, "▶", 11, colors.accent, 600);
  out += text(1416, 243, "Produit B.mp4", 11, colors.text, 700);
  out += text(1397, 262, "Clip sélectionné · Plans", 9, colors.muted, 400);
  out += rect(1385, 285, 458, 174, colors.raised, colors.line, 6);
  out += text(1397, 305, "BORNES TEMPORELLES DU CLIP", 9, colors.accent, 700);
  out += text(1397, 329, "Position timeline", 10, colors.muted);
  out += rect(1705, 313, 124, 24, colors.panel, colors.line, 4);
  out += text(1767, 330, position, 10, colors.text, 500, "middle");
  out += text(1397, 360, "Entrée source", 10, colors.muted);
  out += rect(1705, 344, 124, 24, colors.panel, colors.line, 4);
  out += text(1767, 361, "0.000 s", 10, colors.text, 500, "middle");
  out += text(1397, 391, "Durée", 10, colors.muted);
  out += rect(1705, 375, 124, 24, colors.panel, colors.line, 4);
  out += text(1767, 392, duration, 10, colors.text, 500, "middle");
  out += button(1397, 410, 430, "Appliquer les bornes");
  out += rect(1385, 468, 458, 127, colors.raised, colors.line, 6);
  out += text(1397, 488, "CADRAGE & TRANSFORMATION", 9, colors.accent, 700);
  out += text(1397, 515, "Échelle", 10, colors.muted);
  out += text(1829, 515, "100 %", 10, colors.text, 500, "end");
  out += text(1397, 541, "Position X / Y", 10, colors.muted);
  out += text(1829, 541, "0 / 0", 10, colors.text, 500, "end");
  out += text(1397, 567, "Opacité", 10, colors.muted);
  out += text(1829, 567, "100 %", 10, colors.text, 500, "end");
  return out;
}

function preview(state) {
  const letter = state === "result" ? "B" : "B";
  const line = state === "result" ? "SEGMENT B · 00:03–00:06" : "CLIP B · SÉLECTION";
  let out = rect(684, 188, 670, 376, "#0A0A0D", "#33333E", 2, 2);
  out += '<defs><linearGradient id="screen" x1="0" x2="1" y1="0" y2="1">' +
    '<stop offset="0" stop-color="#17242B"/><stop offset="1" stop-color="#30243F"/></linearGradient></defs>';
  out += rect(693, 197, 652, 358, "url(#screen)");
  out += '<circle cx="1019" cy="365" r="96" fill="#FFFFFF" opacity=".045"/>';
  out += '<circle cx="1019" cy="365" r="68" fill="none" stroke="#FFFFFF" stroke-opacity=".12" stroke-width="1"/>';
  out += text(1019, 397, letter, 104, "#F3F2F7", 700, "middle");
  out += rect(706, 210, 126, 22, "#0D1118", "none", 4);
  out += text(769, 225, "IMAGE FICTIVE", 9, "#B5C2C4", 700, "middle");
  out += rect(877, 503, 284, 27, "#0D1118", "#47414F", 5);
  out += text(1019, 521, line, 10, colors.text, 600, "middle");
  out += text(1019, 544, "Aperçu plein écran du clip sous le curseur.", 9, "#D4D4DA", 400, "middle");
  const time = state === "result" ? "00:03.000" : "00:06.000";
  out += rect(976, 568, 198, 27, "#202025", "none", 4);
  out += text(1075, 587, time + " / 00:16.000", 10, colors.accent, 500, "middle");
  return out;
}

function overlay(state) {
  const title = state === "selection"
    ? "1. Sélectionner A et B dans Montage vidéo"
    : "2. Retrouver la séquence A/B dans Montage vidéo";
  const subtitle = state === "selection"
    ? "La commande se trouve dans cette vue; les clips se choisissent dans sa Timeline intégrée."
    : "Le résultat rejoint l’ordre narratif et se lit dans l’aperçu déjà présent.";
  return '<svg width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + " " + height +
    '" xmlns="http://www.w3.org/2000/svg">' +
    rect(0, 0, width, boardHeight, "#141418", "#2C2C34", 0) +
    text(30, 29, title, 20, colors.text, 700) +
    text(30, 51, subtitle, 11, "#A7A7AF", 400) +
    rect(1596, 16, 294, 36, "#232329", "#46414F", 18) +
    text(1743, 39, "CONCEPT · CAPTURE DE RÉFÉRENCE 30/10", 9, "#D0C5F5", 700, "middle") +
    '<g transform="translate(0 ' + boardHeight + ')">' +
    sequencePanel(state) +
    inspector(state) +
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
  const outputPath = path.join(outputDirectory, "montage-" + state + ".png");
  await sharp(baseBuffer)
    .composite([{ input: Buffer.from(overlay(state)), left: 0, top: 0 }])
    .png()
    .toFile(outputPath);
  process.stdout.write(outputPath + "\n");
}
