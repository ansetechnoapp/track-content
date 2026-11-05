import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const directory = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(directory, "baseline-live-2026-11-05.png");
const mediaName = "eca316e-c900-4836-b8de-cc84470428be.mp4";
const rows = [
  { index: 1, start: "36.73", duration: "3.00" },
  { index: 2, start: "39.73", duration: "3.00" },
  { index: 3, start: "42.73", duration: "3.00" },
  { index: 4, start: "45.73", duration: "3.00" },
  { index: 5, start: "48.73", duration: "3.00" },
  { index: 6, start: "51.73", duration: "3.00" },
  { index: 7, start: "54.73", duration: "3.00" },
  { index: 8, start: "57.73", duration: "3.00" },
  { index: 9, start: "60.73", duration: "3.00" },
  { index: 10, start: "63.73", duration: "1.77" },
  { index: 11, start: "65.49", duration: "0.52" },
];

function escapeXml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function rowMarkup(width, row, y, selected = false) {
  const rowHeight = 44;
  const rowX = 8;
  const rowWidth = width - 18;
  const downX = width - 8 - 26;
  const upX = downX - 4 - 26;
  const titleMax = upX - 10 - 94;
  const approximateTitleWidth = mediaName.length * 6.1;
  let visibleName = mediaName;
  if (approximateTitleWidth > titleMax) {
    const visibleCharacters = Math.max(12, Math.floor((titleMax - 8) / 6.1));
    visibleName = `${mediaName.slice(0, Math.max(8, visibleCharacters - 1))}…`;
  }
  const background = selected ? "#25252C" : "#24242A";
  const border = selected ? "#00C1CD" : "#2C2C34";
  const index = String(row.index).padStart(2, "0");
  const firstLine = y + 17;
  const secondLine = y + 34;
  const upEnabled = row.index > 1;
  const downEnabled = row.index < rows.length;
  const upFill = upEnabled ? "#2B2C33" : "#25262B";
  const downFill = downEnabled ? "#2B2C33" : "#25262B";
  const upStroke = upEnabled ? "#41424B" : "#303139";
  const downStroke = downEnabled ? "#41424B" : "#303139";
  const upText = upEnabled ? "#C4C7C8" : "#6C6F76";
  const downText = downEnabled ? "#C4C7C8" : "#6C6F76";

  return `
    <g>
      <rect x="${rowX}" y="${y}" width="${rowWidth}" height="${rowHeight}" rx="6" fill="${background}" stroke="${border}" stroke-width="${selected ? 1.2 : 0.8}" />
      <text x="20" y="${firstLine}" fill="#00C1CD" font-size="12" font-weight="700">${index}</text>
      <text x="47" y="${firstLine}" fill="#00C1CD" font-size="10.5" font-weight="700">VIDÉO</text>
      <text x="82" y="${firstLine}" fill="#96969E" font-size="10">·</text>
      <text x="94" y="${firstLine}" fill="#E4E8E8" font-size="12" font-weight="600">${escapeXml(visibleName)}</text>
      <text x="20" y="${secondLine}" fill="#96969E" font-size="9.5" font-weight="600">DÉBUT</text>
      <text x="57" y="${secondLine}" fill="#E4E8E8" font-size="10.5">${row.start} s</text>
      <text x="108" y="${secondLine}" fill="#96969E" font-size="9.5" font-weight="600">DURÉE</text>
      <text x="152" y="${secondLine}" fill="#E4E8E8" font-size="10.5">${row.duration} s</text>
      <rect x="${upX}" y="${y + 8}" width="26" height="28" rx="5" fill="${upFill}" stroke="${upStroke}" />
      <rect x="${downX}" y="${y + 8}" width="26" height="28" rx="5" fill="${downFill}" stroke="${downStroke}" />
      <text x="${upX + 13}" y="${y + 26}" fill="${upText}" font-size="13" text-anchor="middle">↑</text>
      <text x="${downX + 13}" y="${y + 26}" fill="${downText}" font-size="13" text-anchor="middle">↓</text>
    </g>`;
}

function panelSvg({ width, height, startIndex, visibleRows, showSequenceHeader, selectedIndex }) {
  const rowsToRender = rows.slice(startIndex - 1, startIndex - 1 + visibleRows);
  const rowStart = showSequenceHeader ? 138 : 108;
  const rowHeight = 44;
  const rowGap = 4;
  const tabWidth = width - 82;
  const tabOne = Math.round(tabWidth * 0.295);
  const tabTwo = Math.round(tabWidth * 0.314);
  const tabThree = tabWidth - tabOne - tabTwo;
  const contentRows = rowsToRender
    .map((row, offset) => rowMarkup(width, row, rowStart + offset * (rowHeight + rowGap), row.index === selectedIndex))
    .join("\n");
  const listTop = showSequenceHeader ? 132 : 102;
  const listHeight = height - listTop - 8;
  const thumbHeight = Math.max(80, listHeight * (visibleRows / rows.length));
  const scrollFraction = Math.max(0, (startIndex - 1) / Math.max(1, rows.length - visibleRows));
  const thumbY = listTop + (listHeight - thumbHeight) * scrollFraction;

  return `<?xml version="1.0" encoding="UTF-8"?>
  <svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="Arial, sans-serif">
    <defs>
      <clipPath id="list-clip"><rect x="4" y="${listTop}" width="${width - 11}" height="${listHeight}" /></clipPath>
    </defs>
    <rect width="${width}" height="${height}" fill="#1B1B1F" />
    <rect x="0.5" y="0.5" width="${width - 1}" height="${height - 1}" fill="none" stroke="#2C2C34" />

    <rect x="6" y="6" width="${tabWidth}" height="40" fill="#222228" />
    <text x="${6 + tabOne / 2}" y="31" fill="#40CCD2" font-size="11" text-anchor="middle">Séquences</text>
    <text x="${6 + tabOne + tabTwo / 2}" y="31" fill="#D8DADB" font-size="11" text-anchor="middle">Médias</text>
    <text x="${6 + tabOne + tabTwo + tabThree / 2}" y="31" fill="#D8DADB" font-size="11" text-anchor="middle">Bibliothèque</text>
    <rect x="6" y="43" width="${tabOne}" height="2" fill="#00C1CD" />

    <text x="8" y="68" fill="#00C1CD" font-size="12" font-weight="700" letter-spacing="0.35">ORDRE NARRATIF</text>
    <text x="8" y="88" fill="#C0C2C4" font-size="10.5">Glisse vers la timeline ou réordonne ici; les liens suivent leur plan.</text>

    ${showSequenceHeader ? `
      <text x="12" y="119" fill="#E4E8E8" font-size="12.5" font-weight="700">Séquence narrative</text>
      <rect x="${width - 113}" y="104" width="99" height="21" rx="5" fill="#27282E" stroke="#3A3B43" />
      <text x="${width - 63.5}" y="118.5" fill="#B9BEC0" font-size="9.5" text-anchor="middle">11 éléments</text>
      <line x1="8" y1="130" x2="${width - 10}" y2="130" stroke="#34353D" />
    ` : ""}

    <g clip-path="url(#list-clip)">${contentRows}</g>
    <rect x="${width - 5}" y="${listTop}" width="2" height="${listHeight}" rx="1" fill="#282930" />
    <rect x="${width - 5}" y="${thumbY.toFixed(1)}" width="2" height="${thumbHeight.toFixed(1)}" rx="1" fill="#74777E" />
  </svg>`;
}

function writeAndRasterize(name, svg) {
  const svgPath = path.join(directory, `${name}.svg`);
  const pngPath = path.join(directory, `${name}.png`);
  writeFileSync(svgPath, svg, "utf8");
  execFileSync("magick", [svgPath, pngPath], { stdio: "inherit" });
  return pngPath;
}

const widePanel = writeAndRasterize(
  "proposition-panneau-large",
  panelSvg({ width: 489, height: 504, startIndex: 1, visibleRows: 8, showSequenceHeader: true, selectedIndex: null }),
);
const compactPanel = writeAndRasterize(
  "proposition-panneau-compact",
  panelSvg({ width: 384, height: 504, startIndex: 4, visibleRows: 8, showSequenceHeader: false, selectedIndex: 9 }),
);

const fullProposal = path.join(directory, "proposition-grand-ecran.png");
execFileSync("magick", [baseline, widePanel, "-geometry", "+14+116", "-composite", fullProposal], { stdio: "inherit" });

const baselineInfo = execFileSync("magick", [baseline, "-format", "%wx%h", "info:"], { encoding: "utf8" }).trim();
const proposalInfo = execFileSync("magick", [fullProposal, "-format", "%wx%h", "info:"], { encoding: "utf8" }).trim();
process.stdout.write(JSON.stringify({ baseline: baselineInfo, proposal: proposalInfo, widePanel, compactPanel, fullProposal }) + "\n");
