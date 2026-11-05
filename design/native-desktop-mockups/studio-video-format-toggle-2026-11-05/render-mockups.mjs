import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const baseline = path.join(directory, "baseline", "preview-live.png");
const metadata = await sharp(baseline).metadata();
const width = metadata.width;
const height = metadata.height;

function text(x, y, value, color = "#e4e5e8", size = 13, weight = 500) {
  return `<text x="${x}" y="${y}" fill="${color}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}">${value}</text>`;
}

function button(x, w, label, value) {
  return `<g><rect x="${x}" y="127" width="${w}" height="30" rx="7" fill="#292a2e" stroke="#414248"/>
    ${text(x + 10, 146, label, "#aeb0b5", 12, 500)}
    ${text(x + 10 + label.length * 6.2, 146, value, "#00d6e8", 12, 600)}
    <path d="M ${x + w - 15} 139 l 4 4 l 4 -4" fill="none" stroke="#aeb0b5" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></g>`;
}

function menu(x, y, w, rows) {
  let content = `<rect x="${x}" y="${y}" width="${w}" height="${rows.reduce((sum, row) => sum + row.height, 0) + 10}" rx="8" fill="#25262b" stroke="#4b4d55"/>`;
  let rowY = y + 8;
  for (const row of rows) {
    if (row.kind === "section") {
      content += text(x + 12, rowY + 14, row.label, "#8c9099", 10, 700);
      rowY += row.height;
      continue;
    }
    if (row.kind === "separator") {
      content += `<path d="M ${x + 10} ${rowY + 3} H ${x + w - 10}" stroke="#41434a"/>`;
      rowY += row.height;
      continue;
    }
    if (row.selected) content += `<rect x="${x + 5}" y="${rowY}" width="${w - 10}" height="${row.height}" rx="5" fill="#183840"/>`;
    if (row.selected) content += text(x + 13, rowY + 20, "✓", "#00d6e8", 13, 700);
    content += text(x + (row.selected ? 32 : 13), rowY + 20, row.label, row.selected ? "#e9fdff" : "#d4d5d9", 12, 500);
    rowY += row.height;
  }
  return content;
}

function overlay({ formatMenu = false, adaptationMenu = false }) {
  let content = `<svg width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" xmlns="http://www.w3.org/2000/svg">`;
  content += button(657, 111, "Format :", "9:16");
  content += button(776, 139, "Vidéo :", "Ajuster");
  if (formatMenu) {
    content += menu(657, 157, 174, [
      { kind: "section", label: "FORMAT DE SORTIE", height: 24 },
      { kind: "option", label: "Paysage · 16:9", height: 29 },
      { kind: "option", label: "Vertical · 9:16", height: 29, selected: true },
    ]);
  }
  if (adaptationMenu) {
    content += menu(776, 157, 250, [
      { kind: "section", label: "ADAPTER LES VIDÉOS", height: 24 },
      { kind: "option", label: "Ajuster · image entière", height: 29, selected: true },
      { kind: "option", label: "Remplir · recadrer les bords", height: 29 },
      { kind: "separator", height: 11 },
      { kind: "section", label: "S’applique aux vidéos du montage", height: 23 },
    ]);
  }
  return `${content}</svg>`;
}

for (const [name, state] of [
  ["format-controls.png", {}],
  ["format-menu-open.png", { formatMenu: true }],
  ["video-fit-menu-open.png", { adaptationMenu: true }],
]) {
  await sharp(baseline)
    .composite([{ input: Buffer.from(overlay(state)), left: 0, top: 0 }])
    .png()
    .toFile(path.join(directory, name));
}
