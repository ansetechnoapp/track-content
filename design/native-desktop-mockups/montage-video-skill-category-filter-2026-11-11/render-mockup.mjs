import { writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const root = path.dirname(fileURLToPath(import.meta.url));
const categories = [
  "Rythme & Découpage",
  "B-Roll & Couverture",
  "Cadrage & Dynamique",
  "Composition & Multi-plans",
  "Vitesse & Temporalité",
  "Transitions & Continuité",
  "🌐 Sites",
];
const cards = [
  { category: "Rythme & Découpage", categoryShort: "Rythme & Décou…", title: "Jump Cut dynamique & Resserrement", titleShort: "Jump Cut dynam…" },
  { category: "B-Roll & Couverture", categoryShort: "B-Roll & Couvert…", title: "Incrustation B-roll contextuel", titleShort: "Incrustation B-r…" },
  { category: "Cadrage & Dynamique", categoryShort: "Cadrage & Dyna…", title: "Zoom punch-in cinématique", titleShort: "Zoom punch-in c…" },
  { category: "Composition & Multi-plans", categoryShort: "Composition & M…", title: "Split Screen comparatif", titleShort: "Split Screen com…" },
  { category: "Vitesse & Temporalité", categoryShort: "Vitesse & Tempo…", title: "Speed Ramp & Arrêt sur image", titleShort: "Speed Ramp & A…" },
  { category: "Transitions & Continuité", categoryShort: "Transitions & Co…", title: "Raccord dans le mouvement", titleShort: "Raccord dans le…" },
  { category: "🌐 Sites", categoryShort: "Sites", title: "Génération Voix Off (VoiceBooking)", titleShort: "Génération Voix…" },
];
const xs = [4, 133, 262, 391];
const escapeXml = (value) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const text = (x, y, className, value, anchor = "start") =>
  '<text x="' + x + '" y="' + y + '" class="' + className + '" text-anchor="' + anchor + '">' + escapeXml(value) + "</text>";

function cardMarkup(card, index) {
  const x = xs[index % 4];
  const y = index < 4 ? 243 : 342;
  return [
    '<g>',
    '<rect x="' + x + '" y="' + y + '" width="121" height="86" rx="8" fill="#1b1b1f" stroke="#34343c"/>',
    text(x + 7, y + 17, "category", card.categoryShort),
    '<title>' + escapeXml(card.category) + '</title>',
    text(x + 7, y + 38, "card-title", card.titleShort),
    '<title>' + escapeXml(card.title) + '</title>',
    '<rect x="' + (x + 74) + '" y="' + (y + 57) + '" width="20" height="25" rx="5" fill="#24252b" stroke="#34343c"/>',
    '<path d="M' + (x + 80) + ' ' + (y + 65) + 'l7 -3 2 6 -7 3 -4 -4 3 -2z" fill="none" stroke="#c4c8c8" stroke-width="1" stroke-linejoin="round"/>',
    '<rect x="' + (x + 97) + '" y="' + (y + 57) + '" width="20" height="25" rx="5" fill="#24252b" stroke="#34343c"/>',
    '<circle cx="' + (x + 107) + '" cy="' + (y + 64) + '" r="1.2" fill="#c4c8c8"/>',
    '<circle cx="' + (x + 107) + '" cy="' + (y + 69) + '" r="1.2" fill="#c4c8c8"/>',
    '<circle cx="' + (x + 107) + '" cy="' + (y + 74) + '" r="1.2" fill="#c4c8c8"/>',
    '</g>',
  ].join("");
}

function menuMarkup(selectedIndex) {
  const labels = ["Toutes (7)", ...categories.map((category) => category + " (1)")];
  const items = labels.map((label, index) => {
    const y = 244 + index * 25;
    const selected = index === selectedIndex;
    const fill = selected ? '<rect x="10" y="' + (y - 16) + '" width="243" height="24" rx="4" fill="#25252c"/>' : "";
    const indicator = selected ? '<rect x="10" y="' + (y - 15) + '" width="2" height="22" rx="1" fill="#00c1cd"/>' : "";
    return fill + indicator + text(20, y, selected ? "menu-selected" : "menu-item", label);
  }).join("");
  return [
    '<g filter="url(#shadow)">',
    '<rect x="4" y="232" width="257" height="219" rx="7" fill="#25262c" stroke="#42434c"/>',
    items,
    '</g>',
  ].join("");
}

function render({ menuOpen = false, selectedIndex = 0 } = {}) {
  const selectedCategory = selectedIndex > 0 ? categories[selectedIndex - 1] : null;
  const selectedText = selectedCategory
    ? "Catégorie · " + selectedCategory + " (1)"
    : "Catégorie · Toutes (7)";
  const visibleCards = selectedCategory
    ? cards.filter((card) => card.category === selectedCategory)
    : cards;
  const cardLayer = visibleCards.map(cardMarkup).join("");
  const menuLayer = menuOpen ? menuMarkup(selectedIndex) : "";
  const comboWidth = selectedCategory ? 224 : 166;
  const combo = [
    '<rect x="4" y="201" width="' + comboWidth + '" height="29" rx="6" fill="#222329" stroke="#34343c"/>',
    text(12, 219, "filter", selectedText),
    '<path d="M' + (comboWidth - 16) + ' 213l5 5 5 -5" fill="none" stroke="#96969e" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>',
  ].join("");
  const svg = [
    '<svg xmlns="http://www.w3.org/2000/svg" width="1030" height="1064" viewBox="0 0 515 532">',
    '<defs><filter id="shadow" x="-20%" y="-20%" width="150%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation="4"/><feOffset dy="2"/><feComponentTransfer><feFuncA type="linear" slope="0.42"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs>',
    '<style>text{font-family:"Segoe UI",Arial,sans-serif}.tab{fill:#c8c8cd;font-size:11px}.tab-active{fill:#00c1cd;font-size:11px;font-weight:600}.heading{fill:#00c1cd;font-size:9px;font-weight:600}.muted{fill:#96969e;font-size:10px}.body{fill:#c4c4c9;font-size:11px}.filter{fill:#b9bbc2;font-size:10px}.category{fill:#96969e;font-size:9px}.card-title{fill:#e4e8e8;font-size:11px}.menu-item{fill:#e4e8e8;font-size:10px}.menu-selected{fill:#00c1cd;font-size:10px;font-weight:600}</style>',
    '<rect width="515" height="532" fill="#1b1b1f"/>',
    '<rect x="4" y="4" width="507" height="38" fill="#222329"/>',
    text(29, 28, "tab", "Séquences"),
    text(137, 28, "tab", "Médias"),
    text(245, 28, "tab-active", "Skills"),
    text(342, 28, "tab", "Effects"),
    text(429, 28, "tab", "Bibliothèque"),
    '<rect x="206" y="40" width="102" height="2" fill="#00c1cd"/>',
    text(4, 78, "heading", "SKILLS MONTAGE VIDÉO · 7"),
    '<rect x="138" y="58" width="77" height="29" rx="8" fill="#25252c" stroke="#34343b"/>',
    text(149, 77, "body", "□ Ajouter"),
    text(510, 77, "muted", "4 colonnes", "end"),
    text(4, 106, "body", "Choisis une technique de découpage, B-roll, cadrage ou raccord, puis demande à l’agent de l’appliquer"),
    text(4, 120, "body", "sur la sélection."),
    '<rect x="4" y="138" width="395" height="46" rx="8" fill="#222228" stroke="#34343d"/>',
    text(15, 165, "muted", "Cible : Curseur : 0.00s (sélectionne un clip dans la timeline pour cibler un plan)"),
    combo,
    cardLayer,
    menuLayer,
    '</svg>',
  ].join("");
  return svg;
}

for (const [name, state] of [
  ["category-filter-compact", { menuOpen: false, selectedIndex: 0 }],
  ["category-filter-open", { menuOpen: true, selectedIndex: 0 }],
  ["category-filter-selected", { menuOpen: false, selectedIndex: 1 }],
]) {
  const svg = render(state);
  await writeFile(path.join(root, name + ".svg"), svg, "utf8");
  await sharp(Buffer.from(svg)).png().toFile(path.join(root, name + ".png"));
}
