import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const parent = path.resolve(directory, "..");
const references = path.join(parent, "user-reference");
const textAudioInput = path.join(references, "text-audio-timeline.png");
const dedicatedInput = path.join(references, "dedicated-timeline.png");
const textAudioOutput = path.join(directory, "text-audio-timeline-fill-proposal.png");
const dedicatedOutput = path.join(directory, "dedicated-timeline-fill-proposal.png");

const textAudioSize = await sharp(textAudioInput).metadata();
if (textAudioSize.width !== 1919 || textAudioSize.height !== 1023) {
  throw new Error(`Dimensions inattendues pour Texte & audio : ${textAudioSize.width} × ${textAudioSize.height}.`);
}
const rowTop = 752;
const rowHeight = 37.5;
const rowNames = ["Passages", "Texte · narration", "Sous-titres", "Texte graphique", "Voix", "Musique", "Effets sonores"];
const textAudioRows = rowNames.map((name, index) => {
  const top = rowTop + index * rowHeight;
  const bottom = top + rowHeight;
  const fill = index % 2 === 0 ? "#0a0a0d" : "#1e1e24";
  const label = `<text x="27" y="${top + rowHeight / 2 + 4}" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#d1d2d5">${name}</text>`;
  const passageClips = index === 0 ? `
    <rect x="19" y="${top + 3}" width="779" height="31.5" rx="6" fill="#1a3328"/>
    <rect x="799" y="${top + 3}" width="779" height="31.5" rx="6" fill="#1a3328"/>
    <rect x="1579" y="${top + 3}" width="326" height="31.5" rx="6" fill="#1a3328"/>
    <text x="26" y="${top + rowHeight / 2 + 4}" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#d1d7d4">La sphère rouge est posée</text>
    <text x="806" y="${top + rowHeight / 2 + 4}" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#d1d7d4">Le panache blanc s’épaissit</text>
    <text x="1586" y="${top + rowHeight / 2 + 4}" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#d1d7d4">La mousse orange déborde</text>` : "";
  const voiceClip = index === 4 ? `
    <rect x="19" y="${top + 3}" width="1886" height="31.5" rx="6" fill="#303628"/>
    <text x="26" y="${top + rowHeight / 2 + 4}" font-family="Segoe UI, Arial, sans-serif" font-size="11" fill="#d1d7d4">exp_mirinda.mp3</text>` : "";
  return `<rect x="19" y="${top}" width="1886" height="${rowHeight}" fill="${fill}"/>
    <path d="M19 ${bottom - 0.5}H1905" stroke="#2b2b31" stroke-width="1"/>
    ${label}${passageClips}${voiceClip}`;
}).join("\n");

const textAudioSvg = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="1919" height="1023" viewBox="0 0 1919 1023">
  <rect x="8" y="751" width="1903" height="265" fill="#1b1b1f"/>
  ${textAudioRows}
</svg>`);
await sharp(textAudioInput)
  .composite([{ input: textAudioSvg }])
  .png()
  .toFile(textAudioOutput);

const dedicatedSize = await sharp(dedicatedInput).metadata();
if (dedicatedSize.width !== 1919 || dedicatedSize.height !== 1018) {
  throw new Error(`Dimensions inattendues pour Timeline : ${dedicatedSize.width} × ${dedicatedSize.height}.`);
}
const rows = [
  { sourceTop: 669, sourceHeight: 86, targetTop: 669 },
  { sourceTop: 756, sourceHeight: 93, targetTop: 774 },
  { sourceTop: 849, sourceHeight: 84, targetTop: 879 },
];
const composites = await Promise.all(rows.map(async (row) => ({
  input: await sharp(dedicatedInput)
    .extract({ left: 13, top: row.sourceTop, width: 1892, height: row.sourceHeight })
    .resize({ width: 1892, height: 105, fit: "fill", kernel: "lanczos3" })
    .png()
    .toBuffer(),
  left: 13,
  top: row.targetTop,
})));
await sharp(dedicatedInput)
  .composite(composites)
  .png()
  .toFile(dedicatedOutput);

console.log(JSON.stringify({ textAudioOutput, dedicatedOutput }));
