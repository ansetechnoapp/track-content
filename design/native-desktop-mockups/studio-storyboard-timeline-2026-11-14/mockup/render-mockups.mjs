import { execFileSync } from "node:child_process";
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const outDir = path.dirname(fileURLToPath(import.meta.url));

const C = {
  app: "#141414",
  panel: "#262626",
  panel2: "#222222",
  canvas: "#121314",
  nav: "#303132",
  line: "#404040",
  text: "#e0e5e5",
  muted: "#9c9c9c",
  dim: "#7c7c7c",
  accent: "#00c1cd",
  accentSoft: "#163b3d",
  amber: "#d0a964",
  red: "#ed917a",
  green: "#90c58f",
};

function esc(value) {
  return String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}

function rect(x, y, w, h, fill, stroke = "none", radius = 0, extra = "") {
  return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="' + radius + '" fill="' + fill + '" stroke="' + stroke + '" ' + extra + '/>';
}

function line(x1, y1, x2, y2, color = C.line, width = 1, extra = "") {
  return '<line x1="' + x1 + '" y1="' + y1 + '" x2="' + x2 + '" y2="' + y2 + '" stroke="' + color + '" stroke-width="' + width + '" ' + extra + '/>';
}

function text(x, y, value, size = 12, color = C.text, weight = 400, extra = "") {
  return '<text x="' + x + '" y="' + y + '" fill="' + color + '" font-family="Segoe UI, Arial, sans-serif" font-size="' + size + '" font-weight="' + weight + '" ' + extra + '>' + esc(value) + '</text>';
}

function button(x, y, w, h, label, mode = "quiet", size = 11) {
  const fill = mode === "active" ? C.accentSoft : mode === "disabled" ? "#343536" : "#303233";
  const stroke = mode === "active" ? C.accent : mode === "disabled" ? "#37393a" : C.line;
  const color = mode === "disabled" ? "#75787a" : mode === "active" ? C.accent : C.text;
  return rect(x, y, w, h, fill, stroke, 5) + text(x + w / 2, y + h / 2 + size * 0.34, label, size, color, mode === "active" ? 600 : 400, 'text-anchor="middle"');
}

function badge(x, y, label, color = C.amber) {
  const w = label.length * 6.1 + 16;
  return rect(x, y, w, 20, "#342d24", "#6a5337", 5) + text(x + 8, y + 13.5, label, 9, color, 700, 'letter-spacing="0.25"');
}

function cabinScene(x, y, w, h, variant = 0, main = false) {
  const sky = ["#17252b", "#1b2b31", "#172832", "#202c31"][variant % 4];
  let s = '<g clip-path="url(#sceneClip' + (main ? "Main" : "Mini") + variant + '")">';
  s += rect(x, y, w, h, sky);
  s += '<circle cx="' + (x + w * 0.78) + '" cy="' + (y + h * 0.22) + '" r="' + (main ? 16 : 5) + '" fill="#d8d2b1" opacity="0.8"/>';
  s += '<path d="M ' + x + ' ' + (y + h * 0.72) + ' Q ' + (x + w * 0.22) + ' ' + (y + h * 0.52) + ' ' + (x + w * 0.42) + ' ' + (y + h * 0.7) + ' T ' + (x + w) + ' ' + (y + h * 0.62) + ' L ' + (x + w) + ' ' + (y + h) + ' L ' + x + ' ' + (y + h) + ' Z" fill="#26382f"/>';
  const treeScale = main ? 1 : 0.25;
  const treeR = main ? 27 : 8;
  const treeY = y + h * 0.66;
  const treePositions = [x + w * 0.1, x + w * 0.25, x + w * 0.85, x + w * 0.94];
  for (let i = 0; i < treePositions.length; i++) {
    const tx = treePositions[i];
    const r = treeR * (i % 2 === 0 ? 1 : 0.8);
    s += '<path d="M ' + tx + ' ' + (treeY - r * 1.9) + ' L ' + (tx - r) + ' ' + (treeY + r * 0.7) + ' L ' + (tx + r) + ' ' + (treeY + r * 0.7) + ' Z" fill="#10201c" opacity="0.96"/>';
    s += '<rect x="' + (tx - r * 0.11) + '" y="' + (treeY + r * 0.45) + '" width="' + (r * 0.22) + '" height="' + (r * 0.55) + '" fill="#171d1a"/>';
  }
  const houseX = x + w * 0.41;
  const houseY = y + h * 0.52;
  const houseW = w * 0.25;
  const houseH = h * 0.28;
  s += '<rect x="' + houseX + '" y="' + houseY + '" width="' + houseW + '" height="' + houseH + '" fill="#514b40"/>';
  s += '<path d="M ' + (houseX - w * 0.035) + ' ' + houseY + ' L ' + (houseX + houseW * 0.5) + ' ' + (houseY - h * 0.15) + ' L ' + (houseX + houseW + w * 0.035) + ' ' + houseY + ' Z" fill="#302e2a"/>';
  s += '<rect x="' + (houseX + houseW * 0.58) + '" y="' + (houseY + houseH * 0.23) + '" width="' + (houseW * 0.19) + '" height="' + (houseH * 0.27) + '" fill="#f0c779" opacity="0.95"/>';
  if (main) {
    for (let i = 0; i < 8; i++) {
      s += '<line x1="' + (x + w * (0.18 + i * 0.09)) + '" y1="' + (y + h * 0.08) + '" x2="' + (x + w * (0.15 + i * 0.09)) + '" y2="' + (y + h * 0.3) + '" stroke="#a5bac0" stroke-width="1" opacity="0.24"/>';
    }
  }
  s += '</g>';
  return s;
}

function baseSvg(width, height, bodyTop) {
  let s = '<svg xmlns="http://www.w3.org/2000/svg" width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + ' ' + height + '">';
  s += '<defs><linearGradient id="sceneGlow" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#25363a"/><stop offset="1" stop-color="#101817"/></linearGradient>';
  s += '<clipPath id="sceneClipMain0"><rect x="0" y="0" width="1" height="1"/></clipPath><clipPath id="sceneClipMain1"><rect x="0" y="0" width="1" height="1"/></clipPath><clipPath id="sceneClipMain2"><rect x="0" y="0" width="1" height="1"/></clipPath><clipPath id="sceneClipMain3"><rect x="0" y="0" width="1" height="1"/></clipPath>';
  s += '<clipPath id="sceneClipMini0"><rect x="0" y="0" width="1" height="1"/></clipPath><clipPath id="sceneClipMini1"><rect x="0" y="0" width="1" height="1"/></clipPath><clipPath id="sceneClipMini2"><rect x="0" y="0" width="1" height="1"/></clipPath><clipPath id="sceneClipMini3"><rect x="0" y="0" width="1" height="1"/></clipPath></defs>';
  s += rect(0, 0, width, height, C.app);
  s += drawShell(width, bodyTop);
  return s;
}

function drawShell(width, bodyTop) {
  let s = "";
  s += rect(0, 0, width, 37, "#191a1b");
  s += rect(11, 11, 12, 12, "none", "#777a7c", 2);
  s += line(14, 17, 20, 17, "#777a7c");
  s += text(50, 24, "Fichier", 12, C.muted) + text(110, 24, "Modifier", 12, C.muted) + text(181, 24, "Affichage", 12, C.muted) + text(270, 24, "Aide", 12, C.muted);
  s += line(0, 37, width, 37, "#323435");
  s += text(160, 66, "Projet de démonstration", 16, C.text, 650);
  s += text(416, 65, "CONTENU SYNTHÉTIQUE", 8.5, C.amber, 700, 'letter-spacing="0.45"');
  s += rect(width - 259, 49, 22, 23, "#292b2c", C.line, 4) + text(width - 248, 65, "☷", 12, C.muted, 500, 'text-anchor="middle"');
  s += rect(width - 231, 49, 22, 23, "#292b2c", C.line, 4) + text(width - 220, 65, "ⓘ", 12, C.muted, 500, 'text-anchor="middle"');
  s += rect(width - 203, 49, 22, 23, "#292b2c", C.line, 4) + text(width - 192, 65, "+", 14, C.muted, 500, 'text-anchor="middle"');
  s += rect(width - 175, 49, 22, 23, "#292b2c", C.line, 4) + text(width - 164, 65, "▣", 10, C.muted, 500, 'text-anchor="middle"');
  s += button(width - 140, 48, 128, 26, "Exporter la timeline", "disabled", 10);
  const navX = 8;
  const navY = 106;
  const navW = width - 16;
  const navInner = navW - 32;
  const tabs = [
    ["Montage vidéo", 166], ["Frame sélectionnée", 178], ["Lecteur vidéo", 150], ["Timeline", 110], ["Texte", 130], ["Audio", 150], ["Visuels du script", 178],
  ];
  let row = 0;
  let x = navX + 16;
  const positions = [];
  for (let i = 0; i < tabs.length; i++) {
    const item = tabs[i];
    if (x > navX + 16 && x + item[1] > navX + 16 + navInner) {
      row += 1;
      x = navX + 16;
    }
    positions.push([x, navY + row * 42, item[1], item[0]]);
    x += item[1] + 8;
  }
  s += rect(navX, navY, navW, 42 * (row + 1), C.nav, "none", 5);
  for (const item of positions) {
    const active = item[3] === "Frame sélectionnée";
    s += text(item[0] + item[2] / 2, item[1] + 26, item[3], 12, active ? C.text : C.muted, active ? 600 : 400, 'text-anchor="middle"');
    if (active) s += rect(item[0] + 12, item[1] + 35, item[2] - 24, 2, C.accent);
  }
  s += line(0, bodyTop - 8, width, bodyTop - 8, "#292a2b");
  return s;
}

function drawPreview(x, y, w, h, compact) {
  let s = rect(x, y, w, h, C.panel, C.line, 5);
  const pad = compact ? 9 : 15;
  const controlsW = compact ? 139 : 168;
  if (compact) {
    s += text(x + pad, y + 16, "FRAME DE CONCEPTION", 9, C.text, 650);
    s += text(x + w - pad, y + 16, "1280 × 720 · v1", 8.5, C.muted, 500, 'text-anchor="end"');
    s += button(x + pad, y + 23, 88, 18, "⟳ Actualiser", "quiet", 8.5);
    s += text(x + pad, y + 55, "APERÇU · L’appel sous la pluie · scène 1 · v1", 8.5, C.text, 600);
  } else {
    s += text(x + pad, y + 20, "FRAME DE CONCEPTION", 10, C.text, 650);
    s += text(x + w - 106, y + 20, "1280 × 720 · v1", 9, C.muted, 500, 'text-anchor="end"');
    s += button(x + w - 97, y + 7, 82, 21, "⟳ Actualiser", "quiet", 8.5);
    s += text(x + pad, y + 44, "APERÇU · L’appel sous la pluie · scène 1 · v1", 9.5, C.text, 600);
  }
  const controlsX = x + w - controlsW - 8;
  const controlsY = compact ? y + 60 : y + 49;
  s += button(controlsX, controlsY, compact ? 25 : 28, compact ? 19 : 21, "−", "quiet", 12);
  s += button(controlsX + (compact ? 29 : 32), controlsY, compact ? 25 : 28, compact ? 19 : 21, "＋", "quiet", 11);
  s += button(controlsX + (compact ? 58 : 64), controlsY, compact ? 47 : 57, compact ? 19 : 21, "Ajuster", "quiet", compact ? 8 : 9);
  s += text(x + w - 8, controlsY + 14, "100%", compact ? 7.5 : 8, C.muted, 500, 'text-anchor="end"');
  const imgX = x + pad;
  const imgY = y + (compact ? 84 : 78);
  const imgW = w - pad * 2;
  const imgH = h - (compact ? 96 : 92);
  s += rect(imgX, imgY, imgW, imgH, "url(#sceneGlow)", C.line, 5);
  s += '<clipPath id="previewCut"><rect x="' + imgX + '" y="' + imgY + '" width="' + imgW + '" height="' + imgH + '" rx="5"/></clipPath>';
  s += '<g clip-path="url(#previewCut)">';
  s += rect(imgX, imgY, imgW, imgH, "url(#sceneGlow)");
  s += '<circle cx="' + (imgX + imgW * 0.78) + '" cy="' + (imgY + imgH * 0.22) + '" r="' + (compact ? 10 : 17) + '" fill="#dbd4b3" opacity="0.76"/>';
  s += '<path d="M ' + imgX + ' ' + (imgY + imgH * 0.68) + ' Q ' + (imgX + imgW * 0.23) + ' ' + (imgY + imgH * 0.56) + ' ' + (imgX + imgW * 0.43) + ' ' + (imgY + imgH * 0.71) + ' T ' + (imgX + imgW) + ' ' + (imgY + imgH * 0.62) + ' L ' + (imgX + imgW) + ' ' + (imgY + imgH) + ' L ' + imgX + ' ' + (imgY + imgH) + ' Z" fill="#283b32"/>';
  for (let i = 0; i < 7; i++) {
    const tx = imgX + imgW * (0.08 + i * 0.14);
    const top = imgY + imgH * (0.28 + (i % 3) * 0.055);
    const bottom = imgY + imgH * 0.85;
    const tw = imgW * (0.09 + (i % 2) * 0.018);
    s += '<path d="M ' + tx + ' ' + top + ' L ' + (tx - tw) + ' ' + bottom + ' L ' + (tx + tw) + ' ' + bottom + ' Z" fill="#10201c" opacity="0.96"/>';
  }
  const houseX = imgX + imgW * 0.42;
  const houseY = imgY + imgH * 0.55;
  const houseW = imgW * 0.21;
  const houseH = imgH * 0.23;
  s += '<rect x="' + houseX + '" y="' + houseY + '" width="' + houseW + '" height="' + houseH + '" fill="#575143"/>';
  s += '<path d="M ' + (houseX - imgW * 0.03) + ' ' + houseY + ' L ' + (houseX + houseW * 0.5) + ' ' + (houseY - imgH * 0.16) + ' L ' + (houseX + houseW + imgW * 0.03) + ' ' + houseY + ' Z" fill="#312f2a"/>';
  s += '<rect x="' + (houseX + houseW * 0.58) + '" y="' + (houseY + houseH * 0.23) + '" width="' + (houseW * 0.2) + '" height="' + (houseH * 0.28) + '" fill="#f5ce80"/>';
  if (!compact) {
    for (let i = 0; i < 12; i++) {
      s += '<line x1="' + (imgX + imgW * (0.14 + i * 0.065)) + '" y1="' + (imgY + imgH * 0.06) + '" x2="' + (imgX + imgW * (0.12 + i * 0.065)) + '" y2="' + (imgY + imgH * 0.29) + '" stroke="#adbec1" stroke-width="1" opacity="0.25"/>';
    }
  }
  s += '</g>';
  if (!compact) {
    s += text(imgX + 10, imgY + imgH - 12, "EXEMPLE VISUEL · ILLUSTRATION VECTORIELLE", 8, "#bdc9c7", 500, 'letter-spacing="0.3"');
  }
  return s;
}

function miniFrame(x, y, w, h, n, selected) {
  const fill = selected ? "#14383a" : C.canvas;
  const stroke = selected ? C.accent : C.line;
  let s = rect(x, y, w, h, fill, stroke, 4);
  const iw = w - 8;
  const ih = Math.max(22, h - 22);
  const ix = x + 4;
  const iy = y + 4;
  const sky = ["#1a2a30", "#203238", "#17252b", "#24333a"][n % 4];
  s += rect(ix, iy, iw, ih, sky, "none", 2);
  s += '<path d="M ' + ix + ' ' + (iy + ih * 0.76) + ' Q ' + (ix + iw * 0.45) + ' ' + (iy + ih * 0.52) + ' ' + (ix + iw) + ' ' + (iy + ih * 0.73) + ' L ' + (ix + iw) + ' ' + (iy + ih) + ' L ' + ix + ' ' + (iy + ih) + ' Z" fill="#263a30"/>';
  s += '<path d="M ' + (ix + iw * 0.13) + ' ' + (iy + ih * 0.73) + ' L ' + (ix + iw * 0.2) + ' ' + (iy + ih * 0.18) + ' L ' + (ix + iw * 0.28) + ' ' + (iy + ih * 0.73) + ' Z" fill="#10201b"/>';
  s += '<rect x="' + (ix + iw * 0.49) + '" y="' + (iy + ih * 0.52) + '" width="' + (iw * 0.17) + '" height="' + (ih * 0.22) + '" fill="#71624b"/>';
  s += '<rect x="' + (ix + iw * 0.58) + '" y="' + (iy + ih * 0.58) + '" width="' + (iw * 0.035) + '" height="' + (ih * 0.06) + '" fill="#f5ce80"/>';
  s += text(x + w / 2, y + h - 5, "F" + String(n + 1).padStart(2, "0"), 9, selected ? C.accent : C.muted, selected ? 700 : 400, 'text-anchor="middle"');
  return s;
}

function drawBoard(x, y, w, h, compact) {
  let s = rect(x, y, w, h, C.panel, C.line, 5);
  const pad = compact ? 8 : 10;
  const tabY = y + 9;
  let titleY = y + 55;
  if (compact) {
    s += button(x + pad, tabY, w - pad * 2, 23, "Planche de conception (12 frames)", "active", 9);
    s += text(x + pad, tabY + 40, "Captures vidéo du projet", 9.5, C.muted);
    titleY = y + 68;
  } else {
    const tabW = Math.min(w * 0.56, 220);
    s += button(x + pad, tabY, tabW, 25, "Planche de conception (12 frames)", "active", 10);
    s += text(x + tabW + pad + 8, tabY + 16, "Captures vidéo du projet", 9.5, C.muted);
  }
  s += text(x + pad, titleY, compact ? "Planche" : "Frames de conception", compact ? 12 : 14, C.text, 650);
  s += button(x + w - (compact ? 79 : 96), titleY - 19, compact ? 70 : 84, 22, "⛶ Agrandir", "quiet", compact ? 9 : 10);
  s += text(x + pad, titleY + 20, "Projet de démonstration", 10, C.dim, 600);
  s += text(x + pad, titleY + 38, "À vérifier · r1", 10, C.amber, 500);
  s += text(x + w - pad, titleY + 38, "12 frames", 10, C.muted, 400, 'text-anchor="end"');
  s += line(x + pad, titleY + 47, x + w - pad, titleY + 47);
  const sceneY = titleY + 55;
  s += text(x + pad, sceneY + 10, "SCÈNE 01", 9.5, C.accent, 700, 'letter-spacing="0.35"');
  s += text(x + pad + 58, sceneY + 10, compact ? "L’appel…" : "L’appel sous la pluie", compact ? 9.5 : 10.5, C.text, 600);
  s += text(x + w - pad, sceneY + 10, "12 / 12 frames", 9.5, C.muted, 400, 'text-anchor="end"');
  const gridY = sceneY + 18;
  if (compact) {
    const cardW = w - pad * 2;
    const cardH = 42;
    for (let i = 2; i < 5; i++) {
      s += miniFrame(x + pad, gridY + (i - 2) * 47, cardW, cardH, i, i === 3);
    }
  } else {
    const gap = 6;
    const cardW = (w - pad * 2 - gap * 5) / 6;
    const cardH = 54;
    for (let i = 0; i < 12; i++) {
      const row = Math.floor(i / 6);
      const col = i % 6;
      s += miniFrame(x + pad + col * (cardW + gap), gridY + row * (cardH + 5), cardW, cardH, i, i === 3);
    }
  }
  return s;
}

function drawComments(x, y, w, h, compact) {
  let s = rect(x, y, w, h, C.panel, C.line, 5);
  const p = compact ? 11 : 14;
  s += text(x + p, y + 25, "Commentaires", 15, C.text, 700);
  s += text(x + p + 126, y + 24, "FACULTATIF", 8.5, C.accent, 700, 'letter-spacing="0.3"');
  s += text(x + w - p, y + 24, "1", 12, C.accent, 650, 'text-anchor="end"');
  s += button(x + p, y + 37, 62, 24, "Corriger", "active", 10);
  s += button(x + p + 67, y + 37, 57, 24, "Refaire", "quiet", 10);
  s += button(x + p + 129, y + 37, 72, 24, "Remarque", "quiet", 10);
  const cardY = y + 70;
  s += rect(x + p, cardY, w - p * 2, 47, "#222526", C.line, 5);
  s += text(x + p + 9, cardY + 16, "CORRIGER · FRAME 04", 9.5, C.amber, 700, 'letter-spacing="0.25"');
  s += text(x + p + 9, cardY + 33, "La lumière doit apparaître plus tard.", compact ? 9.5 : 10.5, C.text, 400);
  const callY = cardY + 55;
  s += rect(x + p, callY, w - p * 2, 45, "#183032", "#286264", 5);
  s += text(x + p + 9, callY + 17, "Le retour est facultatif.", 9.5, C.text, 600);
  s += text(x + p + 9, callY + 33, "Valide d’abord la planche; le retour reste facultatif.", compact ? 9 : 9.5, C.muted, 400);
  const divY = callY + 54;
  s += line(x + p, divY, x + w - p, divY);
  s += text(x + p, divY + 15, "NOUVELLE REMARQUE · VERSION CIBLÉE", 9, C.muted, 700, 'letter-spacing="0.25"');
  s += text(x + p, divY + 31, "v1 · L’appel sous la pluie · scène 1", 10, C.text, 400);
  const anchorY = divY + 39;
  s += button(x + p, anchorY, 45, 22, "Texte", "active", 9);
  s += button(x + p + 49, anchorY, 48, 22, "Point", "quiet", 9);
  s += button(x + p + 101, anchorY, 45, 22, "Zone", "quiet", 9);
  const textY = anchorY + 27;
  const statusY = y + h - 17;
  const editH = Math.max(42, statusY - textY - 31);
  s += rect(x + p, textY, w - p * 2, editH, C.panel2, C.line, 5);
  s += text(x + p + 9, textY + 16, "Décris précisément ce qui fonctionne ou ce qui doit changer…", compact ? 8.5 : 9.5, C.dim, 400);
  s += text(x + p, statusY, "Brouillon sauvegardé sur cet ordinateur", compact ? 8 : 9, C.muted, 400);
  s += button(x + w - p - 108, statusY - 17, 108, 22, "Publier le retour", "disabled", 8.5);
  return s;
}

function drawTimeline(x, y, w, h, compact) {
  let s = rect(x, y, w, h, C.panel, C.line, 5);
  const p = compact ? 12 : 16;
  s += text(x + p, y + 23, "Timeline de conception", compact ? 13 : 15, C.text, 700);
  s += text(x + p + (compact ? 154 : 176), y + 22, "Scène 01 · 8,00 s · 12 / 12 durées définies", compact ? 8 : 9, C.muted, 400);
  const redoX = x + w - p - 52;
  const undoX = redoX - 6 - 52;
  const durationX = undoX - 6 - 122;
  const plusX = durationX - 6 - 27;
  const fitX = plusX - 6 - 44;
  const minusX = fitX - 6 - 28;
  const demoLabel = "EXEMPLE SYNTHÉTIQUE";
  const demoW = demoLabel.length * 6.1 + 16;
  s += badge(minusX - demoW - 12, y + 8, demoLabel, C.amber);
  s += button(minusX, y + 7, 28, 22, "−", "quiet", 12);
  s += button(fitX, y + 7, 44, 22, "Ajuster", "quiet", compact ? 8 : 9);
  s += button(plusX, y + 7, 27, 22, "＋", "quiet", 11);
  s += button(durationX, y + 7, 122, 22, "Définir la durée…", "quiet", compact ? 8 : 9);
  s += button(undoX, y + 7, 52, 22, "Annuler", "quiet", compact ? 8 : 9);
  s += button(redoX, y + 7, 52, 22, "Rétablir", "disabled", compact ? 8 : 9);

  const labelW = compact ? 67 : 82;
  const trackX = x + p + labelW;
  const trackW = w - p * 2 - labelW - 6;
  const rulerY = y + (compact ? 43 : 47);
  const rulerH = compact ? 21 : 23;
  s += rect(trackX, rulerY, trackW, rulerH, C.panel2, C.line, 3);
  const span = 8;
  for (let i = 0; i <= span; i++) {
    const px = trackX + trackW * i / span;
    s += line(px, rulerY + 13, px, rulerY + rulerH, "#55585a", 1);
    const label = "00:0" + String(i) + ".000";
    s += text(px + (i === 0 ? 4 : 0), rulerY + 10, label, 9, C.muted, 400, i === span ? 'text-anchor="end"' : i === 0 ? '' : 'text-anchor="middle"');
  }
  const sceneY = rulerY + rulerH + (compact ? 5 : 7);
  const rowH = compact ? 20 : 22;
  s += text(x + p, sceneY + rowH * 0.68, "SCÈNES", 9, C.dim, 700, 'letter-spacing="0.3"');
  s += rect(trackX, sceneY, trackW, rowH, "#2b4143", "#496b6c", 3);
  s += text(trackX + 8, sceneY + rowH * 0.68, "SCÈNE 01 · L’appel sous la pluie", compact ? 8 : 9, C.text, 600);
  const framesY = sceneY + rowH + (compact ? 4 : 6);
  const framesH = compact ? 43 : 52;
  s += text(x + p, framesY + framesH * 0.57, "FRAMES", 9, C.dim, 700, 'letter-spacing="0.3"');
  const durations = [0.55, 0.65, 0.60, 0.70, 0.55, 0.80, 0.60, 0.70, 0.55, 0.60, 0.60, 1.10];
  let cursor = 0;
  const playheadTime = 2.15;
  for (let i = 0; i < durations.length; i++) {
    const start = cursor;
    const end = start + durations[i];
    const fx = trackX + trackW * start / span;
    const fw = trackW * durations[i] / span;
    const selected = i === 3;
    s += rect(fx, framesY, fw, framesH, selected ? "#164547" : i % 2 ? "#35393a" : "#303435", selected ? C.accent : "#515455", 4, selected ? 'stroke-width="1.5"' : '');
    if (selected) {
      s += rect(fx + 2, framesY + 7, 2, framesH - 14, "#d8ffff", "none", 1);
      s += rect(fx + fw - 4, framesY + 7, 2, framesH - 14, "#d8ffff", "none", 1);
    }
    s += text(fx + fw / 2, framesY + (compact ? 17 : 20), "F" + String(i + 1).padStart(2, "0"), compact ? 9 : 10, selected ? "#e9ffff" : C.text, selected ? 700 : 500, 'text-anchor="middle"');
    s += text(fx + fw / 2, framesY + (compact ? 33 : 38), durations[i].toFixed(2).replace(".", ",") + " s", compact ? 8.5 : 9, selected ? "#c9fafa" : C.muted, 400, 'text-anchor="middle"');
    cursor = end;
  }
  const px = trackX + trackW * playheadTime / span;
  s += '<path d="M ' + (px - 5) + ' ' + (rulerY + rulerH - 1) + ' L ' + (px + 5) + ' ' + (rulerY + rulerH - 1) + ' L ' + px + ' ' + (rulerY + rulerH + 6) + ' Z" fill="#f3f4f4"/>';
  s += line(px, rulerY + rulerH + 4, px, framesY + framesH, "#eff0f0", 1.2);
  s += rect(px - 31, y + 26, 62, 16, "#eceeee", "none", 3);
  s += text(px, y + 37, "00:02.150", 8, "#242627", 700, 'text-anchor="middle"');
  return s;
}

function renderUnassignedState() {
  const width = 1280;
  const height = 280;
  const x = 8;
  const y = 8;
  const w = width - 16;
  let s = '<svg xmlns="http://www.w3.org/2000/svg" width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + ' ' + height + '">';
  s += rect(0, 0, width, height, C.app);
  s += rect(x, y, w, height - 16, C.panel, C.line, 5);
  s += text(x + 16, y + 25, "Timeline de conception", 16, C.text, 700);
  s += text(x + 202, y + 24, "3,85 s connues · 6 / 12 définies · F07 à caler", 10.5, C.muted, 400);
  s += button(x + 624, y + 7, 170, 22, "Définir la durée…", "quiet", 10);
  s += badge(x + w - 252, y + 8, "EXEMPLE SYNTHÉTIQUE", C.amber);
  s += button(x + w - 96, y + 7, 28, 22, "−", "quiet", 12);
  s += button(x + w - 62, y + 7, 44, 22, "Ajuster", "quiet", 9);
  s += button(x + w - 32, y + 7, 27, 22, "＋", "quiet", 11);

  const labelW = 82;
  const trackX = x + 16 + labelW;
  const trackW = w - 32 - labelW - 8;
  const rulerY = y + 42;
  const rulerH = 23;
  const knownSpan = 4;
  s += rect(trackX, rulerY, trackW, rulerH, C.panel2, C.line, 3);
  for (let i = 0; i <= knownSpan; i++) {
    const px = trackX + trackW * i / knownSpan;
    s += line(px, rulerY + 13, px, rulerY + rulerH, "#55585a", 1);
    s += text(px + (i === 0 ? 4 : 0), rulerY + 10, "00:0" + i + ".000", 9.5, C.muted, 400, i === knownSpan ? 'text-anchor="end"' : i === 0 ? '' : 'text-anchor="middle"');
  }
  const sceneY = rulerY + rulerH + 6;
  const knownDuration = 3.85;
  s += text(x + 16, sceneY + 15, "SCÈNES", 9.5, C.dim, 700, 'letter-spacing="0.3"');
  s += rect(trackX, sceneY, trackW * knownDuration / knownSpan, 22, "#2b4143", "#496b6c", 3);
  s += text(trackX + 8, sceneY + 15, "SCÈNE 01 · 3,85 s connues", 10, C.text, 600);

  const framesY = sceneY + 28;
  const framesH = 47;
  s += text(x + 16, framesY + 27, "FRAMES", 9.5, C.dim, 700, 'letter-spacing="0.3"');
  const durations = [0.55, 0.65, 0.60, 0.70, 0.55, 0.80];
  let cursor = 0;
  for (let i = 0; i < durations.length; i++) {
    const fx = trackX + trackW * cursor / knownSpan;
    const fw = trackW * durations[i] / knownSpan;
    s += rect(fx, framesY, fw, framesH, i % 2 ? "#35393a" : "#303435", "#515455", 4);
    s += text(fx + fw / 2, framesY + 19, "F" + String(i + 1).padStart(2, "0"), 10, C.text, 500, 'text-anchor="middle"');
    s += text(fx + fw / 2, framesY + 35, durations[i].toFixed(2).replace(".", ",") + " s", 9, C.muted, 400, 'text-anchor="middle"');
    cursor += durations[i];
  }
  const pendingY = framesY + framesH + 8;
  s += text(x + 16, pendingY + 22, "À CALER", 9.5, C.amber, 700, 'letter-spacing="0.3"');
  const gap = 7;
  const slotW = (trackW - gap * 5) / 6;
  for (let i = 0; i < 6; i++) {
    const slotX = trackX + i * (slotW + gap);
    const selected = i === 0;
    s += rect(slotX, pendingY + 1, slotW, 31, selected ? "#332d24" : "#292b2c", selected ? C.amber : "#68615a", 4, 'stroke-dasharray="5 3"');
    s += text(slotX + 9, pendingY + 21, "F" + String(i + 7).padStart(2, "0") + " · durée à définir", 9.5, selected ? "#f1d8b2" : C.muted, selected ? 600 : 400);
  }
  s += text(x + 16, height - 20, "Les frames sans durée restent dans l’ordre du storyboard; leur position temporelle n’est pas déduite.", 9.5, C.dim, 400);
  s += '</svg>';
  return s;
}

function render(width, height, compact) {
  const bodyTop = compact ? 196 : 158;
  const bottom = height - 8;
  const timelineH = compact ? 188 : 222;
  const splitterH = 12;
  const timelineY = bottom - timelineH;
  const splitterY = timelineY - splitterH;
  const topH = splitterY - bodyTop;
  const margin = 8;
  const outerW = width - margin * 2;
  const inspectorW = compact ? 405 : 379;
  const gap = 8;
  const stageW = outerW - inspectorW - gap;
  const stageX = margin;
  const commentX = stageX + stageW + gap;
  const inner = compact ? 11 : 16;
  const innerGap = compact ? 8 : 12;
  const previewW = Math.round((stageW - inner * 2 - innerGap) * (compact ? 0.64 : 0.52));
  const boardW = stageW - inner * 2 - innerGap - previewW;
  const panelY = bodyTop;
  const panelH = topH;
  const panelInnerY = panelY + inner;
  const panelInnerH = panelH - inner * 2;
  const previewX = stageX + inner;
  const boardX = previewX + previewW + innerGap;
  let s = baseSvg(width, height, bodyTop);

  s += rect(stageX, panelY, stageW, panelH, C.panel, C.line, 5);
  s += drawPreview(previewX, panelInnerY, previewW, panelInnerH, compact);
  s += drawBoard(boardX, panelInnerY, boardW, panelInnerH, compact);
  s += drawComments(commentX, panelY, inspectorW, panelH, compact);

  s += rect(margin, splitterY, outerW, splitterH, "#202122", C.line, 2);
  s += line(width / 2 - 20, splitterY + 6, width / 2 - 3, splitterY + 6, "#747779", 1.5);
  s += line(width / 2 + 3, splitterY + 6, width / 2 + 20, splitterY + 6, "#747779", 1.5);
  s += drawTimeline(margin, timelineY, outerW, timelineH, compact);
  s += '</svg>';
  return s;
}

for (const variant of [
  { name: "storyboard-timeline-wide-1280x820", width: 1280, height: 820, compact: false },
  { name: "storyboard-timeline-compact-980x780", width: 980, height: 780, compact: true },
]) {
  const svg = path.join(outDir, variant.name + ".svg");
  const png = path.join(outDir, variant.name + ".png");
  await writeFile(svg, render(variant.width, variant.height, variant.compact), "utf8");
  execFileSync("magick", ["-background", C.app, svg, png], { stdio: "inherit" });
}

const pendingSvg = path.join(outDir, "storyboard-timeline-partially-timed-1280x280.svg");
const pendingPng = path.join(outDir, "storyboard-timeline-partially-timed-1280x280.png");
await writeFile(pendingSvg, renderUnassignedState(), "utf8");
execFileSync("magick", ["-background", C.app, pendingSvg, pendingPng], { stdio: "inherit" });

process.stdout.write("Rendered two page mockups and one timing-state detail. All story and timing data are synthetic.\n");
