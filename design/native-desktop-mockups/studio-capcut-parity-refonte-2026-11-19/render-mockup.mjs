import sharp from "sharp";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

function escapeXml(unsafe) {
  return String(unsafe).replace(/[<>&'"]/g, (c) => {
    switch (c) {
      case "<": return "&lt;";
      case ">": return "&gt;";
      case "&": return "&amp;";
      case "'": return "&apos;";
      case '"': return "&quot;";
      default: return c;
    }
  });
}

function generateSvg() {
  const width = 1920;
  const height = 1080;

  // Dimensions
  const titlebarH = 38;
  const contentH = height - titlebarH; // 1042
  const topPanelH = 510;
  const timelineY = titlebarH + topPanelH; // 548
  const timelineH = height - timelineY; // 532

  // Upper 3-column split
  const leftW = 440;
  const rightW = 460;
  const centerW = width - leftW - rightW; // 1020
  const centerLeft = leftW;
  const rightLeft = width - rightW;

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
  <rect width="${width}" height="${height}" fill="#121214" />

  <!-- ========================================================================= -->
  <!-- 1. BARRE DE TITRE NATIVE (Titlebar) 38px                                  -->
  <!-- ========================================================================= -->
  <rect x="0" y="0" width="${width}" height="${titlebarH}" fill="#18181C" />
  <line x1="0" y1="${titlebarH}" x2="${width}" y2="${titlebarH}" stroke="#26262B" stroke-width="1" />

  <!-- Logo & Menu à gauche -->
  <g transform="translate(16, 10)">
    <rect width="20" height="20" rx="4" fill="#00C1CD" />
    <polygon points="7,5 15,10 7,15" fill="#141416" />
    <text x="30" y="14" fill="#FFFFFF" font-size="13" font-weight="700" letter-spacing="0.3">Track Content</text>
    <text x="125" y="14" fill="#8E8E98" font-size="12">Fichier</text>
    <text x="175" y="14" fill="#8E8E98" font-size="12">Modifier</text>
    <text x="235" y="14" fill="#8E8E98" font-size="12">Affichage</text>
    <text x="305" y="14" fill="#8E8E98" font-size="12">Aide</text>
  </g>

  <!-- Centre : Capsule Titre de Projet -->
  <g transform="translate(${width / 2 - 160}, 5)">
    <rect width="320" height="28" rx="6" fill="#202026" stroke="#2E2E38" stroke-width="1" />
    <text x="16" y="18" fill="#F0F0F5" font-size="12" font-weight="600">📁 L'énigme de Chevaline : 8 minutes, 25 d...</text>
    <text x="295" y="18" fill="#8E8E98" font-size="10">▾</text>
  </g>

  <!-- Droite : Statut, Export & Contrôles Fenêtre -->
  <g transform="translate(${width - 430}, 6)">
    <!-- Indicateur Enregistré -->
    <circle cx="10" cy="13" r="3.5" fill="#10B981" />
    <text x="20" y="17" fill="#A0A0AB" font-size="12">Enregistré</text>

    <!-- Bouton Layout / Vues -->
    <rect x="100" y="0" width="28" height="26" rx="4" fill="#222228" stroke="#30303A" stroke-width="1" />
    <text x="108" y="17" fill="#C0C0CB" font-size="12">≡</text>

    <!-- Bouton Exporter la timeline (Action Primaire Cyan) -->
    <rect x="138" y="0" width="150" height="26" rx="5" fill="#00C1CD" />
    <text x="156" y="17" fill="#121214" font-size="12" font-weight="700">⇮ Exporter la timeline</text>

    <!-- Contrôles Fenêtre Windows (Min, Max, Fermer) -->
    <text x="310" y="17" fill="#8E8E98" font-size="12">🗕</text>
    <text x="345" y="17" fill="#8E8E98" font-size="12">🗖</text>
    <text x="380" y="17" fill="#8E8E98" font-size="12">✕</text>
  </g>

  <!-- ========================================================================= -->
  <!-- 2. PANNEAU GAUCHE : BIBLIOTHÈQUE & SÉQUENCES (Width: 440px)               -->
  <!-- ========================================================================= -->
  <g transform="translate(0, ${titlebarH})">
    <!-- Fond du panneau gauche -->
    <rect width="${leftW}" height="${topPanelH}" fill="#16161A" />
    <line x1="${leftW}" y1="0" x2="${leftW}" y2="${topPanelH}" stroke="#26262B" stroke-width="1" />

    <!-- Onglets de premier niveau (CapCut Style: Séquences, Médias, Skills, Effects, Quiz, Bibliothèque) -->
    <rect width="${leftW}" height="42" fill="#1A1A20" />
    <line x1="0" y1="42" x2="${leftW}" y2="42" stroke="#26262B" stroke-width="1" />

    <!-- Onglet Séquences (Actif) -->
    <rect x="8" y="6" width="76" height="30" rx="4" fill="#242430" />
    <text x="18" y="25" fill="#00C1CD" font-size="12" font-weight="700">Séquences</text>
    <rect x="12" y="38" width="68" height="2" fill="#00C1CD" />

    <!-- Onglet Médias -->
    <text x="100" y="25" fill="#9A9AA6" font-size="12">Médias</text>
    <!-- Onglet Skills -->
    <text x="160" y="25" fill="#9A9AA6" font-size="12">Skills</text>
    <!-- Onglet Effects -->
    <text x="212" y="25" fill="#9A9AA6" font-size="12">Effects</text>
    <!-- Onglet Quiz -->
    <text x="272" y="25" fill="#9A9AA6" font-size="12">Quiz</text>
    <!-- Onglet Bibliothèque -->
    <text x="325" y="25" fill="#9A9AA6" font-size="12">Bibliothèque</text>

    <!-- Barre de recherche (CapCut Style) -->
    <g transform="translate(12, 54)">
      <rect width="${leftW - 24}" height="32" rx="6" fill="#1F1F26" stroke="#2C2C36" stroke-width="1" />
      <text x="12" y="20" fill="#6A6A78" font-size="13">🔍</text>
      <text x="34" y="20" fill="#7A7A8A" font-size="12">Rechercher une séquence ou un mot-clé du script...</text>
    </g>

    <!-- En-tête de section structurée (Ne rien laisser vide !) -->
    <g transform="translate(16, 102)">
      <text x="0" y="14" fill="#00C1CD" font-size="11" font-weight="700" letter-spacing="0.5">PLAN NARRATIF DU MONTAGE</text>
      <text x="280" y="14" fill="#7A7A8A" font-size="11">6 scènes · 15:42</text>
      <text x="0" y="32" fill="#A0A0B0" font-size="12">Glisse vers la timeline ou réordonne les scènes de l'enquête.</text>
    </g>

    <!-- Liste de cartes de séquences (CapCut Style Card Layout) -->
    <g transform="translate(12, 146)">
      <!-- Scène 1 -->
      <g transform="translate(0, 0)">
        <rect width="${leftW - 24}" height="64" rx="6" fill="#1C1C22" stroke="#282834" stroke-width="1" />
        <rect x="8" y="8" width="80" height="48" rx="4" fill="#282832" />
        <text x="24" y="36" fill="#606070" font-size="18">🏔️</text>
        <text x="98" y="26" fill="#FFFFFF" font-size="13" font-weight="600">Scène 1 : La route forestière</text>
        <text x="98" y="44" fill="#8E8E9C" font-size="11">00:00 - 02:14 · 18 rushs B-roll</text>
        <rect x="${leftW - 80}" y="10" width="46" height="18" rx="3" fill="#242836" />
        <text x="${leftW - 74}" y="23" fill="#00C1CD" font-size="10" font-weight="600">02:14</text>
      </g>

      <!-- Scène 2 (Active / Sélectionnée) -->
      <g transform="translate(0, 72)">
        <rect width="${leftW - 24}" height="64" rx="6" fill="#20242E" stroke="#00C1CD" stroke-width="1.5" />
        <rect x="8" y="8" width="80" height="48" rx="4" fill="#28303C" />
        <text x="24" y="36" fill="#00C1CD" font-size="18">🚗</text>
        <text x="98" y="26" fill="#00E5FF" font-size="13" font-weight="700">Scène 2 : Le véhicule mystère</text>
        <text x="98" y="44" fill="#A0B0C0" font-size="11">02:14 - 05:40 · 32 rushs + Synthèse</text>
        <rect x="${leftW - 80}" y="10" width="46" height="18" rx="3" fill="#00C1CD" />
        <text x="${leftW - 74}" y="23" fill="#121214" font-size="10" font-weight="700">03:26</text>
      </g>

      <!-- Scène 3 -->
      <g transform="translate(0, 144)">
        <rect width="${leftW - 24}" height="64" rx="6" fill="#1C1C22" stroke="#282834" stroke-width="1" />
        <rect x="8" y="8" width="80" height="48" rx="4" fill="#282832" />
        <text x="24" y="36" fill="#606070" font-size="18">🔍</text>
        <text x="98" y="26" fill="#FFFFFF" font-size="13" font-weight="600">Scène 3 : Les indices balistiques</text>
        <text x="98" y="44" fill="#8E8E9C" font-size="11">05:40 - 08:30 · 24 rushs + Quiz</text>
        <rect x="${leftW - 80}" y="10" width="46" height="18" rx="3" fill="#242836" />
        <text x="${leftW - 74}" y="23" fill="#00C1CD" font-size="10" font-weight="600">02:50</text>
      </g>

      <!-- Scène 4 -->
      <g transform="translate(0, 216)">
        <rect width="${leftW - 24}" height="64" rx="6" fill="#1C1C22" stroke="#282834" stroke-width="1" />
        <rect x="8" y="8" width="80" height="48" rx="4" fill="#282832" />
        <text x="24" y="36" fill="#606070" font-size="18">👤</text>
        <text x="98" y="26" fill="#FFFFFF" font-size="13" font-weight="600">Scène 4 : Témoignages &amp; suspects</text>
        <text x="98" y="44" fill="#8E8E9C" font-size="11">08:30 - 12:15 · 26 rushs</text>
        <rect x="${leftW - 80}" y="10" width="46" height="18" rx="3" fill="#242836" />
        <text x="${leftW - 74}" y="23" fill="#00C1CD" font-size="10" font-weight="600">03:45</text>
      </g>

      <!-- Bouton d'action structuré en bas -->
      <g transform="translate(0, 290)">
        <rect width="${leftW - 24}" height="32" rx="5" fill="#22222A" stroke="#32323E" stroke-width="1" />
        <text x="${(leftW - 24) / 2}" y="21" text-anchor="middle" fill="#00C1CD" font-size="12" font-weight="600">+ Insérer un nouveau repère narratif</text>
      </g>
    </g>
  </g>

  <!-- ========================================================================= -->
  <!-- 3. PANNEAU CENTRE : LECTEUR / APERÇU VIDÉO (Width: 1020px)                -->
  <!-- ========================================================================= -->
  <g transform="translate(${centerLeft}, ${titlebarH})">
    <!-- Fond du lecteur -->
    <rect width="${centerW}" height="${topPanelH}" fill="#141416" />
    <line x1="${centerW}" y1="0" x2="${centerW}" y2="${topPanelH}" stroke="#26262B" stroke-width="1" />

    <!-- Barre d'outils supérieure du lecteur -->
    <rect width="${centerW}" height="42" fill="#18181D" />
    <line x1="0" y1="42" x2="${centerW}" y2="42" stroke="#26262B" stroke-width="1" />
    <g transform="translate(16, 26)">
      <text fill="#E0E0E6" font-size="12" font-weight="700">Lecteur — Chronologie principale</text>
      <rect x="250" y="-14" width="80" height="22" rx="4" fill="#222228" stroke="#303038" stroke-width="1" />
      <text x="260" y="2" fill="#00C1CD" font-size="11" font-weight="600">1920 × 1080</text>

      <rect x="340" y="-14" width="56" height="22" rx="4" fill="#222228" stroke="#303038" stroke-width="1" />
      <text x="352" y="2" fill="#C0C0D0" font-size="11">16:9 ▾</text>

      <rect x="406" y="-14" width="60" height="22" rx="4" fill="#222228" stroke="#303038" stroke-width="1" />
      <text x="418" y="2" fill="#C0C0D0" font-size="11">Mixte ▾</text>

      <!-- Bouton A/B Split -->
      <rect x="${centerW - 80}" y="-14" width="50" height="22" rx="4" fill="#222228" stroke="#303038" stroke-width="1" />
      <text x="${centerW - 68}" y="2" fill="#A0A0B0" font-size="11">A/B</text>
    </g>

    <!-- Zone Canevas Vidéo (Letterbox pur avec vidéo 16:9 cadrée) -->
    <rect x="30" y="58" width="${centerW - 60}" height="390" rx="4" fill="#0A0A0C" stroke="#222228" stroke-width="1" />

    <!-- Image simulée dans le moniteur (paysage cinématique) -->
    <rect x="120" y="58" width="${centerW - 240}" height="390" fill="#1A1C24" />
    <!-- Graphismes dans le moniteur -->
    <path d="M 120 380 L 320 240 L 520 320 L 720 180 L 900 380 Z" fill="#252A36" opacity="0.6"/>
    <circle cx="${centerW / 2 - 40}" cy="180" r="45" fill="#3A4254" opacity="0.5"/>
    <text x="${centerW / 2}" y="260" text-anchor="middle" fill="#FFFFFF" font-size="18" font-weight="700" letter-spacing="1">L'ÉNIGME DE CHEVALINE</text>
    <text x="${centerW / 2}" y="285" text-anchor="middle" fill="#00C1CD" font-size="12" font-weight="600">DOSSIER CRIMINEL EXCLUSIF</text>

    <!-- Barre de Contrôles de Lecture (CapCut Style Transport Bar) -->
    <g transform="translate(0, 458)">
      <rect width="${centerW}" height="52" fill="#18181D" />
      <line x1="0" y1="0" x2="${centerW}" y2="0" stroke="#26262B" stroke-width="1" />

      <!-- Timecode gauche (Tabular numbers) -->
      <text x="24" y="30" fill="#00C1CD" font-size="13" font-family="'Consolas', monospace" font-weight="700">00:00.000</text>
      <text x="95" y="30" fill="#6A6A78" font-size="13" font-family="'Consolas', monospace">/ 15:42.969</text>

      <!-- Boutons de Transport Centrés -->
      <g transform="translate(${centerW / 2 - 80}, 14)">
        <!-- Précédent -->
        <rect x="0" y="0" width="26" height="26" rx="4" fill="#222228" />
        <text x="9" y="17" fill="#C0C0D0" font-size="11">|◀</text>

        <!-- Lecture (Bouton Proéminent Rond Blanc/Cyan) -->
        <circle cx="50" cy="13" r="14" fill="#00C1CD" />
        <polygon points="46,8 57,13 46,18" fill="#121214" />

        <!-- Stop -->
        <rect x="74" y="0" width="26" height="26" rx="4" fill="#222228" />
        <rect x="82" y="8" width="10" height="10" fill="#C0C0D0" />

        <!-- Suivant -->
        <rect x="108" y="0" width="26" height="26" rx="4" fill="#222228" />
        <text x="115" y="17" fill="#C0C0D0" font-size="11">▶|</text>
      </g>

      <!-- Vumètre Audio Stéréo Droit (CapCut Style VU Meter) -->
      <g transform="translate(${centerW - 280}, 20)">
        <rect x="0" y="0" width="140" height="4" rx="2" fill="#262630" />
        <rect x="0" y="0" width="92" height="4" rx="2" fill="#10B981" />
        <rect x="80" y="0" width="12" height="4" rx="1" fill="#F59E0B" />
        <rect x="0" y="7" width="140" height="4" rx="2" fill="#262630" />
        <rect x="0" y="7" width="86" height="4" rx="2" fill="#10B981" />
        <text x="148" y="9" fill="#7A7A8A" font-size="9" font-family="monospace">-12dB</text>
      </g>

      <!-- Résolution & Plein Écran -->
      <g transform="translate(${centerW - 75}, 16)">
        <rect x="0" y="0" width="24" height="22" rx="3" fill="#222228" />
        <text x="6" y="15" fill="#A0A0B0" font-size="11">⛶</text>
      </g>
    </g>
  </g>

  <!-- ========================================================================= -->
  <!-- 4. PANNEAU DROIT : INSPECTEUR (CapCut Style "Détails", Width: 460px)       -->
  <!-- ========================================================================= -->
  <g transform="translate(${rightLeft}, ${titlebarH})">
    <!-- Fond du panneau droit -->
    <rect width="${rightW}" height="${topPanelH}" fill="#16161A" />

    <!-- En-tête Onglet Détails (Ne rien laisser vide !) -->
    <rect width="${rightW}" height="42" fill="#1A1A20" />
    <line x1="0" y1="42" x2="${rightW}" y2="42" stroke="#26262B" stroke-width="1" />

    <text x="20" y="26" fill="#00C1CD" font-size="13" font-weight="700">Détails du projet</text>
    <rect x="18" y="38" width="105" height="2" fill="#00C1CD" />

    <text x="160" y="26" fill="#7A7A88" font-size="12">Historique</text>
    <text x="250" y="26" fill="#7A7A88" font-size="12">Performances</text>

    <!-- Contenu structuré : Grille de métadonnées du projet (CapCut Inspection Grid) -->
    <g transform="translate(16, 56)">
      <!-- Fiche 1 : Spécifications Générales -->
      <rect width="${rightW - 32}" height="195" rx="6" fill="#1C1C22" stroke="#282834" stroke-width="1" />
      <text x="16" y="24" fill="#00C1CD" font-size="11" font-weight="700" letter-spacing="0.5">SPÉCIFICATIONS DU MONTAGE</text>

      <g transform="translate(16, 44)">
        <!-- Ligne 1 : Nom -->
        <text x="0" y="0" fill="#8E8E9C" font-size="12">Nom :</text>
        <text x="150" y="0" fill="#FFFFFF" font-size="12" font-weight="600">L'énigme de Chevaline</text>

        <!-- Ligne 2 : Emplacement -->
        <text x="0" y="26" fill="#8E8E9C" font-size="12">Emplacement :</text>
        <text x="150" y="26" fill="#A0A0B2" font-size="11" font-family="'Consolas', monospace">project/00000001/production</text>

        <!-- Ligne 3 : Format & Ratio -->
        <text x="0" y="52" fill="#8E8E9C" font-size="12">Format &amp; Ratio :</text>
        <rect x="150" y="40" width="45" height="18" rx="3" fill="#202A36" />
        <text x="157" y="53" fill="#00C1CD" font-size="11" font-weight="600">16:9</text>

        <!-- Ligne 4 : Résolution -->
        <text x="0" y="78" fill="#8E8E9C" font-size="12">Résolution :</text>
        <text x="150" y="78" fill="#FFFFFF" font-size="12">1920 × 1080 (Full HD)</text>

        <!-- Ligne 5 : Fréquence -->
        <text x="0" y="104" fill="#8E8E9C" font-size="12">Cadence :</text>
        <text x="150" y="104" fill="#FFFFFF" font-size="12">60.00 i/s (Progressif)</text>

        <!-- Ligne 6 : Espace colorimétrique -->
        <text x="0" y="130" fill="#8E8E9C" font-size="12">Espace colorimétrique :</text>
        <text x="150" y="130" fill="#A0A0B2" font-size="12">Rec. 709 SDR</text>
      </g>

      <!-- Fiche 2 : Ressources & Rendu -->
      <g transform="translate(0, 210)">
        <rect width="${rightW - 32}" height="145" rx="6" fill="#1C1C22" stroke="#282834" stroke-width="1" />
        <text x="16" y="24" fill="#00C1CD" font-size="11" font-weight="700" letter-spacing="0.5">RESSOURCES DU PROJET</text>

        <g transform="translate(16, 44)">
          <!-- Ligne 1 : Médias utilisés -->
          <text x="0" y="0" fill="#8E8E9C" font-size="12">Rushs &amp; Médias :</text>
          <text x="150" y="0" fill="#00E5FF" font-size="12" font-weight="600">7 médias (114 éléments)</text>

          <!-- Ligne 2 : Pistes -->
          <text x="0" y="26" fill="#8E8E9C" font-size="12">Organisation :</text>
          <text x="150" y="26" fill="#FFFFFF" font-size="12">5 pistes vidéo · 3 audio</text>

          <!-- Ligne 3 : Moteur de rendu -->
          <text x="0" y="52" fill="#8E8E9C" font-size="12">Moteur de sortie :</text>
          <text x="150" y="52" fill="#FFFFFF" font-size="12">HyperFrames (Pixi / GPU)</text>

          <!-- Ligne 4 : Voix off -->
          <text x="0" y="78" fill="#8E8E9C" font-size="12">Synthèse vocale :</text>
          <text x="150" y="78" fill="#FFFFFF" font-size="12">Duo Edge TTS (15:42)</text>
        </g>
      </g>

      <!-- Bouton Réglages du Projet & Astuce contextuelle (Progressive Disclosure) -->
      <g transform="translate(0, 370)">
        <rect width="${rightW - 32}" height="34" rx="5" fill="#20222A" stroke="#323440" stroke-width="1" />
        <text x="${(rightW - 32) / 2}" y="22" text-anchor="middle" fill="#E0E0EA" font-size="12" font-weight="600">⚙ Modifier les paramètres du projet</text>

        <!-- Notification / Astuce discrète -->
        <rect y="44" width="${rightW - 32}" height="30" rx="4" fill="#181C26" stroke="#222C3D" stroke-width="1" />
        <text x="12" y="63" fill="#00C1CD" font-size="11">💡 Astuce : Sélectionne un clip sur la timeline pour ajuster ses propriétés.</text>
      </g>
    </g>
  </g>

  <!-- ========================================================================= -->
  <!-- 5. TIMELINE MULTIPISTE & BARRE D'OUTILS (Bottom, Height: 532px)          -->
  <!-- ========================================================================= -->
  <g transform="translate(0, ${timelineY})">
    <!-- Fond général de la timeline -->
    <rect width="${width}" height="${timelineH}" fill="#111114" />
    <line x1="0" y1="0" x2="${width}" y2="0" stroke="#26262B" stroke-width="1" />

    <!-- BARRE D'OUTILS DE LA TIMELINE (Height: 38px, CapCut Style Toolbar) -->
    <rect width="${width}" height="38" fill="#18181D" />
    <line x1="0" y1="38" x2="${width}" y2="38" stroke="#26262B" stroke-width="1" />

    <!-- Groupe Outils Gauche -->
    <g transform="translate(16, 6)">
      <!-- Bouton [+] Ajout -->
      <rect x="0" y="0" width="28" height="26" rx="4" fill="#222228" stroke="#2E2E38" stroke-width="1" />
      <text x="9" y="18" fill="#00C1CD" font-size="15" font-weight="700">+</text>

      <!-- Outil Flèche de sélection (Actif) -->
      <rect x="34" y="0" width="28" height="26" rx="4" fill="#262A36" stroke="#00C1CD" stroke-width="1" />
      <text x="42" y="17" fill="#00E5FF" font-size="12">↖</text>

      <!-- Undo / Redo -->
      <rect x="68" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="75" y="17" fill="#A0A0B0" font-size="12">↶</text>
      <rect x="98" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="105" y="17" fill="#A0A0B0" font-size="12">↷</text>

      <!-- Scinder / Split (Ciseaux) -->
      <rect x="130" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="137" y="17" fill="#00C1CD" font-size="12">✂</text>

      <!-- Bouton B-roll Stylisé -->
      <rect x="162" y="0" width="60" height="26" rx="4" fill="#1A3338" stroke="#00C1CD" stroke-width="1" />
      <text x="174" y="17" fill="#00E5FF" font-size="11" font-weight="700">B-roll</text>

      <!-- Supprimer gauche / Supprimer droite / Supprimer -->
      <rect x="228" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="235" y="17" fill="#A0A0B0" font-size="12">⇥|</text>
      <rect x="258" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="265" y="17" fill="#A0A0B0" font-size="12">|⇤</text>
      <rect x="288" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="296" y="17" fill="#EF4444" font-size="12">🗑</text>

      <!-- Marqueur -->
      <rect x="320" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="328" y="17" fill="#F59E0B" font-size="12">📍</text>

      <!-- Ripple Delete -->
      <rect x="350" y="0" width="26" height="26" rx="4" fill="#1E1E24" />
      <text x="357" y="17" fill="#A0A0B0" font-size="12">⇶</text>
    </g>

    <!-- Groupe Outils Droite (CapCut Style Right Controls) -->
    <g transform="translate(${width - 480}, 6)">
      <!-- Micro Voix Off -->
      <rect x="0" y="0" width="28" height="26" rx="4" fill="#1E1E24" />
      <text x="8" y="18" fill="#EF4444" font-size="13">🎙</text>

      <!-- Aimant Magnétique (Actif Cyan) -->
      <rect x="34" y="0" width="28" height="26" rx="4" fill="#202A36" stroke="#00C1CD" stroke-width="1" />
      <text x="41" y="18" fill="#00E5FF" font-size="13">🧲</text>

      <!-- Auto-Snapping (Actif Cyan) -->
      <rect x="68" y="0" width="28" height="26" rx="4" fill="#202A36" stroke="#00C1CD" stroke-width="1" />
      <text x="76" y="18" fill="#00E5FF" font-size="13">⚡</text>

      <!-- Lien entre pistes -->
      <rect x="102" y="0" width="28" height="26" rx="4" fill="#1E1E24" />
      <text x="110" y="18" fill="#A0A0B0" font-size="13">🔗</text>

      <!-- SÉPARATEUR -->
      <line x1="140" y1="4" x2="140" y2="22" stroke="#2C2C34" stroke-width="1" />

      <!-- CONTRÔLE DE ZOOM HARMONISÉ (Pas de "Q" textuel ! Vrais symboles − / +) -->
      <!-- Bouton Zoom Arrière (−) -->
      <rect x="150" y="0" width="24" height="26" rx="4" fill="#222228" />
      <text x="157" y="18" fill="#A0A0B0" font-size="15" font-weight="700">−</text>

      <!-- Slider de Zoom -->
      <g transform="translate(182, 11)">
        <rect x="0" y="0" width="120" height="4" rx="2" fill="#2A2A36" />
        <rect x="0" y="0" width="55" height="4" rx="2" fill="#00C1CD" />
        <circle cx="55" cy="2" r="6" fill="#00C1CD" stroke="#121214" stroke-width="2" />
      </g>

      <!-- Bouton Zoom Avant (+) -->
      <rect x="310" y="0" width="24" height="26" rx="4" fill="#222228" />
      <text x="317" y="18" fill="#A0A0B0" font-size="14" font-weight="700">+</text>

      <!-- Ajuster à l'écran -->
      <rect x="340" y="0" width="28" height="26" rx="4" fill="#222228" />
      <text x="347" y="17" fill="#A0A0B0" font-size="12">↔</text>

      <!-- Mode A/B Timeline -->
      <rect x="376" y="0" width="36" height="26" rx="4" fill="#222228" />
      <text x="384" y="17" fill="#A0A0B0" font-size="11">A/B</text>
    </g>

    <!-- AUCUNE BANNIÈRE PARASITE "Zone In/Out" ! Le Ruler commence immédiatement sous la toolbar -->
    <!-- RÈGLE TEMPORELLE (Ruler, Height: 24px) -->
    <g transform="translate(0, 38)">
      <rect width="${width}" height="24" fill="#141418" />
      <line x1="0" y1="24" x2="${width}" y2="24" stroke="#222228" stroke-width="1" />

      <!-- Coin gauche fixe (aligné sur les en-têtes de pistes) -->
      <rect width="180" height="24" fill="#16161C" />
      <text x="14" y="16" fill="#6E6E7C" font-size="11" font-weight="600">PISTES DU MONTAGE</text>
      <line x1="180" y1="0" x2="180" y2="${timelineH - 38}" stroke="#26262B" stroke-width="1" />

      <!-- Graduations temporelles -->
      <g transform="translate(180, 0)">
        <text x="40" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">00:00.000</text>
        <line x1="40" y1="18" x2="40" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="220" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">02:00.000</text>
        <line x1="220" y1="18" x2="220" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="400" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">04:00.000</text>
        <line x1="400" y1="18" x2="400" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="580" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">06:00.000</text>
        <line x1="580" y1="18" x2="580" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="760" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">08:00.000</text>
        <line x1="760" y1="18" x2="760" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="940" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">10:00.000</text>
        <line x1="940" y1="18" x2="940" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="1120" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">12:00.000</text>
        <line x1="1120" y1="18" x2="1120" y2="24" stroke="#3A3A48" stroke-width="1" />

        <text x="1300" y="16" fill="#7E7E90" font-size="10" font-family="'Consolas', monospace">14:00.000</text>
        <line x1="1300" y1="18" x2="1300" y2="24" stroke="#3A3A48" stroke-width="1" />
      </g>
    </g>

    <!-- CORPS DE LA TIMELINE & PISTES (Height: 460px) -->
    <g transform="translate(0, 62)">
      <!-- Piste 1 : Piste 5 (Audio Narration) -->
      <g transform="translate(0, 0)">
        <rect width="${width}" height="42" fill="#121216" />
        <!-- En-tête gauche -->
        <rect width="180" height="42" fill="#16161C" />
        <text x="12" y="26" fill="#A0A0B0" font-size="12">🔒  👁  🔊</text>
        <text x="90" y="26" fill="#00C1CD" font-size="12" font-weight="700">A1 : Voix off</text>
        <line x1="0" y1="42" x2="${width}" y2="42" stroke="#1E1E24" stroke-width="1" />

        <!-- Clip Audio Vague continue -->
        <g transform="translate(220, 4)">
          <rect width="1480" height="34" rx="4" fill="#1A383E" stroke="#00C1CD" stroke-width="1" />
          <text x="12" y="22" fill="#00E5FF" font-size="11" font-weight="700">AUDIO - narration-v2-duo.mp3 (Français · 15:42)</text>
          <!-- Forme d'onde stylisée -->
          <line x1="320" y1="17" x2="1460" y2="17" stroke="#00C1CD" stroke-dasharray="2,3" stroke-width="8" opacity="0.4"/>
        </g>
      </g>

      <!-- Piste 2 : B-roll paysage (Vidéo principale) -->
      <g transform="translate(0, 44)">
        <rect width="${width}" height="48" fill="#141418" />
        <rect width="180" height="48" fill="#16161C" />
        <text x="12" y="30" fill="#A0A0B0" font-size="12">🔒  👁  🔊</text>
        <text x="90" y="30" fill="#E0E0E8" font-size="12" font-weight="600">V1 : B-roll</text>
        <line x1="0" y1="48" x2="${width}" y2="48" stroke="#1E1E24" stroke-width="1" />

        <!-- Succession de clips vidéo réguliers avec miniatures -->
        <g transform="translate(220, 4)">
          <rect x="0" width="120" height="40" rx="3" fill="#202A36" stroke="#324458" stroke-width="1" />
          <text x="8" y="25" fill="#C0D0E0" font-size="10">RUSH_01.mp4</text>

          <rect x="124" width="180" height="40" rx="3" fill="#243242" stroke="#00C1CD" stroke-width="1.5" />
          <text x="132" y="25" fill="#00E5FF" font-size="10" font-weight="700">RUSH_02_Chevaline.mp4</text>

          <rect x="308" width="140" height="40" rx="3" fill="#202A36" stroke="#324458" stroke-width="1" />
          <text x="316" y="25" fill="#C0D0E0" font-size="10">RUSH_03_Foret.mp4</text>

          <rect x="452" width="220" height="40" rx="3" fill="#202A36" stroke="#324458" stroke-width="1" />
          <text x="460" y="25" fill="#C0D0E0" font-size="10">RUSH_04_Indices.mp4</text>

          <rect x="676" width="160" height="40" rx="3" fill="#202A36" stroke="#324458" stroke-width="1" />
          <text x="684" y="25" fill="#C0D0E0" font-size="10">RUSH_05_Voiture.mp4</text>

          <rect x="840" width="280" height="40" rx="3" fill="#202A36" stroke="#324458" stroke-width="1" />
          <text x="848" y="25" fill="#C0D0E0" font-size="10">RUSH_06_Balistique.mp4</text>

          <rect x="1124" width="350" height="40" rx="3" fill="#202A36" stroke="#324458" stroke-width="1" />
          <text x="1132" y="25" fill="#C0D0E0" font-size="10">RUSH_07_Conclusion.mp4</text>
        </g>
      </g>

      <!-- Piste 3 : Titres & Incrustations -->
      <g transform="translate(0, 94)">
        <rect width="${width}" height="38" fill="#121216" />
        <rect width="180" height="38" fill="#16161C" />
        <text x="12" y="24" fill="#A0A0B0" font-size="12">🔒  👁  🔊</text>
        <text x="90" y="24" fill="#F59E0B" font-size="12" font-weight="600">T1 : Titres</text>
        <line x1="0" y1="38" x2="${width}" y2="38" stroke="#1E1E24" stroke-width="1" />

        <g transform="translate(220, 5)">
          <rect x="10" width="160" height="28" rx="3" fill="#3D2E14" stroke="#F59E0B" stroke-width="1" />
          <text x="20" y="19" fill="#FDE68A" font-size="10" font-weight="600">TITRE : Chevaline</text>

          <rect x="350" width="140" height="28" rx="3" fill="#3D2E14" stroke="#F59E0B" stroke-width="1" />
          <text x="360" y="19" fill="#FDE68A" font-size="10" font-weight="600">INDICE : Les douilles</text>

          <rect x="720" width="180" height="28" rx="3" fill="#3D2E14" stroke="#F59E0B" stroke-width="1" />
          <text x="730" y="19" fill="#FDE68A" font-size="10" font-weight="600">CARTOUCHE : Al-Hilli</text>
        </g>
      </g>

      <!-- Piste 4 : Quiz & Templates -->
      <g transform="translate(0, 134)">
        <rect width="${width}" height="38" fill="#141418" />
        <rect width="180" height="38" fill="#16161C" />
        <text x="12" y="24" fill="#A0A0B0" font-size="12">🔒  👁  🔊</text>
        <text x="90" y="24" fill="#10B981" font-size="12" font-weight="600">V2 : Quiz</text>
        <line x1="0" y1="38" x2="${width}" y2="38" stroke="#1E1E24" stroke-width="1" />

        <g transform="translate(220, 5)">
          <rect x="520" width="190" height="28" rx="3" fill="#163828" stroke="#10B981" stroke-width="1" />
          <text x="532" y="19" fill="#A7F3D0" font-size="10" font-weight="600">QUIZ INTERACTIF : 15s</text>
        </g>
      </g>

      <!-- Piste 5 : Musique & Ambiances -->
      <g transform="translate(0, 174)">
        <rect width="${width}" height="38" fill="#121216" />
        <rect width="180" height="38" fill="#16161C" />
        <text x="12" y="24" fill="#A0A0B0" font-size="12">🔒  👁  🔊</text>
        <text x="90" y="24" fill="#A855F7" font-size="12" font-weight="600">A2 : BGM</text>
        <line x1="0" y1="38" x2="${width}" y2="38" stroke="#1E1E24" stroke-width="1" />

        <g transform="translate(220, 5)">
          <rect x="0" width="1480" height="28" rx="3" fill="#2E1844" stroke="#A855F7" stroke-width="1" />
          <text x="14" y="19" fill="#E9D5FF" font-size="10" font-weight="600">DARK AMBIENCE - Investigation &amp; Tension.mp3 (Ducking −18dB)</text>
        </g>
      </g>

      <!-- Zone vide inférieure : Placeholder / Invitation élégante (Ne rien laisser vide !) -->
      <g transform="translate(180, 240)">
        <rect x="120" y="40" width="${width - 420}" height="100" rx="8" fill="#16161C" stroke="#242430" stroke-dasharray="4,4" stroke-width="1" />
        <text x="${(width - 420) / 2 + 120}" y="85" text-anchor="middle" fill="#6A6A7C" font-size="14" font-weight="600">🎬 Dépose tes rushs ou utilise le bouton [+] ci-dessus pour ajouter une piste</text>
        <text x="${(width - 420) / 2 + 120}" y="110" text-anchor="middle" fill="#4E4E5C" font-size="12">Raccourcis : Espace = Lecture/Pause · I/O = Poser In/Out · Ctrl+B = Couper · Suppr = Effacer</text>
      </g>

      <!-- Playhead / Curseur de Lecture (Ligne verticale cyan traversante) -->
      <line x1="560" y1="-24" x2="560" y2="400" stroke="#00C1CD" stroke-width="1.5" />
      <polygon points="553,-24 567,-24 560,-12" fill="#00C1CD" />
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
