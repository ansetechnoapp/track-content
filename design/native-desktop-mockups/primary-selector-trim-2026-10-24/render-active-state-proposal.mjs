import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const source = path.join(
  directory,
  "source-baseline-selected-space",
  "browser-workspace-hyperframes-studio-primary-section-open.png",
);
const output = path.join(directory, "active-state-proposal.png");
const metadata = await sharp(source).metadata();
const width = metadata.width;
const height = metadata.height;

const svg = `
<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
  <rect x="0" y="38" width="${width}" height="36" fill="#f2f4ee"/>
  <rect x="13" y="42" width="210" height="28" rx="2" fill="#e7f0d3" stroke="#cbd7b6"/>
  <text x="23" y="61" font-family="Segoe UI, Arial, sans-serif" font-size="12.5" font-weight="500" fill="#5f7836">Espace · Navigateur</text>
  <path d="M205 53l9 0l-4.5 5Z" fill="#55702f"/>
  <line x1="235" y1="42" x2="235" y2="70" stroke="#d6ddd2"/>
  <rect x="249" y="42" width="270" height="28" rx="2" fill="#f7f8f6" stroke="#cfd4d0"/>
  <text x="262" y="61" font-family="Segoe UI, Arial, sans-serif" font-size="12.5" font-weight="400" fill="#414846">Choisir un projet…</text>
  <path d="M502 53l9 0l-4.5 5Z" fill="#424a47"/>

  <rect x="13" y="72" width="210" height="118" rx="7" fill="#000000" opacity="0.08"/>
  <rect x="13" y="71" width="210" height="118" rx="7" fill="#ffffff" stroke="#d1ccc8"/>
  <text x="31" y="95" font-family="Segoe UI, Arial, sans-serif" font-size="12.5" font-weight="400" fill="#303b38">Atelier natif</text>
  <text x="31" y="132" font-family="Segoe UI, Arial, sans-serif" font-size="12.5" font-weight="400" fill="#303b38">Studio de montage</text>
  <rect x="20" y="151" width="196" height="28" rx="3" fill="#e7f0d3" stroke="#cbd7b6"/>
  <text x="31" y="170" font-family="Segoe UI, Arial, sans-serif" font-size="12.5" font-weight="600" fill="#5f7836">Navigateur · ACTIF</text>
</svg>`;

await sharp(source)
  .composite([{ input: Buffer.from(svg) }])
  .png()
  .toFile(output);
process.stdout.write(`${output}\n`);

const initialOutput = path.join(directory, "active-state-proposal-initial-checkmark.png");
const initialSvg = svg.replace(
  ">Navigateur · ACTIF</text>",
  ">✓  Navigateur  ·  ACTIF</text>",
);
await sharp(source)
  .composite([{ input: Buffer.from(initialSvg) }])
  .png()
  .toFile(initialOutput);
process.stdout.write(`${initialOutput}\n`);
