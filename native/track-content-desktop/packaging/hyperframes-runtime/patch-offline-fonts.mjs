#!/usr/bin/env node

import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const PATCH_MARKER = "TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1";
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

const signatureIndex = original.indexOf(signature);
const afterSignature = original.slice(signatureIndex + signature.length, signatureIndex + signature.length + 220);
const markerIndex = afterSignature.indexOf(PATCH_MARKER);
if (markerIndex >= 0) {
  if (!/^\r?\n[ \t]*\/\/ TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1\r?\n[ \t]*return \[\];/u.test(afterSignature)) {
    throw new Error("Le marqueur de correctif HyperFrames existe à un emplacement inattendu.");
  }
  process.stdout.write(`HyperFrames 0.8.41 : correctif de polices hors ligne déjà appliqué.\n`);
  process.exit(0);
}

const insertion = /(async function fetchGoogleFont\(familyName, options, fontText\) \{\r?\n)([ \t]*)const slug = fontSlug\(familyName\);/gu;
const matches = [...original.matchAll(insertion)];
if (matches.length !== 1) throw new Error(`La source HyperFrames a changé (${matches.length} point(s) d’insertion); aucun fichier modifié.`);
const newline = matches[0][1].endsWith("\r\n") ? "\r\n" : "\n";
const patched = original.replace(insertion, (_match, head, indent) =>
  `${head}${indent}// ${PATCH_MARKER}${newline}${indent}return [];${newline}${indent}const slug = fontSlug(familyName);`);
if (patched === original || !patched.includes(PATCH_MARKER)) throw new Error("Le correctif HyperFrames n’a pas été appliqué.");
await writeFile(cliPath, patched, "utf8");
process.stdout.write(`HyperFrames 0.8.41 : téléchargements de polices distantes désactivés (${PATCH_MARKER}).\n`);
