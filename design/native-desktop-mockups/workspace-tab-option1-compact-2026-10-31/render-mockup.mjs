import sharp from 'sharp';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = path.dirname(fileURLToPath(import.meta.url));

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="60" viewBox="0 0 1024 60">
  <defs>
    <filter id="subtle-shadow" x="-5%" y="-10%" width="110%" height="130%">
      <feDropShadow dx="0" dy="1" stdDeviation="1" flood-opacity="0.06"/>
    </filter>
  </defs>

  <!-- Fond blanc de la barre d'outils -->
  <rect width="1024" height="60" fill="#ffffff"/>
  <line x1="0" y1="59.5" x2="1024" y2="59.5" stroke="#e2e8f0" stroke-width="1"/>

  <!-- Rangée des onglets (y=16, height=28) -->
  
  <!-- Onglet 1 : Studio de montage (Actif / Option 1 Compact & Léger) -->
  <g transform="translate(14, 16)" filter="url(#subtle-shadow)">
    <!-- Capsule externe nette (aucun cadre intérieur parasite) -->
    <rect x="0" y="0" width="168" height="28" rx="6" fill="#ebf3df" stroke="#799e4b" stroke-width="1"/>
    
    <!-- Icône Play verte -->
    <path d="M12 9 L20 14 L12 19 Z" fill="#4a7324"/>
    
    <!-- Libellé (Pas de retour à la ligne, typo soignée 12.5px) -->
    <text x="26" y="18.5" font-family="'Segoe UI', -apple-system, sans-serif" font-size="12.5" font-weight="600" fill="#1e293b">Studio de montage</text>
    
    <!-- Bouton Fermer micro-pastille ronde -->
    <g transform="translate(144, 6)">
      <circle cx="8" cy="8" r="8" fill="transparent" class="hover:fill-black/5"/>
      <path d="M5 5 L11 11 M11 5 L5 11" stroke="#4a7324" stroke-width="1.3" stroke-linecap="round"/>
    </g>
  </g>

  <!-- Onglet 2 : Accueil agents (Inactif au repos / compact) -->
  <g transform="translate(188, 16)">
    <!-- Fond transparent au repos, micro-bordure douce -->
    <rect x="0" y="0" width="140" height="28" rx="6" fill="transparent"/>
    
    <!-- Icône Home neutre -->
    <g transform="translate(10, 7)" stroke="#64748b" stroke-width="1.3" fill="none">
      <path d="M1.5 6 L7 1.5 L12.5 6 V13 H1.5 Z"/>
      <rect x="5" y="8" width="4" height="5"/>
    </g>
    
    <!-- Libellé mono-ligne -->
    <text x="30" y="18.5" font-family="'Segoe UI', -apple-system, sans-serif" font-size="12.5" font-weight="500" fill="#475569">Accueil agents</text>
    
    <!-- Bouton Fermer discret -->
    <g transform="translate(118, 6)">
      <path d="M5 5 L11 11 M11 5 L5 11" stroke="#94a3b8" stroke-width="1.2" stroke-linecap="round"/>
    </g>
  </g>

  <!-- Onglet 3 : Navigateur (Inactif avec survol suggéré) -->
  <g transform="translate(334, 16)">
    <!-- Fond hover translucide léger pour illustrer l'affordance -->
    <rect x="0" y="0" width="124" height="28" rx="6" fill="#f1f5f9" stroke="#e2e8f0" stroke-width="0.8"/>
    
    <!-- Icône Browser -->
    <g transform="translate(10, 7)" stroke="#475569" stroke-width="1.2" fill="none">
      <rect x="1" y="1" width="12" height="12" rx="1.5"/>
      <path d="M1 5 H13 M5 5 V13"/>
    </g>
    
    <!-- Libellé mono-ligne -->
    <text x="30" y="18.5" font-family="'Segoe UI', -apple-system, sans-serif" font-size="12.5" font-weight="500" fill="#1e293b">Navigateur</text>
    
    <!-- Bouton Fermer -->
    <g transform="translate(102, 6)">
      <circle cx="8" cy="8" r="8" fill="#e2e8f0"/>
      <path d="M5 5 L11 11 M11 5 L5 11" stroke="#475569" stroke-width="1.2" stroke-linecap="round"/>
    </g>
  </g>
</svg>`;

fs.writeFileSync(path.join(dir, 'mockup-option1-compact.svg'), svg, 'utf-8');

await sharp(Buffer.from(svg))
  .png()
  .toFile(path.join(dir, 'mockup-option1-compact.png'));

console.log('Mockup generated successfully.');
