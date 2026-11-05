import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const reference = path.join(directory, "..", "user-reference", "capture-unmarked.png");
const output = path.join(directory, "proposal-expanded-track-rows.png");
const metadata = await sharp(reference).metadata();

if (metadata.width !== 1919 || metadata.height !== 1029) {
  throw new Error(`Dimensions inattendues pour la capture utilisateur : ${metadata.width} × ${metadata.height}.`);
}

const svg = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="1919" height="1029" viewBox="0 0 1919 1029">
  <!-- Recompose only the existing track viewport; all other pixels come from the supplied capture. -->
  <rect x="14" y="761" width="1892" height="246" fill="#1b1b1f"/>
  <rect x="14" y="764" width="160" height="231" fill="#25252c"/>
  <rect x="174" y="764" width="1732" height="231" fill="#0a0a0d"/>
  <g stroke="#25252c" stroke-width="1">
    <path d="M174 764V995 M282 764V995 M391 764V995 M500 764V995 M609 764V995 M718 764V995 M827 764V995 M936 764V995 M1045 764V995 M1154 764V995 M1263 764V995 M1372 764V995 M1481 764V995 M1590 764V995 M1699 764V995 M1808 764V995 M1906 764V995"/>
    <path d="M14 764H1906 M14 879H1906 M14 995H1906"/>
  </g>
  <path d="M174 764V995" stroke="#2c2c34" stroke-width="1"/>

  <!-- Existing first track: its interaction row grows into the available canvas. -->
  <rect x="175" y="765" width="1730" height="113" fill="#0c0d11" stroke="#00c1cd" stroke-width="1.5"/>
  <rect x="176" y="766" width="1728" height="24" fill="#081014"/>
  <text x="182" y="781" font-family="Segoe UI, Arial, sans-serif" font-size="10" fill="#e7ecec">VIDÉO · ecae316e-c900-4836-b8de-cc84470428be.mp4</text>

  <!-- Existing second track and its two clips retain their timeline positions. -->
  <rect x="1273" y="881" width="153" height="112" fill="#1a332a" stroke="#34b68e" stroke-width="1"/>
  <rect x="1274" y="882" width="151" height="22" fill="#081616"/>
  <text x="1280" y="897" font-family="Segoe UI, Arial, sans-serif" font-size="10" fill="#e7ecec">TEXTE · ÇA</text>
  <rect x="1426" y="881" width="211" height="112" fill="#1a332a" stroke="#34b68e" stroke-width="1"/>
  <rect x="1427" y="882" width="209" height="22" fill="#081616"/>
  <text x="1433" y="897" font-family="Segoe UI, Arial, sans-serif" font-size="10" fill="#e7ecec">TEXTE · DÉBORDE</text>

  <!-- The horizontal scrollbar remains below the track canvas. -->
  <rect x="14" y="1000" width="1892" height="5" rx="2" fill="#676767"/>
</svg>`);

const laneHeaderOne = await sharp(reference)
  .extract({ left: 14, top: 766, width: 160, height: 59 })
  .png()
  .toBuffer();
const laneHeaderTwo = await sharp(reference)
  .extract({ left: 14, top: 831, width: 160, height: 59 })
  .png()
  .toBuffer();
const thumbnailStrip = await sharp(reference)
  .extract({ left: 176, top: 791, width: 1728, height: 33 })
  .png()
  .toBuffer();
const thumbnailStripTail = await sharp(thumbnailStrip)
  .extract({ left: 0, top: 0, width: 1728, height: 19 })
  .png()
  .toBuffer();

await sharp(reference)
  .composite([
    { input: svg },
    { input: laneHeaderOne, left: 14, top: 791 },
    { input: laneHeaderTwo, left: 14, top: 909 },
    { input: thumbnailStrip, left: 176, top: 790 },
    { input: thumbnailStrip, left: 176, top: 823 },
    { input: thumbnailStripTail, left: 176, top: 856 },
  ])
  .png()
  .toFile(output);

const result = await sharp(output).metadata();
console.log(JSON.stringify({ output, width: result.width, height: result.height }));
