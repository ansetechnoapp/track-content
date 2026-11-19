import sharp from "sharp";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

function escapeXml(unsafe) {
  return unsafe.replace(/[<>&'"]/g, (c) => {
    switch (c) {
      case "<": return "&lt;";
      case ">": return "&gt;";
      case "&": return "&amp;";
      case "\'": return "&apos;";
      case "\"": return "&quot;";
    }
  });
}

function generateSvg() {
  const width = 1920;
  const height = 1080;
  
  // Dimensions
  const titlebarH = 38;
  const railW = 50;
  const sidebarW = 270;
  const workspaceX = railW + sidebarW; // 320
  const workspaceW = width - workspaceX; // 1600
  const topPanelH = 500;
  const timelineY = titlebarH + topPanelH; // 538
  const timelineH = height - timelineY; // 542

  return `
<svg width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" xmlns="http://www.w3.org/2000/svg" font-family="'Segoe UI', -apple-system, BlinkMacSystemFont, Roboto, sans-serif">
  <defs>
    <linearGradient id="bgGradient" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#141416" />
      <stop offset="100%" stop-color="#101012" />
    </linearGradient>
    <filter id="subtleShadow" x="-5%" y="-5%" width="110%" height="115%">
      <feDropShadow dx="0" dy="2" stdDeviation="3" flood-color="#000000" flood-opacity="0.4"/>
    </filter>
  </defs>

  <!-- Global Window Background -->
  <rect width="${width}" height="${height}" fill="#141416" />

  <!-- ========================================================================= -->
  <!-- 1. BARRE DE TITRE NATIVE (Titlebar)                                       -->
  <!-- ========================================================================= -->
  <rect x="0" y="0" width="${width}" height="${titlebarH}" fill="#1E1E22" />
  <line x1="0" y1="${titlebarH}" x2="${width}" y2="${titlebarH}" stroke="#2A2A30" stroke-width="1" />

  <!-- Logo App & Menus (Gauche) -->
  <g transform="translate(12, 9)">
    <!-- App Logo Icon -->
    <rect x="0" y="0" width="20" height="20" rx="4" fill="#00C1CD" />
    <text x="4" y="14" fill="#0D1117" font-size="11" font-weight="900">TC</text>
    
    <!-- Menus standards -->
    <text x="32" y="15" fill="#E2E2E8" font-size="12" font-weight="500">Fichier</text>
    <text x="82" y="15" fill="#C2C2C8" font-size="12" font-weight="500">Modifier</text>
    <text x="142" y="15" fill="#C2C2C8" font-size="12" font-weight="500">Affichage</text>
    <text x="210" y="15" fill="#C2C2C8" font-size="12" font-weight="500">Aide</text>
  </g>

  <!-- DEMANDE IMAGE 5 : Projet actif au centre de la barre de titre -->
  <g transform="translate(${Math.round(width / 2 - 240)}, 5)">
    <!-- Pill container -->
    <rect x="0" y="0" width="480" height="28" rx="6" fill="#28282E" stroke="#36363E" stroke-width="1" />
    <!-- Project Icon & Title -->
    <path d="M14 9h5l2 2h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H14a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1z" fill="none" stroke="#00C1CD" stroke-width="1.4"/>
    <text x="36" y="18" fill="#F0F0F5" font-size="12" font-weight="600">L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile</text>
    <!-- Dropdown Chevron -->
    <path d="M455 12l4 4 4-4" fill="none" stroke="#90909A" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
  </g>

  <!-- DEMANDE IMAGE 6 : Actions Export & Layout à droite de la barre de titre -->
  <g transform="translate(${width - 430}, 6)">
    <!-- Sync / Saved status -->
    <circle cx="12" cy="13" r="3.5" fill="#00C1CD" />
    <text x="22" y="17" fill="#90909A" font-size="11" font-weight="500">Enregistré</text>

    <!-- Layout Toggle button [≡] -->
    <g transform="translate(90, 0)">
      <rect x="0" y="0" width="30" height="26" rx="4" fill="#28282E" stroke="#383840" stroke-width="1" />
      <path d="M7 8h16M7 13h16M7 18h16" stroke="#C8C8D0" stroke-width="1.5" stroke-linecap="round" />
    </g>

    <!-- Bouton principal EXPORTER LA TIMELINE (Cyan) -->
    <g transform="translate(130, 0)">
      <rect x="0" y="0" width="165" height="26" rx="4" fill="#00C1CD" />
      <path d="M12 16V8m0 0l-3 3m3-3l3 3M6 19h12" stroke="#0D1117" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="32" y="17" fill="#0D1117" font-size="11.5" font-weight="700">Exporter la timeline</text>
    </g>

    <!-- Séparateur vertical -->
    <line x1="310" y1="4" x2="310" y2="22" stroke="#36363E" stroke-width="1" />

    <!-- Contrôles de fenêtre Windows standard (Minimiser, Maximiser, Fermer) -->
    <g transform="translate(325, 0)">
      <rect x="0" y="2" width="28" height="22" rx="3" fill="transparent" />
      <path d="M8 13h12" stroke="#A0A0A8" stroke-width="1.4" />
      
      <rect x="34" y="2" width="28" height="22" rx="3" fill="transparent" />
      <rect x="42" y="7" width="12" height="12" rx="1.5" fill="none" stroke="#A0A0A8" stroke-width="1.4" />

      <rect x="68" y="2" width="30" height="22" rx="3" fill="transparent" />
      <path d="M76 8l14 14M90 8l-14 14" stroke="#A0A0A8" stroke-width="1.4" />
    </g>
  </g>


  <!-- ========================================================================= -->
  <!-- 2. RAIL D'ACTIVITÉ (Activity Rail - Inspiré Codex, tout à gauche)           -->
  <!-- ========================================================================= -->
  <rect x="0" y="${titlebarH}" width="${railW}" height="${height - titlebarH}" fill="#141416" />
  <line x1="${railW}" y1="${titlebarH}" x2="${railW}" y2="${height}" stroke="#222226" stroke-width="1" />

  <!-- Icônes hautes du rail -->
  <g transform="translate(0, ${titlebarH + 12})">
    <!-- Home (Actif, capsule avec point bleu) -->
    <g transform="translate(7, 0)">
      <rect x="0" y="0" width="36" height="36" rx="8" fill="#24242A" />
      <!-- Petite barre d'activation bleue sur le bord gauche -->
      <rect x="-7" y="10" width="3" height="16" rx="1.5" fill="#00C1CD" />
      <path d="M18 10l-8 7v10h5v-6h6v6h5V17l-8-7z" fill="#FFFFFF" />
      <!-- Point bleu notification/activité -->
      <circle cx="28" cy="8" r="3" fill="#00C1CD" />
    </g>

    <!-- Médias / Galerie -->
    <g transform="translate(7, 46)">
      <rect x="0" y="0" width="36" height="36" rx="8" fill="transparent" />
      <path d="M10 11h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V13a2 2 0 0 1 2-2zm2 12l4-5 3 4 3-3 4 5H12z" fill="none" stroke="#8E8E98" stroke-width="1.5"/>
      <circle cx="15" cy="16" r="1.5" fill="#8E8E98" />
    </g>

    <!-- Historique / Horloge -->
    <g transform="translate(7, 92)">
      <circle cx="18" cy="18" r="9" fill="none" stroke="#8E8E98" stroke-width="1.6" />
      <path d="M18 13v5l3 2" fill="none" stroke="#8E8E98" stroke-width="1.6" stroke-linecap="round" />
    </g>

    <!-- Bibliothèque / Livres -->
    <g transform="translate(7, 138)">
      <path d="M11 11h3v14h-3zm5 0h3v14h-3zm5 0h3v14h-3z" fill="none" stroke="#8E8E98" stroke-width="1.6"/>
    </g>

    <!-- Cible / Analyse -->
    <g transform="translate(7, 184)">
      <circle cx="18" cy="18" r="8" fill="none" stroke="#8E8E98" stroke-width="1.5" />
      <circle cx="18" cy="18" r="3" fill="#8E8E98" />
    </g>

    <!-- Options (...) -->
    <g transform="translate(7, 230)">
      <circle cx="12" cy="18" r="1.8" fill="#8E8E98" />
      <circle cx="18" cy="18" r="1.8" fill="#8E8E98" />
      <circle cx="24" cy="18" r="1.8" fill="#8E8E98" />
    </g>

    <!-- Séparateur -->
    <line x1="12" y1="280" x2="38" y2="280" stroke="#25252A" stroke-width="1" />

    <!-- Git Branch -->
    <g transform="translate(7, 294)">
      <path d="M14 13a2 2 0 1 0 0-4 2 2 0 0 0 0 4zm8 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4zm-8 4a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM14 13v10m0-6a5 5 0 0 1 5-5h3" fill="none" stroke="#8E8E98" stroke-width="1.5"/>
    </g>
  </g>

  <!-- Icônes basses du rail -->
  <g transform="translate(0, ${height - 120})">
    <!-- Téléchargement / Rendu (badge bleu) -->
    <g transform="translate(13, 0)">
      <circle cx="12" cy="12" r="12" fill="#0066CC" />
      <path d="M12 7v7m0 0l-3-3m3 3l3-3M8 17h8" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
    </g>
    <!-- Alerte / Diagnostic -->
    <g transform="translate(13, 36)">
      <circle cx="12" cy="12" r="12" fill="#222228" />
      <text x="10" y="16" fill="#8E8E98" font-size="12" font-weight="700">!</text>
    </g>
    <!-- Avatar Utilisateur KO -->
    <g transform="translate(13, 72)">
      <circle cx="12" cy="12" r="12" fill="#E05638" />
      <text x="5" y="15" fill="#FFFFFF" font-size="9.5" font-weight="700">KO</text>
    </g>
  </g>


  <!-- ========================================================================= -->
  <!-- 3. PANNEAU LATÉRAL GAUCHE (Refonte style Codex + Vues Studio Image 4)      -->
  <!-- ========================================================================= -->
  <rect x="${railW}" y="${titlebarH}" width="${sidebarW}" height="${height - titlebarH}" fill="#18181C" />
  <line x1="${workspaceX}" y1="${titlebarH}" x2="${workspaceX}" y2="${height}" stroke="#26262B" stroke-width="1" />

  <!-- En-tête Codex : Titre espace ⌵, Cloche 🔔, Loupe 🔍 -->
  <g transform="translate(${railW + 16}, ${titlebarH + 16})">
    <text x="0" y="15" fill="#F0F0F5" font-size="15" font-weight="700">Track Content</text>
    <path d="M102 10l3.5 4 3.5-4" fill="none" stroke="#90909A" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>

    <!-- Cloche notification avec point bleu -->
    <g transform="translate(180, 0)">
      <path d="M7 4a5 5 0 0 0-5 5v3l-2 3h14l-2-3V9a5 5 0 0 0-5-5zm-2 15a2 2 0 0 0 4 0" fill="none" stroke="#9E9EA8" stroke-width="1.4"/>
      <circle cx="13" cy="2" r="2.5" fill="#00C1CD" />
    </g>

    <!-- Loupe recherche -->
    <g transform="translate(212, 0)">
      <circle cx="7" cy="7" r="5" fill="none" stroke="#9E9EA8" stroke-width="1.5"/>
      <line x1="11" y1="11" x2="15" y2="15" stroke="#9E9EA8" stroke-width="1.5" stroke-linecap="round"/>
    </g>
  </g>

  <!-- Bouton d'action proéminent [+ Nouveau projet] (Comme [+ New chat] de Codex) -->
  <g transform="translate(${railW + 14}, ${titlebarH + 50})">
    <rect x="0" y="0" width="${sidebarW - 28}" height="32" rx="6" fill="#222228" stroke="#32323A" stroke-width="1" />
    <path d="M14 16h8m-4-4v8" stroke="#00C1CD" stroke-width="1.8" stroke-linecap="round"/>
    <text x="32" y="20" fill="#E6E6ED" font-size="12" font-weight="600">Nouveau projet / montage</text>
  </g>

  <!-- ========================================================================= -->
  <!-- DEMANDE IMAGE 4 : VUES DU STUDIO INTÉGRÉES DANS LA SIDEBAR                -->
  <!-- ========================================================================= -->
  <g transform="translate(${railW + 16}, ${titlebarH + 98})">
    <!-- Header section VUES DU MONTAGE -->
    <text x="0" y="12" fill="#7E7E8A" font-size="11" font-weight="700" letter-spacing="0.5">VUES DU STUDIO</text>
    <path d="M96 7l3 3 3-3" fill="none" stroke="#7E7E8A" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>

    <!-- Liste des vues (déplacées du bandeau supérieur jaune) -->
    <!-- Vue 1: Montage vidéo (ACTIVE, capsule en surbrillance avec accent cyan) -->
    <g transform="translate(0, 22)">
      <rect x="-4" y="0" width="${sidebarW - 24}" height="28" rx="6" fill="#282830" stroke="#383844" stroke-width="1" />
      <rect x="-4" y="5" width="3" height="18" rx="1.5" fill="#00C1CD" />
      <text x="10" y="18" font-size="12">🎬</text>
      <text x="32" y="18" fill="#FFFFFF" font-size="12.5" font-weight="600">Montage vidéo</text>
      <circle cx="225" cy="14" r="3" fill="#00C1CD" />
    </g>

    <!-- Vue 2: Timeline -->
    <g transform="translate(0, 54)">
      <text x="10" y="18" font-size="12">⏱</text>
      <text x="32" y="18" fill="#B0B0BA" font-size="12" font-weight="500">Timeline multipiste</text>
    </g>

    <!-- Vue 3: Texte -->
    <g transform="translate(0, 84)">
      <text x="10" y="18" font-size="12">📝</text>
      <text x="32" y="18" fill="#B0B0BA" font-size="12" font-weight="500">Texte &amp; Script</text>
    </g>

    <!-- Vue 4: Audio -->
    <g transform="translate(0, 114)">
      <text x="10" y="18" font-size="12">🎙</text>
      <text x="32" y="18" fill="#B0B0BA" font-size="12" font-weight="500">Audio &amp; Voix TTS</text>
    </g>

    <!-- Vue 5: Visuels -->
    <g transform="translate(0, 144)">
      <text x="10" y="18" font-size="12">🖼</text>
      <text x="32" y="18" fill="#B0B0BA" font-size="12" font-weight="500">Visuels du script</text>
    </g>

    <!-- Vue 6: Frame sélectionnée -->
    <g transform="translate(0, 174)">
      <text x="10" y="18" font-size="12">🎯</text>
      <text x="32" y="18" fill="#B0B0BA" font-size="12" font-weight="500">Frame sélectionnée</text>
    </g>

    <!-- Vue 7: Lecteur vidéo -->
    <g transform="translate(0, 204)">
      <text x="10" y="18" font-size="12">▶</text>
      <text x="32" y="18" fill="#B0B0BA" font-size="12" font-weight="500">Lecteur vidéo seul</text>
    </g>
  </g>

  <!-- Ligne séparatrice fine -->
  <line x1="${railW + 16}" y1="${titlebarH + 342}" x2="${workspaceX - 16}" y2="${titlebarH + 342}" stroke="#24242A" stroke-width="1" />

  <!-- ========================================================================= -->
  <!-- SECTIONS DE PROJETS CODEX (Épinglés, Projets, Récents)                    -->
  <!-- ========================================================================= -->
  <g transform="translate(${railW + 16}, ${titlebarH + 355})">
    <!-- Section 1 : Épinglés > -->
    <g transform="translate(0, 0)">
      <path d="M0 6l4 4-4 4" fill="none" stroke="#7E7E8A" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="14" y="15" fill="#9E9EA8" font-size="12" font-weight="600">Épinglés</text>
    </g>

    <!-- Section 2 : Projets ⌵ (Déplié) -->
    <g transform="translate(0, 28)">
      <path d="M0 6l4 4 4-4" fill="none" stroke="#D0D0D8" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="14" y="15" fill="#F0F0F5" font-size="12.5" font-weight="700">Projets</text>
      <!-- Icônes d'action à droite de la section : Réglages, Plus, point bleu -->
      <g transform="translate(${sidebarW - 80}, 3)">
        <path d="M4 8h8M4 14h8M8 6v4M10 12v4" stroke="#7E7E8A" stroke-width="1.3" stroke-linecap="round"/>
        <path d="M22 10h6m-3-3v6" stroke="#7E7E8A" stroke-width="1.5" stroke-linecap="round"/>
        <circle cx="38" cy="10" r="3" fill="#00C1CD" />
      </g>
    </g>

    <!-- ARBORESCENCE DES PROJETS (Finies les grosses cartes blanches !) -->
    <g transform="translate(0, 60)">
      <!-- Projet Actif (00000016 - Chevaline) avec surbrillance capsule discrète -->
      <g transform="translate(0, 0)">
        <rect x="-4" y="0" width="${sidebarW - 24}" height="28" rx="6" fill="#24242C" stroke="#32323E" stroke-width="1" />
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#00C1CD" stroke-width="1.4"/>
        <text x="24" y="18" fill="#FFFFFF" font-size="11.5" font-weight="600">00000016 Chevaline</text>
        <circle cx="225" cy="14" r="3" fill="#00C1CD" />
      </g>

      <!-- Sous-éléments indentés du projet actif (style Codex) -->
      <g transform="translate(20, 32)">
        <text x="0" y="14" fill="#8E8E98" font-size="11">↳ Montage principal</text>
      </g>
      <g transform="translate(20, 52)">
        <text x="0" y="14" fill="#8E8E98" font-size="11">↳ 25 douilles - Rushs</text>
      </g>

      <!-- Projet 2 : 00000001 -->
      <g transform="translate(0, 80)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000001 0911</text>
      </g>

      <!-- Projet 3 : 00000002 -->
      <g transform="translate(0, 108)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000002 La discipline bat la…</text>
      </g>

      <!-- Projet 4 : 00000003 -->
      <g transform="translate(0, 136)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000003 Maison dans la forêt</text>
      </g>

      <!-- Projet 5 : 00000005 -->
      <g transform="translate(0, 164)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000005 0925</text>
      </g>

      <!-- Projet 6 : 00000007 -->
      <g transform="translate(0, 192)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000007 Le buffet du raton…</text>
      </g>

      <!-- Projet 7 : 00000008 -->
      <g transform="translate(0, 220)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000008 A calm product…</text>
      </g>

      <!-- Projet 8 : 00000010 -->
      <g transform="translate(0, 248)">
        <path d="M6 7h4l1.5 2h6.5a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1z" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
        <text x="24" y="18" fill="#B0B0BA" font-size="11.5">00000010 Le poisson qui…</text>
      </g>
    </g>

    <!-- Section 3 : Récents > -->
    <g transform="translate(0, 348)">
      <path d="M0 6l4 4-4 4" fill="none" stroke="#7E7E8A" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="14" y="15" fill="#9E9EA8" font-size="12" font-weight="600">Récents</text>
      <circle cx="${sidebarW - 48}" cy="12" r="3" fill="#00C1CD" />
    </g>
  </g>


  <!-- ========================================================================= -->
  <!-- 4. ZONE DE TRAVAIL PRINCIPALE (WORKSPACE ÉTENDU EN HAUTEUR)               -->
  <!-- ========================================================================= -->

  <!-- A. Sous-panneau Médias / Ordre narratif (Gauche) -->
  <g transform="translate(${workspaceX}, ${titlebarH})">
    <rect width="360" height="${topPanelH}" fill="#161619" />
    <line x1="360" y1="0" x2="360" y2="${topPanelH}" stroke="#222226" stroke-width="1" />

    <!-- Onglets sous-vues -->
    <g transform="translate(10, 10)">
      <!-- Séquences (actif) -->
      <rect x="0" y="0" width="70" height="24" rx="4" fill="#222228" stroke="#00C1CD" stroke-width="1"/>
      <text x="12" y="16" fill="#00C1CD" font-size="11" font-weight="600">Séquences</text>

      <text x="82" y="16" fill="#8E8E98" font-size="11">Médias</text>
      <text x="135" y="16" fill="#8E8E98" font-size="11">Skills</text>
      <text x="175" y="16" fill="#8E8E98" font-size="11">Effects</text>
      <text x="225" y="16" fill="#8E8E98" font-size="11">Quiz</text>
      <text x="265" y="16" fill="#8E8E98" font-size="11">Bibliothèque</text>
    </g>

    <!-- Titre et description Ordre narratif -->
    <g transform="translate(14, 52)">
      <text x="0" y="14" fill="#00C1CD" font-size="11" font-weight="700">ORDRE NARRATIF</text>
      <text x="0" y="32" fill="#8E8E98" font-size="10.5">Glisse vers la timeline ou réordonne ici; les liens suivent leur plan.</text>
      
      <rect x="0" y="44" width="220" height="28" rx="4" fill="#222226" stroke="#323238" stroke-width="1"/>
      <text x="12" y="62" fill="#A0A0A8" font-size="11">Créer l'ordre depuis le clip sélectionné</text>
      
      <text x="0" y="94" fill="#707078" font-size="10.5">Sélectionne un clip dans la timeline pour commencer.</text>
    </g>
  </g>

  <!-- B. Moniteur de prévisualisation vidéo (Centre) -->
  <g transform="translate(${workspaceX + 360}, ${titlebarH})">
    <rect width="${workspaceW - 360 - 340}" height="${topPanelH}" fill="#141416" />
    <line x1="${workspaceW - 360 - 340}" y1="0" x2="${workspaceW - 360 - 340}" y2="${topPanelH}" stroke="#222226" stroke-width="1" />

    <!-- En-tête du lecteur -->
    <g transform="translate(16, 12)">
      <text x="0" y="15" fill="#E2E2E8" font-size="11.5" font-weight="600">Aperçu du montage</text>
      <text x="125" y="15" fill="#00C1CD" font-size="11.5" font-weight="600">1920 × 1080</text>
      <text x="210" y="15" fill="#8E8E98" font-size="11.5">16:9 ▾</text>
      <text x="260" y="15" fill="#8E8E98" font-size="11.5">Mixte ▾</text>
      
      <g transform="translate(320, 0)">
        <rect x="0" y="0" width="22" height="20" rx="3" fill="#222226" />
        <rect x="4" y="4" width="14" height="12" rx="1.5" fill="none" stroke="#A0A0A8" stroke-width="1.2" />
        
        <rect x="28" y="0" width="22" height="20" rx="3" fill="#222226" />
        <path d="M33 5h5M38 5v5M45 15h-5M40 15v-5" stroke="#A0A0A8" stroke-width="1.2" stroke-linecap="round"/>
      </g>
    </g>

    <!-- Écran noir 16:9 du lecteur (Agrandit grâce au gain de hauteur !) -->
    <rect x="25" y="42" width="850" height="400" rx="4" fill="#000000" stroke="#222226" stroke-width="1" />

    <!-- Barre de commandes du lecteur (Play/Pause, Timecode, Barres audio) -->
    <g transform="translate(25, 452)">
      <!-- Timecode -->
      <text x="0" y="16" fill="#00C1CD" font-size="11.5" font-weight="700">00:00.000</text>
      <text x="62" y="16" fill="#7E7E88" font-size="11.5">/ 15:42.969</text>

      <!-- Contrôles centrés -->
      <g transform="translate(380, 0)">
        <!-- Précédent |< -->
        <path d="M0 6v10m0-5l7-5v10l-7-5z" fill="#B0B0BA" />
        <!-- Play > -->
        <path d="M22 5l12 7-12 7V5z" fill="#00C1CD" />
        <!-- Suivant >| -->
        <path d="M48 6l7 5-7 5V6zm7 0v10" fill="#B0B0BA" stroke="#B0B0BA" stroke-width="1.2" />
        <!-- Stop [] -->
        <rect x="70" y="6" width="10" height="10" fill="#B0B0BA" />
      </g>

      <!-- Indicateur Audio dB -->
      <g transform="translate(560, 4)">
        <rect x="0" y="0" width="150" height="12" rx="2" fill="#1C1C20" stroke="#282830" stroke-width="1"/>
        <rect x="2" y="2" width="75" height="8" rx="1" fill="#00C1CD" opacity="0.8"/>
      </g>
      
      <!-- Plein écran -->
      <g transform="translate(730, 2)">
        <path d="M0 4V0h4M12 0h4v4M16 10v4h-4M4 14H0v-4" fill="none" stroke="#8E8E98" stroke-width="1.3" />
      </g>
    </g>
  </g>

  <!-- C. Panneau Inspecteur (Droite) -->
  <g transform="translate(${width - 340}, ${titlebarH})">
    <rect width="340" height="${topPanelH}" fill="#161619" />
    <g transform="translate(16, 16)">
      <text x="0" y="14" fill="#E2E2E8" font-size="12" font-weight="600">Inspecteur</text>
      <text x="0" y="44" fill="#707078" font-size="11">Sélectionne un élément dans la piste pour régler ses propriétés.</text>
      <text x="0" y="80" fill="#A0A0A8" font-size="11">7 médias utilisés · 114 éléments</text>
      <text x="0" y="100" fill="#707078" font-size="10.5">1920 × 1080 · 60 i/s</text>
    </g>
  </g>


  <!-- ========================================================================= -->
  <!-- 5. TIMELINE MULTIPISTE (Bas, toute la largeur restante)                   -->
  <!-- ========================================================================= -->
  <g transform="translate(${workspaceX}, ${timelineY})">
    <!-- Barre d'outils Timeline -->
    <rect width="${workspaceW}" height="38" fill="#1A1A1E" />
    <line x1="0" y1="0" x2="${workspaceW}" y2="0" stroke="#2B2B32" stroke-width="1" />
    <line x1="0" y1="38" x2="${workspaceW}" y2="38" stroke="#222226" stroke-width="1" />

    <!-- Outils à gauche : +, Pointeur, Couper, Poubelle, B-roll, Aimant, Marqueur -->
    <g transform="translate(12, 8)">
      <rect x="0" y="0" width="22" height="22" rx="3" fill="#24242A"/>
      <path d="M11 6v10m-5-5h10" stroke="#8E8E98" stroke-width="1.5" stroke-linecap="round"/>

      <g transform="translate(30, 0)">
        <rect x="0" y="0" width="22" height="22" rx="3" fill="#00C1CD" opacity="0.2"/>
        <path d="M6 5l10 5-5 2-2 5z" fill="#00C1CD"/>
      </g>

      <g transform="translate(60, 0)">
        <path d="M4 6l6 10m-3-10l6 10" stroke="#8E8E98" stroke-width="1.4"/>
      </g>

      <g transform="translate(85, 0)">
        <rect x="0" y="0" width="55" height="22" rx="3" fill="#24242A" stroke="#32323A" stroke-width="1"/>
        <text x="8" y="15" fill="#00C1CD" font-size="11" font-weight="600">[B-roll]</text>
      </g>

      <!-- Aimant, Alignement, Marqueur -->
      <g transform="translate(150, 4)">
        <path d="M0 0v8a4 4 0 0 0 8 0v-8m-8 3h8" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
      </g>
      <g transform="translate(170, 4)">
        <rect x="0" y="0" width="10" height="10" fill="none" stroke="#8E8E98" stroke-width="1.3"/>
      </g>
    </g>

    <!-- Zone In/Out indication -->
    <text x="210" y="23" fill="#6E6E78" font-size="10.5">Zone In/Out · Marque une plage pour afficher ses actions rapides.</text>

    <!-- Contrôles à droite : Zoom, Vue forme d'onde, A/B -->
    <g transform="translate(${workspaceW - 320}, 8)">
      <!-- Loupe et Slider zoom -->
      <circle cx="10" cy="11" r="5" fill="none" stroke="#8E8E98" stroke-width="1.2"/>
      <line x1="14" y1="15" x2="18" y2="19" stroke="#8E8E98" stroke-width="1.2"/>
      
      <line x1="30" y1="11" x2="120" y2="11" stroke="#363640" stroke-width="3" stroke-linecap="round"/>
      <circle cx="65" cy="11" r="5" fill="#00C1CD"/>

      <!-- A/B Mode -->
      <g transform="translate(145, 0)">
        <rect x="0" y="0" width="34" height="22" rx="3" fill="#24242A" stroke="#32323A" stroke-width="1"/>
        <text x="6" y="15" fill="#8E8E98" font-size="11" font-weight="600">A/B</text>
      </g>

      <!-- Mode plein format timeline -->
      <g transform="translate(190, 0)">
        <rect x="0" y="0" width="22" height="22" rx="3" fill="#24242A"/>
        <path d="M5 11h12m-6-6v12" stroke="#8E8E98" stroke-width="1.3" stroke-linecap="round"/>
      </g>
    </g>

    <!-- Règle de temps / Timecode graduations -->
    <g transform="translate(0, 38)">
      <rect width="${workspaceW}" height="22" fill="#161619" />
      <line x1="0" y1="22" x2="${workspaceW}" y2="22" stroke="#222226" stroke-width="1" />
      
      <g transform="translate(140, 15)">
        <text x="0" y="0" fill="#666670" font-size="9.5">00:00.000</text>
        <line x1="20" y1="3" x2="20" y2="7" stroke="#333338" stroke-width="1"/>
        
        <text x="120" y="0" fill="#666670" font-size="9.5">01:00.000</text>
        <text x="240" y="0" fill="#666670" font-size="9.5">02:00.000</text>
        <text x="360" y="0" fill="#666670" font-size="9.5">03:00.000</text>
        <text x="480" y="0" fill="#666670" font-size="9.5">04:00.000</text>
        <text x="600" y="0" fill="#666670" font-size="9.5">05:00.000</text>
        <text x="720" y="0" fill="#666670" font-size="9.5">06:00.000</text>
        <text x="840" y="0" fill="#666670" font-size="9.5">07:00.000</text>
        <text x="960" y="0" fill="#666670" font-size="9.5">08:00.000</text>
        <text x="1080" y="0" fill="#666670" font-size="9.5">09:00.000</text>
        <text x="1200" y="0" fill="#666670" font-size="9.5">10:00.000</text>
      </g>
    </g>

    <!-- Pistes de la Timeline -->
    <g transform="translate(0, 60)">
      <!-- Colonne En-tête des pistes (Gauche) -->
      <rect width="130" height="${timelineH - 60}" fill="#18181B" />
      <line x1="130" y1="0" x2="130" y2="${timelineH - 60}" stroke="#26262B" stroke-width="1" />

      <!-- Piste 1 : Piste 4 (Vidéo principale) -->
      <g transform="translate(0, 0)">
        <rect width="130" height="34" fill="#1A1A1E" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5" font-weight="600">Piste 4</text>
      </g>

      <!-- Piste 2 : Piste 5 (B-roll) -->
      <g transform="translate(0, 35)">
        <rect width="130" height="34" fill="#18181C" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5">Piste 5</text>
      </g>

      <!-- Piste 3 : Quiz / Template -->
      <g transform="translate(0, 70)">
        <rect width="130" height="34" fill="#1A1A1E" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5">template</text>
      </g>

      <!-- Piste 4 : V_Fond -->
      <g transform="translate(0, 105)">
        <rect width="130" height="34" fill="#18181C" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5">V_Fond</text>
      </g>

      <!-- Piste 5 : V_Indice -->
      <g transform="translate(0, 140)">
        <rect width="130" height="34" fill="#1A1A1E" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5">V_Indice</text>
      </g>

      <!-- Piste 6 : V_Quest -->
      <g transform="translate(0, 175)">
        <rect width="130" height="34" fill="#18181C" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5">V_Quest</text>
      </g>

      <!-- Piste 7 : V_Optio -->
      <g transform="translate(0, 210)">
        <rect width="130" height="34" fill="#1A1A1E" />
        <line x1="0" y1="34" x2="${workspaceW}" y2="34" stroke="#222226" stroke-width="1" />
        <text x="10" y="21" fill="#7E7E88" font-size="10">≡ 👁 🔒 🔊</text>
        <text x="70" y="21" fill="#D0D0D8" font-size="10.5">V_Optio</text>
      </g>

      <!-- Clips sur les pistes -->
      <!-- Clip Piste 4 -->
      <g transform="translate(560, 5)">
        <rect width="120" height="24" rx="3" fill="#1E3A40" stroke="#00C1CD" stroke-width="1.2"/>
        <text x="8" y="16" fill="#00E5FF" font-size="10.5" font-weight="600">Clip intro 0911</text>
      </g>

      <!-- Clips empilés quiz plus loin (vers 06:00.000) -->
      <g transform="translate(760, 0)">
        <!-- Template -->
        <rect y="75" width="40" height="24" rx="2" fill="#2D3748" stroke="#4A5568" stroke-width="1"/>
        <!-- V_Fond -->
        <rect y="110" width="40" height="24" rx="2" fill="#234E52" stroke="#319795" stroke-width="1"/>
        <!-- V_Indice -->
        <rect y="145" width="40" height="24" rx="2" fill="#285E61" stroke="#38B2AC" stroke-width="1"/>
        <!-- V_Quest -->
        <rect y="180" width="40" height="24" rx="2" fill="#2C7A7B" stroke="#4FD1C5" stroke-width="1"/>
        <!-- V_Optio -->
        <rect y="215" width="40" height="24" rx="2" fill="#319795" stroke="#81E6D9" stroke-width="1"/>
      </g>

      <!-- Playhead / Tête de lecture (Ligne verticale cyan) -->
      <line x1="560" y1="-22" x2="560" y2="${timelineH - 60}" stroke="#00C1CD" stroke-width="1.5" />
      <polygon points="554,-22 566,-22 560,-12" fill="#00C1CD" />
    </g>
  </g>
</svg>
`;
}

async function render() {
  const svg = generateSvg();
  const svgPath = path.join(here, "mockup-proposal-1920x1080.svg");
  const pngPath = path.join(here, "mockup-proposal-1920x1080.png");

  await fs.writeFile(svgPath, svg, "utf-8");
  console.log("Wrote SVG:", svgPath);

  await sharp(Buffer.from(svg))
    .png()
    .toFile(pngPath);
  console.log("Rendered PNG:", pngPath);
}

render().catch(console.error);
