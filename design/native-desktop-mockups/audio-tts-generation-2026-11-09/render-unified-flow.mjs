import sharp from 'sharp';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const mockupDir = path.join(here, 'mockup');
const basePath = path.join(mockupDir, 'mockup-audio-tts-modal-1920x1028.svg');
const base = await readFile(basePath, 'utf8');
const modalMarker = '  <!-- 7. MODAL WINDOW';
const modalStart = base.indexOf(modalMarker);
const svgEnd = base.lastIndexOf('</svg>');
if (modalStart < 0 || svgEnd < modalStart) {
  throw new Error('La scène de référence ne contient pas le marqueur attendu pour la modale.');
}
const shell = base.slice(0, modalStart);

const colors = {
  panel: '#1b1b1f',
  titleBar: '#222228',
  raised: '#24242a',
  selected: '#28282e',
  input: '#16161a',
  border: '#2c2c34',
  text: '#e4e8e8',
  muted: '#96969e',
  disabled: '#64646c',
  accent: '#00c1cd',
  green: '#5ba47e',
};

function check(x, y, color) {
  return `<path d="M${x} ${y} l5 5 l9 -11" fill="none" stroke="${color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`;
}

function step(index, label, x, state) {
  const completed = state === 'complete';
  const active = state === 'active';
  const stroke = active ? colors.accent : completed ? colors.green : colors.border;
  const fill = active ? '#17373a' : completed ? '#25352d' : colors.raised;
  const foreground = active ? colors.accent : completed ? colors.green : colors.muted;
  const mark = completed
    ? check(x + 4, 65, colors.green)
    : `<text x="${x + 8}" y="68" fill="${foreground}" font-size="9" font-weight="700">${index}</text>`;
  return `<circle cx="${x + 10}" cy="64" r="9" fill="${fill}" stroke="${stroke}"/>
    ${mark}
    <text x="${x + 25}" y="68" fill="${foreground}" font-size="10"${active ? ' font-weight="600"' : ''}>${label}</text>`;
}

function voiceRows() {
  const rows = [
    ['Vivienne · défaut', 'France · Féminine · fr-FR', true],
    ['Rémy', 'France · Masculine · fr-FR', false],
    ['Denise', 'France · Féminine · fr-FR', false],
    ['Ariane', 'Suisse romande · Féminine · fr-CH', false],
    ['Charline', 'Belgique · Féminine · fr-BE', false],
  ];
  return rows.map(([name, detail, selected], index) => {
    const y = 354 + index * 19;
    const active = Boolean(selected);
    return `<rect x="22" y="${y}" width="536" height="19" fill="${active ? colors.selected : 'transparent'}"/>
      <circle cx="34" cy="${y + 9.5}" r="4.5" fill="${active ? colors.accent : 'transparent'}" stroke="${active ? colors.accent : colors.muted}"/>
      <text x="48" y="${y + 13}" fill="${active ? colors.accent : colors.text}" font-size="10"${active ? ' font-weight="600"' : ''}>${name}</text>
      <text x="220" y="${y + 13}" fill="${colors.muted}" font-size="9">${detail}</text>`;
  }).join('\n');
}

function resultCard(kind) {
  if (kind === 'test') {
    return `<text x="20" y="565" fill="${colors.muted}" font-size="10">L’audition sert à valider la voix. Elle ne peut pas être insérée dans la timeline.</text>
      <text x="20" y="584" fill="${colors.muted}" font-size="10">Après validation, le texte complet et les réglages resteront disponibles.</text>`;
  }

  const audition = kind === 'voice-approved';
  const awaitingReview = kind === 'narration-review';
  const title = audition
    ? '✓ Audition écoutée et voix validée · Vivienne · 8,4 s'
    : awaitingReview
      ? 'Narration générée · écoute complète requise pour la valider'
      : '✓ Narration complète écoutée et validée · 18,4 s';
  const audioLabel = audition ? 'Test vocal · exemple synthétique' : 'Narration · exemple synthétique';
  const duration = audition ? '8,4 / 8,4 s' : awaitingReview ? '0,0 / 18,4 s' : '18,4 / 18,4 s';
  return `<rect x="20" y="556" width="540" height="108" rx="4" fill="${colors.input}" stroke="${colors.border}"/>
    <text x="30" y="574" fill="${awaitingReview ? colors.accent : colors.green}" font-size="10" font-weight="600">${title}</text>
    <text x="30" y="590" fill="${colors.muted}" font-size="9">${audioLabel}</text>
    <rect x="30" y="599" width="56" height="22" rx="3" fill="${colors.raised}" stroke="${colors.border}"/>
    <text x="46" y="614" fill="${colors.text}" font-size="9">Lire</text>
    <rect x="92" y="599" width="82" height="22" rx="3" fill="${colors.raised}" stroke="${colors.border}"/>
    <text x="103" y="614" fill="${colors.text}" font-size="9">Recommencer</text>
    <line x1="184" y1="610" x2="474" y2="610" stroke="${awaitingReview ? colors.border : colors.accent}" stroke-width="3" stroke-linecap="round"/>
    <circle cx="${awaitingReview ? 184 : 474}" cy="610" r="4" fill="${awaitingReview ? colors.muted : colors.accent}"/>
    <text x="482" y="614" fill="${colors.muted}" font-size="8">${duration}</text>
    <rect x="30" y="634" width="244" height="24" rx="3" fill="${colors.raised}" stroke="${awaitingReview ? colors.border : colors.green}"/>
    ${awaitingReview ? '' : check(40, 644, colors.green)}
    <text x="60" y="650" fill="${awaitingReview ? colors.muted : colors.green}" font-size="9" font-weight="600">${awaitingReview ? 'Écoute complète requise pour valider' : 'Écoutée et validée'}</text>`;
}

function modal(kind) {
  const first = kind === 'test';
  const approved = kind === 'voice-approved';
  const awaitingReview = kind === 'narration-review';
  const complete = kind === 'narration-ready';
  const text = kind === 'test'
    ? `<text x="30" y="157" fill="${colors.disabled}" font-size="10">Colle le texte complet de ta narration…</text>`
    : `<text x="30" y="154" fill="${colors.text}" font-size="10">L’enquête balistique confirme le tir de 25 douilles de calibre 7,65 mm.</text>
      <text x="30" y="171" fill="${colors.text}" font-size="10">En 2026, les experts examinent toujours les relevés horodatés de la scène.</text>`;
  const count = first ? '0 / 20 000 caractères · 0 mots' : '146 / 20 000 caractères · 24 mots · exemple synthétique';
  const stageState = kind === 'test'
    ? [step(1, 'Tester la voix', 24, 'active'), step(2, 'Narration complète', 205, 'pending'), step(3, 'Timeline', 405, 'pending')]
    : approved || awaitingReview
      ? [step(1, 'Voix validée', 24, 'complete'), step(2, 'Générer la narration', 205, 'active'), step(3, 'Timeline', 405, 'pending')]
      : [step(1, 'Voix validée', 24, 'complete'), step(2, 'Narration validée', 205, 'complete'), step(3, 'Insérer', 405, 'active')];
  const status = first
    ? `<text x="20" y="550" fill="${colors.muted}" font-size="10">Voix à valider · choisis une voix puis lance un test.</text>`
    : awaitingReview
      ? `<text x="20" y="550" fill="${colors.accent}" font-size="10" font-weight="600">La narration est prête · écoute-la en entier pour la valider.</text>`
      : approved
      ? `<text x="20" y="550" fill="${colors.green}" font-size="10" font-weight="600">Voix approuvée pour ce projet et ces réglages.</text>`
      : `<text x="20" y="550" fill="${colors.green}" font-size="10" font-weight="600">Narration prête à insérer · résultat complet validé.</text>`;
  const primary = first
    ? `<rect x="240" y="690" width="142" height="28" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
       <text x="269" y="708" fill="${colors.disabled}" font-size="10" font-weight="600">Tester la voix</text>`
    : approved
      ? `<rect x="240" y="690" width="170" height="28" rx="4" fill="${colors.accent}"/>
         <text x="258" y="708" fill="#131316" font-size="10" font-weight="600">Générer la narration</text>`
      : awaitingReview
        ? `<rect x="240" y="690" width="170" height="28" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
           <text x="258" y="708" fill="${colors.text}" font-size="10" font-weight="600">Régénérer la narration</text>`
        : '';
  const insert = complete
    ? `<rect x="420" y="690" width="140" height="28" rx="4" fill="${colors.accent}"/>
       <text x="434" y="708" fill="#131316" font-size="10" font-weight="600">Insérer dans la timeline</text>`
    : `<rect x="420" y="690" width="140" height="28" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
       <text x="434" y="708" fill="${colors.disabled}" font-size="10">Insérer dans la timeline</text>`;

  return `  <!-- 7. Proposed unified TTS workflow: ${kind} -->
  <g transform="translate(670, 140)" filter="url(#shadow)">
    <rect x="0" y="0" width="580" height="730" rx="8" fill="${colors.panel}" stroke="${colors.border}" stroke-width="1.5"/>
    <rect x="0" y="0" width="580" height="44" rx="8" fill="${colors.titleBar}"/>
    <rect x="0" y="36" width="580" height="8" fill="${colors.titleBar}"/>
    <line x1="0" y1="44" x2="580" y2="44" stroke="${colors.border}"/>
    <text x="20" y="28" fill="${colors.text}" font-size="14" font-weight="600">Générer une voix TTS</text>
    <text x="548" y="27" fill="${colors.muted}" font-size="16">×</text>

    <g>
      ${stageState.join('\n      ')}
      <line x1="140" y1="64" x2="193" y2="64" stroke="${colors.border}"/>
      <line x1="360" y1="64" x2="393" y2="64" stroke="${colors.border}"/>
    </g>

    <text x="20" y="100" fill="${colors.text}" font-size="12" font-weight="600">Texte de narration</text>
    <text x="20" y="116" fill="${colors.muted}" font-size="9">Le texte complet reste ici pendant l’essai vocal · maximum 20 000 caractères.</text>
    ${kind !== 'test' ? `<text x="450" y="100" fill="${colors.muted}" font-size="8">EXEMPLE SYNTHÉTIQUE</text>` : ''}
    <rect x="20" y="126" width="540" height="82" rx="4" fill="${colors.input}" stroke="${colors.border}"/>
    ${text}
    <text x="20" y="222" fill="${colors.muted}" font-size="9">${count}</text>

    <rect x="20" y="234" width="540" height="28" rx="3" fill="${colors.raised}" stroke="${colors.border}"/>
    <path d="M27 244 l5 5 l-5 5" fill="none" stroke="${colors.muted}" stroke-width="1.5"/>
    <text x="42" y="252" fill="${colors.text}" font-size="10">Extrait pour tester la voix · 1 500 caractères max</text>
    <text x="390" y="252" fill="${colors.muted}" font-size="9">Depuis le texte · Modifier</text>

    <text x="20" y="289" fill="${colors.text}" font-size="12" font-weight="600">Langue et voix</text>
    <text x="20" y="312" fill="${colors.muted}" font-size="10">Langue :</text>
    <rect x="75" y="296" width="150" height="26" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
    <text x="85" y="313" fill="${colors.text}" font-size="10">Français (France) ▼</text>
    <text x="238" y="312" fill="${colors.muted}" font-size="10">Rechercher :</text>
    <rect x="318" y="296" width="242" height="26" rx="4" fill="${colors.input}" stroke="${colors.border}"/>
    <text x="328" y="313" fill="${colors.disabled}" font-size="10">Nom, région, genre…</text>
    <text x="20" y="341" fill="${colors.muted}" font-size="9">Voix disponibles · 5 en français (15 dans le catalogue)</text>
    <rect x="20" y="346" width="540" height="105" rx="4" fill="${colors.input}" stroke="${colors.border}"/>
    ${voiceRows()}

    <text x="20" y="475" fill="${colors.text}" font-size="12" font-weight="600">Profil de rendu</text>
    <g transform="translate(20,482)">
      <rect x="0" y="0" width="126" height="26" rx="4" fill="${colors.selected}" stroke="${colors.accent}"/>
      <text x="39" y="17" fill="${colors.accent}" font-size="10" font-weight="600">Naturelle</text>
      <rect x="134" y="0" width="126" height="26" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
      <text x="164" y="17" fill="${colors.muted}" font-size="10">Chaleureuse</text>
      <rect x="268" y="0" width="126" height="26" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
      <text x="311" y="17" fill="${colors.muted}" font-size="10">Claire</text>
      <rect x="402" y="0" width="138" height="26" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
      <text x="441" y="17" fill="${colors.muted}" font-size="10">Dynamique</text>
    </g>

    <path d="M24 515 l6 6 l-6 6" fill="none" stroke="${colors.muted}" stroke-width="1.5"/>
    <text x="40" y="525" fill="${colors.muted}" font-size="10">Réglages vocaux</text>
    ${status}
    ${resultCard(kind)}

    <line x1="0" y1="678" x2="580" y2="678" stroke="${colors.border}"/>
    <rect x="16" y="690" width="70" height="28" rx="4" fill="${colors.raised}" stroke="${colors.border}"/>
    <text x="34" y="708" fill="${colors.text}" font-size="10">Fermer</text>
    ${primary}
    ${insert}
  </g>`;
}

const states = [
  ['test', 'mockup-unified-flow-2026-11-10-test'],
  ['voice-approved', 'mockup-unified-flow-2026-11-10-voice-approved'],
  ['narration-review', 'mockup-unified-flow-2026-11-10-narration-review'],
  ['narration-ready', 'mockup-unified-flow-2026-11-10-narration-ready'],
];

for (const [kind, stem] of states) {
  const svg = `${shell}${modal(kind)}\n</svg>\n`;
  const svgPath = path.join(mockupDir, `${stem}.svg`);
  const pngPath = path.join(mockupDir, `${stem}.png`);
  await writeFile(svgPath, svg, 'utf8');
  await sharp(Buffer.from(svg)).png().toFile(pngPath);
  process.stdout.write(`${pngPath}\n`);
}
