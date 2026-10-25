import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const outDir = path.dirname(fileURLToPath(import.meta.url));
const width = 1920;
const height = 1032;
const items = [
  { id: "navigator", title: "Navigateur", subtitle: "Web et sessions", icon: "browser" },
  { id: "tools", title: "Outils web", subtitle: "Production web", icon: "tools" },
  { id: "hyperframes", title: "HyperFrames Studio", subtitle: "Composition vidéo", icon: "play" },
];

function text(x, y, value, size, color, weight = 400, extra = "") {
  const safe = value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
  return `<text x="${x}" y="${y}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="${color}" ${extra}>${safe}</text>`;
}

function icon(kind, x, y, size, color, stroke = 1.6) {
  const common = `fill="none" stroke="${color}" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round"`;
  if (kind === "browser") {
    return `<rect x="${x + size * 0.1}" y="${y + size * 0.14}" width="${size * 0.8}" height="${size * 0.72}" rx="2" ${common}/><path d="M${x + size * 0.12} ${y + size * 0.34}H${x + size * 0.88}" ${common}/><circle cx="${x + size * 0.5}" cy="${y + size * 0.61}" r="${size * 0.2}" ${common}/><path d="M${x + size * 0.3} ${y + size * 0.61}H${x + size * 0.7}M${x + size * 0.5} ${y + size * 0.42}V${y + size * 0.8}" ${common}/>`;
  }
  if (kind === "tools") {
    return `<rect x="${x + size * 0.13}" y="${y + size * 0.18}" width="${size * 0.74}" height="${size * 0.64}" rx="2" ${common}/><path d="M${x + size * 0.14} ${y + size * 0.37}H${x + size * 0.86}M${x + size * 0.25} ${y + size * 0.54}H${x + size * 0.75}M${x + size * 0.25} ${y + size * 0.68}H${x + size * 0.62}" ${common}/><circle cx="${x + size * 0.25}" cy="${y + size * 0.28}" r="${size * 0.035}" fill="${color}"/><circle cx="${x + size * 0.37}" cy="${y + size * 0.28}" r="${size * 0.035}" fill="${color}"/>`;
  }
  return `<path d="M${x + size * 0.28} ${y + size * 0.15}L${x + size * 0.28} ${y + size * 0.85}L${x + size * 0.82} ${y + size * 0.5}Z" fill="${color}"/>`;
}

function caret(x, y, color) {
  return `<path d="M${x} ${y}l8 0l-4 5Z" fill="${color}"/>`;
}

function pointer(x, y) {
  return `<path d="M${x} ${y}L${x} ${y + 14}L${x + 4} ${y + 10}L${x + 8} ${y + 18}L${x + 11} ${y + 16.5}L${x + 7} ${y + 8.5}L${x + 13} ${y + 8}Z" fill="#28252a" stroke="#ffffff" stroke-width="1.2" stroke-linejoin="round"/>`;
}

function selectorOverlay(surface, hovered) {
  const isNavigator = surface.id === "navigator";
  const railWidth = isNavigator ? 220 : 205;
  const left = isNavigator ? 12 : 10;
  const controlWidth = isNavigator ? 196 : 180;
  const menuWidth = controlWidth + 10;
  const railFill = isNavigator ? "#f6f2ec" : "#fffefd";
  const triggerY = isNavigator ? 91 : 86;
  const triggerHeight = 42;
  const popupY = triggerY + triggerHeight;
  const active = surface.id;
  const activeFill = isNavigator ? "#302033" : "#e2ebd0";
  const activeEdge = isNavigator ? "#66546d" : "#648b35";
  const activeInk = isNavigator ? "#f4edf5" : "#465d2b";
  const activeMuted = isNavigator ? "#d8cddd" : "#7c8b70";
  const normalInk = isNavigator ? "#453e48" : "#4c5152";
  const mutedInk = isNavigator ? "#a39ba5" : "#9ba4a0";
  const triggerFill = hovered ? (isNavigator ? "#eee7f0" : "#eff3e8") : railFill;
  const triggerStroke = hovered ? activeEdge : "#ddd8d1";
  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">`;

  svg += `<rect x="${left}" y="${triggerY}" width="${controlWidth}" height="${triggerHeight}" rx="7" fill="${triggerFill}" stroke="${triggerStroke}"/>`;
  svg += `<rect x="${left + 6}" y="${triggerY + 7}" width="28" height="28" rx="7" fill="#5f8052"/>`;
  svg += icon(surface.icon, left + 12, triggerY + 13, 16, "#ffffff", 1.45);
  svg += text(left + 41, triggerY + 27, surface.title, 12, normalInk, 600);
  svg += caret(left + controlWidth - 17, triggerY + 18, hovered ? activeInk : "#77717a");

  if (hovered) {
    const menuHeight = 147;
    svg += `<rect x="${left}" y="${popupY}" width="${menuWidth}" height="${menuHeight}" rx="7" fill="#ffffff" stroke="#d8d2d9"/>`;
    for (let index = 0; index < items.length; index += 1) {
      const item = items[index];
      const rowY = popupY + 5 + index * 45;
      const isActive = item.id === active;
      if (isActive) {
        svg += `<rect x="${left + 5}" y="${rowY}" width="${menuWidth - 10}" height="42" rx="5" fill="${activeFill}" stroke="${activeEdge}"/>`;
      }
      const iconInk = isActive ? activeInk : (isNavigator ? "#716976" : "#67706b");
      svg += icon(item.icon, left + 14, rowY + 11, 17, iconInk, 1.45);
      svg += text(left + 40, rowY + 18, item.title, 11.5, isActive ? activeInk : normalInk, isActive ? 600 : 500);
      svg += text(left + 40, rowY + 32, item.subtitle, 9.5, isActive ? activeMuted : mutedInk, 400);
    }
    // The cursor is inside the selector trigger; the open state is hover-only.
    svg += pointer(left + controlWidth - 16, triggerY + 14);
  }
  svg += `</svg>`;
  return svg;
}

async function render(surface, hovered, fileName) {
  const baseline = path.join(outDir, "baseline", `${surface.id}-before.png`);
  const railWidth = surface.id === "navigator" ? 220 : 205;
  const cropTop = surface.id === "navigator" ? 293 : 293;
  const targetTop = surface.id === "navigator" ? 148 : 140;
  const crop = await sharp(baseline)
    .extract({ left: 0, top: cropTop, width: railWidth, height: height - cropTop })
    .png()
    .toBuffer();
  const overlay = Buffer.from(selectorOverlay(surface, hovered));
  const output = path.join(outDir, fileName);
  await sharp(baseline)
    .composite([
      { input: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"><rect x="0" y="74" width="${railWidth}" height="${height - 74}" fill="${surface.id === "navigator" ? "#f6f2ec" : "#fffefd"}"/><path d="M${railWidth - 0.5} 74V${height}" stroke="#d9d5cf"/></svg>`), left: 0, top: 0 },
      { input: crop, left: 0, top: targetTop },
      { input: overlay, left: 0, top: 0 },
    ])
    .png()
    .toFile(output);
  process.stdout.write(`${output}\n`);
}

await render(items[0], false, "navigator-selector-closed-proposal.png");
await render(items[0], true, "navigator-selector-hover-proposal.png");
await render(items[1], true, "tools-selector-hover-proposal.png");
await render(items[2], true, "hyperframes-selector-hover-proposal.png");
