import sharp from 'sharp';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const directory = dirname(fileURLToPath(import.meta.url));
const sourcePath = join(directory, 'capture-utilisateur-baseline-1919x1031.png');
const outputPath = join(directory, 'proposal.png');
const metadata = await sharp(sourcePath).metadata();

if (metadata.width !== 1919 || metadata.height !== 1031) {
  throw new Error(`Unexpected capture size: ${metadata.width} × ${metadata.height}`);
}

const width = metadata.width;
const height = metadata.height;
const shift = 32;
const panelWidth = 261;

const overlay = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
  <rect x="0" y="108" width="${panelWidth}" height="${height - 108}" fill="#f5f7ef"/>
  <rect x="259" y="35" width="204" height="36" fill="#ffffff"/>
  <rect x="261" y="176" width="11" height="12" fill="#141414"/>
  <path d="M272 185.5L340 194.5" fill="none" stroke="#303030" stroke-width="7" stroke-linecap="round"/>

  <rect x="13" y="129" width="238" height="35" rx="7" fill="#fffffd" stroke="#cbd8ca"/>
  <circle cx="29.5" cy="146.5" r="4.6" fill="none" stroke="#82918b" stroke-width="1.35"/>
  <path d="M33 150l3.1 3.1" fill="none" stroke="#82918b" stroke-width="1.35" stroke-linecap="round"/>
  <text x="45" y="151" font-family="Segoe UI, Arial, sans-serif" font-size="12" font-weight="400" fill="#a0aaa6">Rechercher par numéro ou titre…</text>

  <text x="13" y="180" font-family="Segoe UI, Arial, sans-serif" font-size="9" font-weight="600" fill="#7b8b89">PROJET ACTIF</text>
  <text x="13" y="199" font-family="Segoe UI, Arial, sans-serif" font-size="12" font-weight="600" fill="#34433d">Expérience avec une bouteille Mirinda</text>

  <line x1="12" y1="210" x2="250" y2="210" stroke="#cbd8ca" stroke-width="1"/>
</svg>`);

const shiftedProjectList = await sharp(sourcePath)
  .extract({ left: 0, top: 185, width: panelWidth, height: height - 185 - shift })
  .png()
  .toBuffer();

await sharp(sourcePath)
  .composite([
    { input: overlay },
    { input: shiftedProjectList, left: 0, top: 185 + shift },
  ])
  .png()
  .toFile(outputPath);

console.log(`Rendered ${outputPath}`);
