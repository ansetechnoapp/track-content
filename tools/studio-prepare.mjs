#!/usr/bin/env node

import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";

const CLEARED_RIGHTS = new Set(["owned", "licensed", "public-domain"]);

function usage() {
  console.log(`Usage:
  node tools/studio-prepare.mjs --manifest <plan.json> --output <project-dir>

The command creates a local production workspace without downloading or copying
the reference video. It returns exit code 2 when the project is prepared but
blocked by missing rights.`);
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

function asArray(value) {
  return Array.isArray(value) ? value : [];
}

function csvCell(value) {
  const text = String(value ?? "").replaceAll('"', '""');
  return `"${text}"`;
}

async function ensureOutputIsSafe(outputDir) {
  try {
    const entries = await readdir(outputDir);
    if (entries.length) throw new Error(`Le dossier de sortie n’est pas vide : ${outputDir}. Choisissez un nouveau dossier.`);
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
    await mkdir(outputDir, { recursive: true });
  }
}

async function writeText(filePath, content) {
  await mkdir(path.dirname(filePath), { recursive: true });
  await writeFile(filePath, content, "utf8");
}

async function writeJson(filePath, value) {
  await writeText(filePath, `${JSON.stringify(value, null, 2)}\n`);
}

function rightsState(manifest) {
  const rights = manifest.rights ?? {};
  const status = typeof rights.status === "string" ? rights.status : "unknown";
  const note = typeof rights.note === "string" ? rights.note.trim() : "";
  const blockingReasons = asArray(rights.blockingReasons).filter((item) => typeof item === "string");
  const cleared = CLEARED_RIGHTS.has(status) && note.length > 0;
  return {
    status,
    note,
    cleared,
    blockingReasons: cleared ? [] : [...blockingReasons, "Aucune production média ne doit démarrer avant une preuve de droits exploitable."],
  };
}

function buildStoryboardCsv(storyboard) {
  const rows = ["timecode,purpose,visual,narration"];
  for (const scene of asArray(storyboard)) {
    rows.push([scene.timecode, scene.purpose, scene.visual, scene.narration].map(csvCell).join(","));
  }
  return `${rows.join("\n")}\n`;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    usage();
    return;
  }

  const manifestPath = path.resolve(requiredString(args.manifest, "--manifest"));
  const outputDir = path.resolve(requiredString(args.output, "--output"));
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  const rights = rightsState(manifest);
  const source = manifest.source ?? {};
  const brief = manifest.brief ?? {};
  const projectId = typeof manifest.projectId === "string" && manifest.projectId.trim() ? manifest.projectId.trim() : path.basename(outputDir);

  await ensureOutputIsSafe(outputDir);
  await writeJson(path.join(outputDir, "manifest.json"), manifest);
  await writeJson(path.join(outputDir, "00_rights", "rights-check.json"), {
    projectId,
    checkedAt: new Date().toISOString(),
    sourceUrl: source.url ?? null,
    status: rights.status,
    note: rights.note,
    cleared: rights.cleared,
    blockingReasons: rights.blockingReasons,
  });

  await writeText(path.join(outputDir, "README.md"), `# ${projectId}\n\n` +
    `Ce dossier a été préparé localement par Track / Content.\n\n` +
    `- Statut des droits : **${rights.status}**\n` +
    `- Production média autorisée : **${rights.cleared ? "oui, après relecture humaine" : "non"}**\n` +
    `- La référence sert à comprendre un sujet ; elle n’est pas copiée dans ce dossier.\n\n` +
    `${rights.blockingReasons.length ? `## Blocages\n\n${rights.blockingReasons.map((reason) => `- ${reason}`).join("\n")}\n\n` : ""}` +
    `## Dossiers\n\n` +
     `- 00_rights : preuve, statut et journal de droits\n` +
     `- 01_brief : angle, public et différenciation\n` +
     `- 02_script : texte de travail à relire\n` +
     `- 03_storyboard : découpage vertical\n` +
     `- 04_assets : fichiers détenus, licenciés ou créés localement\n` +
     `- 05_audio : narration et sous-titres\n` +
     `- 06_edit : préparation du montage Kdenlive\n` +
     `- 07_export : sorties finales après validation\n`);

  await writeText(path.join(outputDir, "01_brief", "brief.md"), `# Brief original\n\n` +
    `- Niche : ${brief.niche ?? "à préciser"}\n` +
    `- Public : ${brief.audience ?? "à préciser"}\n` +
    `- Angle : ${brief.originalAngle ?? "à préciser"}\n` +
    `- Promesse : ${brief.promise ?? "à préciser"}\n` +
    `- Différenciation : ${brief.differentiator ?? "à préciser"}\n\n` +
    `## Source étudiée\n\n` +
    `- Titre : ${source.title ?? "inconnu"}\n` +
    `- URL : ${source.url ?? "inconnue"}\n` +
    `- Chaîne : ${source.channelName ?? "inconnue"}\n`);
  await writeText(path.join(outputDir, "02_script", "script.txt"), `${typeof manifest.script === "string" ? manifest.script : "Script à rédiger."}\n`);
  await writeText(path.join(outputDir, "03_storyboard", "storyboard.csv"), buildStoryboardCsv(manifest.storyboard));
  await writeText(path.join(outputDir, "04_assets", "ASSETS.md"), `# Assets à préparer\n\n${asArray(manifest.assetChecklist).map((item) => `- [ ] ${item}`).join("\n") || "- [ ] Ajouter un asset autorisé et sa preuve de licence."}\n`);
  await writeText(path.join(outputDir, "05_audio", "README.md"), `# Audio\n\nEnregistrer ou générer localement une voix dont la licence autorise l’usage prévu. Ne pas reprendre automatiquement la voix ou la musique de la référence.\n\n## Post-traitement local\n\nAprès la génération TTS ou l’import d’une prise audio, traiter le fichier avant le montage :\n\n\`pnpm run voice:polish -- --input voix-source.wav --output voix-propre.wav --voice-source generated --voice-pace normal --report voix-propre.json --force\`\n\n- \`generated\` : traitement léger qui conserve le timbre de la voix synthétique.\n- \`recorded\` : réduction de bruit adaptative, clics impulsifs, compression légère et normalisation.\n- \`calm\` ou \`fast\` : changement de cadence limité à 4 % ; cela ne crée pas une nouvelle interprétation.\n- Contrôler toujours le résultat avant de remplacer la voix dans la vidéo.\n\nLe rendu vidéo peut aussi appliquer automatiquement cette étape avec \`--polish-audio\`, \`--voice-source\` et \`--voice-pace\`.\n\nSous-titres : préparer un fichier SRT après validation de la narration.\n`);
  await writeText(path.join(outputDir, "06_edit", "README.md"), `# Montage\n\nCréer le projet Kdenlive en 9:16. Importer uniquement les assets placés dans 04_assets après contrôle de leurs droits.\n\nLe rendu FFmpeg optionnel attend une image de fond, un fichier audio et, si nécessaire, un fichier SRT.\n`);
  await writeText(path.join(outputDir, "07_export", "README.md"), `# Export\n\nExporter en MP4 vertical 1080x1920 après validation humaine du script, des faits, des droits, de l’audio et des sous-titres.\n`);

  console.log(`Projet préparé : ${outputDir}`);
  console.log(`Droits : ${rights.cleared ? "validés pour relecture" : "bloqués — préparation uniquement"}`);
  if (!rights.cleared) process.exitCode = 2;
}

main().catch((error) => {
  console.error(`Erreur : ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});
