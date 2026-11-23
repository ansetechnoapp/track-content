import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const here = path.dirname(fileURLToPath(import.meta.url));
const baselinePath = process.argv[2]
  ?? 'C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/3ce055df67eea33573c4e9988634c793823a95454b1f7cd9a4ad8999bc2220e0.png';
const outputPath = process.argv[3] ?? path.join(here, 'proposal-unified-text-panel.png');
const width = 1138;
const height = 447;
const panelWidth = 565;

const overlay = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
  <rect x="0" y="0" width="${panelWidth}" height="${height}" fill="#202020"/>
  <g font-family="Segoe UI, Arial, sans-serif">
    <text x="10" y="25" fill="#b8b8b8" font-size="12">Séquences</text>
    <text x="89" y="25" fill="#b8b8b8" font-size="12">Médias</text>
    <text x="157" y="25" fill="#00c1cd" font-size="12" font-weight="600">Texte</text>
    <text x="217" y="25" fill="#b8b8b8" font-size="12">Skills</text>
    <text x="276" y="25" fill="#b8b8b8" font-size="12">Effets</text>
    <text x="333" y="25" fill="#b8b8b8" font-size="12">Quiz</text>
    <text x="378" y="25" fill="#b8b8b8" font-size="12">Template</text>
    <text x="454" y="25" fill="#b8b8b8" font-size="12">Bibliothèque</text>
  </g>
  <line x1="0" y1="38" x2="${panelWidth}" y2="38" stroke="#404040" stroke-width="1"/>
  <line x1="151" y1="37" x2="196" y2="37" stroke="#00c1cd" stroke-width="2"/>

  <g font-family="Segoe UI, Arial, sans-serif" fill="#e0e5e5">
    <text x="9" y="61" font-size="16" font-weight="700">Texte</text>
    <text x="9" y="81" font-size="13">Textes standards, titres et import de sous-titres.</text>
  </g>

  <rect x="9" y="94" width="424" height="112" rx="5" fill="#262626" stroke="#404040"/>
  <g font-family="Segoe UI, Arial, sans-serif" fill="#e0e5e5">
    <text x="20" y="112" font-size="13" font-weight="700">Textes &amp; Titres</text>
  </g>
  <rect x="20" y="121" width="192" height="27" rx="3" fill="#383838" stroke="#505050"/>
  <text x="30" y="139" fill="#e0e5e5" font-family="Segoe UI, Arial, sans-serif" font-size="12">+ Ajouter un texte standard</text>
  <g font-family="Segoe UI, Arial, sans-serif" fill="#b8b8b8" font-size="11">
    <text x="20" y="166">12 clips de texte dans le montage actif.</text>
    <text x="20" y="185">Édite les styles, couleurs et animations d’un texte sélectionné</text>
    <text x="20" y="199">dans l’Inspecteur.</text>
  </g>

  <line x1="9" y1="216" x2="548" y2="216" stroke="#404040" stroke-width="1"/>
  <g font-family="Segoe UI, Arial, sans-serif" fill="#e0e5e5">
    <text x="9" y="238" font-size="14" font-weight="700">Sous-titres &amp; Légendes (CapCut)</text>
    <text x="9" y="257" font-size="12">Précontrôle, conversion sécurisée et import direct comme clips éditables.</text>
  </g>

  <rect x="9" y="266" width="424" height="87" rx="5" fill="#262626" stroke="#404040"/>
  <g font-family="Segoe UI, Arial, sans-serif" fill="#e0e5e5">
    <text x="20" y="284" font-size="12" font-weight="700">Projet CapCut lié</text>
    <text x="20" y="300" font-size="10" fill="#b8b8b8">projectId : projet-exemple-001</text>
    <text x="20" y="313" font-size="10" fill="#b8b8b8">draftId : brouillon-exemple-001</text>
    <text x="20" y="326" font-size="10" fill="#b8b8b8">Titre Studio : Projet de démonstration</text>
    <text x="20" y="339" font-size="10" fill="#b8b8b8">Titre CapCut : Projet de démonstration</text>
  </g>

  <rect x="9" y="361" width="153" height="27" rx="3" fill="#383838" stroke="#505050"/>
  <text x="19" y="379" fill="#e0e5e5" font-family="Segoe UI, Arial, sans-serif" font-size="11">Actualiser le précontrôle</text>
  <rect x="167" y="361" width="136" height="27" rx="3" fill="#383838" stroke="#505050"/>
  <text x="178" y="379" fill="#e0e5e5" font-family="Segoe UI, Arial, sans-serif" font-size="11">Migration complète</text>
  <g font-family="Segoe UI, Arial, sans-serif" fill="#b8b8b8" font-size="10">
    <text x="9" y="407">Lance le précontrôle pour détecter les légendes Pro, leurs timecodes</text>
    <text x="9" y="421">et la présence éventuelle d’une piste convertie.</text>
  </g>

  <rect x="568" y="418" width="164" height="28" fill="#262626"/>
  <text x="574" y="436" fill="#00c1cd" font-family="Segoe UI, Arial, sans-serif" font-size="11">00:00.000</text>
  <text x="633" y="436" fill="#b8b8b8" font-family="Segoe UI, Arial, sans-serif" font-size="11"> / 01:00.000</text>
</svg>`);

await sharp(baselinePath)
  .extract({ left: 272, top: 39, width, height })
  .composite([{ input: overlay, left: 0, top: 0 }])
  .png()
  .toFile(outputPath);

process.stdout.write(`${outputPath}\n`);
