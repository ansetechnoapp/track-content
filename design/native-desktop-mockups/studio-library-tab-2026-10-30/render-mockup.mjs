import sharp from "sharp";
import { fileURLToPath } from "node:url";

const basePath = fileURLToPath(new URL("baseline/user-reference.png", import.meta.url));
const outputPath = fileURLToPath(new URL("mockup/moved-library-tab.png", import.meta.url));

const toolbarBackground = await sharp(basePath)
  .extract({ left: 1672, top: 75, width: 1, height: 53 })
  .resize(105, 53, { fit: "fill", kernel: "nearest" })
  .png()
  .toBuffer();

const compositionTabs = Buffer.from(`
  <svg width="1919" height="1027" xmlns="http://www.w3.org/2000/svg">
    <rect x="259" y="171" width="86" height="30" fill="#262626" />
    <rect x="28" y="201" width="399" height="1" fill="#404040" />
    <text x="298" y="184" text-anchor="middle" dominant-baseline="central"
      font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#E0E5E5">
      Bibliothèque
    </text>
  </svg>
`);

await sharp(basePath)
  .composite([
    { input: toolbarBackground, left: 1673, top: 75 },
    { input: compositionTabs, left: 0, top: 0 },
  ])
  .png()
  .toFile(outputPath);

process.stdout.write(`${outputPath}\n`);
