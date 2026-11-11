import { writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const root = path.dirname(fileURLToPath(import.meta.url));
const cards = [
  { x: 11, category: "Titre & Accroche", title: "Titre cinématique..." },
  { x: 141, category: "Typographie cinét...", title: "Reveal cinétique h..." },
  { x: 271, category: "Texte & Voix", title: "Balises Audio Ex..." },
];
const escapeXml = (value) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

const cardMarkup = cards.map(({ x, category, title }) => `
  <g>
    <rect x="${x}" y="185" width="122" height="86" rx="10" fill="#222228" stroke="#34343d" />
    <rect x="${x + 7}" y="192" width="${x === 141 ? 108 : 99}" height="23" rx="5" fill="#292930" />
    <text x="${x + 12}" y="207" class="badge">${escapeXml(category)}</text>
    <text x="${x + 7}" y="228" class="card-title">${escapeXml(title)}</text>
    <rect x="${x + 68}" y="236" width="23" height="27" rx="6" fill="#292a30" stroke="#34343b" />
    <path d="M${x + 75} 243h8v12h-8z M${x + 73} 245h8v12" class="icon" />
    <rect x="${x + 94}" y="236" width="24" height="27" rx="6" fill="#292a30" stroke="#34343b" />
    <text x="${x + 106}" y="255" text-anchor="middle" class="dots">⋮</text>
  </g>`).join("");

const svg = `
<svg xmlns="http://www.w3.org/2000/svg" width="1030" height="1064" viewBox="0 0 515 532">
  <defs>
    <filter id="shadow" x="-20%" y="-20%" width="150%" height="160%">
      <feGaussianBlur in="SourceAlpha" stdDeviation="5" />
      <feOffset dy="3" />
      <feComponentTransfer><feFuncA type="linear" slope="0.5" /></feComponentTransfer>
      <feMerge><feMergeNode /><feMergeNode in="SourceGraphic" /></feMerge>
    </filter>
  </defs>
  <style>
    text { font-family: "Segoe UI", Arial, sans-serif; }
    .tab { fill: #c8c8cd; font-size: 11px; }
    .active { fill: #00c1cd; font-size: 11px; font-weight: 600; }
    .catalogue-title { fill: #00c1cd; font-size: 9px; font-weight: 600; }
    .badge { fill: #00c1cd; font-size: 10px; font-weight: 600; }
    .muted { fill: #a6a6ac; font-size: 10px; }
    .small { fill: #c4c4c9; font-size: 11px; }
    .card-title { fill: #d8d8dd; font-size: 12px; }
    .icon { fill: none; stroke: #d4d4da; stroke-width: 1.2; stroke-linecap: round; stroke-linejoin: round; }
    .dots { fill: #00c1cd; font-size: 20px; font-weight: 600; }
    .menu-item { fill: #ececf0; font-size: 12px; }
    .menu-muted { fill: #bfc0c6; font-size: 11px; }
  </style>
  <rect width="515" height="532" fill="#1b1b1f" />

  <text x="17" y="32" class="tab">SCRIPT SOURCE</text>
  <text x="121" y="32" class="active">Skills</text>
  <text x="181" y="32" class="tab">Bibliothèque</text>
  <rect x="11" y="43" width="498" height="1" fill="#34343a" />
  <rect x="107" y="40" width="52" height="2" fill="#00c1cd" />

  <text x="11" y="76" class="catalogue-title">CATALOGUE DES SKILLS · 3</text>
  <rect x="141" y="58" width="77" height="29" rx="8" fill="#25252c" stroke="#34343b" />
  <text x="152" y="76" class="small">＋ Ajouter</text>
  <rect x="364" y="58" width="92" height="29" rx="8" fill="#25252c" stroke="#34343b" />
  <text x="373" y="76" class="active">↻ Restaurer (3)</text>
  <text x="458" y="76" class="muted">4 colonnes</text>

  <text x="11" y="104" class="small">Parcours les propositions, choisis celle qui convient, puis demande à l'agent de l'appliquer.</text>
  <rect x="11" y="123" width="383" height="46" rx="8" fill="#222228" stroke="#34343d" />
  <text x="22" y="151" class="muted">Cible : Aucun passage sélectionné (sélectionne un passage dans la timeline)</text>

  ${cardMarkup}

  <g filter="url(#shadow)">
    <rect x="103" y="273" width="287" height="165" rx="8" fill="#292a31" stroke="#4a4b54" />
    <text x="117" y="294" class="small" font-weight="600">Titre cinématique</text>
    <text x="117" y="309" class="active">Titre &amp; Accroche</text>
    <rect x="115" y="318" width="263" height="1" fill="#44454d" />

    <text x="121" y="342" class="menu-item">📄  Consulter la fiche technique (.md)</text>
    <text x="121" y="371" class="menu-item">ℹ  Informations</text>
    <text x="365" y="371" class="menu-muted">▸</text>
    <text x="121" y="400" class="menu-item">✎  Modifier ce skill</text>
    <rect x="115" y="410" width="263" height="1" fill="#44454d" />
    <text x="121" y="429" class="menu-item">🗑  Gérer la suppression</text>
  </g>
</svg>`;

await sharp(Buffer.from(svg)).png().toFile(path.join(root, "mockup-menu-ouvert.png"));
await writeFile(path.join(root, "mockup.svg"), svg.trimStart(), "utf8");
