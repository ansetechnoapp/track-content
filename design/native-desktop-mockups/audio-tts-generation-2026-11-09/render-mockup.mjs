import sharp from 'sharp';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = path.dirname(fileURLToPath(import.meta.url));

// 1. Full layout mockup (1920 x 1028)
const svgFull = `<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1028" viewBox="0 0 1920 1028" style="background:#131316; font-family:'Segoe UI', system-ui, sans-serif;">
  <defs>
    <filter id="shadow" x="-10%" y="-10%" width="120%" height="120%">
      <feDropShadow dx="0" dy="8" stdDeviation="16" flood-color="#000000" flood-opacity="0.6"/>
    </filter>
  </defs>

  <!-- 1. Top tabs bar -->
  <rect x="0" y="0" width="1920" height="40" fill="#1b1b1f"/>
  <line x1="0" y1="40" x2="1920" y2="40" stroke="#2c2c34" stroke-width="1"/>
  <!-- Tabs -->
  <rect x="12" y="6" width="160" height="28" rx="6" fill="#28282e" stroke="#2c2c34" stroke-width="1"/>
  <polygon points="24,14 34,20 24,26" fill="#00c1cd"/>
  <text x="42" y="25" fill="#e4e8e8" font-size="12" font-weight="600">Studio de montage</text>
  <text x="156" y="24" fill="#96969e" font-size="12">×</text>

  <rect x="180" y="6" width="140" height="28" rx="6" fill="transparent"/>
  <text x="210" y="25" fill="#96969e" font-size="12">Accueil agents</text>
  <text x="304" y="24" fill="#96969e" font-size="12">×</text>

  <rect x="328" y="6" width="130" height="28" rx="6" fill="transparent"/>
  <text x="358" y="25" fill="#96969e" font-size="12">Navigateur</text>
  <text x="442" y="24" fill="#96969e" font-size="12">×</text>

  <!-- 2. Sub-header bar (Audio workbench active) -->
  <rect x="0" y="41" width="1920" height="44" fill="#24242a"/>
  <line x1="0" y1="85" x2="1920" y2="85" stroke="#2c2c34" stroke-width="1"/>
  <text x="16" y="68" fill="#e4e8e8" font-size="13" font-weight="600">L'énigme de Chevaline : 8 minutes, 25 douilles, 0 ...</text>
  
  <text x="380" y="68" fill="#96969e" font-size="12">Montage vidéo</text>
  <text x="480" y="68" fill="#96969e" font-size="12">Timeline</text>
  <text x="550" y="68" fill="#96969e" font-size="12">Texte</text>
  
  <!-- Active Audio tab -->
  <rect x="600" y="52" width="56" height="26" rx="4" fill="#28282e"/>
  <text x="612" y="69" fill="#00c1cd" font-size="12" font-weight="600">Audio</text>
  <line x1="600" y1="82" x2="656" y2="82" stroke="#00c1cd" stroke-width="2"/>

  <text x="680" y="68" fill="#96969e" font-size="12">Visuels du script</text>
  <text x="800" y="68" fill="#96969e" font-size="12">Montage sans titre</text>
  <text x="920" y="68" fill="#64646c" font-size="12">Annuler</text>
  <text x="980" y="68" fill="#64646c" font-size="12">Rétablir</text>
  <text x="1050" y="68" fill="#5ba47e" font-size="12">✓ Enregistré</text>

  <!-- Exporter bouton -->
  <rect x="1770" y="50" width="134" height="28" rx="4" fill="#00c1cd"/>
  <text x="1786" y="68" fill="#131316" font-size="12" font-weight="600">Exporter la timeline</text>

  <!-- 3. Left panel: Audio Sources & Skills (width 280) -->
  <rect x="0" y="86" width="280" height="680" fill="#1b1b1f"/>
  <line x1="280" y1="86" x2="280" y2="766" stroke="#2c2c34" stroke-width="1"/>
  
  <!-- Left panel tabs: Sources selected -->
  <text x="16" y="112" fill="#00c1cd" font-size="12" font-weight="600">Sources</text>
  <line x1="16" y1="118" x2="62" y2="118" stroke="#00c1cd" stroke-width="2"/>
  <text x="80" y="112" fill="#96969e" font-size="12">Repères</text>
  <text x="140" y="112" fill="#96969e" font-size="12">Skills</text>
  <text x="190" y="112" fill="#96969e" font-size="12">Bibliothèque</text>

  <!-- + Générer une voix TTS button in Sources -->
  <rect x="16" y="132" width="248" height="34" rx="6" fill="#24242a" stroke="#00c1cd" stroke-width="1.2"/>
  <text x="60" y="154" fill="#00c1cd" font-size="12" font-weight="600">+ Générer une voix TTS</text>

  <!-- Sources list items -->
  <rect x="16" y="178" width="248" height="48" rx="4" fill="#24242a"/>
  <text x="26" y="198" fill="#e4e8e8" font-size="11" font-weight="600">voicebooking-lucile-partition-b.wav</text>
  <text x="26" y="214" fill="#96969e" font-size="10">Voix off · 32.9 s · 44.1 kHz</text>

  <!-- 4. Center panel: Video preview (width 1280) -->
  <rect x="281" y="86" width="1298" height="680" fill="#0a0a0d"/>
  <text x="300" y="112" fill="#96969e" font-size="12">Aperçu du montage</text>
  <text x="430" y="112" fill="#96969e" font-size="11">1920 × 1080 · 16:9</text>

  <!-- 5. Right panel: Inspector (width 340) -->
  <rect x="1580" y="86" width="340" height="680" fill="#1b1b1f"/>
  <line x1="1580" y1="86" x2="1580" y2="766" stroke="#2c2c34" stroke-width="1"/>
  <text x="1600" y="112" fill="#e4e8e8" font-size="12" font-weight="600">Voix off</text>
  <text x="1650" y="112" fill="#96969e" font-size="11">voicebooking-lucile-partition-b.wav</text>
  <text x="1600" y="142" fill="#e4e8e8" font-size="12" font-weight="600">▼ Mixage &amp; Dynamique</text>
  <text x="1600" y="168" fill="#96969e" font-size="11">Gain : 0.0 dB</text>

  <!-- 6. Bottom timeline (height 262) -->
  <rect x="0" y="766" width="1920" height="262" fill="#1b1b1f"/>
  <line x1="0" y1="766" x2="1920" y2="766" stroke="#2c2c34" stroke-width="1"/>
  
  <!-- Timeline zoom bar -->
  <rect x="0" y="767" width="1920" height="28" fill="#24242a"/>
  <text x="16" y="786" fill="#96969e" font-size="11">Ajuster</text>
  <text x="66" y="786" fill="#96969e" font-size="11">100%</text>

  <!-- Track headers -->
  <rect x="0" y="796" width="140" height="34" fill="#1b1b1f"/>
  <text x="16" y="818" fill="#96969e" font-size="11">Passages (repère)</text>
  
  <rect x="0" y="832" width="140" height="34" fill="#24242a"/>
  <text x="16" y="854" fill="#00c1cd" font-size="11" font-weight="600">Voix</text>
  <!-- Track clip on Voix track -->
  <rect x="142" y="834" width="480" height="30" rx="3" fill="#303628" stroke="#5ba47e" stroke-width="1"/>
  <text x="152" y="853" fill="#e4e8e8" font-size="11">voicebooking-lucile-pa...</text>

  <rect x="0" y="868" width="140" height="34" fill="#1b1b1f"/>
  <text x="16" y="890" fill="#96969e" font-size="11">Musique</text>

  <rect x="0" y="904" width="140" height="34" fill="#1b1b1f"/>
  <text x="16" y="926" fill="#96969e" font-size="11">Effets sonores</text>

  <!-- Scrim overlay over background -->
  <rect x="0" y="86" width="1920" height="942" fill="#000000" opacity="0.45"/>

  <!-- 7. MODAL WINDOW: Générer une voix TTS (width 580, centered) -->
  <g transform="translate(670, 140)" filter="url(#shadow)">
    <!-- Window frame -->
    <rect x="0" y="0" width="580" height="730" rx="8" fill="#1b1b1f" stroke="#2c2c34" stroke-width="1.5"/>
    
    <!-- Title bar -->
    <rect x="0" y="0" width="580" height="44" rx="8" fill="#222228"/>
    <rect x="0" y="36" width="580" height="8" fill="#222228"/>
    <line x1="0" y1="44" x2="580" y2="44" stroke="#2c2c34" stroke-width="1"/>
    <text x="20" y="28" fill="#e4e8e8" font-size="14" font-weight="600">Générer une voix TTS</text>
    <text x="548" y="27" fill="#96969e" font-size="16" cursor="pointer">×</text>

    <!-- SECTION 1: Étape vocale -->
    <text x="20" y="70" fill="#e4e8e8" font-size="12" font-weight="600">Étape vocale</text>
    <!-- Segmented choice: 1 Audition (active), 2 Narration -->
    <rect x="20" y="80" width="150" height="28" rx="4" fill="#28282e" stroke="#00c1cd" stroke-width="1"/>
    <text x="32" y="98" fill="#00c1cd" font-size="11" font-weight="600">1 · Audition de voix</text>
    <rect x="178" y="80" width="160" height="28" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
    <text x="190" y="98" fill="#96969e" font-size="11">2 · Narration complète</text>
    <text x="20" y="122" fill="#96969e" font-size="10">L'audition vérifie la diction avec un extrait court avant la narration.</text>

    <!-- SECTION 2: Texte d'audition -->
    <text x="20" y="148" fill="#e4e8e8" font-size="12" font-weight="600">Texte d'audition</text>
    <text x="20" y="162" fill="#96969e" font-size="10">Ouvre avec un premier paragraphe, puis ajoute un nombre en chiffres dans le second (max 1 500 caractères).</text>
    <rect x="20" y="172" width="540" height="78" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <text x="30" y="192" fill="#e4e8e8" font-size="11">L'enquête balistique confirme le tir de 25 douilles de calibre 7,65 mm.</text>
    <text x="30" y="210" fill="#e4e8e8" font-size="11">En 2026, les experts examinent toujours les relevés horodatés de la scène.</text>
    <text x="20" y="262" fill="#96969e" font-size="10">142 / 1 500 caractères · 22 mots</text>

    <!-- SECTION 3: Langue et voix (15 voix classées) -->
    <text x="20" y="288" fill="#e4e8e8" font-size="12" font-weight="600">Langue et voix</text>
    <!-- Langue combo -->
    <text x="20" y="310" fill="#96969e" font-size="11">Langue :</text>
    <rect x="75" y="296" width="180" height="26" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
    <text x="85" y="313" fill="#e4e8e8" font-size="11">Français (France) ▼</text>

    <!-- Search box -->
    <text x="270" y="310" fill="#96969e" font-size="11">Rechercher :</text>
    <rect x="350" y="296" width="210" height="26" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <text x="360" y="313" fill="#64646c" font-size="11">Nom, région, genre...</text>

    <!-- Voice list container -->
    <text x="20" y="338" fill="#96969e" font-size="10">Voix disponibles · 5 voix en français (15 dans le catalogue)</text>
    <rect x="20" y="346" width="540" height="130" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    
    <!-- Voice 1: Vivienne (selected, default) -->
    <rect x="22" y="348" width="536" height="25" fill="#28282e"/>
    <polygon points="32,356 38,360 32,364" fill="#00c1cd"/>
    <text x="46" y="364" fill="#00c1cd" font-size="11" font-weight="600">Vivienne · défaut</text>
    <text x="220" y="364" fill="#96969e" font-size="10">France · Féminine · fr-FR</text>
    <rect x="500" y="352" width="50" height="18" rx="3" fill="#24242a" stroke="#00c1cd" stroke-width="0.8"/>
    <text x="510" y="365" fill="#00c1cd" font-size="10">Audition</text>

    <!-- Voice 2: Rémy -->
    <rect x="22" y="373" width="536" height="24" fill="transparent"/>
    <polygon points="32,381 38,385 32,389" fill="#96969e"/>
    <text x="46" y="389" fill="#e4e8e8" font-size="11">Rémy</text>
    <text x="220" y="389" fill="#96969e" font-size="10">France · Masculine · fr-FR</text>
    <rect x="500" y="376" width="50" height="18" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="0.8"/>
    <text x="510" y="389" fill="#96969e" font-size="10">Audition</text>

    <!-- Voice 3: Denise -->
    <rect x="22" y="398" width="536" height="24" fill="transparent"/>
    <polygon points="32,406 38,410 32,414" fill="#96969e"/>
    <text x="46" y="414" fill="#e4e8e8" font-size="11">Denise</text>
    <text x="220" y="414" fill="#96969e" font-size="10">France · Féminine · fr-FR</text>
    <rect x="500" y="401" width="50" height="18" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="0.8"/>
    <text x="510" y="414" fill="#96969e" font-size="10">Audition</text>

    <!-- Voice 4: Ariane (Suisse romande) -->
    <rect x="22" y="423" width="536" height="24" fill="transparent"/>
    <polygon points="32,431 38,435 32,439" fill="#96969e"/>
    <text x="46" y="439" fill="#e4e8e8" font-size="11">Ariane</text>
    <text x="220" y="439" fill="#96969e" font-size="10">Suisse romande · Féminine · fr-CH</text>
    <rect x="500" y="426" width="50" height="18" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="0.8"/>
    <text x="510" y="439" fill="#96969e" font-size="10">Audition</text>

    <!-- Voice 5: Charline (Belgique) -->
    <rect x="22" y="448" width="536" height="24" fill="transparent"/>
    <polygon points="32,456 38,460 32,464" fill="#96969e"/>
    <text x="46" y="464" fill="#e4e8e8" font-size="11">Charline</text>
    <text x="220" y="464" fill="#96969e" font-size="10">Belgique · Féminine · fr-BE</text>
    <rect x="500" y="451" width="50" height="18" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="0.8"/>
    <text x="510" y="464" fill="#96969e" font-size="10">Audition</text>

    <!-- SECTION 4: Profil de rendu (separé des voix) -->
    <text x="20" y="498" fill="#e4e8e8" font-size="12" font-weight="600">Profil de rendu</text>
    <g transform="translate(20, 508)">
      <!-- Naturelle (selected) -->
      <rect x="0" y="0" width="128" height="28" rx="4" fill="#222228" stroke="#00c1cd" stroke-width="1.2"/>
      <text x="36" y="18" fill="#00c1cd" font-size="11" font-weight="600">Naturelle</text>

      <!-- Chaleureuse -->
      <rect x="136" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="164" y="18" fill="#96969e" font-size="11">Chaleureuse</text>

      <!-- Claire -->
      <rect x="272" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="316" y="18" fill="#96969e" font-size="11">Claire</text>

      <!-- Dynamique -->
      <rect x="408" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="442" y="18" fill="#96969e" font-size="11">Dynamique</text>
    </g>

    <!-- Réglages vocaux: disclosure secondaire, repliée par défaut -->
    <polygon points="24,543 30,549 24,555" fill="#96969e"/>
    <text x="38" y="554" fill="#96969e" font-size="11">Réglages vocaux</text>

    <!-- SECTION 5: État & Lecteur audio de résultat -->
    <rect x="20" y="566" width="540" height="96" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <text x="32" y="586" fill="#5ba47e" font-size="11" font-weight="600">✓ Audio généré et résultat vérifié · Durée : 8.4 s</text>
    
    <!-- Player transport controls -->
    <g transform="translate(32, 598)">
      <rect x="0" y="0" width="60" height="24" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="18" y="16" fill="#e4e8e8" font-size="11">Lire</text>

      <rect x="68" y="0" width="90" height="24" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="76" y="16" fill="#e4e8e8" font-size="11">Recommencer</text>

      <!-- Scrubber -->
      <line x1="170" y1="12" x2="380" y2="12" stroke="#2c2c34" stroke-width="4" stroke-linecap="round"/>
      <line x1="170" y1="12" x2="380" y2="12" stroke="#00c1cd" stroke-width="4" stroke-linecap="round"/>
      <circle cx="380" cy="12" r="5" fill="#00c1cd"/>
      
      <text x="395" y="16" fill="#96969e" font-size="10">8.40 s / 8.40 s</text>
    </g>
    <!-- Listen and validate button -->
    <rect x="32" y="630" width="240" height="24" rx="3" fill="#24242a" stroke="#5ba47e" stroke-width="1"/>
    <text x="44" y="646" fill="#5ba47e" font-size="10" font-weight="600">✓ J'ai écouté et je valide cet audio</text>

    <!-- FOOTER ACTIONS -->
    <line x1="0" y1="662" x2="580" y2="662" stroke="#2c2c34" stroke-width="1"/>
    <g transform="translate(20, 678)">
      <!-- Close button -->
      <rect x="0" y="0" width="80" height="32" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="20" y="21" fill="#e4e8e8" font-size="12">Fermer</text>

      <!-- Generate button -->
      <rect x="220" y="0" width="140" height="32" rx="4" fill="#24242a" stroke="#00c1cd" stroke-width="1"/>
      <text x="236" y="21" fill="#00c1cd" font-size="12" font-weight="600">Générer l'audition</text>

      <!-- Insert into timeline button (active) -->
      <rect x="372" y="0" width="168" height="32" rx="4" fill="#00c1cd"/>
      <text x="384" y="21" fill="#131316" font-size="12" font-weight="600">Insérer dans la timeline</text>
    </g>
  </g>
</svg>`;

// 2. Compact layout mockup (980 x 780)
const svgCompact = `<svg xmlns="http://www.w3.org/2000/svg" width="980" height="780" viewBox="0 0 980 780" style="background:#131316; font-family:'Segoe UI', system-ui, sans-serif;">
  <defs>
    <filter id="shadow-compact" x="-10%" y="-10%" width="120%" height="120%">
      <feDropShadow dx="0" dy="6" stdDeviation="12" flood-color="#000000" flood-opacity="0.6"/>
    </filter>
  </defs>

  <!-- 1. Top tabs bar compact -->
  <rect x="0" y="0" width="980" height="36" fill="#1b1b1f"/>
  <line x1="0" y1="36" x2="980" y2="36" stroke="#2c2c34" stroke-width="1"/>
  <rect x="8" y="5" width="150" height="26" rx="5" fill="#28282e" stroke="#2c2c34" stroke-width="1"/>
  <polygon points="18,13 26,18 18,23" fill="#00c1cd"/>
  <text x="32" y="22" fill="#e4e8e8" font-size="11" font-weight="600">Studio de montage</text>

  <!-- 2. Sub-header bar compact -->
  <rect x="0" y="37" width="980" height="40" fill="#24242a"/>
  <line x1="0" y1="77" x2="980" y2="77" stroke="#2c2c34" stroke-width="1"/>
  <text x="12" y="61" fill="#e4e8e8" font-size="12" font-weight="600">L'énigme de Chevaline ...</text>
  <rect x="220" y="45" width="50" height="24" rx="4" fill="#28282e"/>
  <text x="230" y="61" fill="#00c1cd" font-size="11" font-weight="600">Audio</text>

  <!-- Compact navigation: Sources & Skills / Aperçu / Mixage -->
  <rect x="0" y="78" width="980" height="30" fill="#1b1b1f"/>
  <text x="16" y="98" fill="#00c1cd" font-size="11" font-weight="600">Sources &amp; Skills</text>
  <text x="120" y="98" fill="#96969e" font-size="11">Aperçu</text>
  <text x="180" y="98" fill="#96969e" font-size="11">Mixage</text>

  <!-- Scrim -->
  <rect x="0" y="78" width="980" height="702" fill="#000000" opacity="0.5"/>

  <!-- Modal in compact layout (width 540) -->
  <g transform="translate(220, 95)" filter="url(#shadow-compact)">
    <rect x="0" y="0" width="540" height="660" rx="8" fill="#1b1b1f" stroke="#2c2c34" stroke-width="1.5"/>
    <rect x="0" y="0" width="540" height="38" rx="8" fill="#222228"/>
    <rect x="0" y="30" width="540" height="8" fill="#222228"/>
    <line x1="0" y1="38" x2="540" y2="38" stroke="#2c2c34" stroke-width="1"/>
    <text x="16" y="24" fill="#e4e8e8" font-size="13" font-weight="600">Générer une voix TTS</text>

    <!-- Étape vocale -->
    <text x="16" y="60" fill="#e4e8e8" font-size="11" font-weight="600">Étape vocale</text>
    <rect x="16" y="68" width="130" height="24" rx="4" fill="#28282e" stroke="#00c1cd" stroke-width="1"/>
    <text x="24" y="84" fill="#00c1cd" font-size="10" font-weight="600">1 · Audition de voix</text>
    <rect x="154" y="68" width="140" height="24" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
    <text x="164" y="84" fill="#96969e" font-size="10">2 · Narration complète</text>

    <!-- Texte -->
    <text x="16" y="112" fill="#e4e8e8" font-size="11" font-weight="600">Texte d'audition (max 1 500 car.)</text>
    <rect x="16" y="122" width="508" height="64" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <text x="24" y="140" fill="#e4e8e8" font-size="10">L'enquête balistique confirme le tir de 25 douilles de calibre 7,65 mm.</text>
    <text x="24" y="156" fill="#e4e8e8" font-size="10">En 2026, les experts examinent toujours les relevés horodatés.</text>

    <!-- Langue et voix -->
    <text x="16" y="204" fill="#e4e8e8" font-size="11" font-weight="600">Langue et voix (15 voix classées)</text>
    <rect x="16" y="214" width="150" height="24" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
    <text x="24" y="230" fill="#e4e8e8" font-size="10">Français (France) ▼</text>
    <rect x="174" y="214" width="350" height="24" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <text x="182" y="230" fill="#64646c" font-size="10">Rechercher une voix...</text>

    <!-- Voice list -->
    <rect x="16" y="244" width="508" height="110" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <rect x="18" y="246" width="504" height="22" fill="#28282e"/>
    <text x="28" y="261" fill="#00c1cd" font-size="10" font-weight="600">Vivienne · défaut</text>
    <text x="180" y="261" fill="#96969e" font-size="9">France · Féminine · fr-FR</text>
    <text x="28" y="283" fill="#e4e8e8" font-size="10">Rémy</text>
    <text x="180" y="283" fill="#96969e" font-size="9">France · Masculine · fr-FR</text>
    <text x="28" y="305" fill="#e4e8e8" font-size="10">Denise</text>
    <text x="180" y="305" fill="#96969e" font-size="9">France · Féminine · fr-FR</text>
    <text x="28" y="327" fill="#e4e8e8" font-size="10">Ariane</text>
    <text x="180" y="327" fill="#96969e" font-size="9">Suisse romande · Féminine · fr-CH</text>
    <text x="28" y="349" fill="#e4e8e8" font-size="10">Charline</text>
    <text x="180" y="349" fill="#96969e" font-size="9">Belgique · Féminine · fr-BE</text>

    <!-- Profil de rendu -->
    <text x="16" y="372" fill="#e4e8e8" font-size="11" font-weight="600">Profil de rendu</text>
    <g transform="translate(16, 380)">
      <rect x="0" y="0" width="120" height="24" rx="4" fill="#222228" stroke="#00c1cd" stroke-width="1"/>
      <text x="32" y="16" fill="#00c1cd" font-size="10" font-weight="600">Naturelle</text>
      <rect x="128" y="0" width="120" height="24" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="156" y="16" fill="#96969e" font-size="10">Chaleureuse</text>
      <rect x="256" y="0" width="120" height="24" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="296" y="16" fill="#96969e" font-size="10">Claire</text>
      <rect x="384" y="0" width="120" height="24" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="416" y="16" fill="#96969e" font-size="10">Dynamique</text>
    </g>

    <!-- Réglages vocaux: disclosure secondaire, repliée par défaut -->
    <polygon points="20,410 26,416 20,422" fill="#96969e"/>
    <text x="34" y="421" fill="#96969e" font-size="10">Réglages vocaux</text>

    <!-- État & Lecteur audio -->
    <rect x="16" y="432" width="508" height="90" rx="4" fill="#16161a" stroke="#2c2c34" stroke-width="1"/>
    <text x="26" y="450" fill="#5ba47e" font-size="10" font-weight="600">✓ Audio généré et résultat vérifié · Durée : 8.4 s</text>
    <rect x="26" y="460" width="50" height="22" rx="3" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
    <text x="40" y="474" fill="#e4e8e8" font-size="10">Lire</text>
    <line x1="88" y1="471" x2="360" y2="471" stroke="#00c1cd" stroke-width="3" stroke-linecap="round"/>
    <circle cx="360" cy="471" r="4" fill="#00c1cd"/>
    <text x="375" y="474" fill="#96969e" font-size="9">8.4 s / 8.4 s</text>
    <rect x="26" y="490" width="220" height="22" rx="3" fill="#24242a" stroke="#5ba47e" stroke-width="1"/>
    <text x="36" y="504" fill="#5ba47e" font-size="9" font-weight="600">✓ J'ai écouté et je valide cet audio</text>

    <!-- Footer actions -->
    <line x1="0" y1="536" x2="540" y2="536" stroke="#2c2c34" stroke-width="1"/>
    <g transform="translate(16, 548)">
      <rect x="0" y="0" width="70" height="30" rx="4" fill="#24242a" stroke="#2c2c34" stroke-width="1"/>
      <text x="16" y="19" fill="#e4e8e8" font-size="11">Fermer</text>
      <rect x="190" y="0" width="130" height="30" rx="4" fill="#24242a" stroke="#00c1cd" stroke-width="1"/>
      <text x="202" y="19" fill="#00c1cd" font-size="11" font-weight="600">Générer l'audition</text>
      <rect x="330" y="0" width="168" height="30" rx="4" fill="#00c1cd"/>
      <text x="342" y="19" fill="#131316" font-size="11" font-weight="600">Insérer dans la timeline</text>
    </g>
  </g>
</svg>`;

// Focused detail mockup: the same six numeric settings in both disclosure states.
const svgVocalSettings = `<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="430" viewBox="0 0 1280 430" style="background:#131316;font-family:'Segoe UI',system-ui,sans-serif">
  <rect width="1280" height="430" fill="#131316"/>
  <text x="28" y="34" fill="#e4e8e8" font-size="18" font-weight="600">Réglages vocaux dans « Générer une voix TTS »</text>
  <text x="28" y="57" fill="#96969e" font-size="12">État initial replié; le chevron révèle six champs numériques. Toutes les valeurs initiales sont neutres.</text>

  <g transform="translate(28,78)">
    <text x="0" y="0" fill="#96969e" font-size="12" font-weight="600">FERMÉ AU PREMIER AFFICHAGE</text>
    <rect x="0" y="14" width="590" height="300" rx="8" fill="#1b1b1f" stroke="#2c2c34"/>
    <text x="20" y="52" fill="#e4e8e8" font-size="13" font-weight="600">Profil de rendu</text>
    <g transform="translate(20,64)">
      <rect x="0" y="0" width="128" height="28" rx="4" fill="#222228" stroke="#00c1cd"/>
      <text x="35" y="18" fill="#00c1cd" font-size="11" font-weight="600">Naturelle</text>
      <rect x="136" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34"/>
      <text x="163" y="18" fill="#96969e" font-size="11">Chaleureuse</text>
      <rect x="272" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34"/>
      <text x="315" y="18" fill="#96969e" font-size="11">Claire</text>
      <rect x="408" y="0" width="142" height="28" rx="4" fill="#24242a" stroke="#2c2c34"/>
      <text x="450" y="18" fill="#96969e" font-size="11">Dynamique</text>
    </g>
    <line x1="20" y1="115" x2="570" y2="115" stroke="#2c2c34"/>
    <polygon points="24,136 30,142 24,148" fill="#96969e"/>
    <text x="40" y="146" fill="#96969e" font-size="12">Réglages vocaux</text>
    <text x="20" y="188" fill="#96969e" font-size="11">Les valeurs restent cachées jusqu’au clic sur la flèche.</text>
  </g>

  <g transform="translate(662,78)">
    <text x="0" y="0" fill="#96969e" font-size="12" font-weight="600">APRÈS CLIC SUR LE CHEVRON</text>
    <rect x="0" y="14" width="590" height="300" rx="8" fill="#1b1b1f" stroke="#2c2c34"/>
    <text x="20" y="52" fill="#e4e8e8" font-size="13" font-weight="600">Profil de rendu</text>
    <g transform="translate(20,64)">
      <rect x="0" y="0" width="128" height="28" rx="4" fill="#222228" stroke="#00c1cd"/>
      <text x="35" y="18" fill="#00c1cd" font-size="11" font-weight="600">Naturelle</text>
      <rect x="136" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34"/>
      <text x="163" y="18" fill="#96969e" font-size="11">Chaleureuse</text>
      <rect x="272" y="0" width="128" height="28" rx="4" fill="#24242a" stroke="#2c2c34"/>
      <text x="315" y="18" fill="#96969e" font-size="11">Claire</text>
      <rect x="408" y="0" width="142" height="28" rx="4" fill="#24242a" stroke="#2c2c34"/>
      <text x="450" y="18" fill="#96969e" font-size="11">Dynamique</text>
    </g>
    <line x1="20" y1="115" x2="570" y2="115" stroke="#2c2c34"/>
    <polygon points="22,140 34,140 28,147" fill="#96969e"/>
    <text x="40" y="146" fill="#e4e8e8" font-size="12" font-weight="600">Réglages vocaux</text>
    <g font-size="11" fill="#96969e">
      <text x="20" y="184">Cadence · 0 %</text><text x="302" y="184">Tonalité · 0 Hz</text>
      <text x="20" y="222">Volume · 0 %</text><text x="302" y="222">Graves · 0 dB</text>
      <text x="20" y="260">Présence · 0 dB</text><text x="302" y="260">Brillance · 0 dB</text>
    </g>
    <g fill="#24242a" stroke="#2c2c34">
      <rect x="224" y="165" width="44" height="26" rx="3"/><rect x="508" y="165" width="44" height="26" rx="3"/>
      <rect x="224" y="203" width="44" height="26" rx="3"/><rect x="508" y="203" width="44" height="26" rx="3"/>
      <rect x="224" y="241" width="44" height="26" rx="3"/><rect x="508" y="241" width="44" height="26" rx="3"/>
    </g>
    <g fill="#e4e8e8" font-size="11" text-anchor="middle">
      <text x="246" y="183">0</text><text x="530" y="183">0</text>
      <text x="246" y="221">0</text><text x="530" y="221">0</text>
      <text x="246" y="259">0</text><text x="530" y="259">0</text>
    </g>
  </g>
</svg>`;

const mockupDir = path.join(dir, 'mockup');
fs.mkdirSync(mockupDir, { recursive: true });

fs.writeFileSync(path.join(mockupDir, 'mockup-audio-tts-modal-1920x1028.svg'), svgFull, 'utf-8');
fs.writeFileSync(path.join(mockupDir, 'mockup-audio-tts-compact-980x780.svg'), svgCompact, 'utf-8');
fs.writeFileSync(path.join(mockupDir, 'mockup-tts-vocal-settings-2026-11-10.svg'), svgVocalSettings, 'utf-8');

await sharp(Buffer.from(svgFull))
  .png()
  .toFile(path.join(mockupDir, 'mockup-audio-tts-modal-1920x1028.png'));

await sharp(Buffer.from(svgCompact))
  .png()
  .toFile(path.join(mockupDir, 'mockup-audio-tts-compact-980x780.png'));

await sharp(Buffer.from(svgVocalSettings))
  .png()
  .toFile(path.join(mockupDir, 'mockup-tts-vocal-settings-2026-11-10.png'));

console.log('Deterministic mockups rendered successfully: 1920x1028, 980x780, and vocal settings states.');
