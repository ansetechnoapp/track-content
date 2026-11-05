import { fileURLToPath } from 'node:url';
import path from 'node:path';
import sharp from 'sharp';

const root = path.dirname(fileURLToPath(import.meta.url));
const input = path.join(root, 'baseline', 'media-tab-user-capture.png');
const output = path.join(root, 'mockup', 'missing-media-state.png');

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1919" height="1008" viewBox="0 0 1919 1008">
  <defs>
    <style>
      text { font-family: "Segoe UI", Arial, sans-serif; }
      .title { fill:#e4e8e8; font-size:12px; }
      .muted { fill:#96969e; font-size:10px; }
      .small { font-size:9px; }
    </style>
  </defs>
  <!-- Replace only the project-media list; all surrounding pixels come from the user capture. -->
  <rect x="15" y="251" width="419" height="379" fill="#1b1b1f"/>

  <!-- Missing video card -->
  <rect x="20" y="258" width="400" height="120" rx="5" fill="#292327" stroke="#d0a964" stroke-width="1"/>
  <rect x="34" y="270" width="72" height="66" rx="3" fill="#0a0a0d" stroke="#4a3a3a"/>
  <text x="70" y="306" text-anchor="middle" fill="#96969e" font-size="9">VIDÉO</text>
  <circle cx="97" cy="279" r="9" fill="#582c27" stroke="#ed917a" stroke-width="1"/>
  <path d="M97 274 L97 280 M97 284 L97 285" stroke="#ed917a" stroke-width="1.6" stroke-linecap="round"/>
  <text x="120" y="278" class="title">snaptik_7688080020069240086_v3.mp4</text>
  <text x="120" y="297" class="muted">VIDÉO · 155.367 s</text>
  <rect x="120" y="303" width="108" height="16" rx="3" fill="#492d2b"/>
  <circle cx="128" cy="311" r="2.3" fill="#ed917a"/>
  <text x="134" y="314" fill="#ed917a" font-size="9" font-weight="600">FICHIER INTROUVABLE</text>
  <text x="120" y="332" class="muted small">Chemin : snaptik_7688080020069240086_v3.mp4</text>
  <rect x="120" y="340" width="138" height="26" rx="4" fill="#17353a" stroke="#00c1cd"/>
  <text x="189" y="357" text-anchor="middle" fill="#dff8f9" font-size="10">Choisir un autre fichier…</text>
  <rect x="265" y="340" width="146" height="26" rx="4" fill="#492d2b" stroke="#ed917a"/>
  <text x="338" y="357" text-anchor="middle" fill="#e4c6c1" font-size="10">Retirer du montage</text>

  <!-- Remaining cards are kept, shifted to make space for the recovery controls. -->
  <rect x="20" y="385" width="400" height="74" rx="5" fill="#24242a" stroke="#34343e"/>
  <rect x="34" y="389" width="72" height="66" rx="3" fill="#0a0a0d"/>
  <text x="120" y="412" class="title">track-content-voiceover-8f4aa060-3d17-40d2-88…</text>
  <text x="120" y="431" class="muted">AUDIO · 5.000 s</text>

  <rect x="20" y="466" width="400" height="74" rx="5" fill="#24242a" stroke="#34343e"/>
  <rect x="34" y="470" width="72" height="66" rx="3" fill="#0a0a0d"/>
  <rect x="34" y="483" width="72" height="40" fill="#f6f6f7"/>
  <text x="70" y="507" text-anchor="middle" fill="#111111" font-size="9">hello!</text>
  <text x="120" y="493" class="title">A calm product promo animation for Claude- a F…</text>
  <text x="120" y="512" class="muted">VIDÉO · 57.733 s</text>
</svg>`;

await sharp(input)
  .composite([{ input: Buffer.from(svg), left: 0, top: 0 }])
  .png()
  .toFile(output);
process.stdout.write(`${output}\n`);
