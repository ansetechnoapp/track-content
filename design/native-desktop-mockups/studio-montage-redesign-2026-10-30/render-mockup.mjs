import sharp from "sharp";
import { fileURLToPath } from "node:url";
import path from "node:path";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const baselinePath = path.join(__dirname, "baseline", "user-reference.png");
const v3MockupPath = path.join(
  __dirname,
  "..",
  "studio-montage-expert-2026-10-29-v3",
  "01-montage-selection-1919x1031.png"
);
const outputPath = path.join(__dirname, "mockup", "studio-montage-redesign.png");

// 1. Extract real elements:
// Extract video frame of Mirinda experiment from v3 mockup
const portraitVideo = await sharp(v3MockupPath)
  .extract({ left: 880, top: 186, width: 204, height: 366 })
  .resize(218, 388, { fit: "cover" })
  .png()
  .toBuffer();

// Extract clip thumbnail from media bin
const mediaThumb1 = await sharp(baselinePath)
  .extract({ left: 28, top: 247, width: 44, height: 70 })
  .resize(42, 60, { fit: "cover" })
  .png()
  .toBuffer();

// Extract filmstrip thumbnail from v3 or baseline
const trackClipThumb = await sharp(v3MockupPath)
  .extract({ left: 950, top: 681, width: 950, height: 38 })
  .resize(476, 38, { fit: "cover" })
  .png()
  .toBuffer();

// Top shell (Fichier Modifier... and tab bar) from baseline (y: 0 to 72)
const topShell = await sharp(baselinePath)
  .extract({ left: 0, top: 0, width: 1919, height: 72 })
  .png()
  .toBuffer();

const W = 1919;
const H = 1027;

// Generate SVG overlay for (y: 72 to 1027)
const svgOverlay = `
<svg width="${W}" height="${H - 72}" viewBox="0 0 ${W} ${H - 72}" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="panelGrad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#212126"/>
      <stop offset="100%" stop-color="#1B1B1F"/>
    </linearGradient>
    <linearGradient id="headerGrad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#27272E"/>
      <stop offset="100%" stop-color="#202025"/>
    </linearGradient>
    <linearGradient id="accentBtn" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#00D2DF"/>
      <stop offset="100%" stop-color="#00B0BD"/>
    </linearGradient>
    <filter id="glow" x="-10%" y="-10%" width="120%" height="120%">
      <feDropShadow dx="0" dy="0" stdDeviation="3" flood-color="#00E5FF" flood-opacity="0.5"/>
    </filter>
  </defs>

  <!-- Workspace Background -->
  <rect x="0" y="0" width="${W}" height="${H - 72}" fill="#131316" />

  <!-- ======================================================== -->
  <!-- 1. STUDIO CONTEXT BAR (Header) (y: 0 to 52, relative) -->
  <!-- ======================================================== -->
  <rect x="0" y="0" width="${W}" height="52" fill="#1A1A1E" />
  <line x1="0" y1="52" x2="${W}" y2="52" stroke="#2B2B32" stroke-width="1" />

  <!-- Project Title & Dropdown -->
  <g transform="translate(18, 14)">
    <circle cx="8" cy="12" r="4" fill="#00C1CD" />
    <text x="20" y="16" fill="#F0F3F3" font-family="Segoe UI, -apple-system, sans-serif" font-size="13.5" font-weight="600">
      Expérience avec une bouteille Mirinda
    </text>
    <!-- Composition dropdown pill -->
    <rect x="290" y="0" width="168" height="25" rx="5" fill="#25252B" stroke="#35353E" stroke-width="1" />
    <text x="302" y="16" fill="#D2D6D6" font-family="Segoe UI, sans-serif" font-size="11.5">Montage des rushs</text>
    <path d="M 440 10 L 445 16 L 450 10 Z" fill="#9A9EA0" />
  </g>

  <!-- View Switcher (Segmented Control Pill) -->
  <g transform="translate(500, 12)">
    <rect x="0" y="0" width="410" height="28" rx="6" fill="#141416" stroke="#2B2B32" stroke-width="1" />
    <!-- Montage video (Active) -->
    <rect x="2" y="2" width="108" height="24" rx="5" fill="#25252C" />
    <line x1="20" y1="25" x2="92" y2="25" stroke="#00C1CD" stroke-width="2" stroke-linecap="round" />
    <text x="56" y="17" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">
      Montage vidéo
    </text>
    <!-- Frame sélectionnée -->
    <text x="175" y="17" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">
      Frame sélectionnée
    </text>
    <!-- Timeline -->
    <text x="278" y="17" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">
      Timeline
    </text>
    <!-- Texte & audio -->
    <text x="360" y="17" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">
      Texte &amp; audio
    </text>
  </g>

  <!-- Save button & status -->
  <g transform="translate(930, 14)">
    <rect x="0" y="0" width="84" height="24" rx="4" fill="#222227" stroke="#33333C" stroke-width="1" />
    <text x="42" y="16" fill="#C5CACA" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">Enregistrer</text>
    <!-- Status dot -->
    <circle cx="102" cy="12" r="3.5" fill="#4EBA7E" />
    <text x="112" y="16" fill="#929797" font-family="Segoe UI, sans-serif" font-size="11">Enregistré</text>
  </g>

  <!-- Right Actions Group -->
  <g transform="translate(1520, 11)">
    <!-- View Options icon -->
    <rect x="0" y="1" width="30" height="28" rx="4" fill="#222227" stroke="#32323A" stroke-width="1" />
    <path d="M 8 9 L 22 9 M 8 15 L 22 15 M 8 21 L 22 21" stroke="#A4A8A8" stroke-width="1.6" stroke-linecap="round" />
    <circle cx="13" cy="9" r="1.8" fill="#141416" stroke="#A4A8A8" stroke-width="1.4" />
    <circle cx="17" cy="15" r="1.8" fill="#141416" stroke="#A4A8A8" stroke-width="1.4" />
    <circle cx="12" cy="21" r="1.8" fill="#141416" stroke="#A4A8A8" stroke-width="1.4" />

    <!-- Importer des médias -->
    <rect x="38" y="1" width="138" height="28" rx="5" fill="#26262D" stroke="#383842" stroke-width="1" />
    <text x="107" y="19" fill="#E2E6E6" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="500" text-anchor="middle">
      Importer des médias
    </text>

    <!-- Exporter la timeline (Primary CTA) -->
    <rect x="184" y="0" width="168" height="30" rx="6" fill="url(#accentBtn)" />
    <text x="268" y="19" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600" text-anchor="middle">
      Exporter la timeline
    </text>
  </g>

  <!-- ======================================================== -->
  <!-- 2. CENTRAL THREE PANELS (y: 60 to 550, relative) -->
  <!-- Total height: 490px -->
  <!-- ======================================================== -->

  <!-- A. LEFT PANEL: MEDIAS / SEQUENCES / BIBLIOTHEQUE (x: 14, width: 420) -->
  <g transform="translate(14, 60)">
    <!-- Panel Body -->
    <rect x="0" y="0" width="420" height="490" rx="8" fill="url(#panelGrad)" stroke="#2B2B32" stroke-width="1" />
    <!-- Panel Header Bar -->
    <path d="M 0 8 Q 0 0 8 0 L 412 0 Q 420 0 420 8 L 420 38 L 0 38 Z" fill="url(#headerGrad)" />
    <line x1="0" y1="38" x2="420" y2="38" stroke="#2C2C34" stroke-width="1" />

    <!-- Tabs inside Header -->
    <text x="44" y="23" fill="#888892" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Séquences</text>
    <text x="135" y="23" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600" text-anchor="middle">Médias</text>
    <line x1="95" y1="37" x2="175" y2="37" stroke="#00C1CD" stroke-width="2.5" stroke-linecap="round" />
    <text x="240" y="23" fill="#888892" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">Bibliothèque</text>

    <!-- Sub-header bar inside Medias tab -->
    <rect x="0" y="39" width="420" height="34" fill="#1C1C20" />
    <line x1="0" y1="73" x2="420" y2="73" stroke="#27272F" stroke-width="1" />
    <text x="16" y="60" fill="#787882" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="700" letter-spacing="0.5">
      SOURCES DU PROJET (2)
    </text>
    <!-- + Importer pill button -->
    <rect x="320" y="44" width="86" height="23" rx="4" fill="#26262E" stroke="#363640" stroke-width="1" />
    <text x="357" y="59" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600" text-anchor="middle">
      + Importer ▾
    </text>

    <!-- Media Card 1: Snaptik Video -->
    <g transform="translate(12, 84)">
      <rect x="0" y="0" width="396" height="74" rx="6" fill="#24242A" stroke="#34343E" stroke-width="1" />
      <!-- Placeholder for real thumb (left: 8, top: 7, w: 42, h: 60) -->
      <rect x="8" y="7" width="42" height="60" rx="4" fill="#141418" stroke="#40404C" stroke-width="1" />
      <!-- Duration pill overlay on thumb -->
      <rect x="12" y="52" width="34" height="12" rx="2" fill="#000000" fill-opacity="0.8" />
      <text x="29" y="61" fill="#FFFFFF" font-family="Segoe UI, monospace" font-size="8" text-anchor="middle">02:35</text>
      <!-- Title & Details -->
      <text x="60" y="26" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">
        snaptik_7688080020069240086_v3.mp4
      </text>
      <!-- Badges -->
      <rect x="60" y="37" width="46" height="16" rx="3" fill="#143238" />
      <text x="83" y="49" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700" text-anchor="middle">VIDÉO</text>
      <text x="114" y="49" fill="#888892" font-family="Segoe UI, sans-serif" font-size="10.5">155.367 s · 1080×1920 · 30 fps</text>
    </g>

    <!-- Media Card 2: Voiceover Audio -->
    <g transform="translate(12, 166)">
      <rect x="0" y="0" width="396" height="74" rx="6" fill="#24242A" stroke="#303038" stroke-width="1" />
      <!-- Thumbnail box -->
      <rect x="8" y="7" width="42" height="60" rx="4" fill="#162230" stroke="#2C3D52" stroke-width="1" />
      <!-- Waveform icon inside thumb -->
      <path d="M 16 37 L 20 25 L 24 48 L 28 30 L 32 44 L 36 34 L 40 40 L 44 37" stroke="#3898E0" stroke-width="1.8" stroke-linecap="round" fill="none" />
      <rect x="12" y="52" width="34" height="12" rx="2" fill="#000000" fill-opacity="0.8" />
      <text x="29" y="61" fill="#FFFFFF" font-family="Segoe UI, monospace" font-size="8" text-anchor="middle">00:05</text>
      <!-- Title & Details -->
      <text x="60" y="26" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="12" font-weight="600">
        track-content-voiceover-8f4aa060-3d17-40d2-88...
      </text>
      <!-- Badges -->
      <rect x="60" y="37" width="46" height="16" rx="3" fill="#182A40" />
      <text x="83" y="49" fill="#4BA3E8" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700" text-anchor="middle">AUDIO</text>
      <text x="114" y="49" fill="#888892" font-family="Segoe UI, sans-serif" font-size="10.5">5.000 s · 48 kHz · Stéréo</text>
    </g>

    <!-- Dropzone hint in empty area -->
    <g transform="translate(12, 250)">
      <rect x="0" y="0" width="396" height="224" rx="6" fill="#18181C" stroke="#2A2A32" stroke-width="1" stroke-dasharray="4 4" />
      <circle cx="198" cy="100" r="18" fill="#222228" />
      <path d="M 198 92 L 198 108 M 190 100 L 206 100" stroke="#686874" stroke-width="2" stroke-linecap="round" />
      <text x="198" y="132" fill="#6E6E7A" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">
        Glissez-déposez des fichiers ici
      </text>
      <text x="198" y="148" fill="#52525C" font-family="Segoe UI, sans-serif" font-size="10" text-anchor="middle">
        MP4, MOV, PNG, JPG, MP3, WAV
      </text>
    </g>
  </g>

  <!-- B. CENTER PANEL: APERCU DU MONTAGE (x: 444, width: 880) -->
  <g transform="translate(444, 60)">
    <!-- Panel Body -->
    <rect x="0" y="0" width="880" height="490" rx="8" fill="url(#panelGrad)" stroke="#2B2B32" stroke-width="1" />
    <!-- Panel Header Bar -->
    <path d="M 0 8 Q 0 0 8 0 L 872 0 Q 880 0 880 8 L 880 38 L 0 38 Z" fill="url(#headerGrad)" />
    <line x1="0" y1="38" x2="880" y2="38" stroke="#2C2C34" stroke-width="1" />

    <!-- Header Title & Resolution Tag -->
    <text x="18" y="24" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="600">
      Aperçu du montage
    </text>
    <rect x="142" y="11" width="76" height="18" rx="4" fill="#2A2A32" stroke="#383844" stroke-width="1" />
    <text x="180" y="24" fill="#00C1CD" font-family="Segoe UI, monospace" font-size="10" font-weight="600" text-anchor="middle">
      576 × 1024
    </text>

    <!-- Header right buttons: Fullscreen, Share -->
    <rect x="800" y="7" width="28" height="24" rx="4" fill="#24242A" stroke="#34343E" stroke-width="1" />
    <path d="M 808 13 L 808 17 M 808 13 L 812 13 M 820 25 L 820 21 M 820 25 L 816 25" stroke="#A0A5A5" stroke-width="1.4" />
    <rect x="836" y="7" width="28" height="24" rx="4" fill="#24242A" stroke="#34343E" stroke-width="1" />
    <circle cx="846" cy="19" r="2" fill="#00C1CD" />
    <circle cx="854" cy="14" r="2" fill="#00C1CD" />
    <circle cx="854" cy="24" r="2" fill="#00C1CD" />
    <line x1="846" y1="19" x2="854" y2="14" stroke="#00C1CD" stroke-width="1.2" />
    <line x1="846" y1="19" x2="854" y2="24" stroke="#00C1CD" stroke-width="1.2" />

    <!-- Cinema Viewport Canvas -->
    <rect x="10" y="44" width="860" height="398" rx="4" fill="#0A0A0D" stroke="#1E1E24" stroke-width="1" />

    <!-- Phone Bezel / Frame around portrait video (centered in canvas) -->
    <!-- Video width: 218, height: 388 -> x center: 10 + (860 - 218)/2 = 331 -->
    <rect x="329" y="48" width="222" height="392" rx="4" fill="#000000" stroke="#33333E" stroke-width="2" />

    <!-- Transport Bar (at bottom of center panel, y: 446 to 486) -->
    <rect x="0" y="446" width="880" height="44" rx="0" fill="#1C1C21" />
    <line x1="0" y1="446" x2="880" y2="446" stroke="#282830" stroke-width="1" />

    <!-- Play button -->
    <circle cx="34" cy="468" r="14" fill="#2B2B33" stroke="#3D3D48" stroke-width="1" />
    <polygon points="31,462 40,468 31,474" fill="#00E5FF" />
    <!-- Stop button -->
    <rect x="58" y="460" width="16" height="16" rx="2" fill="#2B2B33" stroke="#383842" stroke-width="1" />
    <rect x="62" y="464" width="8" height="8" fill="#A0A5A5" />

    <!-- Seek slider: this is the existing playhead control, not volume -->
    <line x1="94" y1="468" x2="370" y2="468" stroke="#32323C" stroke-width="4" stroke-linecap="round" />
    <line x1="94" y1="468" x2="316" y2="468" stroke="#00C1CD" stroke-width="4" stroke-linecap="round" />
    <circle cx="316" cy="468" r="5" fill="#FFFFFF" />

    <!-- Timecode display (Monospace) -->
    <rect x="390" y="456" width="190" height="24" rx="4" fill="#141418" stroke="#2C2C34" stroke-width="1" />
    <text x="485" y="472" font-family="Segoe UI, Consolas, monospace" font-size="11.5" text-anchor="middle">
      <tspan fill="#00E5FF" font-weight="600">02:05.366</tspan>
      <tspan fill="#666670"> / </tspan>
      <tspan fill="#A0A5A5">02:35.366</tspan>
    </text>

    <!-- Fullscreen toggle on right of transport -->
    <rect x="836" y="456" width="28" height="24" rx="4" fill="#24242A" stroke="#34343E" stroke-width="1" />
    <path d="M 843 462 L 843 465 M 843 462 L 846 462 M 857 474 L 857 471 M 857 474 L 854 474" stroke="#A0A5A5" stroke-width="1.4" />
  </g>

  <!-- C. RIGHT PANEL: INSPECTEUR (x: 1334, width: 571) -->
  <g transform="translate(1334, 60)">
    <!-- Panel Body -->
    <rect x="0" y="0" width="571" height="490" rx="8" fill="url(#panelGrad)" stroke="#2B2B32" stroke-width="1" />
    <!-- Panel Header Bar -->
    <path d="M 0 8 Q 0 0 8 0 L 563 0 Q 571 0 571 8 L 571 38 L 0 38 Z" fill="url(#headerGrad)" />
    <line x1="0" y1="38" x2="571" y2="38" stroke="#2C2C34" stroke-width="1" />

    <!-- Title -->
    <text x="18" y="24" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="600">
      Inspecteur
    </text>
    <!-- Partager selection button in header -->
    <rect x="425" y="7" width="134" height="24" rx="4" fill="#26262E" stroke="#383844" stroke-width="1" />
    <text x="492" y="23" fill="#D2D6D6" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">
      Partager cette sélection
    </text>

    <!-- Selected Clip Card -->
    <g transform="translate(14, 50)">
      <rect x="0" y="0" width="543" height="42" rx="6" fill="#1C1C22" stroke="#2A2A34" stroke-width="1" />
      <rect x="10" y="10" width="22" height="22" rx="3" fill="#143238" />
      <polygon points="17,16 24,21 17,26" fill="#00C1CD" />
      <text x="40" y="24" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600">
        snaptik_7688080020069240086_v3.mp4
      </text>
      <text x="40" y="36" fill="#888892" font-family="Segoe UI, sans-serif" font-size="9.5">
        Clip sélectionné · Piste 4
      </text>
    </g>

    <!-- Context share notice pill -->
    <g transform="translate(14, 100)">
      <rect x="0" y="0" width="543" height="28" rx="4" fill="#16261E" stroke="#20402E" stroke-width="1" />
      <circle cx="16" cy="14" r="3.5" fill="#4EBA7E" />
      <text x="28" y="18" fill="#78CCA0" font-family="Segoe UI, sans-serif" font-size="11">
        Contexte copié — colle-le dans ton agent
      </text>
      <text x="470" y="18" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11" text-decoration="underline">
        Ouvrir le dossier ↗
      </text>
    </g>

    <!-- Property Section: BORNES TEMPORELLES -->
    <g transform="translate(14, 142)">
      <rect x="0" y="0" width="543" height="175" rx="6" fill="#202026" stroke="#2C2C36" stroke-width="1" />
      <!-- Section title -->
      <rect x="0" y="0" width="543" height="30" rx="6" fill="#25252D" />
      <text x="14" y="20" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="700" letter-spacing="0.5">
        BORNES TEMPORELLES DU CLIP
      </text>

      <!-- Row 1: Position timeline -->
      <g transform="translate(16, 42)">
        <text x="0" y="17" fill="#B0B5B5" font-family="Segoe UI, sans-serif" font-size="11.5">Position timeline</text>
        <rect x="240" y="0" width="130" height="26" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="305" y="18" fill="#F0F4F4" font-family="Segoe UI, monospace" font-size="11.5" text-anchor="middle">105.200 s</text>
      </g>

      <!-- Row 2: Entrée source -->
      <g transform="translate(16, 76)">
        <text x="0" y="17" fill="#B0B5B5" font-family="Segoe UI, sans-serif" font-size="11.5">Entrée source</text>
        <rect x="240" y="0" width="130" height="26" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="305" y="18" fill="#F0F4F4" font-family="Segoe UI, monospace" font-size="11.5" text-anchor="middle">105.200 s</text>
      </g>

      <!-- Row 3: Durée -->
      <g transform="translate(16, 110)">
        <text x="0" y="17" fill="#B0B5B5" font-family="Segoe UI, sans-serif" font-size="11.5">Durée</text>
        <rect x="240" y="0" width="130" height="26" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="305" y="18" fill="#F0F4F4" font-family="Segoe UI, monospace" font-size="11.5" text-anchor="middle">40.200 s</text>
      </g>

      <!-- Apply button -->
      <g transform="translate(16, 142)">
        <rect x="0" y="0" width="511" height="26" rx="4" fill="#282832" stroke="#3C3C4A" stroke-width="1" />
        <text x="255" y="17" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600" text-anchor="middle">
          Appliquer les bornes
        </text>
      </g>
    </g>

    <!-- Property Section: CADRAGE & TRANSFORM -->
    <g transform="translate(14, 328)">
      <rect x="0" y="0" width="543" height="148" rx="6" fill="#202026" stroke="#2C2C36" stroke-width="1" />
      <rect x="0" y="0" width="543" height="30" rx="6" fill="#25252D" />
      <text x="14" y="20" fill="#A0A5A5" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="700" letter-spacing="0.5">
        CADRAGE &amp; TRANSFORMATION
      </text>

      <g transform="translate(16, 42)">
        <text x="0" y="17" fill="#B0B5B5" font-family="Segoe UI, sans-serif" font-size="11.5">Échelle</text>
        <rect x="240" y="0" width="130" height="24" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="305" y="16" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">100 %</text>
      </g>
      <g transform="translate(16, 74)">
        <text x="0" y="17" fill="#B0B5B5" font-family="Segoe UI, sans-serif" font-size="11.5">Position X / Y</text>
        <rect x="240" y="0" width="60" height="24" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="270" y="16" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">0 px</text>
        <rect x="310" y="0" width="60" height="24" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="340" y="16" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">0 px</text>
      </g>
      <g transform="translate(16, 106)">
        <text x="0" y="17" fill="#B0B5B5" font-family="Segoe UI, sans-serif" font-size="11.5">Opacité</text>
        <rect x="240" y="0" width="130" height="24" rx="4" fill="#16161A" stroke="#363640" stroke-width="1" />
        <text x="305" y="16" fill="#F0F4F4" font-family="Segoe UI, sans-serif" font-size="11.5" text-anchor="middle">100 %</text>
      </g>
    </g>
  </g>

  <!-- ======================================================== -->
  <!-- 3. TIMELINE PANEL (y: 560 to 955, relative) -->
  <!-- Total height: 395px -->
  <!-- ======================================================== -->
  <g transform="translate(14, 560)">
    <!-- Main Timeline Container -->
    <rect x="0" y="0" width="1891" height="390" rx="8" fill="#16161A" stroke="#2C2C34" stroke-width="1" />

    <!-- Timeline Toolbar (height: 38px) -->
    <path d="M 0 8 Q 0 0 8 0 L 1883 0 Q 1891 0 1891 8 L 1891 38 L 0 38 Z" fill="#1F1F25" />
    <line x1="0" y1="38" x2="1891" y2="38" stroke="#2B2B33" stroke-width="1" />

    <!-- Left tools cluster -->
    <g transform="translate(12, 6)">
      <!-- + Piste button -->
      <rect x="0" y="0" width="68" height="26" rx="4" fill="#282832" stroke="#3C3C4A" stroke-width="1" />
      <text x="34" y="17" fill="#E0E5E5" font-family="Segoe UI, sans-serif" font-size="11" font-weight="600" text-anchor="middle">
        + Piste
      </text>

      <line x1="80" y1="4" x2="80" y2="22" stroke="#34343E" stroke-width="1" />

      <!-- Selection tool (Active with turquoise fill) -->
      <rect x="92" y="0" width="28" height="26" rx="4" fill="#143238" stroke="#00C1CD" stroke-width="1" />
      <polygon points="101,7 101,19 105,15 109,21 112,19 108,13 113,13" fill="#00E5FF" />

      <!-- Razor / Cutter tool -->
      <rect x="126" y="0" width="28" height="26" rx="4" fill="#222228" stroke="#32323C" stroke-width="1" />
      <text x="140" y="18" fill="#A0A5A5" font-family="Segoe UI, sans-serif" font-size="13" text-anchor="middle">✂</text>

      <!-- Split at playhead (||->) -->
      <rect x="160" y="0" width="32" height="26" rx="4" fill="#222228" stroke="#32323C" stroke-width="1" />
      <text x="176" y="17" fill="#A0A5A5" font-family="Segoe UI, monospace" font-size="10.5" font-weight="600" text-anchor="middle">||→</text>

      <!-- Active Playhead Timecode badge -->
      <rect x="202" y="0" width="86" height="26" rx="4" fill="#121216" stroke="#2D2D38" stroke-width="1" />
      <text x="245" y="17" fill="#00E5FF" font-family="Segoe UI, Consolas, monospace" font-size="11.5" font-weight="600" text-anchor="middle">
        125.367 s
      </text>

      <!-- Playhead jump right -->
      <rect x="296" y="0" width="28" height="26" rx="4" fill="#222228" stroke="#32323C" stroke-width="1" />
      <text x="310" y="17" fill="#A0A5A5" font-family="Segoe UI, monospace" font-size="11" text-anchor="middle">|→</text>
    </g>

    <!-- Right tools cluster -->
    <g transform="translate(1450, 6)">
      <!-- Magnet toggle (Active) -->
      <rect x="0" y="0" width="28" height="26" rx="4" fill="#143238" stroke="#00C1CD" stroke-width="1" />
      <text x="14" y="18" fill="#00E5FF" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">🧲</text>

      <!-- Link tracks toggle -->
      <rect x="34" y="0" width="28" height="26" rx="4" fill="#222228" stroke="#32323C" stroke-width="1" />
      <text x="48" y="18" fill="#A0A5A5" font-family="Segoe UI, sans-serif" font-size="12" text-anchor="middle">🔗</text>

      <!-- Zoom controls -->
      <text x="80" y="17" fill="#A0A5A5" font-family="Segoe UI, sans-serif" font-size="13">🔍</text>
      <!-- Zoom slider -->
      <line x1="102" y1="13" x2="202" y2="13" stroke="#2F2F3B" stroke-width="4" stroke-linecap="round" />
      <line x1="102" y1="13" x2="148" y2="13" stroke="#00C1CD" stroke-width="4" stroke-linecap="round" />
      <circle cx="148" cy="13" r="5" fill="#FFFFFF" />
      <text x="214" y="17" fill="#A0A5A5" font-family="Segoe UI, sans-serif" font-size="13">🔎</text>

      <!-- Fit button -->
      <rect x="240" y="0" width="28" height="26" rx="4" fill="#222228" stroke="#32323C" stroke-width="1" />
      <text x="254" y="17" fill="#A0A5A5" font-family="Segoe UI, sans-serif" font-size="11" text-anchor="middle">⛶</text>

      <!-- Selection de passages -->
      <rect x="280" y="0" width="144" height="26" rx="5" fill="#26262E" stroke="#383844" stroke-width="1" />
      <text x="352" y="17" fill="#D0D5D5" font-family="Segoe UI, sans-serif" font-size="11" font-weight="500" text-anchor="middle">
        Sélection de passages
      </text>
    </g>

    <!-- Timeline Ruler (height: 24px, y: 38 to 62) -->
    <rect x="0" y="38" width="1891" height="24" fill="#18181E" />
    <line x1="0" y1="62" x2="1891" y2="62" stroke="#2B2B33" stroke-width="1" />

    <!-- Ruler Track-header area background -->
    <rect x="0" y="38" width="148" height="24" fill="#1C1C22" stroke="#2B2B33" stroke-width="1" />
    <text x="20" y="54" fill="#6E6E78" font-family="Segoe UI, sans-serif" font-size="10" font-weight="700">PISTES</text>

    <!-- Timecode markers & ticks (x: 148 to 1891) -->
    <g transform="translate(148, 38)">
      ${[
        { s: "00:20.000", x: 20 },
        { s: "00:30.000", x: 135 },
        { s: "00:40.000", x: 250 },
        { s: "00:50.000", x: 365 },
        { s: "01:00.000", x: 480 },
        { s: "01:10.000", x: 595 },
        { s: "01:20.000", x: 710 },
        { s: "01:30.000", x: 825 },
        { s: "01:40.000", x: 940 },
        { s: "01:50.000", x: 1055 },
        { s: "02:00.000", x: 1170 },
        { s: "02:10.000", x: 1285 },
        { s: "02:20.000", x: 1400 },
        { s: "02:30.000", x: 1515 },
        { s: "02:35.367", x: 1620 },
      ]
        .map(
          (m) => `
        <line x1="${m.x}" y1="16" x2="${m.x}" y2="24" stroke="#484854" stroke-width="1.2" />
        <line x1="${m.x + 57}" y1="20" x2="${m.x + 57}" y2="24" stroke="#32323C" stroke-width="1" />
        <text x="${m.x + 2}" y="14" fill="#888894" font-family="Segoe UI, Consolas, monospace" font-size="9.5">${m.s}</text>
      `
        )
        .join("")}
    </g>

    <!-- Track Lanes Body (y: 62 to 390, height: 328px) -->
    ${[
      { id: "Piste 1", y: 62, empty: true, icon: "🎬" },
      { id: "Piste 2", y: 128, empty: true, icon: "🖼️" },
      { id: "Piste 3", y: 194, empty: true, icon: "💬" },
      { id: "Piste 4", y: 260, empty: false, icon: "🎞️" },
    ]
      .map(
        (t) => `
      <g transform="translate(0, ${t.y})">
        <!-- Track lane background -->
        <rect x="0" y="0" width="1891" height="66" fill="${t.y % 132 === 0 ? "#141418" : "#16161B"}" />
        <line x1="0" y1="66" x2="1891" y2="66" stroke="#25252E" stroke-width="1" />

        <!-- Track Header (Left) -->
        <rect x="0" y="0" width="148" height="66" fill="#1B1B22" stroke="#2A2A34" stroke-width="1" />
        <!-- Drag grip -->
        <text x="8" y="38" fill="#5A5A66" font-family="Segoe UI, sans-serif" font-size="12">⠿</text>
        <!-- Lock -->
        <text x="24" y="37" fill="#888892" font-family="Segoe UI, sans-serif" font-size="11">🔒</text>
        <!-- Eye -->
        <text x="42" y="37" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="11">👁</text>
        <!-- Audio -->
        <text x="60" y="37" fill="#00C1CD" font-family="Segoe UI, sans-serif" font-size="11">🔊</text>
        <!-- Track Name -->
        <text x="82" y="38" fill="#E0E5E5" font-family="Segoe UI, sans-serif" font-size="11.5" font-weight="600">${t.id}</text>
      </g>
    `
      )
      .join("")}

    <!-- Clips on Track 4 (y: 262, height: 62px) -->
    <g transform="translate(154, 262)">
      <!-- Unselected Clip 1 -->
      <rect x="0" y="2" width="180" height="58" rx="4" fill="#182E33" stroke="#00C1CD" stroke-width="1" stroke-opacity="0.4" />
      <path d="M 0 6 Q 0 2 4 2 L 176 2 Q 180 2 180 6 L 180 18 L 0 18 Z" fill="#00C1CD" fill-opacity="0.8" />
      <text x="8" y="14" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700">VIDÉO · Plan 1</text>

      <!-- Unselected Clip 2 -->
      <rect x="184" y="2" width="240" height="58" rx="4" fill="#182E33" stroke="#00C1CD" stroke-width="1" stroke-opacity="0.4" />
      <path d="M 184 6 Q 184 2 188 2 L 420 2 Q 424 2 424 6 L 424 18 L 184 18 Z" fill="#00C1CD" fill-opacity="0.8" />
      <text x="192" y="14" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700">VIDÉO · Plan 2</text>

      <!-- Unselected Clip 3 -->
      <rect x="428" y="2" width="280" height="58" rx="4" fill="#182E33" stroke="#00C1CD" stroke-width="1" stroke-opacity="0.4" />
      <path d="M 428 6 Q 428 2 432 2 L 704 2 Q 708 2 708 6 L 708 18 L 428 18 Z" fill="#00C1CD" fill-opacity="0.8" />
      <text x="436" y="14" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700">VIDÉO · Plan 3</text>

      <!-- Unselected Clip 4 -->
      <rect x="712" y="2" width="418" height="58" rx="4" fill="#182E33" stroke="#00C1CD" stroke-width="1" stroke-opacity="0.4" />
      <path d="M 712 6 Q 712 2 716 2 L 1126 2 Q 1130 2 1130 6 L 1130 18 L 712 18 Z" fill="#00C1CD" fill-opacity="0.8" />
      <text x="720" y="14" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700">VIDÉO · snaptik_7688080020069240086_v3.mp4</text>

      <!-- SELECTED CLIP (Active, with turquoise glow and handles) -->
      <g filter="url(#glow)">
        <rect x="1136" y="2" width="478" height="58" rx="4" fill="#18363D" stroke="#00E5FF" stroke-width="2" />
      </g>
      <path d="M 1136 6 Q 1136 2 1140 2 L 1610 2 Q 1614 2 1614 6 L 1614 18 L 1136 18 Z" fill="#00E5FF" />
      <text x="1144" y="14" fill="#052427" font-family="Segoe UI, sans-serif" font-size="9.5" font-weight="800">
        VIDÉO · snaptik_7688080020069240086_v3.mp4 (Sélectionné)
      </text>

      <!-- Corner resize handles on selected clip -->
      <rect x="1134" y="22" width="4" height="18" rx="2" fill="#FFFFFF" />
      <rect x="1612" y="22" width="4" height="18" rx="2" fill="#FFFFFF" />

      <!-- Subsequent clip -->
      <rect x="1618" y="2" width="112" height="58" rx="4" fill="#182E33" stroke="#00C1CD" stroke-width="1" stroke-opacity="0.4" />
      <path d="M 1618 6 Q 1618 2 1622 2 L 1726 2 Q 1730 2 1730 6 L 1730 18 L 1618 18 Z" fill="#00C1CD" fill-opacity="0.8" />
      <text x="1626" y="14" fill="#06282B" font-family="Segoe UI, sans-serif" font-size="9" font-weight="700">VIDÉO · Fin</text>
    </g>

    <!-- Vertical Playhead Line -->
    <g transform="translate(1530, 38)">
      <polygon points="0,0 6,10 -6,10" fill="#FFFFFF" />
      <polygon points="0,0 5,8 -5,8" fill="#00E5FF" />
      <line x1="0" y1="8" x2="0" y2="340" stroke="#FFFFFF" stroke-width="1.5" />
    </g>
  </g>
</svg>
`;

const svgBuffer = Buffer.from(svgOverlay);
const renderedSvg = await sharp(svgBuffer).png().toBuffer();

// Composite final mockup image
await sharp({
  create: {
    width: W,
    height: H,
    channels: 4,
    background: { r: 19, g: 19, b: 22, alpha: 1 },
  },
})
  .composite([
    // 1. Top shell preserved from baseline
    { input: topShell, left: 0, top: 0 },
    // 2. The main SVG layout (header, 3 panels, timeline)
    { input: renderedSvg, left: 0, top: 72 },
    // 3. Extracted real portrait video placed centered in middle panel canvas
    // Canvas is at x: 444 + 10 = 454. Phone frame is at x: 444 + 329 = 773, y: 72 + 60 + 48 = 180.
    // Video inside phone frame: left: 775, top: 182
    { input: portraitVideo, left: 775, top: 182 },
    // 4. Extracted real thumbnail placed in media card 1
    // Left panel media card 1 thumb: x: 14 + 12 + 8 = 34, y: 72 + 60 + 84 + 7 = 223
    { input: mediaThumb1, left: 34, top: 223 },
    // 5. Filmstrip thumbnails inside the selected clip on track 4
    // Track 4 selected clip: x: 14 + 154 + 1136 = 1304, y: 72 + 560 + 262 + 20 = 914
    { input: trackClipThumb, left: 1305, top: 914 },
  ])
  .png()
  .toFile(outputPath);

console.log(`Updated mockup generated at: ${outputPath}`);
