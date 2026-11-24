import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const dir = path.dirname(fileURLToPath(import.meta.url));
const base = path.join(dir, "baseline-live-1920x1028.png");
const projects = [
  ["00000001", "0911"],
  ["00000002", "La discipline bat la motivation"],
  ["00000003", "Maison dans la forêt"],
  ["00000005", "0925"],
  ["00000006", "0927"],
  ["00000007", "Le buffet du raton laveur"],
  ["00000008", "A calm product promo animation for Claude- a Fable 5.5 video"],
  ["00000009", "Une minute pour commencer"],
  ["00000010", "Le poisson qui produit de la foudre"],
  ["00000011", "Une minute pour prendre soin de soi"],
  ["00000012", "Expérience avec une bouteille Mirinda"],
  ["00000013", "Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi"],
  ["00000014", "60 secondes pour commencer"],
  ["00000015", "Les mots prennent le rythme"],
  ["00000016", "L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile"],
];

const escapeXml = (value) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&apos;");
const truncate = (value, max = 23) => Array.from(value).length <= max ? value : Array.from(value).slice(0, max - 1).join("") + "…";
const text = (x, y, value, color, size = 12, weight = 400, family = "Segoe UI, sans-serif") =>
  '<text x="' + x + '" y="' + y + '" fill="' + color + '" font-family="' + family + '" font-size="' + size + '" font-weight="' + weight + '">' + escapeXml(value) + "</text>";
const rowTop = (index) => 484 + index * 29.5;

function rowMarkup(id, title, y, options = {}) {
  const active = options.active === true;
  const archived = options.archived === true;
  const hovered = options.hovered === true;
  const rowX = 10;
  const rowW = 250;
  const status = archived ? "#9199A1" : "#E5A93C";
  const out = [];
  if (active) {
    out.push('<rect x="' + rowX + '" y="' + y + '" width="' + rowW + '" height="28" rx="6" fill="#14393D" stroke="#086E77"/>');
    out.push('<rect x="' + rowX + '" y="' + y + '" width="3" height="28" rx="2" fill="#00C1CD"/>');
  } else if (hovered) {
    out.push('<rect x="' + rowX + '" y="' + y + '" width="' + rowW + '" height="28" rx="6" fill="#2A2F35"/>');
  }
  out.push('<circle cx="21" cy="' + (y + 14) + '" r="2.5" fill="' + status + '"/>');
  out.push(text(28, y + 18, id, "#9199A1", 11, 400, "Consolas, monospace"));
  out.push(text(85, y + 18, truncate(title), active ? "#F0F0F5" : "#A0A9B2", 12, active ? 700 : 400));
  if (active || hovered) {
    const kebabX = rowX + rowW - 13;
    if (hovered && !active) out.push('<rect x="' + (kebabX - 11) + '" y="' + (y + 3) + '" width="22" height="22" rx="6" fill="#23272C"/>');
    [-4, 0, 4].forEach((offset) => out.push('<circle cx="' + kebabX + '" cy="' + (y + 14 + offset) + '" r="1.25" fill="' + (hovered ? "#F0F0F5" : "#A0A9B2") + '"/>'));
  }
  return out.join("");
}

function sidebarOverlay(mode) {
  const out = [
    '<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1028" viewBox="0 0 1920 1028">',
    '<rect x="0" y="456" width="271" height="572" fill="#17191C"/>',
    '<line x1="270.5" y1="456" x2="270.5" y2="1028" stroke="#363C43"/>',
    text(16, 475, "Projets", "#F0F0F5", 12, 700),
    text(250, 475, "15", "#9199A1", 10, 400),
  ];
  projects.forEach(([id, title], index) => {
    out.push(rowMarkup(id, title, rowTop(index), { active: id === "00000016", hovered: mode === "list" && id === "00000001" }));
  });

  const archiveHeaderY = rowTop(projects.length) + 5;
  out.push('<path d="M15 ' + (archiveHeaderY + 9) + ' l4 4 l4 -4" fill="none" stroke="#9199A1" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>');
  out.push(text(27, archiveHeaderY + 16, "Archivés (1)", "#A0A9B2", 11, 600));
  out.push(rowMarkup("00000004", "Formation Codex — prise en main en 1 minute", archiveHeaderY + 21, { archived: true, hovered: mode === "list" }));

  // The folder destination is selected while the panel is open. Sites remains the active center view.
  out.push('<rect x="286" y="145" width="48" height="48" rx="8" fill="#D6EEF3" stroke="#00AEBB"/>');
  out.push('<path d="M301 160 h7 l3 3 h10 v15 h-20 z" fill="none" stroke="#087D88" stroke-width="1.8" stroke-linejoin="round"/>');

  if (mode === "context") {
    const x = 10;
    const y = 502;
    out.push('<rect x="' + x + '" y="' + y + '" width="252" height="254" rx="8" fill="#26282E" stroke="#3A3D46"/>');
    out.push('<rect x="' + (x + 6) + '" y="' + (y + 7) + '" width="240" height="27" rx="5" fill="#353843"/>');
    out.push(text(x + 15, y + 25, "Ouvrir dans le Studio", "#F0F0F5", 12, 600));
    out.push(text(x + 15, y + 58, "Ouvrir le dossier local", "#D6D8E0", 12));
    out.push(text(x + 15, y + 86, "Médias du projet", "#D6D8E0", 12));
    out.push(text(x + 15, y + 114, "Dossier & Prompts", "#D6D8E0", 12));
    out.push('<line x1="' + (x + 8) + '" y1="' + (y + 129) + '" x2="' + (x + 244) + '" y2="' + (y + 129) + '" stroke="#444750"/>');
    out.push(text(x + 15, y + 151, "Liaison CapCut : À vérifier", "#E5A93C", 11));
    out.push(text(x + 15, y + 179, "Copier le projectId", "#D6D8E0", 12));
    out.push('<line x1="' + (x + 8) + '" y1="' + (y + 194) + '" x2="' + (x + 244) + '" y2="' + (y + 194) + '" stroke="#444750"/>');
    out.push(text(x + 15, y + 218, "Archiver le projet", "#777D88", 12));
    out.push(text(x + 15, y + 239, "Indisponible sans coordinateur canonique", "#777D88", 9));
  }

  if (mode === "create") {
    const x = 10;
    const y = 153;
    out.push('<rect x="' + x + '" y="' + y + '" width="252" height="116" rx="8" fill="#26282E" stroke="#3A3D46"/>');
    out.push('<rect x="' + (x + 6) + '" y="' + (y + 6) + '" width="240" height="30" rx="5" fill="#353843"/>');
    out.push(text(x + 14, y + 26, "Nouveau projet complet…", "#F0F0F5", 12, 600));
    out.push(text(x + 14, y + 65, "Nouveau montage vide", "#D6D8E0", 12));
    out.push(text(x + 14, y + 94, "Dossier & Prompts", "#D6D8E0", 12));
  }

  out.push("</svg>");
  return out.join("");
}

async function render(name, mode) {
  const svg = Buffer.from(sidebarOverlay(mode));
  await sharp(base).composite([{ input: svg, left: 0, top: 0 }]).png().toFile(path.join(dir, name));
}

await render("proposal-sidebar-list-1920x1028.png", "list");
await render("proposal-context-menu-1920x1028.png", "context");
await render("proposal-create-menu-1920x1028.png", "create");
console.log("Rendered three deterministic sidebar proposals at 1920x1028.");
