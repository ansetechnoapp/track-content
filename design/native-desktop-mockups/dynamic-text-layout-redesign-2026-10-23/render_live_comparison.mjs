import sharp from "sharp";
import path from "node:path";
import { fileURLToPath } from "node:url";

const dir = path.dirname(fileURLToPath(import.meta.url));
const cells = [
  ["baseline-live-panel-hidden.png", "AVANT · panneau droit masqué"],
  ["post-build-panel-hidden.png", "APRÈS · bundle a29a3a4b… · panneau droit masqué"],
  ["baseline-live-panel-open.png", "AVANT · panneau droit affiché"],
  ["post-build-panel-open.png", "APRÈS · bundle a29a3a4b… · panneau droit affiché"],
];
const cellWidth = 1280;
const cellHeight = 820;
const headerHeight = 46;
const imageTop = headerHeight + 8;
const outer = 12;
const gutter = 20;
const rowHeight = imageTop + cellHeight;
const boardWidth = outer * 2 + cellWidth * 2 + gutter;
const boardHeight = outer * 2 + rowHeight * 2 + gutter;
const esc = (value) =>
  String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

const parts = [];
for (let index = 0; index < cells.length; index += 1) {
  const [filename, title] = cells[index];
  const row = Math.floor(index / 2);
  const column = index % 2;
  const left = outer + column * (cellWidth + gutter);
  const top = outer + row * (rowHeight + gutter);
  const filenamePath = path.join(dir, filename);
  const metadata = await sharp(filenamePath).metadata();
  if (metadata.width !== cellWidth || metadata.height !== cellHeight) {
    throw new Error(filename + " doit mesurer " + cellWidth + " × " + cellHeight + "px.");
  }
  parts.push({
    input: Buffer.from(
      '<svg xmlns="http://www.w3.org/2000/svg" width="' +
        cellWidth +
        '" height="' +
        headerHeight +
        '"><rect width="100%" height="100%" rx="6" fill="#fff"/><text x="16" y="29" font-family="Segoe UI,Arial,sans-serif" font-size="17" font-weight="600" fill="#435256">' +
        esc(title) +
        "</text></svg>",
    ),
    left,
    top,
  });
  parts.push({
    input: await sharp(filenamePath).png().toBuffer(),
    left,
    top: top + imageTop,
  });
}

await sharp({
  create: {
    width: boardWidth,
    height: boardHeight,
    channels: 4,
    background: "#e8ece8",
  },
})
  .composite(parts)
  .png()
  .toFile(path.join(dir, "before-after-live-four-states.png"));

console.log(
  JSON.stringify({
    output: path.join(dir, "before-after-live-four-states.png"),
    sourceStates: cells.map(([filename]) => filename),
    dimensions: boardWidth + " × " + boardHeight,
  }),
);
