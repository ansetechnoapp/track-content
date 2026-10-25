import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const outDir = path.dirname(fileURLToPath(import.meta.url));
const baselineDir = path.resolve(
  outDir,
  "../browser-workspace-selector-hover-2026-10-24/post-build-verified",
);
const width = 1920;
const height = 1032;
const bodyTop = 74;
const bodyBottom = 995;
const collapsedWidth = 40;
const buttonSize = 28;

const surfaces = [
  {
    id: "navigator",
    label: "Navigateur",
    sourceStart: 220,
    railWidth: 220,
    bands: [
      { top: 74, bottom: 140, sample: { left: 320, top: 90 } },
      { top: 140, bottom: 172, sample: { left: 500, top: 152 } },
      { top: 172, bottom: 995, sample: { left: 500, top: 500 } },
    ],
    restorePinned: { left: 1700, top: 74, width: 220, height: 66, clearTop: 74, clearBottom: 140 },
  },
  {
    id: "tools",
    label: "Outils web",
    sourceStart: 214,
    railWidth: 204,
    bands: [{ top: 74, bottom: 995, sample: { left: 500, top: 500 } }],
  },
  {
    id: "hyperframes",
    label: "HyperFrames Studio",
    sourceStart: 214,
    railWidth: 204,
    bands: [
      { top: 74, bottom: 117, sample: { left: 700, top: 82 } },
      { top: 117, bottom: 995, sample: { left: 600, top: 150 } },
    ],
    restorePinned: { left: 1636, top: 74, width: 284, height: 43, clearTop: 74, clearBottom: 117 },
    centeredCard: { left: 852, top: 181, width: 440, height: 528 },
  },
];

function hex([r, g, b]) {
  return `#${[r, g, b].map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

async function sampleColor(input, point) {
  const { data } = await sharp(input)
    .extract({ left: point.left, top: point.top, width: 1, height: 1 })
    .removeAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  return hex([data[0], data[1], data[2]]);
}

function sidebarGlyph(x, y, size, collapsed, color) {
  const x0 = x + size * 0.13;
  const x1 = x + size * 0.87;
  const y0 = y + size * 0.16;
  const y1 = y + size * 0.84;
  const split = x + size * 0.38;
  const chevronX = x + size * 0.69;
  const chevronTip = x + size * (collapsed ? 0.78 : 0.56);
  const chevronTail = x + size * (collapsed ? 0.60 : 0.69);
  return `<g fill="none" stroke="${color}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="${x0}" y="${y0}" width="${x1 - x0}" height="${y1 - y0}" rx="1.7"/><path d="M${split} ${y0 + 1}V${y1 - 1}"/><path d="M${chevronTail} ${y + size * 0.36}L${chevronTip} ${y + size * 0.5}L${chevronTail} ${y + size * 0.64}"/></g>`;
}

function colorSvg(rectangles, extra = "") {
  const fills = rectangles
    .map(({ left, top, width: rectWidth, height: rectHeight, fill }) =>
      `<rect x="${left}" y="${top}" width="${rectWidth}" height="${rectHeight}" fill="${fill}"/>`,
    )
    .join("");
  return Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${fills}${extra}</svg>`,
  );
}

function toggleSvg(surface, collapsed, railFill) {
  const panelWidth = collapsed ? collapsedWidth : surface.railWidth;
  const x = collapsed
    ? (collapsedWidth - buttonSize) / 2
    : panelWidth - buttonSize - 8;
  const y = bodyBottom - 70;
  const color = surface.id === "navigator" ? "#817981" : "#858a84";
  return `<rect x="${x}" y="${y}" width="${buttonSize}" height="${buttonSize}" rx="4" fill="${railFill}" fill-opacity="0.01"/>${sidebarGlyph(x + 6, y + 6, 16, collapsed, color)}`;
}

async function renderExpanded(surface) {
  const baseline = path.join(baselineDir, `${surface.id}-closed.png`);
  const railFill = await sampleColor(baseline, { left: 10, top: 200 });
  const output = path.join(outDir, `${surface.id}-panel-visible-proposal.png`);
  await sharp(baseline)
    .composite([
      { input: colorSvg([], toggleSvg(surface, false, railFill)), left: 0, top: 0 },
    ])
    .png()
    .toFile(output);
  return output;
}

async function renderCollapsed(surface) {
  const baseline = path.join(baselineDir, `${surface.id}-closed.png`);
  const shift = surface.sourceStart - collapsedWidth;
  const railFill = await sampleColor(baseline, { left: 10, top: 200 });
  const bands = await Promise.all(
    surface.bands.map(async (band) => ({
      left: collapsedWidth,
      top: band.top,
      width: width - collapsedWidth,
      height: band.bottom - band.top,
      fill: await sampleColor(baseline, band.sample),
    })),
  );
  const panel = colorSvg(
    [
      ...bands,
      { left: 0, top: bodyTop, width: collapsedWidth, height: bodyBottom - bodyTop, fill: railFill },
    ],
    `<path d="M${collapsedWidth - 0.5} ${bodyTop}V${bodyBottom}" stroke="#d9d5cf"/>${toggleSvg(surface, true, railFill)}`,
  );
  const body = await sharp(baseline)
    .extract({
      left: surface.sourceStart,
      top: bodyTop,
      width: width - surface.sourceStart,
      height: bodyBottom - bodyTop,
    })
    .png()
    .toBuffer();
  const layers = [
    { input: panel, left: 0, top: 0 },
    { input: body, left: collapsedWidth, top: bodyTop },
  ];

  if (surface.restorePinned) {
    const region = surface.restorePinned;
    const bandFill = bands.find((band) => band.top === region.clearTop).fill;
    const shiftedLeft = region.left - shift;
    layers.push({
      input: colorSvg([
        {
          left: shiftedLeft,
          top: region.clearTop,
          width: region.width,
          height: region.clearBottom - region.clearTop,
          fill: bandFill,
        },
      ]),
      left: 0,
      top: 0,
    });
    const pinned = await sharp(baseline)
      .extract({ left: region.left, top: region.top, width: region.width, height: region.height })
      .png()
      .toBuffer();
    layers.push({ input: pinned, left: region.left, top: region.top });
  }

  if (surface.centeredCard) {
    const card = surface.centeredCard;
    const background = bands.find((band) => band.top <= card.top && band.top + band.height > card.top).fill;
    const oldLeft = card.left - shift;
    const targetLeft = card.left - Math.round(shift / 2);
    layers.push({
      input: colorSvg([
        { left: oldLeft, top: card.top, width: card.width, height: card.height, fill: background },
      ]),
      left: 0,
      top: 0,
    });
    const cardBuffer = await sharp(baseline)
      .extract({ left: card.left, top: card.top, width: card.width, height: card.height })
      .png()
      .toBuffer();
    layers.push({ input: cardBuffer, left: targetLeft, top: card.top });
  }

  const output = path.join(outDir, `${surface.id}-panel-collapsed-proposal.png`);
  await sharp(baseline).composite(layers).png().toFile(output);
  return output;
}

for (const surface of surfaces) {
  const expanded = await renderExpanded(surface);
  const collapsed = await renderCollapsed(surface);
  process.stdout.write(`${expanded}\n${collapsed}\n`);
}
