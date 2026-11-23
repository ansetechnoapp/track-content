import { createHash } from "node:crypto";
import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { spawnSync } from "node:child_process";

const TIMELINE_FILE_NAMES = new Set(["draft_content.json", "draft_info.json", "template-2.tmp"]);
const CACHE_ROOT = path.join(process.env.LOCALAPPDATA || "", "CapCut", "User Data", "Cache", "effect");

const AVAILABLE_TRANSITIONS = [
  { slug: "bandes-dynamiques", name: "Bandes dynamiques", category: "Glissement" },
  { slug: "balayage-avec-bogue", name: "Balayage avec bogue", category: "Glitch" },
  { slug: "balayage-avec-zoom", name: "Balayage avec zoom", category: "Glissement" },
  { slug: "balayage-eclat", name: "Balayage avec éblouissement", category: "Lumière" },
  { slug: "balayage-arc", name: "Balayage en arc", category: "Glissement" },
  { slug: "centre-agrandi", name: "Centre agrandi", category: "Zoom" },
  { slug: "decalage-echo", name: "Décalage d’écho", category: "Glitch" },
  { slug: "decoupage-balayage", name: "Découpage et balayage", category: "Glissement" },
  { slug: "distorsion-cauchemardesque", name: "Distorsion cauchemardesque", category: "Distorsion" },
  { slug: "effacement-ondulant", name: "Effacement ondulant", category: "Glissement" },
  { slug: "flash-couleurs", name: "Flash couleurs canicule", category: "Flash" },
  { slug: "flou-focalisation", name: "Flou et focalisation", category: "Flou" },
  { slug: "flux-liquide", name: "Flux liquide", category: "Distorsion" },
  { slug: "fondu-panneau", name: "Fondu de panneau", category: "Glissement" },
  { slug: "fonte-rotative", name: "Fonte rotative", category: "Rotation" },
  { slug: "fuite-solaire", name: "Fuite solaire", category: "Lumière" },
  { slug: "morphing-rvb", name: "Morphing RVB", category: "Glitch" },
  { slug: "parcours-domino", name: "Parcours domino", category: "3D" },
  { slug: "pieces-grille", name: "Pièces de grille", category: "3D" },
  { slug: "pixellise", name: "Pixellisé", category: "Pixel" },
  { slug: "publier-3d", name: "Publier sur les réseaux sociaux en 3D", category: "3D" },
  { slug: "rayures-decalees", name: "Rayures décalées", category: "Lumière" },
  { slug: "retournement-collage", name: "Retournement dans un collage", category: "3D" },
  { slug: "retour-bas", name: "Retourner vers le bas 2x", category: "Glissement" },
  { slug: "rotation-doigt", name: "Rotation du doigt", category: "Rotation" },
  { slug: "scintillement-flou", name: "Scintillement flou", category: "Flou" },
  { slug: "vue-bleu-rose", name: "Vue bleu-rose", category: "Lumière" },
];

function number(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function seconds(value) {
  return number(value) / 1_000_000;
}

async function readJson(filePath) {
  try {
    return JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    return null;
  }
}

async function collectTimelineFiles(directory, depth = 0) {
  if (depth > 3) return [];
  let entries = [];
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch {
    return [];
  }
  const files = [];
  for (const entry of entries) {
    const candidate = path.join(directory, entry.name);
    if (entry.isFile() && TIMELINE_FILE_NAMES.has(entry.name)) {
      const data = await readJson(candidate);
      if (data && Array.isArray(data.tracks) && data.materials && typeof data.materials === "object") files.push(candidate);
    }
    if (entry.isDirectory()) files.push(...await collectTimelineFiles(candidate, depth + 1));
  }
  return files;
}

async function sha256(filePath) {
  try {
    return createHash("sha256").update(await readFile(filePath)).digest("hex");
  } catch {
    return "";
  }
}

function transitionLabel(material) {
  return String(material?.name || material?.material_name || "Transition sans nom").trim();
}

function transitionCategory(material) {
  return String(material?.category_name || material?.category || "Autre").trim() || "Autre";
}

function isTransitionMaterial(material) {
  return material && (material.type === "transition" || material.effect_id || material.resource_id || material.category_name);
}

function capcutOpenStatus() {
  if (process.platform !== "win32") return { open: false, processes: [], detectable: false, detectionError: "Windows est requis pour détecter CapCut." };
  const windowsRoot = String(process.env.SystemRoot || process.env.WINDIR || "C:\\Windows").trim();
  const powershell = path.join(windowsRoot, "System32", "WindowsPowerShell", "v1.0", "powershell.exe");
  const command = "$ErrorActionPreference = 'Stop'; try { Get-Process | Where-Object { $_.ProcessName -ieq 'CapCut' } | ForEach-Object { $_.ProcessName }; exit 0 } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }";
  const result = spawnSync(powershell, ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", command], {
    encoding: "utf8", windowsHide: true, timeout: 15000, maxBuffer: 4 * 1024 * 1024,
  });
  const detectable = !result.error && result.status === 0;
  const detectionError = result.error?.message || (result.status !== 0
    ? String(result.stderr || `PowerShell a quitté avec le code ${result.status}.`).trim()
    : "");
  const lines = String(result.stdout || "").split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
  const processes = lines.filter((line) => /^capcut$/i.test(line)).map((name) => `${name}.exe`);
  return { open: detectable && processes.length > 0, processes, detectable, detectionError };
}

function timelineSegment(segment, index, materialPaths) {
  const materialId = String(segment?.material_id || "");
  return {
    index,
    materialId,
    materialPath: materialPaths.get(materialId) || "",
    start: seconds(segment?.target_timerange?.start),
    duration: seconds(segment?.target_timerange?.duration),
    end: seconds(segment?.target_timerange?.start) + seconds(segment?.target_timerange?.duration),
    sourceStart: seconds(segment?.source_timerange?.start),
    sourceDuration: seconds(segment?.source_timerange?.duration),
    refs: Array.isArray(segment?.extra_material_refs) ? segment.extra_material_refs.map(String) : [],
  };
}

function videoTracks(data) {
  const materialPaths = new Map((Array.isArray(data?.materials?.videos) ? data.materials.videos : [])
    .map((material) => [String(material?.id || ""), String(material?.path || material?.media_path || "")]));
  return (Array.isArray(data?.tracks) ? data.tracks : [])
    .map((track, index) => ({ track, index }))
    .filter(({ track }) => String(track?.type || "") === "video")
    .map(({ track, index }) => ({
      index,
      id: String(track?.id || index),
      name: String(track?.name || `Piste vidéo ${index + 1}`),
      segments: (Array.isArray(track?.segments) ? track.segments : []).map((segment, segmentIndex) => timelineSegment(segment, segmentIndex, materialPaths)).filter((segment) => segment.duration > 0),
    }));
}

export async function resolveCapcutCutPreview(projectPath, cutNumber, side, requestedTrackIndex = null) {
  const directory = String(projectPath || "").trim();
  const data = await readJson(path.join(directory, "draft_content.json"));
  if (!data || !Array.isArray(data.tracks)) throw new Error("Le brouillon CapCut est introuvable ou illisible.");
  const boundary = Number.parseInt(String(cutNumber || ""), 10);
  if (!Number.isInteger(boundary) || boundary < 1) throw new Error("Le numéro de raccord est invalide.");
  if (side !== "before" && side !== "after") throw new Error("Le côté de l’aperçu est invalide.");

  const candidates = videoTracks(data)
    .filter((track) => track.segments[boundary - 1]?.materialPath && track.segments[boundary]?.materialPath)
    .sort((left, right) => right.segments.length - left.segments.length || left.index - right.index);
  if (!candidates.length) throw new Error("Aucun média local n’est disponible autour de ce raccord.");

  const requested = Number.parseInt(String(requestedTrackIndex ?? ""), 10);
  const track = candidates.find((candidate) => candidate.index === requested) || candidates[0];
  const segment = side === "before" ? track.segments[boundary - 1] : track.segments[boundary];
  const sourceDuration = Math.max(0, segment.sourceDuration || segment.duration || 0);
  const inset = Math.min(0.08, sourceDuration / 4);
  const timestamp = segment.sourceStart + (side === "before" ? Math.max(0, sourceDuration - inset) : inset);
  return { filePath: segment.materialPath, timestamp, trackIndex: track.index, boundary, side };
}

function transitionMaterials(data) {
  return (Array.isArray(data?.materials?.transitions) ? data.materials.transitions : [])
    .filter(isTransitionMaterial)
    .map((material) => ({
      id: String(material.id || ""),
      name: transitionLabel(material),
      category: transitionCategory(material),
      duration: seconds(material.duration),
      path: String(material.path || ""),
      resourceId: String(material.resource_id || material.effect_id || ""),
      local: Boolean(material.path),
      overlap: material.is_overlap === true,
    }))
    .filter((material) => material.id);
}

function buildInventory(materials, tracks) {
  const refs = new Map(materials.map((material) => [material.id, { ...material, occurrences: 0, boundaries: new Set(), tracks: new Set() }]));
  for (const track of tracks) {
    for (const segment of track.segments) {
      for (const ref of segment.refs) {
        const material = refs.get(ref);
        if (!material) continue;
        material.occurrences += 1;
        material.tracks.add(track.index);
        if (segment.index > 0) material.boundaries.add(segment.index);
      }
    }
  }
  return [...refs.values()].map((material) => ({
    ...material,
    boundaries: [...material.boundaries].sort((a, b) => a - b),
    tracks: [...material.tracks].sort((a, b) => a - b),
  })).sort((a, b) => b.occurrences - a.occurrences || a.name.localeCompare(b.name, "fr"));
}

function buildCuts(tracks, transitionIds) {
  const segmentCount = tracks.length ? Math.max(...tracks.map((track) => track.segments.length)) : 0;
  return Array.from({ length: Math.max(0, segmentCount - 1) }, (_, offset) => {
    const boundary = offset + 1;
    const trackDetails = tracks.map((track) => {
      const left = track.segments[offset];
      const right = track.segments[offset + 1];
      // CapCut stores a transition reference on the outgoing (left) segment.
      // Keeping this aligned with the Python writer makes post-write coverage
      // audits report the same raccord that was actually edited.
      const transition = left?.refs.find((ref) => transitionIds.has(ref)) || "";
      return {
        trackIndex: track.index,
        leftDuration: left?.duration || 0,
        rightDuration: right?.duration || 0,
        atSeconds: right?.start || (left?.end || 0),
        transitionRef: transition,
      };
    });
    const times = trackDetails.map((detail) => detail.atSeconds).filter((value) => value > 0);
    const atSeconds = times.length ? times.reduce((sum, value) => sum + value, 0) / times.length : 0;
    return { number: boundary, atSeconds, tracks: trackDetails };
  });
}

function suggestions(inventory, cuts) {
  const categories = new Set(inventory.map((item) => item.category));
  const has3d = categories.has("3D");
  const hasSoft = categories.has("Flou") || categories.has("Lumière");
  const hasMotion = categories.has("Glissement") || categories.has("Zoom");
  return [
    {
      id: "viral-clean",
      name: "Virale propre",
      tone: "Rythme lisible",
      description: "Glissements et flous courts pour garder la vidéo dynamique sans surcharger chaque plan.",
      fit: hasMotion && hasSoft ? 96 : hasMotion ? 82 : 64,
      recipe: "Glissement 55% · Flou/Lumière 30% · accents 3D 15%",
      recommendation: "À privilégier sur les raccords ordinaires et les plans avec texte.",
    },
    {
      id: "energy-3d",
      name: "Énergique 3D",
      tone: "Accents forts",
      description: "Réserve les transitions 3D aux changements de lieu, de mouvement ou aux moments forts.",
      fit: has3d ? 93 : 55,
      recipe: "3D 30% · Glitch/Flash 25% · Glissement 45%",
      recommendation: has3d ? "Compatible avec les transitions 3D déjà présentes localement." : "À utiliser après téléchargement de transitions 3D locales.",
    },
    {
      id: "soft-continuity",
      name: "Continuité douce",
      tone: "Caméra fluide",
      description: "Flou, lumière et balayage léger pour masquer les changements de cadrage et les noirs.",
      fit: hasSoft ? 91 : 58,
      recipe: "Flou/Lumière 65% · Glissement 25% · 3D 10%",
      recommendation: "Le meilleur choix quand l’objectif principal est de camoufler les bandes noires.",
    },
  ].map((item) => ({ ...item, cutCount: cuts.length, basedOn: inventory.length }));
}

export function capcutRunning() {
  return capcutOpenStatus();
}

export async function inspectCapcutProject(projectPath, projectInfo = null) {
  const directory = String(projectPath || "").trim();
  const draftPath = path.join(directory, "draft_content.json");
  const data = await readJson(draftPath);
  if (!data || !Array.isArray(data.tracks)) throw new Error("Le brouillon CapCut est introuvable ou illisible.");
  const tracks = videoTracks(data);
  const materials = transitionMaterials(data);
  const inventory = buildInventory(materials, tracks);
  const transitionIds = new Set(materials.map((material) => material.id));
  const cuts = buildCuts(tracks, transitionIds);
  const timelineFiles = (await collectTimelineFiles(directory)).sort((a, b) => a.localeCompare(b));
  const hashes = await Promise.all(timelineFiles.map(sha256));
  const allSynchronized = hashes.length > 0 && new Set(hashes).size === 1;
  const transitionRefCount = tracks.reduce((sum, track) => sum + track.segments.reduce((inner, segment) => inner + segment.refs.filter((ref) => transitionIds.has(ref)).length, 0), 0);
  const perTrack = tracks.map((track) => {
    const covered = cuts.filter((cut) => cut.tracks.find((detail) => detail.trackIndex === track.index)?.transitionRef && transitionIds.has(cut.tracks.find((detail) => detail.trackIndex === track.index)?.transitionRef || "")).length;
    return {
      trackIndex: track.index,
      name: track.name,
      segmentCount: track.segments.length,
      cutCount: Math.max(0, track.segments.length - 1),
      transitionCount: track.segments.reduce((sum, segment) => sum + segment.refs.filter((ref) => transitionIds.has(ref)).length, 0),
      coveredCuts: covered,
      missingCuts: cuts.filter((cut) => !cut.tracks.find((detail) => detail.trackIndex === track.index)?.transitionRef).map((cut) => cut.number),
      coveragePercent: cuts.length ? Math.round((covered / cuts.length) * 100) : 100,
    };
  });
  const aligned = tracks.length === 2
    && tracks.every((track) => track.segments.length >= 2 && track.segments.length === tracks[0].segments.length)
    && tracks[0].segments.every((segment, index) => {
      const matching = tracks[1].segments[index];
      return matching && segment.start === matching.start && segment.duration === matching.duration;
    })
    && tracks[0].segments.every((segment, index, values) => index === 0 || segment.start === values[index - 1].end);
  let cachePackageCount = 0;
  try { cachePackageCount = (await readdir(CACHE_ROOT, { withFileTypes: true })).filter((entry) => entry.isDirectory()).length; } catch { cachePackageCount = 0; }
  const capcut = capcutOpenStatus();
  return {
    projectPath: directory,
    name: String(projectInfo?.name || data.name || path.basename(directory)),
    draftId: String(projectInfo?.draftId || data.id || ""),
    schemaVersion: number(data.version),
    appVersion: String(data.platform?.app_version || data.last_modified_platform?.app_version || ""),
    duration: seconds(data.duration),
    fps: number(data.fps, 30),
    trackCount: Array.isArray(data.tracks) ? data.tracks.length : 0,
    videoTrackCount: tracks.length,
    tracks: perTrack,
    segmentCountPerVideoTrack: tracks.length && tracks.every((track) => track.segments.length === tracks[0].segments.length) ? tracks[0].segments.length : null,
    cutCount: cuts.length,
    aligned,
    cuts: cuts.map((cut) => ({
      ...cut,
      transitions: cut.tracks.map((detail) => inventory.find((item) => item.id === detail.transitionRef) || null),
    })),
    transitions: inventory,
    availableTransitions: AVAILABLE_TRANSITIONS,
    transitionRefCount,
    transitionMaterialCount: materials.length,
    categoryCounts: inventory.reduce((result, item) => { result[item.category] = (result[item.category] || 0) + item.occurrences; return result; }, {}),
    timelineFiles,
    timelineHashes: hashes,
    mirrorsInSync: allSynchronized,
    cache: { root: CACHE_ROOT, packageCount: cachePackageCount, detectedLocally: inventory.filter((item) => item.local).length },
    capcut,
    suggestions: suggestions(inventory, cuts),
    guardrails: [
      { key: "capcut-closed", label: "CapCut fermé avant écriture", passed: !capcut.open },
      { key: "mirrors", label: "Miroirs de timeline synchronisés", passed: allSynchronized },
      { key: "video-tracks", label: "Pistes vidéo détectées", passed: tracks.length > 0 },
      { key: "cuts", label: "Raccords logiques calculés", passed: cuts.length > 0 },
    ],
  };
}

export function summarizeCapcutControlAudit(audit) {
  return {
    projectPath: audit.projectPath,
    name: audit.name,
    duration: audit.duration,
    fps: audit.fps,
    videoTrackCount: audit.videoTrackCount,
    segmentCountPerVideoTrack: audit.segmentCountPerVideoTrack,
    cutCount: audit.cutCount,
    transitionRefCount: audit.transitionRefCount,
    transitionMaterialCount: audit.transitionMaterialCount,
    mirrorsInSync: audit.mirrorsInSync,
    capcutOpen: audit.capcut.open,
    coveragePercent: audit.tracks.length ? Math.min(...audit.tracks.map((track) => track.coveragePercent)) : 0,
    categoryCounts: audit.categoryCounts,
  };
}
