import { execFileSync } from "node:child_process";
import { rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const folder = path.dirname(fileURLToPath(import.meta.url));
const brief = path.dirname(folder);
const baseline = path.join(brief, "baseline", "capture", "editing-studio-terminal.png");
const overlayPath = path.join(folder, "terminal-default-shell-overlay.svg");
const overlayPng = path.join(folder, "terminal-default-shell-overlay.png");
const output = path.join(folder, "terminal-default-shell.png");

const overlay = `
<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="820" viewBox="0 0 1280 820">
  <rect x="922" y="79" width="198" height="20" rx="4" fill="#e2ebd0"/>
  <text x="929" y="92" font-family="Segoe UI, sans-serif" font-size="11" fill="#53634e">Terminal 1 · cmd.exe · Arrêté</text>
  <rect x="985" y="128" width="185" height="19" fill="#131316"/>
  <text x="989" y="141" font-family="Segoe UI, sans-serif" font-size="9" fill="#899391">cmd.exe · session arrêtée</text>
</svg>
`;

await writeFile(overlayPath, overlay.trimStart(), "utf8");
execFileSync("magick", ["-background", "none", overlayPath, "-depth", "8", overlayPng], {
  stdio: "inherit",
});
execFileSync("magick", [baseline, overlayPng, "-compose", "over", "-composite", output], {
  stdio: "inherit",
});
await rm(overlayPng, { force: true });
process.stdout.write(`${output}\n`);
