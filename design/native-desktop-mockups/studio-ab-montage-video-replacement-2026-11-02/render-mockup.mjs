import sharp from "sharp";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { mkdir } from "node:fs/promises";

const directory = path.dirname(fileURLToPath(import.meta.url));
const referencePath = path.join(directory, "reference", "current-build-egui.png");
const outputDirectory = path.join(directory, "mockup");
const width = 1920;
const sourceHeight = 1032;
const boardHeight = 62;
const selectionRowHeight = 58;
const insertAtY = 680;
const outputHeight = sourceHeight + boardHeight + selectionRowHeight;
const rowY = boardHeight + insertAtY;
const timelineClipY = boardHeight + selectionRowHeight + 912;

const colors = {
  panel: "#19191d",
  panelRaised: "#222228",
  line: "#393941",
  text: "#e4e8e8",
  muted: "#a5a6ae",
  accent: "#00c1cd",
  accentDark: "#172c30",
  b: "#a08aff",
  bDark: "#282333",
  track: "#24252a",
  neighboring: "#35313a",
};

function esc(value) {
  return String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function rect(x, y, w, h, fill, stroke = "none", radius = 0, strokeWidth = 1) {
  return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h +
    '" rx="' + radius + '" fill="' + fill + '" stroke="' + stroke +
    '" stroke-width="' + strokeWidth + '"/>';
}

function line(x1, y1, x2, y2, stroke, strokeWidth = 1) {
  return '<line x1="' + x1 + '" y1="' + y1 + '" x2="' + x2 + '" y2="' + y2 +
    '" stroke="' + stroke + '" stroke-width="' + strokeWidth + '"/>';
}

function label(x, y, value, size = 11, fill = colors.text, weight = 400, anchor = "start") {
  return '<text x="' + x + '" y="' + y + '" font-family="Segoe UI, Arial, sans-serif" font-size="' +
    size + '" font-weight="' + weight + '" fill="' + fill + '" text-anchor="' + anchor +
    '">' + esc(value) + "</text>";
}

function button(x, y, w, value, primary = false) {
  const fill = primary ? colors.accent : colors.panelRaised;
  const stroke = primary ? colors.accent : colors.line;
  const ink = primary ? "#06282b" : colors.text;
  return rect(x, y, w, 34, fill, stroke, 5) +
    label(x + w / 2, y + 22, value, 11, ink, 650, "middle");
}

function board(state) {
  const title = state === "entry"
    ? "Montage vidéo · accès à Assembler A/B"
    : state === "selection"
      ? "Assembler A/B · choisir deux clips voisins"
      : "Assembler A/B · résultat dans la séquence active";
  const subtitle = state === "entry"
    ? "Le bouton d’accès apparaît sous la barre d’outils de la timeline"
    : state === "selection"
      ? "Proposition basée sur la capture native du build courant · exemple A=6 s, B=6 s à 00:34"
      : "La paire à 00:34 est remplacée dans la même piste · aucun nouvel élément de séquence";
  return rect(0, 0, width, boardHeight, "#141418", "#303038") +
    label(24, 27, title, 18, colors.text, 700) +
    label(24, 48, subtitle, 10, colors.muted, 400) +
    rect(1647, 13, 244, 36, "#25222f", "#53486f", 18) +
    label(1769, 36, "MAQUETTE · DONNÉES D’EXEMPLE", 9, "#d1c5fa", 700, "middle");
}

function selectionRow(state) {
  let out = rect(8, rowY, 1900, selectionRowHeight, colors.panel, colors.line);
  const ready = state === "selection";
  const result = state === "result";
  out += label(21, rowY + 20, result ? "ALTERNANCE A/B" : "ASSEMBLER A/B", 10, colors.accent, 700);
  out += label(21, rowY + 39, result ? "résultat modifiable" : "blocs de 3 s", 9, colors.muted, 400);

  if (state === "entry") {
    out += button(188, rowY + 12, 164, "Assembler A/B", true);
    out += label(370, rowY + 22, "Choisir A puis le clip suivant B dans la timeline", 11, colors.text, 600);
    out += label(370, rowY + 40, "Même piste et même séquence · les clips suivants restent en place", 9, colors.muted);
    return out;
  }

  const cardA = { x: 188, y: rowY + 7, w: 326, h: 44 };
  const cardB = { x: 522, y: rowY + 7, w: 326, h: 44 };
  out += rect(cardA.x, cardA.y, cardA.w, cardA.h, colors.accentDark, colors.accent, 5);
  out += rect(cardA.x + 9, cardA.y + 8, 20, 20, colors.accent, "none", 4);
  out += label(cardA.x + 19, cardA.y + 22, "A", 10, "#06282b", 700, "middle");
  out += label(cardA.x + 38, cardA.y + 17, ready ? "Clip vidéo A" : "A · Plan A", 10, colors.text, 650);
  out += label(cardA.x + 38, cardA.y + 34, ready ? "source 00–06 s · vitesse 1×" : "0–3 s + 3–6 s · audio coupé", 9, colors.muted);
  if (ready) {
    out += label(cardA.x + cardA.w - 13, cardA.y + 18, "×", 16, colors.muted, 500, "middle");
    out += '<title>Retirer A</title>';
  }

  out += rect(cardB.x, cardB.y, cardB.w, cardB.h, colors.bDark, colors.b, 5);
  out += rect(cardB.x + 9, cardB.y + 8, 20, 20, colors.b, "none", 4);
  out += label(cardB.x + 19, cardB.y + 22, "B", 10, "#241d3a", 700, "middle");
  out += label(cardB.x + 38, cardB.y + 17, ready ? "Clip vidéo B" : "B · Plan B", 10, colors.text, 650);
  out += label(cardB.x + 38, cardB.y + 34, ready ? "source 00–06 s · vitesse 1×" : "0–3 s + 3–6 s · audio coupé", 9, colors.muted);
  if (ready) {
    out += label(cardB.x + cardB.w - 13, cardB.y + 18, "×", 16, colors.muted, 500, "middle");
    out += '<title>Retirer B</title>';
  }

  if (ready) {
    out += button(860, rowY + 12, 108, "Inverser A/B");
    out += label(984, rowY + 22, "Voisins · même piste / séquence", 10, colors.text, 600);
    out += label(984, rowY + 40, "Sortie : 4 segments · 12 s", 9, colors.muted);
    out += button(1571, rowY + 12, 192, "Créer l’alternance", true);
    out += button(1772, rowY + 12, 117, "Annuler");
  } else {
    out += label(875, rowY + 22, "A/B alternés · 4 segments · 12 s", 10, colors.text, 650);
    out += label(875, rowY + 40, "les clips suivants gardent leur position", 9, colors.muted);
    out += label(1571, rowY + 32, "Une seule action Annuler", 10, colors.accent, 600);
  }
  return out;
}

function demoClips(state) {
  const y = timelineClipY;
  const h = 56;
  const trackStart = 174;
  const trackEnd = 1908;
  const x = 554;
  const segmentWidth = 67;
  let out = rect(trackStart, y, trackEnd - trackStart, h, colors.track, colors.line);
  for (let tick = trackStart + 111; tick < trackEnd; tick += 111) {
    out += line(tick, y + 1, tick, y + h - 1, "#303138", 1);
  }

  const previousWidth = x - trackStart;
  out += rect(trackStart, y + 1, previousWidth, h - 2, colors.neighboring, "#65616d", 2);
  out += rect(trackStart, y + 1, previousWidth, 4, "#71717a", "none", 1);
  out += label(trackStart + previousWidth / 2, y + 30, "clips précédents · même piste", 9, colors.muted, 600, "middle");

  function clipSegment(left, w, letter, start, end, role) {
    const accent = letter === "B" ? colors.b : colors.accent;
    const body = letter === "B" ? colors.bDark : colors.accentDark;
    let segment = rect(left, y + 1, w, h - 2, body, accent, 2, 1.5);
    segment += rect(left, y + 1, w, 4, accent, "none", 1);
    if (w >= 60) {
      segment += rect(left + 5, y + 8, 18, 18, accent, "none", 4);
      segment += label(left + 14, y + 21, letter, 9, letter === "A" ? "#06282b" : "#241d3a", 700, "middle");
      segment += label(left + 28, y + 18, role, 8, colors.text, 650);
      segment += label(left + 6, y + 42, start + "–" + end + " s", 8, colors.muted);
    } else {
      segment += label(left + w / 2, y + 22, letter, 10, letter === "A" ? colors.accent : colors.b, 700, "middle");
      segment += label(left + w / 2, y + 40, start + "–" + end, 7, colors.muted, 500, "middle");
    }
    return segment;
  }

  if (state !== "result") {
    out += clipSegment(x, segmentWidth, "A", "0", "6", "Plan A");
    out += clipSegment(x + segmentWidth, segmentWidth, "B", "0", "6", "Plan B");
  } else {
    out += clipSegment(x, segmentWidth / 2, "A", "0", "3", "A");
    out += clipSegment(x + segmentWidth / 2, segmentWidth / 2, "B", "0", "3", "B");
    out += clipSegment(x + segmentWidth, segmentWidth / 2, "A", "3", "6", "A");
    out += clipSegment(x + segmentWidth * 1.5, segmentWidth / 2, "B", "3", "6", "B");
  }

  const nextX = x + segmentWidth * 2;
  const nextWidth = trackEnd - nextX;
  out += rect(nextX, y + 1, nextWidth, h - 2, colors.neighboring, "#65616d", 2);
  out += rect(nextX, y + 1, nextWidth, 4, "#71717a", "none", 1);
  out += label(nextX + nextWidth / 2, y + 24, "suite de la séquence", 9, colors.text, 600, "middle");
  out += label(nextX + nextWidth / 2, y + 41, "position inchangée · même piste", 8, colors.muted, 400, "middle");
  return out;
}

function resultPlayhead() {
  const x = 554;
  let out = rect(171, 801, 7, 289, "#17171b");
  out += rect(550, 800, 7, 290, "#2b2b31");
  out += line(x, 800, x, 1090, "#e5e7eb", 2);
  out += rect(x - 4, 800, 8, 8, "#f4f4f5", "none", 1);
  out += rect(313, 705, 92, 29, colors.panelRaised, colors.line, 4);
  out += label(359, 724, "34.000 s", 10, colors.text, 500, "middle");
  return out;
}

function undoToast() {
  return rect(1312, 1093, 578, 42, "#202d2a", "#477e69", 6) +
    label(1327, 1110, "✓  Alternance A/B créée", 10, "#8ee0b2", 700) +
    label(1327, 1127, "Annuler restaure l’ordre précédent en une seule étape.", 9, colors.text, 500);
}

function overlay(state) {
  let out = '<svg width="' + width + '" height="' + outputHeight + '" viewBox="0 0 ' + width + " " + outputHeight +
    '" xmlns="http://www.w3.org/2000/svg">';
  out += board(state);
  out += selectionRow(state);
  out += demoClips(state);
  if (state === "result") {
    out += resultPlayhead();
    out += undoToast();
  }
  out += "</svg>";
  return out;
}

const metadata = await sharp(referencePath).metadata();
if (metadata.width !== width || metadata.height !== sourceHeight) {
  throw new Error("La capture native attendue est 1920 × 1032 pixels.");
}

const top = await sharp(referencePath)
  .extract({ left: 0, top: 0, width, height: insertAtY })
  .png()
  .toBuffer();
const lower = await sharp(referencePath)
  .extract({ left: 0, top: insertAtY, width, height: sourceHeight - insertAtY })
  .png()
  .toBuffer();
const baseBuffer = await sharp({
  create: {
    width,
    height: outputHeight,
    channels: 4,
    background: { r: 20, g: 20, b: 24, alpha: 1 },
  },
})
  .composite([
    { input: top, left: 0, top: boardHeight },
    { input: lower, left: 0, top: rowY + selectionRowHeight },
  ])
  .png()
  .toBuffer();

await mkdir(outputDirectory, { recursive: true });
for (const state of ["entry", "selection", "result"]) {
  const outputPath = path.join(outputDirectory, "montage-" + state + ".png");
  await sharp(baseBuffer)
    .composite([{ input: Buffer.from(overlay(state)), left: 0, top: 0 }])
    .png()
    .toFile(outputPath);
  process.stdout.write(outputPath + "\n");
}
