import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const reference = path.join(directory, "..", "reference", "capture-utilisateur.png");
const output = path.join(directory, "proposal-reduced-gap.png");
const metadata = await sharp(reference).metadata();

if (metadata.width !== 1919 || metadata.height !== 1036) {
  throw new Error(`Dimensions inattendues pour la capture : ${metadata.width} × ${metadata.height}.`);
}

const svg = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="1919" height="1036" viewBox="0 0 1919 1036">
  <!-- Clear the user's yellow annotation and rebuild only the affected layout band. -->
  <rect x="0" y="584" width="1919" height="73" fill="#131316"/>
  <path d="M14 584 V626 Q14 636 24 636 H422 Q432 636 432 626 V584 Z" fill="#1b1b1f"/>
  <path d="M14 584 V626 Q14 636 24 636 H422 Q432 636 432 626 V584" fill="none" stroke="#2c2c34" stroke-width="1"/>
  <path d="M444 584 V626 Q444 636 454 636 H1325 Q1335 636 1335 626 V584 Z" fill="#1b1b1f"/>
  <path d="M444 584 V626 Q444 636 454 636 H1325 Q1335 636 1335 626 V584" fill="none" stroke="#2c2c34" stroke-width="1"/>
  <path d="M1346 584 V626 Q1346 636 1356 636 H1887 Q1897 636 1897 626 V584 Z" fill="#1b1b1f"/>
  <path d="M1346 584 V626 Q1346 636 1356 636 H1887 Q1897 636 1897 626 V584" fill="none" stroke="#2c2c34" stroke-width="1"/>
  <!-- The timeline now begins one 8 px spacing below the extended upper panels. -->
  <rect x="13" y="644" width="1894" height="13" fill="#1b1b1f"/>
  <path d="M13 644 H1907" fill="none" stroke="#2c2c34" stroke-width="1"/>
  <path d="M954 643 H966 M954 645 H966" fill="none" stroke="#46464f" stroke-width="1"/>
  <!-- The preview footer is shown in its lower position within the taller preview panel. -->
  <rect x="455" y="556" width="879" height="32" fill="#1b1b1f"/>
</svg>`);

const preview = await sharp(reference)
  .extract({ left: 784, top: 170, width: 213, height: 380 })
  .resize({ width: 234, height: 416 })
  .png()
  .toBuffer();
const previewTransport = await sharp(reference)
  .extract({ left: 455, top: 557, width: 879, height: 30 })
  .png()
  .toBuffer();
const timelineContent = await sharp(reference)
  .extract({ left: 0, top: 652, width: 1919, height: 384 })
  .png()
  .toBuffer();

await sharp(reference)
  .composite([
    { input: svg },
    { input: preview, left: 774, top: 170 },
    { input: previewTransport, left: 455, top: 593 },
    { input: timelineContent, left: 0, top: 657 },
  ])
  .png()
  .toFile(output);

const result = await sharp(output).metadata();
console.log(JSON.stringify({ output, width: result.width, height: result.height }));
