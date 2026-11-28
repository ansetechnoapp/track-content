#!/usr/bin/env node
/**
 * Prépare et nettoie un fichier SVG pour Track Content (pont Illustrator / SVG -> Studio).
 *
 * - Refuse tout script, gestionnaire d'événement inline (`on*`) ou URL distante (`http://`, `https://`, `//`).
 * - Optimise via `svgo` tout en préservant `viewBox` et les identifiants de calques `<g id="...">` / `<path id="...">`
 *   pour permettre leur animation par `CodeMotionSpec` (`gsap_local` / `motion_local`).
 * - Retourne un résumé JSON (viewBox, dimensions, calques animables, empreinte SHA-256).
 */
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { optimize } from "svgo";

const MAX_SVG_BYTES = 2 * 1024 * 1024;

function fail(message) {
  throw new Error(message);
}

export function validateSvgSafety(rawSvg) {
  if (typeof rawSvg !== "string" || !rawSvg.trim()) {
    fail("Le document SVG est vide.");
  }
  if (Buffer.byteLength(rawSvg, "utf8") > MAX_SVG_BYTES) {
    fail("Le SVG dépasse la taille maximale de 2 Mio.");
  }
  // Retirer uniquement les déclarations d'espace de noms XML W3C standards avant de bloquer les URL distantes.
  const withoutStdXmlns = rawSvg.replace(
    /\bxmlns(?::[a-zA-Z0-9_-]+)?\s*=\s*["']http:\/\/www\.w3\.org\/(?:2000\/svg|1999\/xlink|XML\/1998\/namespace|2000\/xmlns\/)["']/giu,
    "",
  );
  const lowered = withoutStdXmlns.toLowerCase();
  for (const forbidden of [
    "<script",
    "javascript:",
    "http://",
    "https://",
    "//",
    "<foreignobject",
    "<iframe",
    "<object",
    "<embed",
  ]) {
    if (forbidden === "//") {
      // Autoriser les commentaires ou URL relatives? Vérifier uniquement src=//, href=//, url(//)
      if (/(?:src|href)\s*=\s*["']?\/\/|url\(\s*["']?\/\//iu.test(lowered)) {
        fail("Le SVG contient une référence réseau interdite (//).");
      }
      continue;
    }
    if (lowered.includes(forbidden)) {
      fail(`Le SVG contient un élément ou lien interdit : ${forbidden}`);
    }
  }
  if (/\bon[a-z]+\s*=/iu.test(rawSvg)) {
    fail("Le SVG contient un gestionnaire d'événement inline interdit (on*=).");
  }
  if (!/<svg\b/iu.test(rawSvg)) {
    fail("Le fichier ne contient pas de balise racine <svg>.");
  }
}

export function extractSvgMetadata(svgText) {
  const viewBoxMatch = svgText.match(/\bviewBox\s*=\s*["']([^"']+)["']/iu);
  const widthMatch = svgText.match(/<svg\b[^>]*\bwidth\s*=\s*["']([^"']+)["']/iu);
  const heightMatch = svgText.match(/<svg\b[^>]*\bheight\s*=\s*["']([^"']+)["']/iu);
  const layers = [];
  const seenIds = new Set();
  for (const match of svgText.matchAll(/<([a-zA-Z][\w:-]*)\b[^>]*\bid\s*=\s*["']([^"']+)["']/gu)) {
    const tag = match[1];
    const id = match[2];
    if (seenIds.has(id)) continue;
    seenIds.add(id);
    layers.push({ tag, id });
  }
  return {
    viewBox: viewBoxMatch ? viewBoxMatch[1].trim() : null,
    width: widthMatch ? widthMatch[1].trim() : null,
    height: heightMatch ? heightMatch[1].trim() : null,
    layers,
  };
}

export function prepareSvgSource(rawSvg) {
  validateSvgSafety(rawSvg);
  const result = optimize(rawSvg, {
    multipass: true,
    plugins: [
      {
        name: "preset-default",
        params: {
          overrides: {
            cleanupIds: false,
            collapseGroups: false,
            removeUnknownsAndDefaults: { keepDataAttrs: true },
          },
        },
      },
    ],
  });
  const optimized = result.data;
  validateSvgSafety(optimized);
  const metadata = extractSvgMetadata(optimized);
  const sha256 = createHash("sha256").update(optimized, "utf8").digest("hex");
  return {
    svg: optimized,
    byteLength: Buffer.byteLength(optimized, "utf8"),
    sha256,
    ...metadata,
  };
}

function parseArgs(argv) {
  const args = { write: false, inPlace: false };
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    if (flag === "--input" && argv[i + 1]) args.input = argv[++i];
    else if (flag === "--output" && argv[i + 1]) args.output = argv[++i];
    else if (flag === "--in-place") args.inPlace = true;
    else if (flag === "--help" || flag === "-h") args.help = true;
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help || !args.input) {
    console.log("Usage: node tools/svg-asset-prepare.mjs --input <file.svg> [--output <clean.svg> | --in-place]");
    if (!args.help) process.exitCode = 1;
    return;
  }
  const inputPath = path.resolve(args.input);
  const raw = await readFile(inputPath, "utf8");
  const prepared = prepareSvgSource(raw);
  let writtenPath = null;
  if (args.inPlace) {
    await writeFile(inputPath, prepared.svg + "\n", "utf8");
    writtenPath = inputPath;
  } else if (args.output) {
    const outPath = path.resolve(args.output);
    await writeFile(outPath, prepared.svg + "\n", "utf8");
    writtenPath = outPath;
  }
  process.stdout.write(JSON.stringify({
    schema_version: 1,
    input: inputPath,
    output: writtenPath,
    byte_length: prepared.byteLength,
    sha256: prepared.sha256,
    view_box: prepared.viewBox,
    width: prepared.width,
    height: prepared.height,
    animatable_layers: prepared.layers,
  }, null, 2) + "\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
