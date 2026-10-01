#!/usr/bin/env node

import path from "node:path";
import process from "node:process";
import { VOICE_HUMS, VOICE_PACES, VOICE_SOURCES, polishVoiceFile } from "./voice-polish-core.mjs";

function usage() {
  console.log(`Usage:
  node tools/voice-polish.mjs --input <audio> --output <audio> [options]

Traite une voix déjà générée ou enregistrée, entièrement en local.

Options:
  --voice-source generated|recorded   Profil de traitement (défaut : generated)
  --voice-pace normal|calm|fast       Cadence très légèrement ajustée (défaut : normal)
  --hum auto|50|60|off                Recherche/retire une ronflette secteur (recorded : auto)
  --declip                            Tente de réparer un audio écrêté (à contrôler)
  --report <json>                     Écrit un rapport détaillé
  --force                             Remplace la sortie si elle existe
  --help                              Affiche cette aide

Le traitement améliore le bruit, les clics, la dynamique et le niveau. Il ne
fabrique pas une interprétation humaine et ne remplace pas une bonne génération.`);
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--help" || value === "-h") args.help = true;
    else if (value.startsWith("--")) args[value.slice(2)] = argv[index + 1] && !argv[index + 1].startsWith("--") ? argv[++index] : true;
  }
  return args;
}

function requiredString(value, label) {
  if (typeof value !== "string" || !value.trim()) throw new Error(`${label} est requis.`);
  return value.trim();
}

function assertChoice(value, choices, label) {
  if (!choices.has(value)) throw new Error(`${label} invalide : ${value}. Valeurs acceptées : ${[...choices].join(", ")}.`);
}

function optionalToggle(value, label, defaultValue = false) {
  if (value === undefined) return defaultValue;
  if (value === true || value === "true" || value === "on") return true;
  if (value === false || value === "false" || value === "off") return false;
  throw new Error(`${label} doit valoir on/off ou true/false.`);
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) { usage(); return; }

  const inputPath = path.resolve(requiredString(args.input, "--input"));
  const outputPath = path.resolve(requiredString(args.output, "--output"));
  const source = args["voice-source"] ?? "generated";
  const pace = args["voice-pace"] ?? "normal";
  const hum = args.hum ?? (source === "recorded" ? "auto" : "off");
  const declip = optionalToggle(args.declip, "--declip");
  const force = optionalToggle(args.force, "--force");
  assertChoice(source, VOICE_SOURCES, "--voice-source");
  assertChoice(pace, VOICE_PACES, "--voice-pace");
  assertChoice(hum, VOICE_HUMS, "--hum");
  const report = await polishVoiceFile({
    inputPath,
    outputPath,
    source,
    pace,
    hum,
    declip,
    force,
    reportPath: args.report ? path.resolve(String(args.report)) : null,
  });
  console.log(`Voix traitée : ${report.output}`);
  console.log(`Profil : ${report.source} · cadence : ${report.pace} · cible : ${report.target.loudness}`);
  if (args.report) console.log(`Rapport : ${path.resolve(String(args.report))}`);
}

main().catch((error) => {
  console.error(`Erreur : ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});
