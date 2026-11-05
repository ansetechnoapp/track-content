import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const folder = path.dirname(fileURLToPath(import.meta.url));

const references = [
  {
    source: "baseline/text-audio-wide-1920x1028.png",
    output: "mockup/text-audio-wide-hover.png",
    handles: [
      { x: 609, y: 326 },
      { x: 1452, y: 326 },
    ],
  },
  {
    source: "baseline/timeline-media-inspector-open.png",
    output: "mockup/timeline-media-inspector-open-hover.png",
    handles: [
      { x: 397, y: 429 },
      { x: 907, y: 429 },
    ],
  },
];

for (const reference of references) {
  const source = path.join(folder, reference.source);
  const output = path.join(folder, reference.output);
  const image = await readFile(source);
  const { width, height } = await sharp(image).metadata();
  const lines = reference.handles
    .map(
      ({ x, y }) => `
        <line x1="${x - 3}" y1="${y - 10}" x2="${x - 3}" y2="${y + 10}" stroke="#00c1cd" stroke-width="1.5"/>
        <line x1="${x + 3}" y1="${y - 10}" x2="${x + 3}" y2="${y + 10}" stroke="#00c1cd" stroke-width="1.5"/>`,
    )
    .join("");
  const overlay = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${lines}</svg>`,
  );
  await sharp(image).composite([{ input: overlay }]).png().toFile(output);
  console.log(output);
}
