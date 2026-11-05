import { execFileSync } from "node:child_process";
import { writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const folder = path.dirname(fileURLToPath(import.meta.url));
const brief = path.dirname(folder);
const liveBaseline = path.join(brief, "baseline", "live-terminal-panel-1280x820.png");
const compactOverlaySvg = path.join(folder, "terminal-panel-compact-overlay.svg");
const compactOverlayPng = path.join(folder, "terminal-panel-compact-overlay.png");
const compactOutput = path.join(folder, "terminal-panel-compact.png");
const wideSvg = path.join(folder, "terminal-panel-wide.svg");
const wideOutput = path.join(folder, "terminal-panel-wide.png");

const sessions = [
  { id: 1, shell: "cmd.exe", visible: "cmd.exe", status: "Arrêté", tone: "muted" },
  { id: 2, shell: "Outils web · superviseur Node", visible: "Outils web · superviseur Node", status: "Actif", tone: "active" },
  { id: 3, shell: "HyperFrames Studio · projet-777d310e-93ff-4e7c-b546-838c5ce79553 · 13014", visible: "HyperFrames Studio · 13014", status: "Actif", tone: "active", selected: true, managed: true },
];

function statusLabel(right, y, session) {
  const width = session.status === "Arrêté" ? 31 : 26;
  const color = session.tone === "active" ? "#4FBF8F" : "#96969E";
  return `<circle cx="${right - width - 8}" cy="${y - 4}" r="3" fill="${color}"/><text x="${right}" y="${y}" text-anchor="end" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="600" fill="${color}">${session.status}</text>`;
}

function compactRow(session, y) {
  const fill = session.selected ? "#102F33" : "none";
  const stroke = session.selected ? ` stroke="#00C1CD" stroke-width="1"` : "";
  const icon = session.selected ? "#00C1CD" : "#96969E";
  const subtitle = session.id === 3 ? "HyperFrames Studio · 13014" : session.visible;
  const closeColor = session.managed ? "#64646C" : "#C4C8C8";
  return `
  <rect x="932" y="${y}" width="304" height="48" rx="5" fill="${fill}"${stroke}/>
  <rect x="943" y="${y + 17}" width="13" height="10" rx="1" fill="none" stroke="${icon}" stroke-width="1.2"/>
  <path d="M946 ${y + 20}h7M946 ${y + 23}h5" stroke="${icon}" stroke-width="1"/>
  <text x="966" y="${y + 18}" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="700" fill="#E4E8E8">Terminal ${session.id}</text>
  ${statusLabel(1225, y + 18, session)}
  <text x="966" y="${y + 37}" font-family="Segoe UI, sans-serif" font-size="10.5" fill="#96969E">${subtitle}</text>
  <text x="1250" y="${y + 25}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-size="17" fill="${closeColor}">×</text>`;
}

function wideRow(session, y) {
  const fill = session.selected ? "#102F33" : "none";
  const stroke = session.selected ? ` stroke="#00C1CD" stroke-width="1"` : "";
  const icon = session.selected ? "#00C1CD" : "#96969E";
  const subtitle = session.id === 1 ? "cmd.exe" : session.id === 2 ? "Outils web…" : "HyperFrames…";
  const closeColor = session.managed ? "#64646C" : "#C4C8C8";
  return `
  <rect x="15" y="${y}" width="147" height="48" rx="5" fill="${fill}"${stroke}/>
  <rect x="21" y="${y + 18}" width="13" height="10" rx="1" fill="none" stroke="${icon}" stroke-width="1.2"/>
  <path d="M24 ${y + 21}h7M24 ${y + 24}h5" stroke="${icon}" stroke-width="1"/>
  <text x="43" y="${y + 18}" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="700" fill="#E4E8E8">Terminal ${session.id}</text>
  <circle cx="51" cy="${y + 35}" r="3" fill="${session.tone === "active" ? "#4FBF8F" : "#96969E"}"/>
  <text x="58" y="${y + 39}" font-family="Segoe UI, sans-serif" font-size="10.5" font-weight="600" fill="${session.tone === "active" ? "#4FBF8F" : "#96969E"}">${session.status}</text>
  <text x="${session.status === "Arrêté" ? 97 : 91}" y="${y + 39}" font-family="Segoe UI, sans-serif" font-size="10.5" fill="#96969E">${subtitle}</text>
  <text x="183" y="${y + 29}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-size="16" fill="${closeColor}">×</text>`;
}

function terminalActions(x1, x2, y) {
  return `
  <rect x="${x1}" y="${y}" width="28" height="26" rx="4" fill="#24242A" stroke="#2C2C34"/>
  <path d="M${x1 + 9} ${y + 19}v-4h4v-4h4M${x1 + 17} ${y + 8}v4h-4v4h-4" fill="none" stroke="#d2dad6" stroke-width="1.2"/>
  <rect x="${x2}" y="${y}" width="28" height="26" rx="4" fill="#24242A" stroke="#2C2C34"/>
  <rect x="${x2 + 8}" y="${y + 7}" width="12" height="12" rx="1.5" fill="none" stroke="#d2dad6" stroke-width="1.2"/>
  <path d="M${x2 + 10} ${y + 10}h8M${x2 + 10} ${y + 13}h6M${x2 + 10} ${y + 16}h4" stroke="#d2dad6" stroke-width="1"/>`;
}

const compactRows = sessions.map((session, index) => compactRow(session, 124 + index * 52)).join("");
const compact = `
<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="820" viewBox="0 0 1280 820">
  <rect x="920" y="76" width="360" height="744" fill="#131316"/>
  <line x1="920" y1="76" x2="1279" y2="76" stroke="#2C2C34"/>
  <text x="938" y="100" font-family="Segoe UI, sans-serif" font-size="12" font-weight="700" letter-spacing=".7" fill="#96969E">SESSIONS</text>
  <rect x="1232" y="84" width="34" height="30" rx="4" fill="#383842"/>
  <text x="1249" y="105" text-anchor="middle" font-family="Segoe UI, sans-serif" font-size="20" fill="#E4E8E8">+</text>
  <line x1="932" y1="117" x2="1268" y2="117" stroke="#2C2C34"/>
  ${compactRows}
  <line x1="920" y1="281" x2="1280" y2="281" stroke="#2C2C34"/>
  <text x="936" y="302" font-family="Segoe UI, sans-serif" font-size="13" font-weight="700" letter-spacing=".5" fill="#E4E8E8">TERMINAL</text>
  <text x="936" y="322" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="600" fill="#E4E8E8">HyperFrames Studio</text>
  <text x="936" y="339" font-family="Segoe UI, sans-serif" font-size="11.5" fill="#4FBF8F">Session active</text>
  <text x="1030" y="339" font-family="Segoe UI, sans-serif" font-size="11" fill="#96969E">projet-777d310e-… · 13014 · service géré</text>
  ${terminalActions(1215, 1248, 289)}
  <line x1="920" y1="347" x2="1280" y2="347" stroke="#2C2C34"/>
  <rect x="920" y="348" width="360" height="472" fill="#020617"/>
  <rect x="928" y="362" width="2" height="16" rx="1" fill="#4ade80"/>
</svg>`;

const wideRows = sessions.map((session, index) => wideRow(session, 72 + index * 52)).join("");
const wide = `
<svg xmlns="http://www.w3.org/2000/svg" width="833" height="959" viewBox="0 0 833 959">
  <rect width="833" height="959" fill="#111316"/>
  <rect x="0" y="0" width="204" height="959" fill="#131316"/>
  <line x1="203" y1="0" x2="203" y2="1018" stroke="#2C2C34"/>
  <text x="15" y="38" font-family="Segoe UI, sans-serif" font-size="14" font-weight="700" letter-spacing=".7" fill="#E4E8E8">SESSIONS</text>
  <rect x="160" y="13" width="34" height="30" rx="4" fill="#383842"/>
  <text x="177" y="34" text-anchor="middle" font-family="Segoe UI, sans-serif" font-size="20" fill="#E4E8E8">+</text>
  <line x1="15" y1="57" x2="195" y2="57" stroke="#2C2C34"/>
  ${wideRows}
  <text x="228" y="36" font-family="Segoe UI, sans-serif" font-size="14" font-weight="700" letter-spacing=".6" fill="#E4E8E8">TERMINAL</text>
  <text x="228" y="60" font-family="Segoe UI, sans-serif" font-size="12.5" font-weight="600" fill="#E4E8E8">HyperFrames Studio</text>
  <text x="228" y="79" font-family="Segoe UI, sans-serif" font-size="11.5" fill="#4FBF8F">Session active</text>
  <text x="321" y="79" font-family="Segoe UI, sans-serif" font-size="11" fill="#96969E">projet-777d310e-… · 13014 · service géré</text>
  ${terminalActions(770, 802, 22)}
  <line x1="204" y1="91" x2="833" y2="91" stroke="#2C2C34"/>
  <rect x="204" y="92" width="629" height="867" fill="#020617"/>
  <rect x="214" y="107" width="2" height="18" rx="1" fill="#4ade80"/>
</svg>`;

await writeFile(compactOverlaySvg, compact.trimStart(), "utf8");
execFileSync("magick", ["-background", "none", compactOverlaySvg, "-depth", "8", compactOverlayPng], { stdio: "inherit" });
execFileSync("magick", [liveBaseline, compactOverlayPng, "-compose", "over", "-composite", compactOutput], { stdio: "inherit" });
await writeFile(wideSvg, wide.trimStart(), "utf8");
execFileSync("magick", ["-background", "none", wideSvg, "-depth", "8", wideOutput], { stdio: "inherit" });
process.stdout.write(`${compactOutput}\n${wideOutput}\n`);




