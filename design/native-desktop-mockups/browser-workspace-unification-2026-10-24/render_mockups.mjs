import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const outDir = path.dirname(fileURLToPath(import.meta.url));
const W = 1920;
const H = 1032;
const C = {
  cream: "#f5f6ef",
  rail: "#f7f3ed",
  ink: "#34333a",
  muted: "#8b8990",
  border: "#d9d5cf",
  green: "#6b9145",
  greenPale: "#e7efd8",
  plum: "#302033",
  navy: "#0f172a",
  white: "#ffffff",
  orange: "#b45309",
  orangePale: "#ffede1",
  blue: "#2563eb",
};

function xml(value) {
  return String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}
function rect(x, y, w, h, fill, rx = 0, stroke = "none", sw = 1, extra = "") {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}" ${extra}/>`;
}
function line(x1, y1, x2, y2, color = C.border, sw = 1) {
  return `<path d="M${x1} ${y1}H${x2}" fill="none" stroke="${color}" stroke-width="${sw}"/>`;
}
function text(x, y, value, size = 13, fill = C.ink, weight = 400, extra = "") {
  return `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="${fill}" ${extra}>${xml(value)}</text>`;
}
function centered(x, y, value, size = 13, fill = C.ink, weight = 400, extra = "") {
  return text(x, y, value, size, fill, weight, `text-anchor="middle" ${extra}`);
}
function icon(type, x, y, color = C.muted, size = 18, sw = 1.8) {
  const s = size;
  const common = `fill="none" stroke="${color}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"`;
  const paths = {
    back: `<path d="M${x + s * 0.72} ${y + s * 0.18}L${x + s * 0.32} ${y + s * 0.5}L${x + s * 0.72} ${y + s * 0.82}M${x + s * 0.33} ${y + s * 0.5}H${x + s * 0.86}" ${common}/>` ,
    forward: `<path d="M${x + s * 0.28} ${y + s * 0.18}L${x + s * 0.68} ${y + s * 0.5}L${x + s * 0.28} ${y + s * 0.82}M${x + s * 0.67} ${y + s * 0.5}H${x + s * 0.14}" ${common}/>` ,
    refresh: `<path d="M${x + s * 0.78} ${y + s * 0.4}A${s * 0.32} ${s * 0.32} 0 1 0 ${x + s * 0.77} ${y + s * 0.63}M${x + s * 0.78} ${y + s * 0.18}V${y + s * 0.43}H${x + s * 0.53}" ${common}/>` ,
    globe: `<circle cx="${x + s / 2}" cy="${y + s / 2}" r="${s * 0.39}" ${common}/><path d="M${x + s * 0.11} ${y + s * 0.5}H${x + s * 0.89}M${x + s * 0.5} ${y + s * 0.11}C${x + s * 0.22} ${y + s * 0.31} ${x + s * 0.22} ${y + s * 0.69} ${x + s * 0.5} ${y + s * 0.89}M${x + s * 0.5} ${y + s * 0.11}C${x + s * 0.78} ${y + s * 0.31} ${x + s * 0.78} ${y + s * 0.69} ${x + s * 0.5} ${y + s * 0.89}" ${common}/>` ,
    tools: `<path d="M${x + s * 0.69} ${y + s * 0.18}A${s * 0.23} ${s * 0.23} 0 0 0 ${x + s * 0.35} ${y + s * 0.47}L${x + s * 0.16} ${y + s * 0.67}A${s * 0.12} ${s * 0.12} 0 0 0 ${x + s * 0.33} ${y + s * 0.84}L${x + s * 0.53} ${y + s * 0.64}A${s * 0.23} ${s * 0.23} 0 0 0 ${x + s * 0.82} ${y + s * 0.3}L${x + s * 0.62} ${y + s * 0.5}L${x + s * 0.5} ${y + s * 0.38}Z" ${common}/>` ,
    film: `<rect x="${x + s * 0.13}" y="${y + s * 0.18}" width="${s * 0.74}" height="${s * 0.64}" rx="2" ${common}/><path d="M${x + s * 0.13} ${y + s * 0.36}H${x + s * 0.87}M${x + s * 0.33} ${y + s * 0.18}V${y + s * 0.35}M${x + s * 0.67} ${y + s * 0.18}V${y + s * 0.35}" ${common}/>` ,
    plus: `<path d="M${x + s * 0.5} ${y + s * 0.2}V${y + s * 0.8}M${x + s * 0.2} ${y + s * 0.5}H${x + s * 0.8}" ${common}/>` ,
    search: `<circle cx="${x + s * 0.43}" cy="${y + s * 0.43}" r="${s * 0.25}" ${common}/><path d="M${x + s * 0.61} ${y + s * 0.61}L${x + s * 0.84} ${y + s * 0.84}" ${common}/>` ,
    mic: `<rect x="${x + s * 0.39}" y="${y + s * 0.17}" width="${s * 0.22}" height="${s * 0.42}" rx="${s * 0.11}" ${common}/><path d="M${x + s * 0.27} ${y + s * 0.5}A${s * 0.23} ${s * 0.23} 0 0 0 ${x + s * 0.73} ${y + s * 0.5}M${x + s * 0.5} ${y + s * 0.74}V${y + s * 0.88}M${x + s * 0.38} ${y + s * 0.88}H${x + s * 0.62}" ${common}/>` ,
    camera: `<path d="M${x + s * 0.12} ${y + s * 0.35}H${x + s * 0.31}L${x + s * 0.4} ${y + s * 0.24}H${x + s * 0.62}L${x + s * 0.71} ${y + s * 0.35}H${x + s * 0.88}V${y + s * 0.78}H${x + s * 0.12}Z" ${common}/><circle cx="${x + s * 0.5}" cy="${y + s * 0.55}" r="${s * 0.15}" ${common}/>` ,
    imageplus: `<rect x="${x + s * 0.1}" y="${y + s * 0.18}" width="${s * 0.68}" height="${s * 0.6}" rx="2" ${common}/><path d="M${x + s * 0.18} ${y + s * 0.67}L${x + s * 0.38} ${y + s * 0.45}L${x + s * 0.5} ${y + s * 0.57}L${x + s * 0.65} ${y + s * 0.4}M${x + s * 0.8} ${y + s * 0.28}V${y + s * 0.62}M${x + s * 0.63} ${y + s * 0.45}H${x + s * 0.97}" ${common}/>` ,
    download: `<path d="M${x + s * 0.5} ${y + s * 0.12}V${y + s * 0.62}M${x + s * 0.28} ${y + s * 0.42}L${x + s * 0.5} ${y + s * 0.65}L${x + s * 0.72} ${y + s * 0.42}M${x + s * 0.2} ${y + s * 0.78}V${y + s * 0.88}H${x + s * 0.8}V${y + s * 0.78}" ${common}/>` ,
    bookmark: `<path d="M${x + s * 0.25} ${y + s * 0.12}H${x + s * 0.75}V${y + s * 0.88}L${x + s * 0.5} ${y + s * 0.7}L${x + s * 0.25} ${y + s * 0.88}Z" ${common}/>` ,
    star: `<path d="M${x + s * 0.5} ${y + s * 0.12}L${x + s * 0.62} ${y + s * 0.39}L${x + s * 0.9} ${y + s * 0.42}L${x + s * 0.69} ${y + s * 0.61}L${x + s * 0.75} ${y + s * 0.89}L${x + s * 0.5} ${y + s * 0.74}L${x + s * 0.25} ${y + s * 0.89}L${x + s * 0.31} ${y + s * 0.61}L${x + s * 0.1} ${y + s * 0.42}L${x + s * 0.38} ${y + s * 0.39}Z" ${common}/>` ,
    menu: `<circle cx="${x + s * 0.25}" cy="${y + s * 0.5}" r="${s * 0.06}" fill="${color}"/><circle cx="${x + s * 0.5}" cy="${y + s * 0.5}" r="${s * 0.06}" fill="${color}"/><circle cx="${x + s * 0.75}" cy="${y + s * 0.5}" r="${s * 0.06}" fill="${color}"/>` ,
    grid: Array.from({ length: 9 }, (_, i) => `<rect x="${x + s * (0.16 + (i % 3) * 0.28)}" y="${y + s * (0.16 + Math.floor(i / 3) * 0.28)}" width="${s * 0.14}" height="${s * 0.14}" rx="${s * 0.03}" fill="${color}"/>`).join(""),
  };
  return paths[type] ?? "";
}

function topChrome() {
  return [
    rect(0, 0, W, 37, "#1d1d1d"),
    rect(8, 6, 19, 25, "#292b2d", 4),
    centered(17.5, 24, "e", 16, "#ffffff", 500),
    rect(1745, 4, 33, 30, "#26310f", 2, "#a5ce58", 1),
    icon("globe", 1754, 10, "#c4e76c", 16, 1.7),
    text(1807, 23, "−", 18, "#d7d7d7", 400),
    rect(1846, 10, 12, 12, "none", 1, "#d7d7d7", 1),
    text(1888, 23, "×", 18, "#d7d7d7", 400),
    rect(0, 37, W, 37, C.cream),
    rect(14, 43, 158, 27, "#e7efd8", 2, "#cedbc0", 1),
    text(24, 61, "Espace", 13, "#607b3f"),
    `<path d="M150 54l9 0l-4.5 5.5Z" fill="#5e733e"/>`,
    rect(195, 43, 270, 27, "#eceeed", 2, "#d6d9d9", 1),
    text(207, 61, "Une minute pour commencer", 13, "#4e5558"),
    `<path d="M444 54l9 0l-4.5 5.5Z" fill="#374047"/>`,
    line(0, 73.5, W, 73.5, "#d9ddd7", 1),
  ].join("");
}

function spaceRow(y, name, type, active) {
  const fill = active ? "#e8eddc" : "transparent";
  const stroke = active ? "#d0dcbf" : "transparent";
  return [
    rect(12, y, 196, 35, fill, 6, stroke, 1),
    active ? rect(12, y + 6, 3, 23, C.green, 1) : "",
    icon(type, 23, y + 9, active ? C.green : "#79777b", 17, 1.6),
    text(49, y + 23, name, 13, active ? "#536d37" : "#56545a", active ? 600 : 400),
  ].join("");
}

function sidebar(active) {
  const browserActive = active === "browser";
  let s = [
    rect(0, 74, 220, H - 74, C.rail),
    line(219.5, 74, 219.5, H, "#d9d5cf", 1),
    rect(12, 92, 35, 35, "#5f8052", 9),
    icon("globe", 21, 101, "#ffffff", 17, 1.8),
    text(56, 100, "SOURCES", 8, "#98919a", 600),
    text(56, 119, "Navigateur intégré", 14, "#5f5862", 400),
    line(12, 143.5, 208, 143.5),
    text(13, 166, "ESPACES", 9, "#9c969a", 600, `letter-spacing=".5"`),
    spaceRow(177, "Navigateur", "globe", browserActive),
    spaceRow(216, "Outils web", "tools", active === "tools"),
    spaceRow(255, "HyperFrames Studio", "film", active === "hyperframes"),
    line(12, 303.5, 208, 303.5),
  ].join("");
  if (browserActive) {
    s += [
      text(13, 326, "SESSION", 9, "#9c969a", 600, `letter-spacing=".4"`),
      rect(13, 337, 194, 34, C.white, 7, "#ded8d0", 1),
      `<circle cx="26" cy="354" r="4" fill="#9acb62"/>`,
      text(39, 358, "Personnel", 12, "#5b555b"),
      `<path d="M193 351l7 0l-3.5 4Z" fill="#8d898e"/>`,
      rect(13, 382, 194, 28, "#eee8e0", 5),
      text(27, 401, "Principal", 11, "#5f5862", 500),
      text(144, 401, "Tous les onglets", 9, "#a19ba1"),
      rect(18, 418, 181, 33, "#f8edf4", 5),
      rect(18, 424, 3, 21, "#f28b82", 2),
      `<circle cx="31" cy="434" r="4" fill="#91c66c"/>`,
      text(42, 438, "Personnel", 11, "#5e5660"),
      rect(140, 421, 54, 26, C.white, 5, "#ded6df", 1),
      text(150, 438, "Renommer", 9, "#6c5e6d"),
      text(27, 474, "Recherche B-roll", 11, "#655e66"),
      text(27, 505, "test", 11, "#655e66"),
      line(19, 519, 200, 519, "#d8d1ca", 1),
      rect(18, 528, 182, 30, "#f2edf0", 6),
      text(28, 547, "+ Nouvelle session", 10, "#817883"),
      text(13, 586, "ONGLETS", 9, "#9c969a", 600, `letter-spacing=".4"`),
      rect(154, 568, 22, 25, "#ece8e1", 11),
      centered(165, 585, "01", 8, "#918a8e", 500),
      rect(183, 568, 25, 25, "#f0ebe5", 4, "#ded8d0", 1),
      icon("plus", 189, 574, "#746d74", 13, 1.5),
      rect(13, 601, 195, 38, C.plum, 6),
      rect(13, 609, 3, 22, "#ef8377", 2),
      icon("globe", 26, 611, "#e9e4eb", 17, 1.5),
      text(56, 625, "Google", 11, "#f3edf4"),
      rect(153, 607, 24, 26, "#49384d", 5, "#75657b", 1),
      icon("menu", 158, 614, "#f5edf7", 14, 1.2),
      rect(180, 607, 26, 26, "#f7f2f4", 5),
      centered(193, 626, "×", 17, C.plum, 400),
    ].join("");
  }
  return s;
}

function browserPage() {
  let s = [
    rect(220, 74, W - 220, 66, C.plum),
    rect(240, 94, 65, 30, "#413046", 12, "#5c4b63", 1),
    `<circle cx="254" cy="109" r="4" fill="#51d18d"/>`,
    text(265, 113, "FLOW", 9, "#d7cbd9", 600),
    text(329, 100, "PROJET CIBLE", 8, "#c7b8cb", 600),
    text(346, 120, "Une minute pour commencer", 12, "#ece6ed", 400),
    rect(539, 102, 63, 28, "#f7f3fa", 6, "#8b7b90", 1),
    centered(570.5, 120, "Médias", 11, "#4c3c50", 500),
    rect(1735, 96, 32, 31, "#47364d", 7, "#69586f", 1),
    icon("imageplus", 1742, 103, "#d4c8d7", 17, 1.3),
    rect(1779, 96, 32, 31, "#47364d", 7, "#69586f", 1),
    icon("download", 1787, 103, "#d4c8d7", 17, 1.3),
    rect(1823, 96, 32, 31, C.white, 7, "#d7cdd9", 1),
    icon("bookmark", 1831, 103, C.plum, 17, 1.4),
    rect(1868, 96, 32, 31, "#47364d", 7, "#69586f", 1),
    icon("back", 1876, 103, "#e3dce5", 17, 1.6),
    rect(220, 140, W - 220, 42, "#f1efec"),
    icon("back", 239, 151, "#74727a", 17, 1.7),
    icon("forward", 276, 151, "#74727a", 17, 1.7),
    icon("refresh", 310, 151, "#5c5a60", 18, 1.7),
    rect(342, 146, 1492, 30, "#edf2fb", 16),
    `<circle cx="359" cy="161" r="8" fill="#ffffff" stroke="#d4d8e0" stroke-width="1"/>`,
    icon("search", 353, 155, "#67717e", 12, 1.5),
    text(379, 165, "google.com", 14, "#1c325e"),
    icon("star", 1792, 152, "#4c515b", 18, 1.4),
    `<circle cx="1860" cy="161" r="9" fill="#4285f4"/>`,
    centered(1860, 165, "d", 11, "#ffffff", 500),
    icon("menu", 1892, 153, "#52545a", 17, 1.4),
    rect(220, 182, W - 220, 38, "#ffffff"),
    icon("grid", 231, 192, "#585b61", 17, 1.2),
    line(263, 193, 263, 208, "#d7d7d7", 1),
    rect(280, 194, 15, 12, "none", 1, "#656a70", 1.4),
    text(306, 205, "Track Content", 12, "#28313d"),
    line(220, 219.5, W, 219.5, "#e0dedb", 1),
    rect(220, 220, W - 220, H - 220, C.white),
    text(1674, 255, "Gmail", 12, "#202124", 400),
    text(1730, 255, "Images", 12, "#4c2ca5", 400),
    icon("grid", 1800, 240, "#55585d", 21, 1.1),
    `<circle cx="1888" cy="250" r="16" fill="#78909c"/>`,
    centered(1888, 255, "d", 15, "#ffffff", 500),
    `<circle cx="1900" cy="263" r="6" fill="#fbbc04" stroke="#ffffff" stroke-width="1.5"/>`,
    `<text x="1070" y="508" text-anchor="middle" font-family="Arial, sans-serif" font-size="82" font-weight="500"><tspan fill="#4285f4">G</tspan><tspan fill="#ea4335">o</tspan><tspan fill="#fbbc05">o</tspan><tspan fill="#4285f4">g</tspan><tspan fill="#34a853">l</tspan><tspan fill="#ea4335">e</tspan></text>`,
    rect(726, 559, 688, 52, "#ffffff", 27, "#dadce0", 1),
    icon("plus", 744, 576, "#202124", 20, 2.4),
    icon("mic", 1230, 575, "#202124", 21, 1.7),
    icon("camera", 1273, 575, "#202124", 21, 1.7),
    rect(1311, 566, 91, 36, "#f4f5f7", 20),
    icon("search", 1320, 575, "#3c4043", 17, 1.7),
    text(1341, 590, "Mode IA", 14, "#202124", 500),
    rect(920, 642, 152, 38, "#f8f9fa", 5),
    centered(996, 666, "Recherche Google", 13, "#3c4043"),
    rect(1084, 642, 138, 38, "#f8f9fa", 5),
    centered(1153, 666, "J’ai de la chance", 13, "#3c4043"),
    centered(1070, 737, "Google disponible en : Èdè Yorùbá", 13, "#1a0dab"),
    rect(220, 944, W - 220, 41, "#f8f9fa"),
    text(254, 970, "Bénin", 14, "#202124"),
    line(220, 984.5, W, 984.5, "#dadce0", 1),
    text(254, 1011, "À propos", 13, "#202124"),
    text(340, 1011, "Publicité", 13, "#202124"),
    text(423, 1011, "Entreprise", 13, "#202124"),
    text(520, 1011, "Comment fonctionne la recherche Google ?", 13, "#202124"),
    text(1596, 1011, "Confidentialité", 13, "#202124"),
    text(1724, 1011, "Conditions", 13, "#202124"),
    text(1827, 1011, "Paramètres", 13, "#202124"),
  ].join("");
  return s;
}

function toolsPage() {
  return [
    rect(220, 74, W - 220, 56, C.navy),
    icon("back", 1538, 93, "#a5b1c0", 18, 2),
    icon("forward", 1584, 93, "#a5b1c0", 18, 2),
    icon("refresh", 1629, 92, "#a5b1c0", 20, 2),
    line(1666, 84, 1666, 119, "#596274", 1),
    rect(1682, 84, 176, 29, "#2563eb", 2, "#6d9cf3", 1),
    centered(1770, 103, "Démarrer ou vérifier /tools", 12, "#ffffff", 500),
    rect(1877, 85, 27, 27, "none", 2, "#46556b", 1),
    centered(1890.5, 104, "i", 15, "#8ea0b9", 600),
    rect(220, 130, W - 220, H - 130, "#f7f8fc"),
    text(236, 153, "CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`.", 9, "#7b848b"),
    rect(236, 164, 1668, 852, "#f7f8fc", 9, "#dbe4ef", 1),
    rect(790, 468, 560, 228, C.white, 12, "#e2e8f0", 1),
    `<circle cx="1070" cy="512" r="17" fill="#dbeafe"/>`,
    centered(1070, 518, "↗", 18, C.blue, 600),
    centered(1070, 560, "Votre espace de production web", 20, "#1e293b", 400),
    centered(1070, 595, "Vérifiez le service local pour ouvrir /tools dans cette fenêtre.", 13, "#64748b", 400),
  ].join("");
}

function hyperframesPage() {
  return [
    rect(220, 74, W - 220, 56, C.cream),
    text(236, 107, "HyperFrames Studio", 19, "#59666b", 400),
    rect(426, 86, 82, 29, C.orangePale, 15),
    centered(467, 105, "HORS LIGNE", 10, "#c14c19", 500),
    rect(1550, 85, 39, 31, "#eeeeeb", 3, "#e0e0dc", 1),
    icon("back", 1560, 92, "#b7b8b4", 17, 1.8),
    rect(1598, 85, 39, 31, "#eeeeeb", 3, "#e0e0dc", 1),
    icon("forward", 1608, 92, "#b7b8b4", 17, 1.8),
    line(1653, 84, 1653, 118, "#deded9", 1),
    rect(1667, 85, 39, 31, "#e8e9e5", 3, "#d7d8d4", 1),
    icon("refresh", 1677, 92, "#42484c", 18, 1.8),
    rect(1723, 85, 181, 31, "#e5e5e1", 3, "#d0d1cd", 1),
    centered(1813.5, 105, "Démarrer", 13, "#42484c", 400),
    line(220, 129.5, W, 129.5, "#d9ddd7", 1),
    rect(220, 130, W - 220, H - 130, C.cream),
    rect(850, 446, 440, 272, C.white, 12, "#d3ddd7", 1),
    `<circle cx="1070" cy="502" r="28" fill="#ffede1"/>`,
    centered(1070, 510, "×", 24, "#c2410c", 400),
    centered(1070, 566, "HyperFrames Studio est hors ligne", 18, "#59666b", 400),
    centered(1070, 643, "Démarre le service local avec le bouton ci-dessus.", 13, "#a1aaa9", 400),
    centered(1070, 704, "Ce projet n’a pas encore d’espace HyperFrames. Utilise Démarrer pour le créer.", 11, "#d94841", 400),
  ].join("");
}

function makeSvg(kind) {
  const body = kind === "browser" ? browserPage() : kind === "tools" ? toolsPage() : hyperframesPage();
  const side = sidebar(kind);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">
    <rect width="${W}" height="${H}" fill="${C.cream}"/>
    ${topChrome()}
    ${body}
    ${side}
  </svg>`;
}

const screens = [
  ["browser", "navigateur-web-proposal-1920x1032"],
  ["tools", "outils-web-proposal-1920x1032"],
  ["hyperframes", "hyperframes-studio-proposal-1920x1032"],
];

for (const [kind, name] of screens) {
  const svg = makeSvg(kind);
  const svgPath = path.join(outDir, `${name}.svg`);
  const pngPath = path.join(outDir, `${name}.png`);
  await fs.writeFile(svgPath, svg, "utf8");
  await sharp(Buffer.from(svg)).png().toFile(pngPath);
  process.stdout.write(`${pngPath}\n`);
}
