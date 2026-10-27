import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const folder = dirname(fileURLToPath(import.meta.url));
const capture = `data:image/png;base64,${readFileSync(join(folder, "user-capture.png")).toString("base64")}`;
const timelineLeft = 141;
const timelineRight = 1907;
const pixelsPerSecond = (timelineRight - timelineLeft) / 20;
const dropTime = 7;
const dropX = timelineLeft + dropTime * pixelsPerSecond;

const ticks = Array.from({ length: 20 }, (_, second) => {
  const x = timelineLeft + second * pixelsPerSecond;
  const label = `00:${String(second).padStart(2, "0")}.000`;
  return `
    <line x1="${x.toFixed(1)}" y1="817" x2="${x.toFixed(1)}" y2="1006" stroke="#424647" stroke-width="1" opacity=".74"/>
    <line x1="${x.toFixed(1)}" y1="817" x2="${x.toFixed(1)}" y2="824" stroke="#717677" stroke-width="1"/>
    <text x="${(x + 4).toFixed(1)}" y="829" fill="#a0a3a4" font-family="Consolas, monospace" font-size="8.5">${label}</text>`;
}).join("");

const trackRows = [846, 886, 926, 966];
const rowBackgrounds = trackRows.map((y, index) =>
  `<rect x="8" y="${y}" width="1900" height="40" fill="${index % 2 ? "#282a2b" : "#222425"}"/>`,
).join("");

const controls = trackRows.map((y, index) => {
  const cy = y + 20;
  const video = index === 0 || index === 3;
  const textGlyph = index === 1;
  const glyph = video
    ? `<rect x="14.5" y="${cy - 5.5}" width="13" height="10" rx="1" fill="none" stroke="#a8adae" stroke-width="1.2"/><path d="M19 ${cy - 3.5} L24 ${cy - .5} L19 ${cy + 2.5} Z" fill="#a8adae"/>`
    : textGlyph
      ? `<text x="21" y="${cy + 4}" text-anchor="middle" font-family="Consolas, monospace" font-size="13" fill="#a8adae">T</text>`
      : [4, 9, 6, 11, 5].map((height, bar) => {
          const x = 14 + bar * 3.2;
          return `<line x1="${x}" y1="${cy - height / 2}" x2="${x}" y2="${cy + height / 2}" stroke="#a8adae" stroke-width="1.2" stroke-linecap="round"/>`;
        }).join("");
  return `
    <g aria-label="${index === 3 ? "Nouvelle piste Piste 4" : index === 0 ? "Piste vidéo" : index === 1 ? "Piste texte" : "Piste voix off"}">
      ${glyph}
      <path d="M43 ${cy - 1}v-3a4 4 0 0 1 8 0v3m-9 0h10v7H42v-7Z" fill="none" stroke="#9ea3a4" stroke-width="1.1" stroke-linejoin="round"/>
      <path d="M65 ${cy}c3-5 9-5 12 0-3 5-9 5-12 0Zm3 0a2 2 0 1 0 4 0a2 2 0 1 0 -4 0" fill="none" stroke="#9ea3a4" stroke-width="1.1"/>
      <path d="M84 ${cy - 2}h3l4-3v10l-4-3h-3zM93 ${cy - 2}q4 2 0 4" fill="none" stroke="#9ea3a4" stroke-width="1.1" stroke-linejoin="round"/>
      <circle cx="107" cy="${cy - 4}" r="1.2" fill="#9ea3a4"/><circle cx="107" cy="${cy}" r="1.2" fill="#9ea3a4"/><circle cx="107" cy="${cy + 4}" r="1.2" fill="#9ea3a4"/>
      ${index === 3 ? `<text x="115" y="${cy + 3}" fill="#c7d1cf" font-family="Arial, sans-serif" font-size="9">Piste 4</text>` : ""}
    </g>`;
}).join("");

function buildSvg(dragging) {
  const title = dragging ? "Proposition — glisser une vidéo vers la rangée de création" : "Proposition — piste vidéo créée au dépôt";
  const description = dragging
    ? "Capture utilisateur du Studio de montage avec la rangée provisoire Piste 4 surlignée et l’aperçu vidéo fantôme à 7 secondes. Les deux boutons Piste sont déjà présents dans le code source."
    : "Capture utilisateur du Studio de montage avec une piste générique Piste 4 créée et le clip vidéo déposé à 7 secondes. Les deux boutons Piste sont déjà présents dans le code source.";
  const saveLabel = dragging ? "Enregistré" : "Modifications à enregistrer";
  const saveFill = dragging ? "#303333" : "#343738";
  const renderFill = dragging ? "#343738" : "#303333";
  const renderText = dragging ? "#d1d4d4" : "#85898a";
  const compositionDuration = dragging ? "02:35.367" : "02:42.367";
  const clipState = dragging
    ? `
  <!-- Aperçu translucide déjà employé pour le drop sur une rangée existante. -->
  <rect x="${dropX.toFixed(1)}" y="969" width="${(timelineRight - dropX).toFixed(1)}" height="34" rx="2" fill="#00aab9" opacity=".49" stroke="#00beca" stroke-width="1.6" stroke-dasharray="5 3"/>
  <text x="${(dropX + 6).toFixed(1)}" y="989" fill="#e2ffff" font-family="Arial, sans-serif" font-size="9">VIDÉO · snaptik_768800020069240086_v3.mp4</text>
  <line x1="${dropX.toFixed(1)}" y1="846" x2="${dropX.toFixed(1)}" y2="1006" stroke="#20cdd4" stroke-width="1.3" stroke-dasharray="3 3" opacity=".9"/>
  <path d="M${(dropX - 4).toFixed(1)} 846h8l-4 6z" fill="#20cdd4"/>
  <rect x="${(dropX - 28).toFixed(1)}" y="830" width="56" height="15" rx="2" fill="#16383b" stroke="#20cdd4" stroke-width=".8"/>
  <text x="${dropX.toFixed(1)}" y="840.5" text-anchor="middle" fill="#c9ffff" font-family="Consolas, monospace" font-size="8">00:07.000</text>`
    : `
  <!-- Clip vidéo engagé sur la nouvelle piste; sa durée dépasse la fenêtre visible. -->
  <rect x="${dropX.toFixed(1)}" y="967" width="${(timelineRight - dropX).toFixed(1)}" height="15" fill="#087580"/>
  <text x="${(dropX + 5).toFixed(1)}" y="978" fill="#e2ffff" font-family="Arial, sans-serif" font-size="8.5">snaptik_768800020069240086_v3.mp4</text>
  <svg x="${dropX.toFixed(1)}" y="982" width="${(timelineRight - dropX).toFixed(1)}" height="24" viewBox="141 867 1148 22" preserveAspectRatio="none">
    <image xlink:href="${capture}" x="0" y="0" width="1920" height="1010"/>
  </svg>
  <rect x="${dropX.toFixed(1)}" y="982" width="${(timelineRight - dropX).toFixed(1)}" height="24" fill="#08a8b5" opacity=".12"/>
  <rect x="${dropX.toFixed(1)}" y="967" width="${(timelineRight - dropX).toFixed(1)}" height="39" fill="none" stroke="#20cdd4" stroke-width="1.5"/>
  <path d="M1897 985l7 2v6l-7 2z" fill="#20cdd4" opacity=".95"/>`;

  const targetRowStyle = dragging
    ? `<rect x="9" y="967" width="1898" height="39" fill="#0d5257" opacity=".34"/><rect x="9" y="967" width="1898" height="39" fill="none" stroke="#20cdd4" stroke-width="1.5" stroke-dasharray="5 3"/>`
    : `<rect x="9" y="967" width="1898" height="39" fill="none" stroke="#20cdd4" stroke-width="1.4"/>`;

  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1919" height="1010" viewBox="0 0 1920 1010" role="img" aria-labelledby="title description">
  <title id="title">${title}</title>
  <desc id="description">${description}</desc>
  <image xlink:href="${capture}" x="0" y="0" width="1920" height="1010"/>

  <!-- En-tête : boutons existants de la source actuelle, y compris « ＋ Piste ». -->
  <rect x="230" y="242" width="620" height="50" fill="#0e1718"/>
  <line x1="228" y1="246" x2="228" y2="276" stroke="#42494a" stroke-width="1"/>
  <rect x="240" y="246" width="78" height="29" rx="2" fill="#343738" stroke="#4d5152" stroke-width=".7"/>
  <text x="279" y="264.5" text-anchor="middle" fill="#d1d4d4" font-family="Arial, sans-serif" font-size="10">＋ Piste</text>
  <rect x="326" y="246" width="87" height="29" rx="2" fill="${saveFill}" stroke="#4d5152" stroke-width=".7"/>
  <text x="369.5" y="264.5" text-anchor="middle" fill="#d1d4d4" font-family="Arial, sans-serif" font-size="10.5">Enregistrer</text>
  <rect x="421" y="246" width="126" height="29" rx="2" fill="${renderFill}" stroke="#464a4b" stroke-width=".7"/>
  <text x="484" y="264.5" text-anchor="middle" fill="${renderText}" font-family="Arial, sans-serif" font-size="11">▶ Rendre la vidéo</text>
  <text x="557" y="264.5" fill="#a0a5a6" font-family="Arial, sans-serif" font-size="9">${saveLabel}</text>

  <!-- Durée et playhead conservés pendant le glisser; durée mise à jour après commit. -->
  <rect x="914" y="732" width="145" height="30" fill="#172122"/>
  <text x="986.5" y="747" text-anchor="middle" fill="#a0a3a4" font-family="Consolas, monospace" font-size="8">00:02.000 / ${compositionDuration}</text>
  <rect x="8" y="278" width="190" height="18" fill="#0e1718"/>
  <text x="8" y="290" fill="#8e9e9b" font-family="Arial, sans-serif" font-size="8">${dragging ? "Montage enregistré" : "Montage modifié"}</text>

  <!-- Barre timeline : menu + et commande « ＋ Piste » déjà présents dans le code. -->
  <rect x="8" y="774" width="1900" height="43" fill="#282a2b"/>
  <svg x="96" y="774" width="1812" height="43" viewBox="37 774 1812 43" preserveAspectRatio="none">
    <image xlink:href="${capture}" x="0" y="0" width="1920" height="1010"/>
  </svg>
  <rect x="9" y="779" width="24" height="31" rx="2" fill="#343738" stroke="#5b6061" stroke-width=".8"/>
  <path d="M21 786v17M12.5 794.5h17" stroke="#00beca" stroke-width="2" stroke-linecap="round"/>
  <rect x="38" y="779" width="54" height="31" rx="2" fill="#343738" stroke="#5b6061" stroke-width=".8"/>
  <text x="65" y="798" text-anchor="middle" fill="#d1d4d4" font-family="Arial, sans-serif" font-size="9">＋ Piste</text>

  <!-- Rangées de la capture; la quatrième est la seule rangée ajoutée par cette proposition. -->
  <rect x="8" y="817" width="1900" height="193" fill="#242627"/>
  <rect x="8" y="817" width="1900" height="29" fill="#252728"/>
  ${rowBackgrounds}
  <line x1="8" y1="846" x2="1908" y2="846" stroke="#404344" stroke-width="1"/>
  <line x1="8" y1="886" x2="1908" y2="886" stroke="#414445" stroke-width="1"/>
  <line x1="8" y1="926" x2="1908" y2="926" stroke="#414445" stroke-width="1"/>
  <line x1="8" y1="966" x2="1908" y2="966" stroke="#414445" stroke-width="1"/>
  <line x1="8" y1="1006" x2="1908" y2="1006" stroke="#414445" stroke-width="1"/>
  <line x1="141" y1="817" x2="141" y2="1006" stroke="#515657" stroke-width="1"/>
  ${ticks}
  ${controls}
  ${targetRowStyle}

  <!-- Clip vidéo existant, repris de la capture. -->
  <rect x="141" y="846" width="1766" height="15" fill="#087580"/>
  <text x="146" y="857" fill="#d8fbfc" font-family="Arial, sans-serif" font-size="9">snaptik_768800020069240086_v3.mp4</text>
  <svg x="141" y="861" width="1766" height="25" viewBox="141 867 1766 22" preserveAspectRatio="none">
    <image xlink:href="${capture}" x="0" y="0" width="1920" height="1010"/>
  </svg>
  <rect x="141" y="861" width="1766" height="25" fill="#08a8b5" opacity=".12"/>

  <!-- Clip texte existant, 00:02.000–00:05.000. -->
  <rect x="317.6" y="887" width="264.9" height="39" fill="#145a49" stroke="#00b8c4" stroke-width="1"/>
  <rect x="317.6" y="887" width="264.9" height="13" fill="#067d76"/>
  <text x="321.5" y="897" fill="#e1f4ef" font-family="Arial, sans-serif" font-size="9">Votre texte</text>

  ${clipState}

  <!-- Grille discrète et playhead inchangé à 2 s. -->
  ${Array.from({ length: 20 }, (_, second) => {
    const x = timelineLeft + second * pixelsPerSecond;
    return `<line x1="${x.toFixed(1)}" y1="846" x2="${x.toFixed(1)}" y2="1006" stroke="#596061" stroke-width=".65" opacity=".37"/>`;
  }).join("")}
  <line x1="317.6" y1="817" x2="317.6" y2="1006" stroke="#f1f2f2" stroke-width="1.6"/>
  <path d="M313 817h9l-4.5 7z" fill="#f1f2f2"/>
</svg>`;
}

writeFileSync(join(folder, "proposal.svg"), buildSvg(false), "utf8");
writeFileSync(join(folder, "drag-state.svg"), buildSvg(true), "utf8");
console.log("Wrote proposal.svg and drag-state.svg (1919×1010) from the included clipboard capture.");
