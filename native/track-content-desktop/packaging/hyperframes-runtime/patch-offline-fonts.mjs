#!/usr/bin/env node

import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const FONT_PATCH_MARKER = "TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1";
const AUTO_CHECK_PATCH_MARKER = "TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1";
const GPU_PROBE_PATCH_MARKER = "TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1";
const HIDDEN_PREVIEW_PATCH_MARKER = "TRACK_CONTENT_DESKTOP_HIDDEN_PREVIEW_PATCH_V1";
const packageRoot = process.argv[2] ? path.resolve(process.argv[2]) : "";
if (!packageRoot || process.argv.length !== 3) {
  throw new Error("Usage: node patch-offline-fonts.mjs <hyperframes-package-root>");
}

const packageJsonPath = path.join(packageRoot, "package.json");
const packageInfo = JSON.parse(await readFile(packageJsonPath, "utf8"));
if (packageInfo.name !== "hyperframes" || packageInfo.version !== "0.8.41") {
  throw new Error(`Le correctif hors ligne attend HyperFrames 0.8.41, reçu ${packageInfo.name}@${packageInfo.version}.`);
}

const cliPath = path.join(packageRoot, "dist", "cli.js");
const original = await readFile(cliPath, "utf8");
const signature = "async function fetchGoogleFont(familyName, options, fontText) {";
const signatureCount = original.split(signature).length - 1;
if (signatureCount !== 1) throw new Error(`Le point d’insertion HyperFrames n’est plus unique (${signatureCount}); aucun fichier modifié.`);

let patched = original;
const gpuProbeTimeout = "GPU_PROBE_TIMEOUT_MS = 2e3;";
const gpuProbeTimeoutCount = patched.split(gpuProbeTimeout).length - 1;
if (patched.includes(GPU_PROBE_PATCH_MARKER)) {
  if (gpuProbeTimeoutCount !== 0 || !patched.includes(`GPU_PROBE_TIMEOUT_MS = 15e3; // ${GPU_PROBE_PATCH_MARKER}`)) {
    throw new Error("Le marqueur de délai de détection GPU HyperFrames existe à un emplacement inattendu.");
  }
} else {
  if (gpuProbeTimeoutCount !== 1) throw new Error(`La source HyperFrames a changé (${gpuProbeTimeoutCount} délai(s) de détection GPU); aucun fichier modifié.`);
  patched = patched.replace(gpuProbeTimeout, `GPU_PROBE_TIMEOUT_MS = 15e3; // ${GPU_PROBE_PATCH_MARKER}`);
}

const signatureIndex = patched.indexOf(signature);
const afterSignature = patched.slice(signatureIndex + signature.length, signatureIndex + signature.length + 260);
if (signatureIndex < 0) throw new Error("La fonction HyperFrames de téléchargement des polices est absente; aucun fichier modifié.");
if (afterSignature.includes(FONT_PATCH_MARKER)) {
  if (!new RegExp(`^\\r?\\n[ \\t]*// ${FONT_PATCH_MARKER}\\r?\\n[ \\t]*return \\[\\];`, "u").test(afterSignature)) {
    throw new Error("Le marqueur de correctif des polices HyperFrames existe à un emplacement inattendu.");
  }
} else {
  const insertion = /(async function fetchGoogleFont\(familyName, options, fontText\) \{\r?\n)([ \t]*)const slug = fontSlug\(familyName\);/gu;
  const matches = [...patched.matchAll(insertion)];
  if (matches.length !== 1) throw new Error(`La source HyperFrames a changé (${matches.length} point(s) d’insertion de police); aucun fichier modifié.`);
  const newline = matches[0][1].endsWith("\r\n") ? "\r\n" : "\n";
  patched = patched.replace(insertion, (_match, head, indent) =>
    `${head}${indent}// ${FONT_PATCH_MARKER}${newline}${indent}return [];${newline}${indent}const slug = fontSlug(familyName);`);
}

const autoChecksStart = "if (!isHelp && !hasJsonFlag && command !== \"upgrade\" && command !== \"events\" && command !== \"telemetry\" && command !== \"skills\") {";
const autoChecksEnd = "var commandStart = Date.now();";
const autoChecksStartCount = patched.split(autoChecksStart).length - 1;
const autoChecksEndCount = patched.split(autoChecksEnd).length - 1;
if (patched.includes(AUTO_CHECK_PATCH_MARKER)) {
  if (autoChecksStartCount !== 0 || !patched.includes("// The Desktop package owns updates for its pinned HyperFrames runtime.")) {
    throw new Error("Le marqueur de désactivation des vérifications réseau HyperFrames existe à un emplacement inattendu.");
  }
} else {
  if (autoChecksStartCount !== 1 || autoChecksEndCount !== 1) {
    throw new Error(`La source HyperFrames a changé (${autoChecksStartCount} bloc(s) d’auto-vérification, ${autoChecksEndCount} fin(s)); aucun fichier modifié.`);
  }
  const autoChecksIndex = patched.indexOf(autoChecksStart);
  const autoChecksEndIndex = patched.indexOf(autoChecksEnd, autoChecksIndex);
  if (autoChecksEndIndex <= autoChecksIndex) throw new Error("Le bloc d’auto-vérification HyperFrames est mal délimité; aucun fichier modifié.");
  const autoChecksBlock = patched.slice(autoChecksIndex, autoChecksEndIndex);
  for (const required of ["mod.checkForUpdate().catch(() => null)", "mod.checkSkillsForUpdate().catch(() => null)", "auto?.scheduleBackgroundInstall(result.latest, result.current)"]) {
    if (!autoChecksBlock.includes(required)) throw new Error(`Le bloc d’auto-vérification HyperFrames a changé (${required} absent); aucun fichier modifié.`);
  }
  patched = `${patched.slice(0, autoChecksIndex)}// ${AUTO_CHECK_PATCH_MARKER}\n// The Desktop package owns updates for its pinned HyperFrames runtime.\n${patched.slice(autoChecksEndIndex)}`;
}

const previewSpawnOptions = `{
        detached: true,
        stdio: ["ignore", logFd, logFd],
        env: process.env
      }`;
const previewSpawnOptionsPatched = `{
        detached: true,
        stdio: ["ignore", logFd, logFd],
        windowsHide: true, // ${HIDDEN_PREVIEW_PATCH_MARKER}
        env: process.env
      }`;
if (patched.includes(HIDDEN_PREVIEW_PATCH_MARKER)) {
  if (patched.includes(previewSpawnOptions) || !patched.includes(`windowsHide: true, // ${HIDDEN_PREVIEW_PATCH_MARKER}`)) {
    throw new Error("Le marqueur de masquage du processus HyperFrames existe à un emplacement inattendu.");
  }
} else {
  const previewSpawnOptionsCount = patched.split(previewSpawnOptions).length - 1;
  if (previewSpawnOptionsCount !== 1) {
    throw new Error(`La source HyperFrames a changé (${previewSpawnOptionsCount} options de serveur d’aperçu détaché); aucun fichier modifié.`);
  }
  patched = patched.replace(previewSpawnOptions, previewSpawnOptionsPatched);
}

if (!patched.includes(FONT_PATCH_MARKER) || !patched.includes(AUTO_CHECK_PATCH_MARKER)
    || !patched.includes(GPU_PROBE_PATCH_MARKER) || !patched.includes(HIDDEN_PREVIEW_PATCH_MARKER)) {
  throw new Error("Les correctifs HyperFrames hors ligne n’ont pas tous été appliqués.");
}
await writeFile(cliPath, patched, "utf8");
process.stdout.write(`HyperFrames 0.8.41 : polices distantes et auto-vérifications réseau désactivées; délai GPU étendu à 15 s; serveur d’aperçu sans fenêtre console (${FONT_PATCH_MARKER}, ${AUTO_CHECK_PATCH_MARKER}, ${GPU_PROBE_PATCH_MARKER}, ${HIDDEN_PREVIEW_PATCH_MARKER}).\n`);
