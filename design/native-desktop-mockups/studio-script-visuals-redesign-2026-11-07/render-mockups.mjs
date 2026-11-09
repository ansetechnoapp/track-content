import sharp from "sharp";
import { fileURLToPath } from "node:url";
import path from "node:path";
import fs from "node:fs/promises";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const outDir = path.join(__dirname, "mockup");
await fs.mkdir(outDir, { recursive: true });

const W = 1920;
const H = 1028;

// Common Definitions & Top Bars (Windows Titlebar + Workspace Tabs + Unified Studio Context Bar)
function commonDefs() {
  return `
  <defs>
    <linearGradient id="panelGrad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#1E1E24"/>
      <stop offset="100%" stop-color="#1B1B1F"/>
    </linearGradient>
    <linearGradient id="headerGrad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#25252C"/>
      <stop offset="100%" stop-color="#202026"/>
    </linearGradient>
    <linearGradient id="accentBtn" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#00D2DF"/>
      <stop offset="100%" stop-color="#00A8B5"/>
    </linearGradient>
    <linearGradient id="cardActive" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#193338"/>
      <stop offset="100%" stop-color="#1E242B"/>
    </linearGradient>
    <linearGradient id="skyThumb" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#1F3A52"/>
      <stop offset="55%" stop-color="#D9824B"/>
      <stop offset="100%" stop-color="#2B213A"/>
    </linearGradient>
    <linearGradient id="deskThumb" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#1B2A32"/>
      <stop offset="100%" stop-color="#0F5257"/>
    </linearGradient>
  </defs>
  `;
}

function topChrome(statusText = "Enregistré · rév. 2", statusColor = "#4EBA7E", canSave = false, hasDocument = true) {
  return `
  <!-- Fond général APP_BG -->
  <rect x="0" y="0" width="${W}" height="${H}" fill="#131316" />

  <!-- 1. Barre de titre Windows native (y: 0..34) -->
  <rect x="0" y="0" width="${W}" height="34" fill="#18181C" />
  <line x1="0" y1="34" x2="${W}" y2="34" stroke="#282830" stroke-width="1" />
  <!-- Icône panneau projets + menus -->
  <rect x="10" y="7" width="22" height="20" rx="4" fill="#232329" stroke="#34343E" />
  <rect x="14" y="11" width="5" height="12" rx="1" fill="#00C1CD" />
  <rect x="21" y="11" width="7" height="12" rx="1" fill="#8C9099" />
  <text x="46" y="22" fill="#D5D9D9" font-family="Segoe UI, sans-serif" font-size="12">Fichier</text>
  <text x="98" y="22" fill="#D5D9D9" font-family="Segoe UI, sans-serif" font-size="12">Modifier</text>
  <text x="160" y="22" fill="#D5D9D9" font-family="Segoe UI, sans-serif" font-size="12">Affichage</text>
  <text x="228" y="22" fill="#D5D9D9" font-family="Segoe UI, sans-serif" font-size="12">Aide</text>
  <!-- Contrôles fenêtre droite -->
  <text x="1748" y="22" fill="#9A9EA6" font-family="Segoe UI, sans-serif" font-size="13">+</text>
  <text x="1805" y="22" fill="#9A9EA6" font-family="Segoe UI, sans-serif" font-size="12">—</text>
  <text x="1848" y="22" fill="#9A9EA6" font-family="Segoe UI, sans-serif" font-size="12">▢</text>
  <text x="1890" y="22" fill="#9A9EA6" font-family="Segoe UI, sans-serif" font-size="12">✕</text>

  <!-- 2. Barre unifiée du Studio (y: 34..86) — Fini le double bandeau et l'alerte de scroll ! -->
  <rect x="0" y="34" width="${W}" height="52" fill="#1B1B1F" />
  <line x1="0" y1="86" x2="${W}" y2="86" stroke="#2C2C34" stroke-width="1" />

  <!-- Titre du projet actif -->
  <circle cx="22" cy="60" r="4.5" fill="#00C1CD" />
  <text x="36" y="65" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="15" font-weight="700">60 secondes pour commencer</text>

  <!-- Onglets de vues du Studio (centrés/alignés proprement) -->
  <g transform="translate(310, 44)">
    <rect x="0" y="0" width="760" height="32" rx="6" fill="#141418" stroke="#282830" />
    <text x="64" y="21" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Montage vidéo</text>
    <text x="195" y="21" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Frame sélectionnée</text>
    <text x="320" y="21" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Lecteur vidéo</text>
    <text x="425" y="21" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Timeline</text>
    <text x="535" y="21" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Texte &amp; audio</text>
    <!-- Onglet actif : Visuels du script -->
    <rect x="602" y="3" width="154" height="26" rx="5" fill="#24242C" />
    <line x1="622" y1="28" x2="736" y2="28" stroke="#00C1CD" stroke-width="2" stroke-linecap="round" />
    <text x="679" y="20" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600" text-anchor="middle">Visuels du script</text>
  </g>

  <!-- Actions du document Visuels du script directement intégrées dans la barre supérieure -->
  <g transform="translate(1105, 46)">
    <!-- Badge Source / Voix repère -->
    <rect x="0" y="2" width="235" height="24" rx="5" fill="#222228" stroke="#34343E" />
    <circle cx="13" cy="14" r="3.5" fill="${hasDocument ? "#00C1CD" : "#686872"}" />
    <text x="24" y="18" fill="${hasDocument ? "#D0D4D8" : "#888892"}" font-family="Segoe UI, sans-serif" font-size="11.5">${hasDocument ? "Source : Montage principal · Voix 1" : "Source : Aucun script initialisé"}</text>

    <!-- Statut de sauvegarde -->
    <circle cx="256" cy="14" r="3.5" fill="${statusColor}" />
    <text x="266" y="18" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11.5">${statusText}</text>

    <!-- Bouton Recharger -->
    <rect x="385" y="1" width="84" height="26" rx="5" fill="#24242A" stroke="#363640" />
    <text x="427" y="18" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Recharger</text>

    <!-- Bouton Enregistrer -->
    <rect x="477" y="1" width="90" height="26" rx="5" fill="${canSave ? "#00C1CD" : "#202026"}" stroke="${canSave ? "#00C1CD" : "#303038"}" />
    <text x="522" y="18" fill="${canSave ? "#06282B" : "#686872"}" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">Enregistrer</text>

    <!-- Bouton Exporter la timeline (global Studio) -->
    <rect x="650" y="1" width="145" height="26" rx="5" fill="#24242A" stroke="#363640" />
    <text x="722" y="18" fill="#D5D9D9" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Exporter la timeline</text>
  </g>
  `;
}

// Shared bottom Independent Timeline component (for Style 1 & Style 2)
function bottomIndependentTimeline(yTop, height) {
  const trackAreaY = yTop + 36;
  const rowH = Math.floor((height - 46) / 4);
  const trackLeft = 175;
  const trackWidth = W - 24 - trackLeft;

  return `
  <!-- PANNEAU BAS : TIMELINE DÉDIÉE (Toujours visible, ancrée en bas comme dans Montage vidéo & Texte & audio) -->
  <rect x="12" y="${yTop}" width="${W - 24}" height="${height}" rx="8" fill="#1B1B1F" stroke="#2C2C34" />
  <rect x="12" y="${yTop}" width="${W - 24}" height="34" rx="8" fill="url(#headerGrad)" />
  <line x1="12" y1="${yTop + 34}" x2="${W - 12}" y2="${yTop + 34}" stroke="#2C2C34" />

  <!-- Titre & Rassurance non-technique -->
  <text x="26" y="${yTop + 22}" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700" letter-spacing="0.5">TIMELINE DÉDIÉE (BAC À SABLE)</text>
  <rect x="242" y="${yTop + 8}" width="320" height="18" rx="4" fill="#16292D" stroke="#21464D" />
  <text x="252" y="${yTop + 21}" fill="#8AD8E0" font-family="Segoe UI, sans-serif" font-size="10.5">✓ Indépendante : aucun impact sur le montage avant transfert</text>

  <!-- Contrôles de timeline à droite -->
  <text x="1360" y="${yTop + 21}" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11">Curseur : 00:02.40</text>
  <text x="1500" y="${yTop + 21}" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11">Zoom</text>
  <rect x="1540" y="${yTop + 14}" width="110" height="6" rx="3" fill="#141418" stroke="#303038" />
  <rect x="1540" y="${yTop + 14}" width="52" height="6" rx="3" fill="#00C1CD" />
  <circle cx="1592" cy="${yTop + 17}" r="6" fill="#E4E8E8" stroke="#00C1CD" stroke-width="2" />
  <rect x="1670" y="${yTop + 6}" width="110" height="22" rx="4" fill="#24242A" stroke="#34343E" />
  <text x="1725" y="${yTop + 21}" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="10.5" text-anchor="middle">1 non minuté (▾)</text>

  <!-- Règle temporelle -->
  <rect x="${trackLeft}" y="${yTop + 35}" width="${trackWidth}" height="20" fill="#151519" />
  ${[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map((sec) => {
    const x = trackLeft + sec * 135;
    return `
      <line x1="${x}" y1="${yTop + 48}" x2="${x}" y2="${yTop + height - 6}" stroke="#25252D" stroke-width="1" />
      <text x="${x + 4}" y="${yTop + 49}" fill="#888892" font-family="Consolas, monospace" font-size="10">00:${String(sec).padStart(2, "0")}</text>
    `;
  }).join("")}

  <!-- 4 Pistes : Passages, Voix repère, Visuels, À explorer -->
  <!-- Piste 1 : Passages -->
  <rect x="14" y="${trackAreaY + 20}" width="${W - 28}" height="${rowH - 2}" fill="#18181C" />
  <text x="28" y="${trackAreaY + 20 + rowH / 2 + 4}" fill="#C8CCCC" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600">1 · Passages</text>
  <!-- Segments Passages -->
  <rect x="${trackLeft + 2}" y="${trackAreaY + 23}" width="470" height="${rowH - 8}" rx="4" fill="#1A3328" stroke="#4FBF8F" stroke-width="1.5" />
  <text x="${trackLeft + 12}" y="${trackAreaY + 23 + rowH / 2}" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600">P1 · Au lever du jour, la lumière traverse la vieille ville (0.0–3.5s)</text>

  <rect x="${trackLeft + 478}" y="${trackAreaY + 23}" width="535" height="${rowH - 8}" rx="4" fill="#1D2A32" stroke="#3C6E78" stroke-width="1" />
  <text x="${trackLeft + 488}" y="${trackAreaY + 23 + rowH / 2}" fill="#C8D0D4" font-family="Segoe UI, sans-serif" font-size="11">P2 · Chaque seconde compte quand on lance son projet (3.5–7.5s)</text>

  <rect x="${trackLeft + 1020}" y="${trackAreaY + 23}" width="580" height="${rowH - 8}" rx="4" fill="#1D2A32" stroke="#3C6E78" stroke-width="1" />
  <text x="${trackLeft + 1030}" y="${trackAreaY + 23 + rowH / 2}" fill="#C8D0D4" font-family="Segoe UI, sans-serif" font-size="11">P3 · Voici comment structurer vos 60 premières secondes (7.5–11.8s)</text>

  <!-- Piste 2 : Voix repère -->
  <rect x="14" y="${trackAreaY + 20 + rowH}" width="${W - 28}" height="${rowH - 2}" fill="#16161A" />
  <text x="28" y="${trackAreaY + 20 + rowH + rowH / 2 + 4}" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11.5">2 · Voix repère</text>
  <rect x="${trackLeft + 2}" y="${trackAreaY + 23 + rowH}" width="1600" height="${rowH - 8}" rx="4" fill="#303628" stroke="#7A8B62" />
  <text x="${trackLeft + 12}" y="${trackAreaY + 23 + rowH + rowH / 2}" fill="#DCE4D0" font-family="Segoe UI, sans-serif" font-size="10.5">VOIX OFF · prise_finale_60s.wav (0.00s – 11.85s · à jour)</text>

  <!-- Piste 3 : Visuels (Placements retenus) -->
  <rect x="14" y="${trackAreaY + 20 + rowH * 2}" width="${W - 28}" height="${rowH - 2}" fill="#18181C" />
  <text x="28" y="${trackAreaY + 20 + rowH * 2 + rowH / 2 + 4}" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600">3 · Visuels</text>
  <!-- Clip Visuel 1 (Sélectionné) -->
  <rect x="${trackLeft + 2}" y="${trackAreaY + 23 + rowH * 2}" width="470" height="${rowH - 8}" rx="4" fill="#182E33" stroke="#00C1CD" stroke-width="2" />
  <text x="${trackLeft + 12}" y="${trackAreaY + 23 + rowH * 2 + rowH / 2}" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600">VIDÉO · Rue ancienne au lever du jour.mp4 · Prêt à transférer</text>
  <!-- Clip Visuel 2 -->
  <rect x="${trackLeft + 478}" y="${trackAreaY + 23 + rowH * 2}" width="535" height="${rowH - 8}" rx="4" fill="#2B1E38" stroke="#9B84D6" stroke-width="1" />
  <text x="${trackLeft + 488}" y="${trackAreaY + 23 + rowH * 2 + rowH / 2}" fill="#E2D8F8" font-family="Segoe UI, sans-serif" font-size="11">IMAGE · Chrono_bureau_travail.jpg · Transféré (Piste 2)</text>

  <!-- Piste 4 : À explorer (Idées & Références) -->
  <rect x="14" y="${trackAreaY + 20 + rowH * 3}" width="${W - 28}" height="${rowH - 2}" fill="#16161A" />
  <text x="28" y="${trackAreaY + 20 + rowH * 3 + rowH / 2 + 4}" fill="#D0A964" font-family="Segoe UI, sans-serif" font-size="11.5">4 · À explorer</text>
  <rect x="${trackLeft + 1020}" y="${trackAreaY + 23 + rowH * 3}" width="580" height="${rowH - 8}" rx="4" fill="#332B1E" stroke="#D0A964" stroke-dasharray="4 2" />
  <text x="${trackLeft + 1030}" y="${trackAreaY + 23 + rowH * 3 + rowH / 2}" fill="#F2D7A0" font-family="Segoe UI, sans-serif" font-size="11">IDÉE · Schéma animé 3 étapes (chercher dans Sites)</text>

  <!-- Tête de lecture blanche -->
  <line x1="${trackLeft + 324}" y1="${yTop + 35}" x2="${trackLeft + 324}" y2="${yTop + height - 4}" stroke="#FFFFFF" stroke-width="1.5" />
  <polygon points="${trackLeft + 319},${yTop + 35} ${trackLeft + 329},${yTop + 35} ${trackLeft + 324},${yTop + 43}" fill="#00C1CD" />
  `;
}

// ============================================================================
// MOCKUP 0 : ÉTAT VIDE ACCUEILLANT (Remplace l'écran noir incompréhensible)
// ============================================================================
const svgEmptyState = `
<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">
  ${commonDefs()}
  ${topChrome("Aucun document", "#96969E", false, false)}

  <!-- Conteneur central accueillant (Hero Empty State) -->
  <rect x="310" y="130" width="1300" height="580" rx="12" fill="#1B1B1F" stroke="#2C2C34" />

  <!-- Bandeau d'explication clair et humain -->
  <rect x="310" y="130" width="1300" height="105" rx="12" fill="url(#headerGrad)" />
  <line x1="310" y1="235" x2="1610" y2="235" stroke="#2C2C34" />
  <circle cx="358" cy="182" r="22" fill="#162D31" stroke="#00C1CD" stroke-width="1.5" />
  <text x="358" y="189" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="20" font-weight="700" text-anchor="middle">✦</text>
  <text x="396" y="172" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="18" font-weight="700">Atelier d'illustration du script (B-roll &amp; Visuels)</text>
  <text x="396" y="198" fill="#A2A6AE" font-family="Segoe UI, sans-serif" font-size="13">Découpez votre texte en passages, associez-leur des vidéos ou images (Pexels, Pixabay, fichiers locaux),</text>
  <text x="396" y="218" fill="#A2A6AE" font-family="Segoe UI, sans-serif" font-size="13">puis transférez les plans validés vers votre montage vidéo sans jamais dérégler votre timeline principale.</text>

  <!-- Parcours en 3 étapes visuelles -->
  <g transform="translate(350, 255)">
    <rect x="0" y="0" width="380" height="44" rx="6" fill="#16161A" stroke="#282830" />
    <circle cx="24" cy="22" r="11" fill="#00C1CD" />
    <text x="24" y="26" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="11" font-weight="700" text-anchor="middle">1</text>
    <text x="44" y="26" fill="#D8DCDC" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">Importer ou coller le script</text>

    <text x="398" y="27" fill="#686872" font-family="Segoe UI, sans-serif" font-size="16">→</text>

    <rect x="420" y="0" width="380" height="44" rx="6" fill="#16161A" stroke="#282830" />
    <circle cx="444" cy="22" r="11" fill="#28383C" stroke="#00C1CD" />
    <text x="444" y="26" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="11" font-weight="700" text-anchor="middle">2</text>
    <text x="464" y="26" fill="#D8DCDC" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">Associer des images / vidéos par phrase</text>

    <text x="818" y="27" fill="#686872" font-family="Segoe UI, sans-serif" font-size="16">→</text>

    <rect x="840" y="0" width="380" height="44" rx="6" fill="#16161A" stroke="#282830" />
    <circle cx="864" cy="22" r="11" fill="#28383C" stroke="#00C1CD" />
    <text x="864" y="26" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="11" font-weight="700" text-anchor="middle">3</text>
    <text x="884" y="26" fill="#D8DCDC" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">Transférer les visuels choisis vers le montage</text>
  </g>

  <!-- 2 Grandes Cartes de Démarrage côte à côte -->
  <!-- Carte Gauche : Créer un script libre -->
  <g transform="translate(350, 325)">
    <rect x="0" y="0" width="585" height="345" rx="10" fill="#212127" stroke="#00C1CD" stroke-width="1.5" />
    <rect x="24" y="24" width="120" height="24" rx="4" fill="#143338" />
    <text x="84" y="40" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11" font-weight="700" text-anchor="middle">DÉMARRAGE RAPIDE</text>

    <text x="24" y="80" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="17" font-weight="700">Créer un script de travail</text>
    <text x="24" y="108" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="12.5">Idéal pour commencer tout de suite : collez ou écrivez votre texte</text>
    <text x="24" y="128" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="12.5">directement ici, même si vous n'avez pas encore commencé le montage.</text>

    <rect x="24" y="155" width="537" height="96" rx="6" fill="#17171C" stroke="#2E2E38" />
    <text x="40" y="182" fill="#8A8E96" font-family="Segoe UI, sans-serif" font-size="12">✓ Éditeur de texte libre modifiable à tout moment</text>
    <text x="40" y="206" fill="#8A8E96" font-family="Segoe UI, sans-serif" font-size="12">✓ Découpage rapide en passages (mots-clés et intentions visuelles)</text>
    <text x="40" y="230" fill="#8A8E96" font-family="Segoe UI, sans-serif" font-size="12">✓ Recherche directe vers Pexels / Pixabay (Sites) et fichiers locaux</text>

    <!-- Bouton CTA Principal -->
    <rect x="24" y="278" width="260" height="42" rx="6" fill="url(#accentBtn)" />
    <text x="154" y="304" fill="#052528" font-family="Segoe UI, sans-serif" font-size="13.5" font-weight="700" text-anchor="middle">+ Créer un script de travail</text>
  </g>

  <!-- Carte Droite : Importer depuis un montage existant -->
  <g transform="translate(985, 325)">
    <rect x="0" y="0" width="585" height="345" rx="10" fill="#212127" stroke="#34343E" stroke-width="1" />
    <rect x="24" y="24" width="170" height="24" rx="4" fill="#2A2A32" />
    <text x="109" y="40" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600" text-anchor="middle">DEPUIS UN MONTAGE EXISTANT</text>

    <text x="24" y="80" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="17" font-weight="700">Importer une copie figée d'un script existant</text>
    <text x="24" y="108" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="12.5">Récupère le script et la voix off repère d'une composition créée</text>
    <text x="24" y="128" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="12.5">dans Montage vidéo / Texte &amp; audio pour caler vos visuels sur la voix.</text>

    <!-- État : Aucun montage disponible (ou sélecteur si disponible) -->
    <rect x="24" y="155" width="537" height="96" rx="6" fill="#17171C" stroke="#3A3224" />
    <text x="40" y="185" fill="#D0A964" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">⚠ Aucun montage n'est encore disponible dans ce projet</text>
    <text x="40" y="210" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12">Crée un montage dans l'onglet Montage vidéo, puis reviens importer</text>
    <text x="40" y="230" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12">son script et sa voix off repère si nécessaire.</text>

    <rect x="24" y="278" width="290" height="42" rx="6" fill="#282830" stroke="#3A3A44" />
    <text x="169" y="304" fill="#787882" font-family="Segoe UI, sans-serif" font-size="13" font-weight="600" text-anchor="middle">Importer une copie figée du script</text>
  </g>

  <!-- Bas d'écran : Aperçu discret de la Timeline dédiée vide -->
  <rect x="12" y="740" width="${W - 24}" height="270" rx="8" fill="#18181C" stroke="#282830" />
  <rect x="12" y="740" width="${W - 24}" height="34" rx="8" fill="#202026" />
  <text x="28" y="762" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">TIMELINE DÉDIÉE</text>
  <text x="160" y="762" fill="#6E7078" font-family="Segoe UI, sans-serif" font-size="11.5">Elle ne partage aucun clip avec Montage vidéo, Timeline ou Frames de conception.</text>
  ${["1 · Passages", "2 · Voix repère", "3 · Visuels", "4 · À explorer"].map((label, idx) => `
    <rect x="24" y="${786 + idx * 52}" width="${W - 48}" height="44" rx="4" fill="#151519" stroke="#222228" />
    <text x="40" y="${813 + idx * 52}" fill="#787882" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">${label}</text>
    <text x="200" y="${813 + idx * 52}" fill="#585862" font-family="Segoe UI, sans-serif" font-size="12">— aucun repère tant que le document est vide</text>
  `).join("")}
</svg>
`;

// ============================================================================
// MOCKUP 1 : STYLE 1 — ÉTABLI STUDIO NLE (3 Colonnes + Timeline en bas)
// ============================================================================
const svgStyle1 = `
<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">
  ${commonDefs()}
  ${topChrome("Enregistré · rév. 2", "#4EBA7E", false)}

  <!-- ================================================================== -->
  <!-- COLONNE GAUCHE : SCRIPT & PASSAGES (x: 12..472, w: 460, h: 664)    -->
  <!-- ================================================================== -->
  <rect x="12" y="96" width="460" height="664" rx="8" fill="#1B1B1F" stroke="#2C2C34" />
  <rect x="12" y="96" width="460" height="38" rx="8" fill="url(#headerGrad)" />
  <line x1="12" y1="134" x2="472" y2="134" stroke="#2C2C34" />
  <text x="26" y="120" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">1 · SCRIPT &amp; PASSAGES</text>
  <line x1="26" y1="133" x2="162" y2="133" stroke="#00C1CD" stroke-width="2" />
  <rect x="332" y="104" width="128" height="22" rx="4" fill="#25252D" stroke="#363640" />
  <text x="396" y="119" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">Copie modifiable</text>

  <!-- Zone de texte du script (compacte et lisible) -->
  <rect x="24" y="144" width="436" height="118" rx="6" fill="#141418" stroke="#00C1CD" stroke-width="1" />
  <text x="36" y="168" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12.5">Au lever du jour, la lumière traverse la vieille ville.</text>
  <text x="36" y="192" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12.5">Chaque seconde compte quand on lance son projet.</text>
  <text x="36" y="216" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12.5">Voici comment structurer vos 60 premières secondes.</text>
  <text x="36" y="248" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11">26 mots repérés · sélectionne des mots pour créer un passage</text>

  <!-- Barre rapide de découpage de mots (Pills cliquables) -->
  <rect x="24" y="270" width="436" height="72" rx="6" fill="#17171C" stroke="#282830" />
  <g transform="translate(32, 278)">
    ${[
      ["1 Au", true], ["2 lever", true], ["3 du", true], ["4 jour,", true],
      ["5 la", true], ["6 lumière", true], ["7 traverse", true], ["8 la", false], ["9 vieille", false], ["10 ville.", false]
    ].map(([w, active], i) => {
      const x = (i % 5) * 84;
      const y = Math.floor(i / 5) * 28;
      return `
        <rect x="${x}" y="${y}" width="78" height="22" rx="4" fill="${active ? "#15363B" : "#222228"}" stroke="${active ? "#00C1CD" : "#32323A"}" />
        <text x="${x + 39}" y="${y + 15}" fill="${active ? "#00E5FF" : "#B0B4BC"}" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">${w}</text>
      `;
    }).join("")}
  </g>

  <!-- En-tête Liste des Passages -->
  <text x="26" y="366" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700">Passages du script (3)</text>
  <rect x="330" y="348" width="130" height="26" rx="5" fill="url(#accentBtn)" />
  <text x="395" y="365" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="700" text-anchor="middle">+ Créer ce passage</text>

  <!-- Carte Passage 1 (Sélectionnée) -->
  <g transform="translate(24, 382)">
    <rect x="0" y="0" width="436" height="114" rx="7" fill="url(#cardActive)" stroke="#00C1CD" stroke-width="1.5" />
    <rect x="12" y="10" width="92" height="20" rx="4" fill="#1A3A32" />
    <text x="58" y="24" fill="#5CE0A8" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="700" text-anchor="middle">● 1 visuel prêt</text>
    <text x="114" y="24" fill="#00E5FF" font-family="Consolas, monospace" font-size="11.5" font-weight="700">00:00.0 – 00:03.5 s</text>
    <text x="345" y="24" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="10.5">timing importé</text>
    <text x="12" y="50" fill="#FFFFFF" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700">« Au lever du jour, la lumière traverse la vieille ville. »</text>
    <text x="12" y="74" fill="#B8C4C8" font-family="Segoe UI, sans-serif" font-size="11.5">Sens : Ouverture calme et lumineuse · Intention : Plan large urbain</text>
    <text x="12" y="98" fill="#8AD8E0" font-family="Segoe UI, sans-serif" font-size="11">Mots-clés : lever, lumière, vieille ville · 1 candidat associé</text>
  </g>

  <!-- Carte Passage 2 -->
  <g transform="translate(24, 506)">
    <rect x="0" y="0" width="436" height="104" rx="7" fill="#222228" stroke="#32323C" />
    <rect x="12" y="10" width="106" height="20" rx="4" fill="#2B2238" />
    <text x="65" y="24" fill="#C4B0F0" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="600" text-anchor="middle">✓ Déjà transféré</text>
    <text x="128" y="24" fill="#D0D4D8" font-family="Consolas, monospace" font-size="11.5">00:03.5 – 00:07.5 s</text>
    <text x="345" y="24" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="10.5">timing importé</text>
    <text x="12" y="50" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="600">« Chaque seconde compte quand on lance son projet. »</text>
    <text x="12" y="74" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11.5">Intention : Dynamisme, horloge ou travail au bureau</text>
  </g>

  <!-- Carte Passage 3 -->
  <g transform="translate(24, 620)">
    <rect x="0" y="0" width="436" height="104" rx="7" fill="#222228" stroke="#32323C" />
    <rect x="12" y="10" width="96" height="20" rx="4" fill="#352B1D" />
    <text x="60" y="24" fill="#E6B86A" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="600" text-anchor="middle">● À explorer</text>
    <text x="118" y="24" fill="#D0D4D8" font-family="Consolas, monospace" font-size="11.5">00:07.5 – 00:11.8 s</text>
    <text x="12" y="50" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="600">« Voici comment structurer vos 60 premières secondes. »</text>
    <text x="12" y="74" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11.5">1 idée notée · Aucun média local encore sélectionné</text>
  </g>

  <!-- ================================================================== -->
  <!-- COLONNE CENTRALE : RECHERCHE & APERÇU VISUEL (x: 482..1418, w: 936) -->
  <!-- ================================================================== -->
  <rect x="482" y="96" width="936" height="664" rx="8" fill="#1B1B1F" stroke="#2C2C34" />
  <rect x="482" y="96" width="936" height="38" rx="8" fill="url(#headerGrad)" />
  <line x1="482" y1="134" x2="1418" y2="134" stroke="#2C2C34" />
  <text x="498" y="120" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">2 · RECHERCHE &amp; APERÇU DU VISUEL CANDIDAT</text>
  <text x="820" y="120" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11.5">Passage actif : « la lumière traverse la vieille ville »</text>

  <!-- Barre d'action Recherche Sites & Ajout rapide (En haut du panneau central) -->
  <rect x="496" y="146" width="908" height="86" rx="7" fill="#212127" stroke="#32323C" />
  <text x="512" y="168" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600">Requête de recherche (Sites : Pexels / Pixabay)</text>
  <rect x="512" y="176" width="380" height="30" rx="5" fill="#141418" stroke="#383844" />
  <text x="524" y="196" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12">rue ancienne ville lumière aube</text>

  <!-- Les 2 CTA Sites officiels -->
  <rect x="902" y="176" width="235" height="30" rx="5" fill="#263339" stroke="#00C1CD" />
  <text x="1019" y="195" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">↗ Préparer recherche d'images (Sites)</text>

  <rect x="1145" y="176" width="245" height="30" rx="5" fill="#263339" stroke="#00C1CD" />
  <text x="1267" y="195" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">↗ Préparer recherche vidéo (Sites)</text>

  <text x="512" y="222" fill="#888892" font-family="Segoe UI, sans-serif" font-size="10.5">Sites s'ouvre prérempli, sans lancer la recherche. Vérifie la source et les droits avant usage.</text>

  <!-- Grand Canevas d'Aperçu du Média Candidat (Style NLE Cinéma) -->
  <rect x="496" y="242" width="908" height="340" rx="7" fill="#0A0A0D" stroke="#282832" />
  <!-- Vignette simulée 16:9 dans le lecteur -->
  <rect x="650" y="256" width="600" height="280" rx="6" fill="url(#skyThumb)" stroke="#383844" />
  <!-- Décor visuel abstrait de rue au lever du soleil -->
  <circle cx="950" cy="360" r="48" fill="#FFD27D" fill-opacity="0.85" />
  <polygon points="650,536 650,410 780,350 910,450 910,536" fill="#181822" fill-opacity="0.85" />
  <polygon points="990,536 990,430 1120,330 1250,400 1250,536" fill="#14141D" fill-opacity="0.9" />
  <rect x="664" y="268" width="242" height="24" rx="4" fill="#0A0A0D" fill-opacity="0.82" />
  <text x="674" y="284" fill="#00E5FF" font-family="Consolas, monospace" font-size="11" font-weight="700">VIDÉO LOCALE · 1920×1080 · 25 fps</text>

  <!-- Barre d'info sous l'aperçu -->
  <text x="514" y="564" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700">Rue ancienne au lever du jour.mp4</text>
  <text x="760" y="564" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12">Durée source : 11.52 s · Pixabay (Usage déclaré : Autorisé)</text>

  <!-- Grille horizontale des Candidats pour ce passage (Bas du panneau central) -->
  <text x="498" y="606" fill="#C8CCCC" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">Candidats associés à ce passage (2)</text>
  <rect x="1080" y="588" width="155" height="26" rx="5" fill="#25252D" stroke="#383844" />
  <text x="1157" y="605" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">+ Ajouter fichier local</text>
  <rect x="1243" y="588" width="160" height="26" rx="5" fill="#25252D" stroke="#383844" />
  <text x="1323" y="605" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">+ Ajouter idée / réf.</text>

  <!-- Carte Candidat 1 (Sélectionnée) -->
  <g transform="translate(496, 620)">
    <rect x="0" y="0" width="445" height="124" rx="7" fill="url(#cardActive)" stroke="#00C1CD" stroke-width="1.5" />
    <rect x="12" y="12" width="120" height="76" rx="5" fill="url(#skyThumb)" stroke="#00C1CD" />
    <rect x="18" y="66" width="44" height="16" rx="3" fill="#0A0A0D" fill-opacity="0.8" />
    <text x="40" y="78" fill="#FFFFFF" font-family="Consolas, monospace" font-size="10" text-anchor="middle">11.5s</text>
    <text x="144" y="30" fill="#FFFFFF" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700">Rue ancienne au lever du jour</text>
    <text x="144" y="50" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5">Vidéo locale (MP4) · Placée à 0.00–3.50 s</text>
    <text x="144" y="70" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="11">Correspondance : Lumière dorée rasante sur pavés</text>
    <rect x="144" y="84" width="130" height="24" rx="4" fill="#1A3A32" />
    <text x="209" y="100" fill="#5CE0A8" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600" text-anchor="middle">✓ Droits confirmés</text>
  </g>

  <!-- Carte Candidat 2 (Alternative) -->
  <g transform="translate(955, 620)">
    <rect x="0" y="0" width="449" height="124" rx="7" fill="#222228" stroke="#32323C" />
    <rect x="12" y="12" width="120" height="76" rx="5" fill="#282832" stroke="#3A3A46" />
    <text x="72" y="55" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">Référence</text>
    <text x="144" y="30" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="13" font-weight="600">Idée B · Plan drone toits de Paris</text>
    <text x="144" y="50" fill="#D0A964" font-family="Segoe UI, sans-serif" font-size="11.5">Référence · Non téléchargé</text>
    <text x="144" y="70" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11">Alternative si le plan rue est trop serré</text>
    <rect x="144" y="84" width="160" height="24" rx="4" fill="#2C2C36" />
    <text x="224" y="100" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">Associer un fichier local…</text>
  </g>

  <!-- ================================================================== -->
  <!-- COLONNE DROITE : INSPECTEUR & TRANSFERT (x: 1428..1908, w: 480)    -->
  <!-- ================================================================== -->
  <rect x="1428" y="96" width="480" height="664" rx="8" fill="#1B1B1F" stroke="#2C2C34" />
  <rect x="1428" y="96" width="480" height="38" rx="8" fill="url(#headerGrad)" />
  <line x1="1428" y1="134" x2="1908" y2="134" stroke="#2C2C34" />
  <text x="1444" y="120" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">3 · INSPECTEUR &amp; TRANSFERT</text>

  <!-- Section A : Calage dans la Timeline dédiée & Transfert vers le Montage (Priorité #1) -->
  <g transform="translate(1442, 146)">
    <rect x="0" y="0" width="452" height="295" rx="7" fill="#212127" stroke="#32323C" />
    <rect x="0" y="0" width="452" height="32" rx="7" fill="#26262E" />
    <text x="14" y="21" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="700">SYNCHRONISER &amp; TRANSFÉRER VERS LE MONTAGE</text>

    <!-- Bornes temporelles alignées proprement en 2 colonnes -->
    <text x="14" y="56" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="12">Plage sur la timeline</text>
    <rect x="210" y="38" width="105" height="26" rx="4" fill="#141418" stroke="#363640" />
    <text x="262" y="55" fill="#E4E8E8" font-family="Consolas, monospace" font-size="12" text-anchor="middle">0.00 s</text>
    <text x="323" y="55" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12">à</text>
    <rect x="336" y="38" width="102" height="26" rx="4" fill="#141418" stroke="#363640" />
    <text x="387" y="55" fill="#E4E8E8" font-family="Consolas, monospace" font-size="12" text-anchor="middle">3.50 s</text>

    <text x="14" y="92" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="12">Entrée dans la vidéo source</text>
    <rect x="210" y="74" width="228" height="26" rx="4" fill="#141418" stroke="#363640" />
    <text x="324" y="91" fill="#E4E8E8" font-family="Consolas, monospace" font-size="12" text-anchor="middle">0.50 s (durée : 3.50 s)</text>

    <line x1="14" y1="114" x2="438" y2="114" stroke="#2E2E38" />

    <!-- Destination du transfert -->
    <text x="14" y="138" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="12">Montage cible</text>
    <rect x="170" y="120" width="268" height="26" rx="4" fill="#18181E" stroke="#363640" />
    <text x="182" y="137" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5">Montage principal · rév. 4 ▾</text>

    <text x="14" y="172" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="12">Piste de destination</text>
    <rect x="170" y="154" width="268" height="26" rx="4" fill="#18181E" stroke="#363640" />
    <text x="182" y="171" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5">Piste 2 · B-roll (déverrouillée) ▾</text>

    <!-- Vérification de non-collision -->
    <rect x="14" y="192" width="424" height="28" rx="4" fill="#152C26" stroke="#285A48" />
    <text x="26" y="210" fill="#6BE0B0" font-family="Segoe UI, sans-serif" font-size="11">✓ Aucun chevauchement vidéo sur Piste 2 (son source coupé)</text>

    <!-- Gros Bouton CTA Transfert -->
    <rect x="14" y="232" width="424" height="44" rx="6" fill="url(#accentBtn)" />
    <text x="226" y="259" fill="#052528" font-family="Segoe UI, sans-serif" font-size="13.5" font-weight="700" text-anchor="middle">↗ Transférer ce visuel dans le montage</text>
  </g>

  <!-- Section B : Propriétés éditoriales du passage & du candidat -->
  <g transform="translate(1442, 454)">
    <rect x="0" y="0" width="452" height="190" rx="7" fill="#212127" stroke="#32323C" />
    <rect x="0" y="0" width="452" height="30" rx="7" fill="#26262E" />
    <text x="14" y="20" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="700">DÉCISION ÉDITORIALE &amp; DROITS D'USAGE</text>

    <text x="14" y="52" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Décision pour ce passage</text>
    <rect x="170" y="36" width="268" height="24" rx="4" fill="#18181E" stroke="#363640" />
    <text x="182" y="52" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5">Illustrer avec ce visuel ▾</text>

    <text x="14" y="86" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Usage déclaré du média</text>
    <rect x="170" y="70" width="268" height="24" rx="4" fill="#18181E" stroke="#4FBF8F" />
    <text x="182" y="86" fill="#5CE0A8" font-family="Segoe UI, sans-serif" font-size="11.5">Média interne ou sous licence ▾</text>

    <text x="14" y="120" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Intention visuelle</text>
    <rect x="14" y="128" width="424" height="48" rx="4" fill="#141418" stroke="#303038" />
    <text x="24" y="148" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11.5">Plan large lumineux pour capter l'attention dès la 1re seconde</text>
    <text x="24" y="166" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11">Fournisseur : Pixabay · Créateur : Coverr-Free-Footage</text>
  </g>

  <!-- Section C : Accordéon replié pour les détails techniques (Fini le bruit visuel !) -->
  <g transform="translate(1442, 656)">
    <rect x="0" y="0" width="452" height="42" rx="7" fill="#1E1E24" stroke="#2C2C34" />
    <text x="16" y="26" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600">▸ Détails techniques, empreinte SHA-256 et historique des reçus (1)</text>
  </g>

  <!-- TIMELINE DÉDIÉE EN BAS (y: 770..1016, h: 246) -->
  ${bottomIndependentTimeline(770, 246)}
</svg>
`;

// ============================================================================
// MOCKUP 2 : STYLE 2 — STORYBOARD CÔTÉ À CÔTE (Script à gauche ↔ Visuel en face)
// ============================================================================
const svgStyle2 = `
<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" xmlns="http://www.w3.org/2000/svg">
  ${commonDefs()}
  ${topChrome("Enregistré · rév. 2", "#4EBA7E", false)}

  <!-- ================================================================== -->
  <!-- TABLEAU STORYBOARD CENTRAL (x: 12..1450, w: 1438, h: 664)          -->
  <!-- ================================================================== -->
  <rect x="12" y="96" width="1438" height="664" rx="8" fill="#1B1B1F" stroke="#2C2C34" />
  <rect x="12" y="96" width="1438" height="38" rx="8" fill="url(#headerGrad)" />
  <line x1="12" y1="134" x2="1450" y2="134" stroke="#2C2C34" />

  <!-- En-têtes des 2 grandes colonnes alignées -->
  <text x="28" y="120" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">PASSAGES DU SCRIPT (TEXTE &amp; VOIX)</text>
  <text x="640" y="120" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">VISUEL EN FACE (B-ROLL, IDÉE &amp; TRANSFERT DIRECT)</text>
  <rect x="1260" y="103" width="174" height="24" rx="5" fill="#25252D" stroke="#383844" />
  <text x="1347" y="119" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">✎ Modifier le script complet</text>

  <!-- Ligne verticale de séparation Storyboard -->
  <line x1="620" y1="134" x2="620" y2="760" stroke="#282830" stroke-width="1" />

  <!-- ================================================================== -->
  <!-- LIGNE STORYBOARD 1 (Active / Sélectionnée — y: 148..338)           -->
  <!-- ================================================================== -->
  <g transform="translate(24, 148)">
    <!-- Fond unifiant la paire Passage 1 <-> Visuel 1 -->
    <rect x="0" y="0" width="1414" height="186" rx="8" fill="url(#cardActive)" stroke="#00C1CD" stroke-width="1.5" />
    <line x1="596" y1="0" x2="596" y2="186" stroke="#00C1CD" stroke-opacity="0.4" />

    <!-- Côté Gauche : Passage 1 -->
    <rect x="16" y="14" width="32" height="22" rx="4" fill="#00C1CD" />
    <text x="32" y="29" fill="#052528" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="700" text-anchor="middle">#1</text>
    <text x="58" y="29" fill="#00E5FF" font-family="Consolas, monospace" font-size="12" font-weight="700">00:00.0 – 00:03.5 s (3.5s)</text>
    <rect x="240" y="14" width="96" height="20" rx="4" fill="#1E2E34" />
    <text x="288" y="28" fill="#8AD8E0" font-family="Segoe UI, sans-serif" font-size="10.5" text-anchor="middle">timing importé</text>

    <text x="16" y="64" fill="#FFFFFF" font-family="Segoe UI, sans-serif" font-size="15" font-weight="700">« Au lever du jour, la lumière traverse</text>
    <text x="16" y="86" fill="#FFFFFF" font-family="Segoe UI, sans-serif" font-size="15" font-weight="700">la vieille ville. »</text>

    <text x="16" y="118" fill="#B8C4C8" font-family="Segoe UI, sans-serif" font-size="12">Intention : Plan large lumineux pour capter l'attention dès l'ouverture</text>
    <!-- Mots-clés taggés -->
    <rect x="16" y="136" width="76" height="22" rx="4" fill="#16282C" stroke="#2B525A" />
    <text x="54" y="151" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">lever du jour</text>
    <rect x="100" y="136" width="64" height="22" rx="4" fill="#16282C" stroke="#2B525A" />
    <text x="132" y="151" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">lumière</text>
    <rect x="172" y="136" width="80" height="22" rx="4" fill="#16282C" stroke="#2B525A" />
    <text x="212" y="151" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">vieille ville</text>

    <!-- Côté Droit : Visuel associé en face -->
    <g transform="translate(614, 14)">
      <!-- Vignette 16:9 -->
      <rect x="0" y="0" width="248" height="140" rx="6" fill="url(#skyThumb)" stroke="#00C1CD" />
      <circle cx="124" cy="58" r="24" fill="#FFD27D" fill-opacity="0.85" />
      <polygon points="0,140 0,85 75,55 145,105 145,140" fill="#181822" fill-opacity="0.85" />
      <polygon points="130,140 130,90 200,45 248,80 248,140" fill="#14141D" fill-opacity="0.9" />
      <rect x="8" y="8" width="90" height="18" rx="3" fill="#0A0A0D" fill-opacity="0.75" />
      <text x="53" y="21" fill="#00E5FF" font-family="Consolas, monospace" font-size="10" text-anchor="middle">MP4 · 1080p</text>

      <!-- Infos du média & actions rapides -->
      <text x="268" y="22" fill="#FFFFFF" font-family="Segoe UI, sans-serif" font-size="14" font-weight="700">Rue ancienne au lever du jour.mp4</text>
      <rect x="268" y="34" width="136" height="20" rx="4" fill="#1A3A32" />
      <text x="336" y="48" fill="#5CE0A8" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600" text-anchor="middle">✓ Droits confirmés</text>
      <text x="416" y="48" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="11.5">Pixabay · Coupe : 0.50s → 4.00s</text>

      <text x="268" y="78" fill="#C8D0D4" font-family="Segoe UI, sans-serif" font-size="12">Destination : Montage principal → Piste 2 (aucune collision)</text>

      <!-- Boutons d'action directe sur la ligne -->
      <rect x="268" y="98" width="230" height="38" rx="6" fill="url(#accentBtn)" />
      <text x="383" y="122" fill="#052528" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="700" text-anchor="middle">↗ Transférer vers Piste 2</text>

      <rect x="508" y="98" width="130" height="38" rx="6" fill="#25252E" stroke="#383844" />
      <text x="573" y="122" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Changer média…</text>

      <rect x="646" y="98" width="128" height="38" rx="6" fill="#25252E" stroke="#383844" />
      <text x="710" y="122" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">+ Alternative (1)</text>
    </g>
  </g>

  <!-- ================================================================== -->
  <!-- LIGNE STORYBOARD 2 (Déjà transférée — y: 348..534)                 -->
  <!-- ================================================================== -->
  <g transform="translate(24, 348)">
    <rect x="0" y="0" width="1414" height="180" rx="8" fill="#212127" stroke="#32323C" />
    <line x1="596" y1="0" x2="596" y2="180" stroke="#2E2E38" />

    <!-- Côté Gauche : Passage 2 -->
    <rect x="16" y="14" width="32" height="22" rx="4" fill="#2C2C36" />
    <text x="32" y="29" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="700" text-anchor="middle">#2</text>
    <text x="58" y="29" fill="#D0D4D8" font-family="Consolas, monospace" font-size="12" font-weight="600">00:03.5 – 00:07.5 s (4.0s)</text>

    <text x="16" y="64" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="14.5" font-weight="600">« Chaque seconde compte quand on lance</text>
    <text x="16" y="86" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="14.5" font-weight="600">son projet. »</text>
    <text x="16" y="118" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12">Intention : Montrer l'action immédiate au bureau, démarrage chrono</text>

    <!-- Côté Droit : Visuel 2 -->
    <g transform="translate(614, 14)">
      <rect x="0" y="0" width="248" height="140" rx="6" fill="url(#deskThumb)" stroke="#4A4A58" />
      <rect x="8" y="8" width="90" height="18" rx="3" fill="#0A0A0D" fill-opacity="0.75" />
      <text x="53" y="21" fill="#C4B0F0" font-family="Consolas, monospace" font-size="10" text-anchor="middle">JPG · 4K</text>

      <text x="268" y="22" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="14" font-weight="700">Chrono_bureau_travail.jpg</text>
      <rect x="268" y="34" width="175" height="20" rx="4" fill="#2B2238" />
      <text x="355" y="48" fill="#D4C4F8" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600" text-anchor="middle">✓ Transféré sur Piste 2 (3.5–7.5s)</text>

      <text x="268" y="78" fill="#96969E" font-family="Segoe UI, sans-serif" font-size="12">Reçu confirmé · révision cible 4 · Aucun conflit</text>

      <rect x="268" y="98" width="185" height="36" rx="6" fill="#25252E" stroke="#383844" />
      <text x="360" y="120" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Voir dans Montage vidéo</text>

      <rect x="462" y="98" width="160" height="36" rx="6" fill="#25252E" stroke="#383844" />
      <text x="542" y="120" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Remplacer le média…</text>
    </g>
  </g>

  <!-- ================================================================== -->
  <!-- LIGNE STORYBOARD 3 (À illustrer : barre de recherche en face)      -->
  <!-- ================================================================== -->
  <g transform="translate(24, 542)">
    <rect x="0" y="0" width="1414" height="196" rx="8" fill="#1E1E24" stroke="#383226" />
    <line x1="596" y1="0" x2="596" y2="196" stroke="#2E2E38" />

    <!-- Côté Gauche : Passage 3 -->
    <rect x="16" y="14" width="32" height="22" rx="4" fill="#352B1D" />
    <text x="32" y="29" fill="#E6B86A" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="700" text-anchor="middle">#3</text>
    <text x="58" y="29" fill="#E6B86A" font-family="Consolas, monospace" font-size="12" font-weight="600">00:07.5 – 00:11.8 s (4.3s)</text>

    <text x="16" y="64" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="14.5" font-weight="600">« Voici comment structurer vos 60 premières</text>
    <text x="16" y="86" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="14.5" font-weight="600">secondes. »</text>
    <text x="16" y="118" fill="#D0A964" font-family="Segoe UI, sans-serif" font-size="12">● Idée notée : Schéma animé 3 étapes · En attente d'un visuel</text>

    <!-- Côté Droit : Zone directe de recherche / dépôt de visuel pour ce passage -->
    <g transform="translate(614, 14)">
      <rect x="0" y="0" width="776" height="168" rx="6" fill="#17171C" stroke="#343440" stroke-dasharray="5 3" />
      <text x="20" y="28" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700">Trouver ou associer un visuel pour ce passage :</text>

      <!-- Champ requête pré-rempli avec le passage -->
      <rect x="20" y="42" width="440" height="32" rx="5" fill="#121216" stroke="#383844" />
      <text x="32" y="63" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="12">chronomètre 60 secondes structure plan</text>

      <rect x="470" y="42" width="142" height="32" rx="5" fill="#263339" stroke="#00C1CD" />
      <text x="541" y="63" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">↗ Images (Sites)</text>

      <rect x="620" y="42" width="138" height="32" rx="5" fill="#263339" stroke="#00C1CD" />
      <text x="689" y="63" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">↗ Vidéos (Sites)</text>

      <!-- Boutons rapides fichier local / idée / garder plan -->
      <rect x="20" y="92" width="195" height="34" rx="5" fill="#24242C" stroke="#383844" />
      <text x="117" y="114" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">+ Choisir un fichier local…</text>

      <rect x="225" y="92" width="185" height="34" rx="5" fill="#24242C" stroke="#383844" />
      <text x="317" y="114" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">+ Ajouter une idée / réf.</text>

      <rect x="420" y="92" width="190" height="34" rx="5" fill="#24242C" stroke="#383844" />
      <text x="515" y="114" fill="#A6AAB2" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">— Aucun visuel nécessaire</text>

      <text x="20" y="150" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11">Sites s'ouvre prérempli sans lancer la recherche automatique. Vérifie la source et les droits.</text>
    </g>
  </g>

  <!-- ================================================================== -->
  <!-- TIROIR DROIT CONTEXTUEL : APERÇU & DÉTAILS DU PASSAGE #1 (x: 1460) -->
  <!-- ================================================================== -->
  <rect x="1460" y="96" width="448" height="664" rx="8" fill="#1B1B1F" stroke="#2C2C34" />
  <rect x="1460" y="96" width="448" height="38" rx="8" fill="url(#headerGrad)" />
  <line x1="1460" y1="134" x2="1908" y2="134" stroke="#2C2C34" />
  <text x="1476" y="120" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">APERÇU &amp; RÉGLAGES (#1)</text>

  <!-- Lecteur d'aperçu compact dans le tiroir droit -->
  <rect x="1474" y="146" width="420" height="220" rx="6" fill="#0A0A0D" stroke="#282832" />
  <rect x="1504" y="156" width="360" height="176" rx="4" fill="url(#skyThumb)" />
  <circle cx="1684" cy="224" r="28" fill="#FFD27D" fill-opacity="0.85" />
  <text x="1684" y="352" fill="#96969E" font-family="Consolas, monospace" font-size="11" text-anchor="middle">Rue ancienne au lever du jour.mp4 · 00:00.5 – 00:04.0</text>

  <!-- Réglages rapides de calage et droits -->
  <g transform="translate(1474, 380)">
    <rect x="0" y="0" width="420" height="300" rx="7" fill="#212127" stroke="#32323C" />
    <text x="16" y="28" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700">PARAMÈTRES DE TRANSFERT (#1)</text>

    <text x="16" y="60" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Plage temporelle</text>
    <rect x="165" y="42" width="238" height="26" rx="4" fill="#141418" stroke="#363640" />
    <text x="284" y="59" fill="#E4E8E8" font-family="Consolas, monospace" font-size="11.5" text-anchor="middle">0.00 s → 3.50 s (Entrée : 0.50 s)</text>

    <text x="16" y="96" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Montage &amp; Piste</text>
    <rect x="165" y="78" width="238" height="26" rx="4" fill="#141418" stroke="#363640" />
    <text x="284" y="95" fill="#E4E8E8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Montage principal · Piste 2 ▾</text>

    <text x="16" y="132" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Droits d'usage</text>
    <rect x="165" y="114" width="238" height="26" rx="4" fill="#141418" stroke="#4FBF8F" />
    <text x="284" y="131" fill="#5CE0A8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Média interne ou sous licence ▾</text>

    <text x="16" y="168" fill="#B8BCC4" font-family="Segoe UI, sans-serif" font-size="11.5">Fournisseur / Crédits</text>
    <rect x="165" y="150" width="238" height="26" rx="4" fill="#141418" stroke="#363640" />
    <text x="284" y="167" fill="#D0D4D8" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">Pixabay · Coverr-Free-Footage</text>

    <rect x="16" y="194" width="388" height="42" rx="6" fill="url(#accentBtn)" />
    <text x="210" y="220" fill="#052528" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700" text-anchor="middle">↗ Transférer ce visuel dans le montage</text>

    <text x="16" y="268" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11">▸ Voir empreinte SHA-256, fichier local et reçus</text>
  </g>

  <!-- TIMELINE DÉDIÉE EN BAS (y: 770..1016, h: 246) -->
  ${bottomIndependentTimeline(770, 246)}
</svg>
`;

await sharp(Buffer.from(svgEmptyState)).png().toFile(path.join(outDir, "00-etat-vide-accueillant-1920x1028.png"));
await sharp(Buffer.from(svgStyle1)).png().toFile(path.join(outDir, "01-style1-etabli-nle-3colonnes-1920x1028.png"));
await sharp(Buffer.from(svgStyle2)).png().toFile(path.join(outDir, "02-style2-storyboard-cote-a-cote-1920x1028.png"));

console.log("Rendered 3 mockups successfully.");
