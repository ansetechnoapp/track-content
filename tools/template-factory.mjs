#!/usr/bin/env node
/**
 * Usine d'ingestion « Template & Skill Factory » (Lot 4).
 *
 * Absorbe une vidéo de référence (URL ou MP4 local, durée libre — y compris > 30 s,
 * découpée automatiquement en fenêtres/beats <= 30 s) ou un paquet de templates/skills :
 * 1) Sonde vidéo + détection de coupes visuelles sur toute la durée utile
 * 2) Génération du Pêle-mêle Augmenté WebP (~60–110 Ko) dans <templates-hub>/boards/
 * 3) Synchronisation optionnelle vers ImageKit / Publitio / Cloudinary sans CB
 * 4) Création / enrichissement du blueprint multi-scènes + TemplateManifest JSON + SKILL.md lié
 * 5) Suppression du MP4 téléchargé temporaire pour garder le hub ultra-léger
 * 6) Prépare le manifeste pour l'indexation SQLite FTS5 (`editing-studio template index`)
 */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createWriteStream, existsSync } from "node:fs";
import { mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { ensureTemplatesHubLayout, TEMPLATES_HUB_LOCK_NAME } from "./templates-hub-paths.mjs";
import { generateBoardSet, resolveFfmpegTools } from "./template-board-generator.mjs";
import { templateTaxonomy } from "./template-taxonomy.mjs";
import { uploadBoardToPool } from "./cdn-storage-pool.mjs";
import { hashSourceVideo, storeTemplateReference, templateSchemaReference } from "./template-reference-store.mjs";
import { probeVideo } from "./video-media-probe.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const RESOURCES = { profile: "light", memoryMiB: 512, cpuThreads: 1, locks: [TEMPLATES_HUB_LOCK_NAME] };

export function parseFactoryArgs(argv) {
  let source = "";
  let slug = "";
  let title = "";
  let skillId = "";
  let referenceId = "";
  let creator = "";
  let platform = "";
  let discoveryPageUrl = "";
  let originalPostUrl = "";
  let sourceVideoUrl = "";
  let rightsStatus = "unverified";
  let sceneThreshold = 0.28;
  let syncCdn = false;
  let coldBackup = false;
  let mode = "reference_only";
  let narrativeRole = "hook";
  let motionEnergy = "kinetic";
  let mediaMode = "graphic-only";
  let rows = 4;

  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if ([
      "--slug", "--title", "--skill", "--scene-threshold", "--rows", "--reference-id", "--creator",
      "--platform", "--discovery-url", "--post-url", "--source-video-url", "--rights-status", "--mode",
      "--narrative-role", "--motion-energy", "--media-mode",
    ].includes(token)) {
      const value = argv[i + 1];
      i += 1;
      if (!value || value.startsWith("--")) throw new Error(`L'option ${token} attend une valeur.`);
      if (token === "--slug") slug = value;
      else if (token === "--title") title = value;
      else if (token === "--skill") skillId = value;
      else if (token === "--scene-threshold") sceneThreshold = Number(value);
      else if (token === "--rows") {
        rows = Number(value);
        if (!Number.isInteger(rows) || rows < 2 || rows > 4) {
          throw new Error("L'option --rows attend un entier compris entre 2 et 4.");
        }
      }
      else if (token === "--reference-id") referenceId = value;
      else if (token === "--creator") creator = value;
      else if (token === "--platform") platform = value;
      else if (token === "--discovery-url") discoveryPageUrl = value;
      else if (token === "--post-url") originalPostUrl = value;
      else if (token === "--source-video-url") sourceVideoUrl = value;
      else if (token === "--rights-status") rightsStatus = value;
      else if (token === "--mode") {
        if (!["reference_only", "scaffold"].includes(value)) throw new Error("L’option --mode attend reference_only ou scaffold.");
        mode = value;
      }
      else if (token === "--narrative-role") narrativeRole = value;
      else if (token === "--motion-energy") motionEnergy = value;
      else if (token === "--media-mode") mediaMode = value;
      continue;
    }
    if (token === "--cold-backup") {
      coldBackup = true;
      continue;
    }
    if (token === "--sync-cdn") {
      const value = String(argv[i + 1] || "").toLowerCase();
      if (["true", "false", "online", "local_only"].includes(value)) {
        syncCdn = value === "true" || value === "online";
        i += 1;
      } else {
        syncCdn = true;
      }
      continue;
    }
    if (token.startsWith("--")) throw new Error(`Option inconnue : ${token}`);
    if (source) throw new Error("Une seule source vidéo peut être ingérée à la fois.");
    source = token;
  }
  if (!source) {
    throw new Error(
      "Utilisation : node tools/template-factory.mjs <url-ou-mp4> [--slug <id>] [--title <nom>] [--skill <skill-id>] [--rows 2|3|4] [--reference-id <id>] [--creator <nom>] [--platform <site>] [--discovery-url <https-url>] [--post-url <https-url>] [--source-video-url <https-url>] [--rights-status unverified|licensed|permission_granted|public_domain|restricted] [--sync-cdn [online|local_only]]",
    );
  }
  const isUrl = /^https?:\/\//iu.test(source);
  if (!Number.isFinite(sceneThreshold) || sceneThreshold < 0 || sceneThreshold > 1) {
    throw new Error("L'option --scene-threshold doit être comprise entre 0 et 1.");
  }
  if (!isUrl && !path.isAbsolute(source)) source = path.resolve(ROOT, source);
  return {
    source, isUrl, slug, title, skillId, referenceId, creator, platform, discoveryPageUrl,
    originalPostUrl, sourceVideoUrl, rightsStatus, sceneThreshold, syncCdn, coldBackup, mode,
    narrativeRole, motionEnergy, mediaMode, rows,
  };
}

function runProcess(executable, args, timeout = 180_000) {
  const result = spawnSync(executable, args, {
    cwd: ROOT,
    encoding: "buffer",
    windowsHide: true,
    timeout,
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw new Error(`${executable} introuvable : ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(`${executable} a échoué : ${(result.stderr ? result.stderr.toString("utf8") : "").slice(-700)}`);
  }
  return result;
}

async function downloadTempVideo(url, destination) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 180_000);
  try {
    const response = await fetch(url, {
      redirect: "follow",
      signal: controller.signal,
      headers: { "user-agent": "Track-Content-Template-Factory/1.0" },
    });
    if (!response.ok || !response.body) throw new Error(`Téléchargement refusé (${response.status}) par ${url}.`);
    await pipeline(Readable.fromWeb(response.body), createWriteStream(destination));
  } finally {
    clearTimeout(timer);
  }
  const info = await stat(destination);
  if (info.size < 1024) throw new Error("Vidéo téléchargée vide ou invalide.");
}

function sanitizeSlug(raw) {
  return String(raw || "template-web")
    .toLowerCase()
    .replace(/[^a-z0-9-]+/gu, "-")
    .replace(/^-+|-+$/gu, "")
    .slice(0, 64) || "template-web";
}

function detectAllSceneCuts(ffmpeg, videoPath, durationSeconds, threshold) {
  const log = runProcess(ffmpeg, [
    "-hide_banner", "-nostats", "-i", videoPath,
    "-vf", `select='gt(scene,${threshold})',showinfo`, "-an", "-f", "null", "-",
  ]);
  const text = (log.stdout ? log.stdout.toString("utf8") : "") + (log.stderr ? log.stderr.toString("utf8") : "");
  const times = [];
  for (const match of text.matchAll(/pts_time:([0-9.]+)/gu)) {
    const val = Number(match[1]);
    if (Number.isFinite(val) && val > 0 && val < durationSeconds) {
      if (!times.length || val - times[times.length - 1] >= 0.25) {
        times.push(Number(val.toFixed(3)));
      }
    }
  }
  return times;
}

export function samplePaletteHex(ffmpeg, videoPath, timestamps, { run = runProcess } = {}) {
  const picks = timestamps.slice(0, 6);
  const buckets = new Map();
  for (const ts of picks) {
    const raw = run(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-ss", String(ts), "-i", videoPath,
      "-frames:v", "1", "-vf", "scale=96:96:flags=area", "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
    ]).stdout;
    for (let i = 0; i + 2 < raw.length; i += 3) {
      const rgb = [raw[i], raw[i + 1], raw[i + 2]];
      const max = Math.max(...rgb), min = Math.min(...rgb);
      const chroma = max === 0 ? 0 : (max - min) / max;
      const key = rgb.map((channel) => Math.round(channel / 16) * 16).join(",");
      const entry = buckets.get(key) || { rgb, weight: 0, chroma };
      entry.weight += 1;
      buckets.set(key, entry);
    }
  }
  const luminance = ([r, g, b]) => (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  const sorted = [...buckets.values()].sort((left, right) => right.weight - left.weight);
  const backgroundEntry = sorted.find((entry) => entry.chroma < 0.25) || sorted[0];
  const background = backgroundEntry?.rgb || [16, 18, 22];
  const accentEntry = sorted
    .filter((entry) => entry.chroma >= 0.4 && Math.abs(luminance(entry.rgb) - luminance(background)) >= 0.25)
    .sort((left, right) => (right.chroma * Math.sqrt(right.weight)) - (left.chroma * Math.sqrt(left.weight)))[0];
  const accent = accentEntry?.rgb || [198, 255, 51];
  const secondary = luminance(background) < 0.5 ? [242, 244, 247] : [17, 24, 39];
  const toHex = (rgb) => "#" + rgb.map((channel) => Math.max(0, Math.min(255, Math.round(channel))).toString(16).padStart(2, "0")).join("").toUpperCase();
  return { background: toHex(background), accent: toHex(accent), secondary: toHex(secondary) };
}

export function chunkIntoScenes(durationSeconds, sceneTimes) {
  const points = [0, ...sceneTimes, durationSeconds];
  const segments = [];
  let start = 0;
  for (let i = 1; i < points.length; i += 1) {
    const end = points[i];
    if (end - start >= 1 || i === points.length - 1) {
      const durationUs = Math.max(500_000, Math.min(30_000_000, Math.round((end - start) * 1_000_000)));
      segments.push({
        index: segments.length + 1,
        startSeconds: Number(start.toFixed(6)),
        durationSeconds: durationUs / 1_000_000,
        durationUs,
      });
      start = end;
    }
  }
  if (!segments.length) {
    const durationUs = Math.max(500_000, Math.min(30_000_000, Math.round(durationSeconds * 1_000_000)));
    segments.push({ index: 1, startSeconds: 0, durationSeconds: durationUs / 1_000_000, durationUs });
  }
  return segments;
}

export async function runTemplateFactory(options) {
  return withResourceLease(RESOURCES, () => runTemplateFactoryUnlocked(options));
}

async function runTemplateFactoryUnlocked(options) {
  const layout = await ensureTemplatesHubLayout();
  const { ffmpeg, ffprobe } = resolveFfmpegTools();
  const slug = sanitizeSlug(options.slug || path.basename(options.source, path.extname(options.source)));
  const title = options.title || slug.replace(/-/gu, " ");
  const skillId = sanitizeSlug(options.skillId || `${slug}-skill`);

  let localVideo = options.source;
  let downloaded = false;
  try {
    if (options.isUrl) {
      localVideo = path.join(layout.hubRoot, `.ingest-${slug}-${Date.now()}.mp4`);
      downloaded = true;
      await downloadTempVideo(options.source, localVideo);
    } else if (!existsSync(localVideo)) {
      throw new Error(`Fichier vidéo introuvable : ${localVideo}`);
    }
    const probe = probeVideo(localVideo, { ffprobe });
    const sourceIdentity = await hashSourceVideo(localVideo);
    const sceneTimes = detectAllSceneCuts(ffmpeg, localVideo, probe.durationSeconds, options.sceneThreshold);
    const samplingTimes = sceneTimes.length
      ? sceneTimes
      : Array.from({ length: Math.max(1, Math.floor(probe.durationSeconds)) }, (_, index) => Math.min(index + 0.5, probe.durationSeconds * 0.5));
    const palette = samplePaletteHex(ffmpeg, localVideo, samplingTimes);
    const boardSet = await generateBoardSet(localVideo, {
      columns: 4,
      rows: options.rows,
      sceneTimes,
    });
    const board = boardSet.primaryBoard;

    const boardSyncs = [];
    if (options.syncCdn || options.coldBackup) {
      for (const entry of boardSet.boards) {
        boardSyncs.push(await uploadBoardToPool(entry.path, {
          sha256: entry.sha256,
          coldBackup: Boolean(options.coldBackup),
        }));
      }
    }
    const cdnSync = boardSyncs[0] || {
      synced: false,
      provider: "local_only",
      urls: [],
      reason: "Synchronisation CDN non demandée.",
    };
    const boardUrls = boardSyncs.flatMap((entry) => entry.urls || []).slice(0, 12);
    const reference = await storeTemplateReference(layout, {
      referenceId: options.referenceId,
      sourceSha256: sourceIdentity.sha256,
      sourceBytes: sourceIdentity.bytes,
      durationUs: Math.round(probe.durationSeconds * 1_000_000),
      creator: options.creator,
      platform: options.platform,
      discoveryPageUrl: options.discoveryPageUrl,
      originalPostUrl: options.originalPostUrl,
      sourceVideoUrl: options.sourceVideoUrl || (options.isUrl && /^https:\/\//iu.test(options.source) ? options.source : ""),
      rightsStatus: options.rightsStatus || "unverified",
    });

    const taxonomy = templateTaxonomy({
      narrativeRole: options.narrativeRole,
      motionEnergy: options.motionEnergy,
      mediaMode: options.mediaMode,
    });
    const boards = boardSet.boards.map((entry, index) => ({
      ...entry,
      urls: boardSyncs[index]?.urls || [],
      cdnProvider: boardSyncs[index]?.provider || "local_only",
      cdnSynced: Boolean(boardSyncs[index]?.synced),
      coldBackup: boardSyncs[index]?.coldBackup || null,
    }));
    const segments = chunkIntoScenes(probe.durationSeconds, sceneTimes);
    if (options.mode === "reference_only") {
      return {
        mode: "reference_only",
        slug,
        referenceId: reference.id,
        referenceVersion: reference.version,
        referencePath: reference.path,
        sourceVideoSha256: sourceIdentity.sha256,
        sourceVideoBytes: sourceIdentity.bytes,
        boards,
        palette,
        taxonomy,
        detectedCuts: sceneTimes,
        suggestedBeats: segments,
        nextStep: "Inspecter la planche puis rédiger un TemplateManifest typé",
      };
    }
    let templateVersion = await nextManifestVersion(layout.manifestsDir, slug);
    const manifest = {
      $schema: templateSchemaReference(layout.manifestsDir, "manifest"),
      id: slug,
      version: templateVersion,
      kind: "scene",
      category: "motion",
      maturity: "scaffold",
      name: title,
      description: `Template extrait d’une vidéo de référence (${probe.durationSeconds.toFixed(1)} s, ${sceneTimes.length + 1} plans détectés).`,
      durationSecondsDefault: Math.max(1, Math.round(segments[0].durationUs / 1_000_000)),
      durationSecondsRange: [1, 30],
      durationUsDefault: segments[0].durationUs,
      durationUsRange: [500_000, 30_000_000],
      taxonomyVersion: taxonomy.taxonomyVersion,
      supportedAspectRatios: ["16:9", "9:16"],
      skillId,
      toneTags: ["web-extracted", taxonomy.motionEnergy],
      intentTags: [taxonomy.narrativeRole, taxonomy.mediaMode, "modular"],
      beatMarkers: sceneTimes.slice(0, 16).map((t, idx) => ({
        id: `beat-${idx + 1}`,
        label: `Coupe ${idx + 1} (${t.toFixed(2)}s)`,
        offsetUs: Math.round(t * 1_000_000),
      })),
      boardSha256: board.sha256,
      boardUrls,
      reference: { id: reference.id, version: reference.version },
      parameters: [
        { key: "kicker", type: "text", label: "Surtitre", default: "POINT CLÉ", targetClipRole: "kicker", maxChars: 60 },
        { key: "headline", type: "text", label: "Titre principal", default: title, targetClipRole: "headline", maxChars: 80 },
        { key: "badge", type: "text", label: "Badge accent", default: "À VÉRIFIER", targetClipRole: "badge", maxChars: 40 },
        { key: "backgroundColor", type: "color_hex", label: "Fond", default: palette.background, targetClipRole: "background" },
        { key: "accentColor", type: "color_hex", label: "Accent", default: palette.accent, targetClipRole: "badge" },
        { key: "secondaryColor", type: "color_hex", label: "Secondaire", default: palette.secondary, targetClipRole: "headline" },
        { key: "durationSeconds", type: "integer", label: "Durée globale (secondes, compatibilité)", default: Math.max(1, Math.round(segments[0].durationUs / 1_000_000)), minimum: 1, maximum: 30, targetClipRole: "timeline_duration" },
        { key: "durationUs", type: "integer", label: "Durée globale exacte (microsecondes)", default: segments[0].durationUs, minimum: 500_000, maximum: 30_000_000, targetClipRole: "timeline_duration" },
      ],
      timelineRecipe: {
        tracks: [
          { name: "V_Fond", kind: "video" },
          { name: "V_Titre", kind: "video" },
          { name: "V_Badge", kind: "video" },
        ],
        clips: [
          {
            role: "background",
            label: "Fond graphique",
            kind: "graphic",
            track: "V_Fond",
            offsetUs: 0,
            durationUs: segments[0].durationUs,
            style: {
              boxStyle: {
                widthPercent: 100,
                heightPercent: 100,
                backgroundColorParameter: "backgroundColor",
                vectorRig: {
                  version: 1,
                  elements: [
                    { kind: "rect", x: 0, y: 0, w: 100, h: 100, fill: "surface" },
                    { kind: "viewfinder", corner_size: 6, stroke: "accent", stroke_width: 1.5, rec_dot: true },
                  ],
                },
              },
            },
          },
          {
            role: "kicker",
            kind: "text",
            track: "V_Titre",
            offsetUs: 0,
            durationUs: segments[0].durationUs,
            parameterKey: "kicker",
            textTemplate: "{{kicker}}",
            style: {
              fontSizePx: 22,
              fontWeight: "bold",
              uppercase: true,
              align: "left",
              xPercent: 10,
              yPercent: 22,
              colorParameter: "accentColor",
              boxStyle: { widthPercent: 80 },
            },
            keyframes: [
              { property: "opacity", offsetUs: 0, timingAnchor: "from_start", value: 0, interpolation: "snappy" },
              { property: "opacity", offsetUs: 220000, value: 1 },
            ],
          },
          {
            role: "headline",
            kind: "text",
            track: "V_Titre",
            offsetUs: 120000,
            durationUs: Math.max(1, segments[0].durationUs - 120000),
            parameterKey: "headline",
            textTemplate: "{{headline}}",
            style: {
              fontSizePx: 64,
              fontWeight: "bold",
              autoShrinkMinPx: 28,
              align: "left",
              xPercent: 10,
              yPercent: 42,
              colorParameter: "secondaryColor",
              boxStyle: { widthPercent: 80 },
            },
            aspectRatioStyles: {
              "9:16": { fontSizePx: 52, xPercent: 8, boxStyle: { widthPercent: 84 } },
            },
            keyframes: [
              { property: "position_y", offsetUs: 0, timingAnchor: "from_start", value: 24, interpolation: "snappy" },
              { property: "position_y", offsetUs: 280000, value: 0 },
              { property: "opacity", offsetUs: 0, timingAnchor: "from_start", value: 0 },
              { property: "opacity", offsetUs: 220000, value: 1 },
            ],
          },
          {
            role: "badge",
            kind: "text",
            track: "V_Badge",
            offsetUs: 300000,
            durationUs: Math.max(1, segments[0].durationUs - 300000),
            parameterKey: "badge",
            textTemplate: "{{badge}}",
            style: {
              fontSizePx: 26,
              fontWeight: "bold",
              align: "center",
              xPercent: 50,
              yPercent: 70,
              colorParameter: "accentColor",
              boxStyle: {
                widthPercent: 44,
                heightPercent: 10,
                backgroundColorHex: "#0B0D10",
                borderColorParameter: "accentColor",
                borderWidthPx: 2,
                cornerRadiusPx: 8,
                proceduralPattern: "angled_neon_badge",
              },
            },
            aspectRatioStyles: {
              "9:16": { fontSizePx: 22, boxStyle: { widthPercent: 64, heightPercent: 7 } },
            },
            keyframes: [
              { property: "scale_x", offsetUs: 0, timingAnchor: "from_start", value: 0.85, interpolation: "spring_overshoot" },
              { property: "scale_x", offsetUs: 280000, value: 1 },
              { property: "scale_y", offsetUs: 0, timingAnchor: "from_start", value: 0.85, interpolation: "spring_overshoot" },
              { property: "scale_y", offsetUs: 280000, value: 1 },
            ],
          },
        ],
      },
    };

    const skillFiles = await ensureTemplateSkill(layout, {
      skillId,
      title,
      probe,
      sceneTimes,
      segments,
      palette,
      taxonomy,
      reference,
      sourceIdentity,
    });
    const skillPin = pinTemplateManifestSkill(manifest, skillFiles);

    let manifestPath;
    while (true) {
      manifest.version = templateVersion;
      manifestPath = path.join(layout.manifestsDir, `${slug}.v${templateVersion}.json`);
      try {
        await writeFile(manifestPath, JSON.stringify(manifest, null, 2) + "\n", { encoding: "utf8", flag: "wx" });
        break;
      } catch (error) {
        if (error?.code !== "EEXIST") throw error;
        templateVersion += 1;
      }
    }

    return {
      mode: "scaffold",
      slug,
      version: templateVersion,
      manifestPath,
      referenceId: reference.id,
      referenceVersion: reference.version,
      referencePath: reference.path,
      sourceVideoSha256: sourceIdentity.sha256,
      sourceVideoBytes: sourceIdentity.bytes,
      skillMdPath: skillFiles.markdownPath,
      skillPinStatus: skillPin.status,
      skillVersion: skillPin.version,
      skillSha256: skillPin.sha256,
      boardPath: board.path,
      boardSha256: board.sha256,
      boardBytes: board.bytes,
      boardUrls,
      boards,
      taxonomy,
      cdnProvider: cdnSync.provider || "local_only",
      cdnSynced: Boolean(cdnSync.synced),
      cdnReason: cdnSync.reason || null,
      catalogIndexCommand: "editing-studio template index",
      sourceDurationSeconds: probe.durationSeconds,
      detectedCuts: sceneTimes,
      palette,
    };
  } finally {
    if (downloaded && existsSync(localVideo)) {
      await rm(localVideo, { force: true }).catch(() => {});
    }
  }
}

export async function ensureTemplateSkill(layout, {
  skillId,
  title,
  probe,
  sceneTimes,
  segments,
  palette,
  taxonomy = templateTaxonomy(),
  reference,
  sourceIdentity,
}) {
  await mkdir(layout.skillsDir, { recursive: true });
  const markdownPath = path.join(layout.skillsDir, `${skillId}.md`);
  const rulesPath = path.join(layout.skillsDir, `${skillId}.rules.json`);
  const skillMd = `# ${title} — Skill de réalisation\n\n`
    + `Source analysée : vidéo de référence (${probe.durationSeconds.toFixed(1)} s, ${probe.width}×${probe.height} @ ${probe.fps} i/s, ${sceneTimes.length + 1} plans).\n\n`
    + `Fiche de provenance : ${reference.id} v${reference.version} · statut des droits : ${reference.rightsStatus}. La vidéo source reste une référence d’analyse; elle n’est pas un média du template.\n\n`
    + `## Quand l’utiliser\n- Accroche rapide ou explication structurée en beats courts (${segments.map((s) => `${s.durationSeconds}s`).join(", ")}).\n\n`
    + `## Règles de rythme & lisibilité\n- Conserver des textes courts (<= 8 mots par titre).\n- Caler les changements de brique sur les temps forts de la voix off ou des SFX.\n- Adapter la palette (${palette.background} / ${palette.accent}) au projet actif si ce n’est pas un sujet tech.\n- Garder les textes éditables sur des pistes texte et les formes sur des pistes graphiques.\n- Ne pas insérer la vidéo de référence comme arrière-plan du template.\n`;
  const skillRules = JSON.stringify({
    skillId,
    version: "1.0.0",
    sourceReference: { id: reference.id, version: reference.version },
    sourceVideoSha256: sourceIdentity.sha256,
    intendedUse: "visual_analysis_only",
    summary: `Extrait de ${probe.durationSeconds.toFixed(1)}s (${sceneTimes.length + 1} plans), palette ${palette.background}/${palette.accent}.`,
    averageBeatSeconds: sceneTimes.length ? Number((probe.durationSeconds / sceneTimes.length).toFixed(2)) : probe.durationSeconds,
    palette,
    taxonomy,
    avoidList: ["Dépasser 8 mots sur un écran split/hook", "Garder la palette source si elle contredit le ton du projet", "Insérer la vidéo source dans le template", "Traiter une forme graphique comme un clip texte"],
  }, null, 2) + "\n";

  await writeIfMissing(markdownPath, skillMd);
  await writeIfMissing(rulesPath, skillRules);
  try {
    JSON.parse(await readFile(rulesPath, "utf8"));
  } catch (error) {
    throw new Error(`Le fichier de règles du skill « ${skillId} » est absent ou invalide : ${error.message}`);
  }
  const markdown = await readFile(markdownPath, "utf8");
  const rulesJson = await readFile(rulesPath, "utf8");
  const rules = JSON.parse(rulesJson);
  const version = validLinkedSkillVersion(rules, rulesJson);
  return {
    markdownPath,
    rulesPath,
    markdown,
    rules,
    version,
    sha256: version ? linkedSkillSha256(markdown, rules) : null,
  };
}

export function validLinkedSkillVersion(rules, rulesJson = "") {
  const version = rules && typeof rules === "object" && !Array.isArray(rules) ? rules.version : undefined;
  if (typeof version === "string") return version.trim() && version.length <= 64 ? version : null;
  if (typeof version === "number") {
    const rawVersion = rawTopLevelJsonValue(rulesJson, "version");
    if (!rawVersion || !/^(?:0|[1-9][0-9]*)$/u.test(rawVersion)) return null;
    const exactVersion = BigInt(rawVersion);
    return exactVersion <= 18_446_744_073_709_551_615n ? exactVersion.toString() : null;
  }
  return null;
}

function rawTopLevelJsonValue(jsonText, property) {
  if (typeof jsonText !== "string") return null;
  let index = skipJsonWhitespace(jsonText, 0);
  if (jsonText[index] !== "{") return null;
  index = skipJsonWhitespace(jsonText, index + 1);
  let result = null;
  while (index < jsonText.length && jsonText[index] !== "}") {
    if (jsonText[index] !== '"') return null;
    const keyEnd = scanJsonString(jsonText, index);
    const key = JSON.parse(jsonText.slice(index, keyEnd));
    index = skipJsonWhitespace(jsonText, keyEnd);
    if (jsonText[index] !== ":") return null;
    const valueStart = skipJsonWhitespace(jsonText, index + 1);
    const valueEnd = scanJsonValue(jsonText, valueStart);
    if (valueEnd <= valueStart) return null;
    if (key === property) result = jsonText.slice(valueStart, valueEnd).trim();
    index = skipJsonWhitespace(jsonText, valueEnd);
    if (jsonText[index] !== ",") break;
    index = skipJsonWhitespace(jsonText, index + 1);
  }
  return result;
}

function scanJsonString(text, start) {
  for (let index = start + 1; index < text.length; index += 1) {
    if (text[index] === "\\") index += 1;
    else if (text[index] === '"') return index + 1;
  }
  return text.length;
}

function scanJsonValue(text, start) {
  if (text[start] === '"') return scanJsonString(text, start);
  if (text[start] !== "{" && text[start] !== "[") {
    let end = start;
    while (end < text.length && !/[\s,}\]]/u.test(text[end])) end += 1;
    return end;
  }
  const stack = [text[start] === "{" ? "}" : "]"];
  let inString = false;
  for (let index = start + 1; index < text.length; index += 1) {
    const char = text[index];
    if (inString) {
      if (char === "\\") index += 1;
      else if (char === '"') inString = false;
      continue;
    }
    if (char === '"') inString = true;
    else if (char === "{") stack.push("}");
    else if (char === "[") stack.push("]");
    else if (char === stack[stack.length - 1]) {
      stack.pop();
      if (stack.length === 0) return index + 1;
    }
  }
  return text.length;
}

function skipJsonWhitespace(text, start) {
  let index = start;
  while (index < text.length && /\s/u.test(text[index])) index += 1;
  return index;
}

export function canonicalRulesJson(value) {
  if (Array.isArray(value)) return `[${value.map(canonicalRulesJson).join(",")}]`;
  if (value && typeof value === "object") {
    const keys = Object.keys(value).sort((left, right) => Buffer.compare(Buffer.from(left, "utf8"), Buffer.from(right, "utf8")));
    return `{${keys.map((key) => `${JSON.stringify(key)}:${canonicalRulesJson(value[key])}`).join(",")}}`;
  }
  return JSON.stringify(value);
}

export function linkedSkillSha256(markdown, rules) {
  const markdownBytes = Buffer.from(markdown, "utf8");
  const rulesBytes = Buffer.from(canonicalRulesJson(rules), "utf8");
  const markdownLength = Buffer.alloc(8);
  markdownLength.writeBigUInt64BE(BigInt(markdownBytes.length));
  const rulesLength = Buffer.alloc(8);
  rulesLength.writeBigUInt64BE(BigInt(rulesBytes.length));
  return createHash("sha256")
    .update(Buffer.from("track-content-linked-skill-v1\0", "utf8"))
    .update(markdownLength)
    .update(markdownBytes)
    .update(rulesLength)
    .update(rulesBytes)
    .digest("hex");
}

export function pinTemplateManifestSkill(manifest, skill) {
  if (!skill.version || !/^[a-f0-9]{64}$/u.test(skill.sha256 || "")) {
    return { status: "unpinned", version: null, sha256: null };
  }
  manifest.skillVersion = skill.version;
  manifest.skillSha256 = skill.sha256;
  return { status: "pinned", version: skill.version, sha256: skill.sha256 };
}

async function writeIfMissing(filePath, content) {
  try {
    await writeFile(filePath, content, { encoding: "utf8", flag: "wx" });
  } catch (error) {
    if (error?.code !== "EEXIST") throw error;
  }
}

async function nextManifestVersion(manifestsDir, slug) {
  const prefix = `${slug}.v`;
  const versions = (await readdir(manifestsDir))
    .filter((filename) => filename.startsWith(prefix) && filename.endsWith(".json"))
    .map((filename) => Number(filename.slice(prefix.length, -".json".length)))
    .filter((version) => Number.isSafeInteger(version) && version > 0);
  return Math.max(0, ...versions) + 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  initializeWorktreeRuntime();
  const options = parseFactoryArgs(process.argv.slice(2));
  const result = await withResourceLease(RESOURCES, () => runTemplateFactory(options), {});
  console.log(JSON.stringify(result, null, 2));
}
