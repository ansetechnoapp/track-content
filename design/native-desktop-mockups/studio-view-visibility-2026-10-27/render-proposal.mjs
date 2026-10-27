import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
const source = path.join(here, "baseline", "live-montage-1920x1032.png");
const destination = path.join(here, "proposal", "view-visibility-manager-1920x1032.png");

const overlay = Buffer.from(`
<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1032" viewBox="0 0 1920 1032">
  <defs>
    <filter id="shadow" x="-20%" y="-20%" width="140%" height="150%">
      <feDropShadow dx="0" dy="4" stdDeviation="8" flood-color="#000000" flood-opacity="0.42"/>
    </filter>
  </defs>

  <!-- Header control at the red-box position -->
  <rect x="1480" y="94" width="36" height="30" rx="4" fill="#1b4b40" stroke="#19a889" stroke-width="1"/>
  <g fill="none" stroke="#dbe8e3" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1483.5" y="97.7" width="8.4" height="4.6" rx="0.8"/>
    <path d="M1484.5 99.9l1.6 1.4 3.2-2.7"/>
    <path d="M1495 100h16"/>
    <rect x="1483.5" y="103.5" width="8.4" height="4.6" rx="0.8"/>
    <path d="M1484.5 105.7l1.6 1.4 3.2-2.7"/>
    <path d="M1495 105.8h16"/>
    <rect x="1483.5" y="109.3" width="8.4" height="4.6" rx="0.8"/>
    <path d="M1495 111.6h16"/>
    <rect x="1483.5" y="115.1" width="8.4" height="4.6" rx="0.8"/>
    <path d="M1484.5 117.3l1.6 1.4 3.2-2.7"/>
    <path d="M1495 117.4h16"/>
  </g>

  <!-- Visibility manager menu; right-aligned under its trigger -->
  <g filter="url(#shadow)">
    <rect x="1188" y="126" width="328" height="302" rx="9" fill="#1a2527" stroke="#415452" stroke-width="1"/>
  </g>
  <text x="1205" y="151" fill="#dae6e3" font-family="Segoe UI, Arial, sans-serif" font-size="15" font-weight="600">Vues du Studio</text>
  <text x="1499" y="151" text-anchor="end" fill="#a9beb9" font-family="Segoe UI, Arial, sans-serif" font-size="12">2 visibles</text>
  <path d="M1204 164H1500" stroke="#3b4b4c" stroke-width="1"/>

  <!-- Montage vidéo -->
  <rect x="1205" y="177" width="16" height="16" rx="2" fill="#172022" stroke="#96dec1" stroke-width="1.5"/>
  <path d="M1208.2 185l3 3 6-7" fill="none" stroke="#96dec1" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
  <text x="1230" y="190" fill="#dae6e3" font-family="Segoe UI, Arial, sans-serif" font-size="14">Montage vidéo</text>
  <text x="1230" y="211" fill="#a9beb9" font-family="Segoe UI, Arial, sans-serif" font-size="12">Automatique · contenu présent</text>
  <path d="M1204 222H1500" stroke="#2e3b3d" stroke-width="1"/>

  <!-- Frame sélectionnée -->
  <rect x="1205" y="232" width="16" height="16" rx="2" fill="#172022" stroke="#829893" stroke-width="1.2"/>
  <text x="1230" y="245" fill="#dae6e3" font-family="Segoe UI, Arial, sans-serif" font-size="14">Frame sélectionnée</text>
  <text x="1230" y="266" fill="#a9beb9" font-family="Segoe UI, Arial, sans-serif" font-size="12">Masquée automatiquement · aucune frame</text>
  <path d="M1204 277H1500" stroke="#2e3b3d" stroke-width="1"/>

  <!-- Lecteur vidéo -->
  <rect x="1205" y="287" width="16" height="16" rx="2" fill="#172022" stroke="#829893" stroke-width="1.2"/>
  <text x="1230" y="300" fill="#dae6e3" font-family="Segoe UI, Arial, sans-serif" font-size="14">Lecteur vidéo</text>
  <text x="1230" y="321" fill="#a9beb9" font-family="Segoe UI, Arial, sans-serif" font-size="12">Masqué automatiquement · aucun rendu</text>
  <path d="M1204 332H1500" stroke="#2e3b3d" stroke-width="1"/>

  <!-- Timeline -->
  <rect x="1205" y="342" width="16" height="16" rx="2" fill="#172022" stroke="#96dec1" stroke-width="1.5"/>
  <path d="M1208.2 350l3 3 6-7" fill="none" stroke="#96dec1" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
  <text x="1230" y="355" fill="#dae6e3" font-family="Segoe UI, Arial, sans-serif" font-size="14">Timeline</text>
  <text x="1230" y="376" fill="#a9beb9" font-family="Segoe UI, Arial, sans-serif" font-size="12">Automatique · contenu présent</text>
  <path d="M1204 387H1500" stroke="#3b4b4c" stroke-width="1"/>
  <text x="1205" y="411" fill="#44c7a5" font-family="Segoe UI, Arial, sans-serif" font-size="12.5">Rétablir les règles automatiques</text>
</svg>`);

await sharp(source)
  .composite([{ input: overlay, left: 0, top: 0 }])
  .png()
  .toFile(destination);

process.stdout.write(`${destination}\n`);
