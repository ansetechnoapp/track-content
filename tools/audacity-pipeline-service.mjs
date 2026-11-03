import { createReadStream, existsSync } from "node:fs";
import { appendFile, mkdir, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import { EventEmitter } from "node:events";
import path from "node:path";
import { runLocalCommand } from "./local-process.mjs";
import { audacityAdapterFor, fingerprintAudacityProject, preflightAudacityLink } from "./audacity-gateway.mjs";
import { resolveFfmpegCommand } from "./voice-polish-core.mjs";
import { buildWordSrt, validateWordCues } from "./word-subtitles.mjs";

/**
 * Pipeline audio automatique des prises Audacity.
 *
 * Surveillance : empreinte + mtime du .aup3 → temporisation → stabilité →
 * lecture pistes/clips → comparaison snapshot → détection d'une nouvelle prise
 * → job audio. Une seule prise est traitée à la fois par projet ; les
 * modifications rapides sont coalescées.
 *
 * Les fichiers restent dans le stockage de travail du produit courant :
 * work/audacity-pipeline côté web, artifacts/audacity-pipeline sous Desktop.
 * Redux et l'interface ne reçoivent que des métadonnées sérialisables.
 */

const DESKTOP_DATA_DIR = String(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
const ROOT = DESKTOP_DATA_DIR
  ? path.join(path.resolve(DESKTOP_DATA_DIR), "artifacts", "audacity-pipeline")
  : path.join(process.cwd(), "work", "audacity-pipeline");
const REGISTRY_FILE = path.join(ROOT, "watchers.json");
const SCAN_INTERVAL_MS = Number.parseInt(process.env.TRACK_AUDACITY_WATCH_MS || "4000", 10);
const DEBOUNCE_MS = Number.parseInt(process.env.TRACK_AUDACITY_DEBOUNCE_MS || "4000", 10);
const STABILITY_CHECKS = 2;
const MAX_VARIANT_CONCURRENCY = 2;
const MAX_DURATION_DELTA_MS = 50;

export function audacityPipelineRoot() { return ROOT; }

async function fingerprintFile(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

export const PIPELINE_STATES = new Set([
  "idle",
  "change-detected",
  "exporting",
  "analyzing",
  "processing-variants",
  "transcribing",
  "awaiting-validation",
  "approved",
  "writing-capcut",
  "verified",
  "failed",
]);

export const VARIANT_PROFILES = Object.freeze({
  naturelle: {
    key: "naturelle",
    label: "NATURELLE",
    note: "Traitement modéré, priorité au timbre original.",
    source: "recorded",
    pace: "normal",
    hum: "auto",
    declip: false,
  },
  claire: {
    key: "claire",
    label: "CLAIRE",
    note: "Présence et intelligibilité renforcées.",
    source: "recorded",
    pace: "normal",
    hum: "auto",
    declip: false,
  },
  secours: {
    key: "secours",
    label: "SECOURS",
    note: "Traitement plus fort, réservé aux prises difficiles.",
    source: "recorded",
    pace: "normal",
    hum: "auto",
    declip: true,
  },
});

const bus = new EventEmitter();
bus.setMaxListeners(64);
export function pipelineEventBus() { return bus; }

const watchers = new Map();
const runs = new Map();
const busyProjects = new Set();
let registryLoaded = false;
let registryLoading = null;
let watcherTimer = null;
let scanPromise = null;

function now() { return new Date().toISOString(); }

async function writeJsonAtomic(file, value) {
  await mkdir(path.dirname(file), { recursive: true });
  const temp = `${file}.${randomUUID()}.tmp`;
  try {
    await writeFile(temp, `${JSON.stringify(value, null, 2)}\n`, "utf8");
    await rename(temp, file);
  } catch (error) {
    await rm(temp, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function readJson(file) {
  try { return JSON.parse(await readFile(file, "utf8")); } catch { return null; }
}

function publicWatcher(watcher) {
  return {
    watcherId: watcher.watcherId,
    projectId: watcher.projectId,
    projectPath: watcher.projectPath,
    title: watcher.title,
    appVersion: watcher.appVersion,
    selectedTrackId: watcher.selectedTrackId,
    selectedTrackName: watcher.selectedTrackName,
    watcherEnabled: watcher.watcherEnabled,
    lastFingerprint: watcher.lastFingerprint,
    lastSeenAt: watcher.lastSeenAt,
    state: watcher.state,
    lastError: watcher.lastError,
    lastRunId: watcher.lastRunId,
    lastTakeId: watcher.lastTakeId,
    pendingFingerprint: watcher.pendingFingerprint,
    stableCount: watcher.stableCount,
    updatedAt: watcher.updatedAt,
  };
}

function publicRun(run) {
  return {
    runId: run.runId,
    projectId: run.projectId,
    takeId: run.takeId,
    state: run.state,
    startedAt: run.startedAt,
    updatedAt: run.updatedAt,
    completedAt: run.completedAt,
    selectedTrackName: run.selectedTrackName,
    take: run.take,
    variants: run.variants.map((variant) => ({
      profile: variant.profile,
      label: variant.label,
      state: variant.state,
      fileName: variant.fileName,
      durationSeconds: variant.durationSeconds,
      durationDeltaMs: variant.durationDeltaMs,
      analysis: variant.analysis,
      engine: variant.engine,
      warnings: variant.warnings,
      fingerprint: variant.fingerprint,
      reportFile: variant.reportFile,
    })),
    transcription: run.transcription ? {
      state: run.transcription.state,
      segmentCount: run.transcription.segmentCount,
      cueCount: run.transcription.cueCount,
      wordTimecodesComplete: run.transcription.wordTimecodesComplete,
      wordTimecodesMonotonic: run.transcription.wordTimecodesMonotonic,
      language: run.transcription.language,
      sourceFingerprint: run.transcription.sourceFingerprint,
      engine: run.transcription.engine,
      warnings: run.transcription.warnings,
    } : null,
    approval: run.approval ? {
      variantProfile: run.approval.variantProfile || null,
      audioApproved: Boolean(run.approval.audioApproved),
      transcriptionApproved: Boolean(run.approval.transcriptionApproved),
    } : null,
    capcut: run.capcut ? { ...run.capcut, rollbackFile: run.capcut.rollback ? "backup.json" : null } : null,
    error: run.error,
  };
}

function emitState(projectId, payload) {
  bus.emit("event", { projectId, at: now(), ...payload });
}

async function persistWatchers() {
  await writeJsonAtomic(REGISTRY_FILE, {
    version: 1,
    watchers: [...watchers.values()].map((watcher) => ({
      ...watcher,
      snapshot: watcher.snapshot || null,
    })),
  });
}

async function loadRegistry() {
  if (registryLoaded) return;
  if (registryLoading) return registryLoading;
  registryLoading = (async () => {
    const saved = await readJson(REGISTRY_FILE);
    for (const value of (Array.isArray(saved?.watchers) ? saved.watchers : [])) {
      if (!value?.projectId) continue;
      watchers.set(value.projectId, { ...value, stableCount: 0, pendingFingerprint: "" });
    }
    const runsRoot = ROOT;
    let entries = [];
    try { entries = await readdir(runsRoot, { withFileTypes: true }); } catch { entries = []; }
    for (const projectEntry of entries.filter((item) => item.isDirectory())) {
      const takesRoot = path.join(runsRoot, projectEntry.name);
      let takeEntries = [];
      try { takeEntries = await readdir(takesRoot, { withFileTypes: true }); } catch { continue; }
      for (const takeEntry of takeEntries.filter((item) => item.isDirectory())) {
        const runRoot = path.join(takesRoot, takeEntry.name);
        let runEntries = [];
        try { runEntries = await readdir(runRoot, { withFileTypes: true }); } catch { continue; }
        for (const runEntry of runEntries.filter((item) => item.isDirectory())) {
          const run = await readJson(path.join(runRoot, runEntry.name, "run.json"));
          if (run?.runId) {
            const restored = { ...run, variants: Array.isArray(run.variants) ? run.variants : [] };
            // Un run interrompu en cours de traitement repasse en échec explicite.
            if (!["awaiting-validation", "verified", "failed", "approved"].includes(restored.state)) {
              restored.state = "failed";
              restored.error = restored.error || "Le traitement local a été interrompu (redémarrage du service).";
            }
            runs.set(restored.runId, restored);
          }
        }
      }
    }
    registryLoaded = true;
  })();
  try { await registryLoading; }
  finally { registryLoading = null; }
}

export async function hydrateAudacityPipeline({ startWatcher = true } = {}) {
  await loadRegistry();
  if (startWatcher && !watcherTimer) {
    watcherTimer = setInterval(() => { void scanAllWatchers(); }, SCAN_INTERVAL_MS);
    watcherTimer.unref?.();
  }
}

export async function setAudacityWatcherEnabled(projectId, enabled) {
  await loadRegistry();
  const watcher = watchers.get(String(projectId || ""));
  if (!watcher) throw new Error("Aucune surveillance Audacity n’est configurée pour ce projet Desktop.");
  watcher.watcherEnabled = Boolean(enabled);
  watcher.pendingFingerprint = "";
  watcher.stableCount = 0;
  watcher.state = watcher.watcherEnabled ? "idle" : "paused";
  watcher.updatedAt = now();
  watcher.lastError = "";
  await persistWatchers();
  emitState(watcher.projectId, { type: "watcher-state", state: watcher.state });
  return publicWatcher(watcher);
}

export async function audacityPipelineSnapshot() {
  await loadRegistry();
  return {
    watchers: [...watchers.values()].map(publicWatcher),
    runs: listAudacityRuns(""),
    activeRunIds: [...runs.values()].filter((run) => ["exporting", "analyzing", "processing-variants", "transcribing", "writing-capcut"].includes(run.state)).map((run) => run.runId),
  };
}

export function stopAudacityWatcherLoop() {
  if (!watcherTimer) return;
  clearInterval(watcherTimer);
  watcherTimer = null;
}

export async function configureAudacityWatcher(input) {
  await loadRegistry();
  const projectId = String(input?.projectId || "").trim();
  const projectPath = String(input?.projectPath || "").trim();
  const title = String(input?.title || "").trim();
  const previous = watchers.get(projectId);
  if (!projectId || !projectPath || !title) throw new Error("Le projet Studio, le chemin .aup3 et le titre exact sont obligatoires pour la surveillance.");
  const selectedTrackName = String(input?.selectedTrackName || previous?.selectedTrackName || "").trim();
  if (!selectedTrackName) throw new Error("La piste Audacity surveillée est obligatoire pour la surveillance.");
  const preflight = await preflightAudacityLink({
    projectPath,
    expectedTitle: title,
    expectedFingerprint: String(input?.fingerprint || ""),
    adapterVersion: String(input?.appVersion || previous?.appVersion || "3.7.x"),
  });
  const adapter = audacityAdapterFor(preflight.appVersion);
  const info = await adapter.getProjectInfo(projectPath);
  const requestedTrackIndex = Number(input?.selectedTrackId || previous?.selectedTrackId || "");
  const selectedTrack = info.tracks.find((track) => track.name === selectedTrackName && (!Number.isInteger(requestedTrackIndex) || track.trackIndex === requestedTrackIndex));
  if (!selectedTrack) throw new Error(`La piste Audacity « ${selectedTrackName} » n'existe pas dans le projet actif ou son index ne correspond plus.`);
  const fingerprint = preflight.fingerprint || fingerprintAudacityProject(await stat(projectPath));
  const watcher = {
    watcherId: previous?.watcherId || `audacity-watcher-${randomUUID()}`,
    projectId,
    projectPath,
    title,
    appVersion: String(input?.appVersion || previous?.appVersion || "3.7.x"),
    selectedTrackId: String(selectedTrack.trackId),
    selectedTrackName,
    watcherEnabled: input?.watcherEnabled === undefined ? previous?.watcherEnabled ?? true : Boolean(input.watcherEnabled),
    lastFingerprint: fingerprint,
    lastSeenAt: now(),
    state: "idle",
    lastError: "",
    lastRunId: previous?.lastRunId || "",
    lastTakeId: previous?.lastTakeId || "",
    pendingFingerprint: "",
    stableCount: 0,
    snapshot: input?.snapshot || previous?.snapshot || createInitialTrackSnapshot(info.tracks, selectedTrack, fingerprint),
    updatedAt: now(),
  };
  watchers.set(projectId, watcher);
  await persistWatchers();
  emitState(projectId, { type: "watcher-configured", watcher: publicWatcher(watcher) });
  return publicWatcher(watcher);
}

export async function getAudacityWatcher(projectId) {
  await loadRegistry();
  const watcher = watchers.get(String(projectId || ""));
  return watcher ? publicWatcher(watcher) : null;
}

export async function getAudacityRun(runId) {
  await loadRegistry();
  const run = runs.get(String(runId || ""));
  return run ? publicRun(run) : null;
}

export function listAudacityRuns(projectId) {
  return [...runs.values()]
    .filter((run) => !projectId || run.projectId === String(projectId))
    .sort((left, right) => String(right.startedAt).localeCompare(String(left.startedAt)))
    .slice(0, 50)
    .map(publicRun);
}

function runRoot(run) {
  return path.join(ROOT, run.projectId, run.takeId, run.runId);
}

async function saveRun(run) {
  run.updatedAt = now();
  await writeJsonAtomic(path.join(runRoot(run), "run.json"), run);
}

function setRunState(run, state) {
  if (!PIPELINE_STATES.has(state)) throw new Error(`État de pipeline inconnu : ${state}`);
  run.state = state;
  emitState(run.projectId, { type: "run-state", runId: run.runId, state, takeId: run.takeId });
}

function trackSnapshotKey(tracks, selectedTrackId, selectedTrackName) {
  const selected = tracks.find((track) => track.trackId === selectedTrackId)
    || tracks.find((track) => track.name === selectedTrackName)
    || null;
  if (!selected) return null;
  return createHash("sha256").update(JSON.stringify({ trackId: selected.trackId, name: selected.name, start: selected.startSeconds, end: selected.endSeconds })).digest("hex");
}

export function createInitialTrackSnapshot(tracks, selectedTrack, fingerprint, capturedAt = now()) {
  if (!selectedTrack || !String(selectedTrack.trackId || "") || !Array.isArray(tracks)) {
    throw new Error("Une piste Audacity sélectionnée est requise pour initialiser le snapshot.");
  }
  return {
    fingerprint,
    selectedTrackId: String(selectedTrack.trackId),
    selectedTrackName: String(selectedTrack.name || ""),
    selectedTrackEndSeconds: Number(selectedTrack.endSeconds ?? -1),
    snapshotKey: trackSnapshotKey(tracks, String(selectedTrack.trackId), String(selectedTrack.name || "")),
    capturedAt,
  };
}

/** Détection d'une nouvelle prise : la fin de la piste sélectionnée a avancé. */
function detectNewTake(previousSnapshot, info, watcher) {
  const selected = info.tracks.find((track) => track.trackId === watcher.selectedTrackId)
    || info.tracks.find((track) => track.name === watcher.selectedTrackName)
    || null;
  if (!selected) return { selected: null, newTake: false, reason: "piste-sélectionnée-introuvable" };
  const previousEnd = Number(previousSnapshot?.selectedTrackEndSeconds ?? -1);
  const currentEnd = Number(selected.endSeconds ?? 0);
  const newTake = currentEnd > previousEnd + 0.01 && currentEnd > 0.05;
  return {
    selected,
    newTake,
    reason: newTake ? "nouvelle-prise" : previousSnapshot ? "aucun-changement" : "premier-snapshot",
    take: newTake ? {
      startSeconds: Math.max(0, Number(previousEnd > 0 ? previousEnd : selected.startSeconds)),
      endSeconds: currentEnd,
    } : null,
  };
}

async function scanWatcher(watcher) {
  if (!watcher.watcherEnabled) return;
  if (busyProjects.has(watcher.projectId)) return;
  try {
    const stats = await stat(watcher.projectPath);
    const fingerprint = fingerprintAudacityProject(stats);
    if (fingerprint === watcher.lastFingerprint) {
      if (watcher.state === "change-detected") watcher.state = "idle";
      return;
    }
    // Temporisation puis vérification de stabilité : l'empreinte doit rester
    // identique sur deux scans consécutifs avant tout traitement.
    if (watcher.pendingFingerprint !== fingerprint) {
      watcher.pendingFingerprint = fingerprint;
      watcher.stableCount = 1;
      watcher.state = "change-detected";
      watcher.pendingSince = now();
      watcher.updatedAt = now();
      await persistWatchers();
      emitState(watcher.projectId, { type: "watcher-state", state: "change-detected" });
      return;
    }
    watcher.stableCount += 1;
    if (watcher.stableCount < STABILITY_CHECKS + 1) {
      const sinceMs = Date.now() - Date.parse(watcher.pendingSince || watcher.updatedAt);
      if (sinceMs < DEBOUNCE_MS) return;
      watcher.updatedAt = now();
      return;
    }
    // Stabilité confirmée : lecture des pistes puis comparaison du snapshot.
    const info = await audacityAdapterFor(watcher.appVersion).getProjectInfo(watcher.projectPath);
    const snapshotKey = trackSnapshotKey(info.tracks, watcher.selectedTrackId, watcher.selectedTrackName);
    const previousSnapshot = watcher.snapshot;
    const detection = detectNewTake(previousSnapshot, info, watcher);
    watcher.lastFingerprint = fingerprint;
    watcher.lastSeenAt = now();
    watcher.pendingFingerprint = "";
    watcher.stableCount = 0;
    if (!detection.newTake) {
      watcher.snapshot = {
        fingerprint,
        selectedTrackId: watcher.selectedTrackId,
        selectedTrackName: watcher.selectedTrackName,
        selectedTrackEndSeconds: detection.selected?.endSeconds ?? previousSnapshot?.selectedTrackEndSeconds ?? -1,
        snapshotKey,
        capturedAt: now(),
      };
      watcher.state = "idle";
      watcher.updatedAt = now();
      await persistWatchers();
      emitState(watcher.projectId, { type: "watcher-state", state: "idle", reason: detection.reason });
      return;
    }
    // Une seule prise à la fois par projet.
    if (busyProjects.has(watcher.projectId)) return;
    busyProjects.add(watcher.projectId);
    try {
      await startAudacityRun(watcher, info, detection);
    } finally {
      busyProjects.delete(watcher.projectId);
    }
  } catch (error) {
    watcher.state = "failed";
    watcher.lastError = error instanceof Error ? error.message : "La surveillance Audacity a échoué.";
    watcher.updatedAt = now();
    await persistWatchers().catch(() => undefined);
    emitState(watcher.projectId, { type: "watcher-error", error: watcher.lastError });
  }
}

async function scanAllWatchers() {
  await loadRegistry();
  if (scanPromise) return scanPromise;
  scanPromise = (async () => {
    for (const watcher of [...watchers.values()]) await scanWatcher(watcher);
    await persistWatchers().catch(() => undefined);
  })().finally(() => { scanPromise = null; });
  return scanPromise;
}

async function startAudacityRun(watcher, info, detection) {
  const takeId = `take-${randomUUID()}`;
  const runId = `run-${randomUUID()}`;
  const run = {
    runId,
    projectId: watcher.projectId,
    takeId,
    state: "exporting",
    startedAt: now(),
    updatedAt: now(),
    completedAt: null,
    selectedTrackName: detection.selected?.name || watcher.selectedTrackName,
    appVersion: watcher.appVersion,
    sourceFingerprint: info.fingerprint,
    take: {
      startSeconds: detection.take.startSeconds,
      endSeconds: detection.take.endSeconds,
      durationSeconds: Number((detection.take.endSeconds - detection.take.startSeconds).toFixed(3)),
      trackId: detection.selected?.trackId || watcher.selectedTrackId,
      trackName: detection.selected?.name || watcher.selectedTrackName,
      trackIndex: Number.isInteger(detection.selected?.trackIndex) ? detection.selected.trackIndex : null,
    },
    variants: [],
    transcription: null,
    capcut: null,
    error: "",
  };
  runs.set(runId, run);
  const directory = runRoot(run);
  await mkdir(directory, { recursive: true });
  await saveRun(run);
  watcher.state = "exporting";
  watcher.lastRunId = runId;
  watcher.lastTakeId = takeId;
  await persistWatchers();
  emitState(run.projectId, { type: "run-started", runId, takeId });
  // Le pipeline complet tourne en tâche de fond ; l'interface suit via SSE/polling.
  void runAudacityPipeline(run, watcher, directory).catch(async (error) => {
    run.error = error instanceof Error ? error.message : "Le pipeline audio a échoué.";
    run.completedAt = now();
    setRunState(run, "failed");
    await saveRun(run).catch(() => undefined);
    watcher.state = "failed";
    watcher.lastError = run.error;
    await persistWatchers().catch(() => undefined);
  });
  return publicRun(run);
}

async function exportAudacityTake(run, directory) {
  setRunState(run, "exporting");
  const outputPath = path.join(directory, "prise-source.wav");
  const watcher = await getAudacityWatcher(run.projectId);
  await audacityAdapterFor(run.appVersion).exportSelection({
    projectPath: watcher?.projectPath || "",
    outputPath,
    format: "wav",
    trackName: run.take.trackName,
    trackIndex: run.take.trackIndex,
    startSeconds: run.take.startSeconds,
    endSeconds: run.take.endSeconds,
  });
  const stats = await stat(outputPath);
  if (stats.size <= 0) throw new Error("L'export de la prise Audacity est vide.");
  const sourceFingerprint = await fingerprintFile(outputPath);
  return { outputPath, sourceFingerprint, sizeBytes: stats.size };
}

async function measureVolume(command, inputPath) {
  const nullOutput = process.platform === "win32" ? "NUL" : "/dev/null";
  const result = await runLocalCommand(command, ["-hide_banner", "-i", inputPath, "-af", "volumedetect", "-f", "null", nullOutput], {
    timeoutMs: 120000,
    maxStderrBytes: 12000,
    resources: { profile: "audio-check", memoryMiB: 256, cpuThreads: 1, locks: [] },
  });
  const stderr = String(result.stderr || "");
  const maxMatch = stderr.match(/max_volume:\s*(-?\d+(?:\.\d+)?)\s*dB/i);
  const meanMatch = stderr.match(/mean_volume:\s*(-?\d+(?:\.\d+)?)\s*dB/i);
  const humMatch = stderr.match(/histogram_[^:]*50hz[^:]*:\s*(\d+)/i);
  return {
    maxVolumeDb: maxMatch ? Number(maxMatch[1]) : null,
    meanVolumeDb: meanMatch ? Number(meanMatch[1]) : null,
    clippingLikely: maxMatch ? Number(maxMatch[1]) >= -0.1 : false,
    humEvidence: humMatch ? Number(humMatch[1]) : null,
  };
}

async function variantLimit(tasks, limit = MAX_VARIANT_CONCURRENCY) {
  const results = new Array(tasks.length);
  let cursor = 0;
  const workers = Array.from({ length: Math.min(limit, tasks.length) }, async () => {
    while (cursor < tasks.length) {
      const index = cursor;
      cursor += 1;
      results[index] = await tasks[index]();
    }
  });
  await Promise.all(workers);
  return results;
}

function claireFilter() {
  // Présence renforcée : léger boost médium-haut + compression plus ferme.
  return "highpass=f=80,equalizer=f=3200:t=q:w=1.2:g=2.5,deesser=i=0.25:m=0.4:f=0.55,acompressor=threshold=0.14:ratio=2.8:attack=6:release=100:makeup=1.2:knee=3:mix=1,loudnorm=I=-16:LRA=6:TP=-1.5:dual_mono=true";
}

function secoursFilter() {
  // Traitement fort : réduction de bruit appuyée + réparation saturation.
  return "highpass=f=90,afftdn=nr=16:nf=-48:tn=1,adeclick=t=3,adeclip=t=12,deesser=i=0.3:m=0.5:f=0.55,acompressor=threshold=0.12:ratio=3.2:attack=5:release=90:makeup=1.35:knee=3:mix=1,loudnorm=I=-16:LRA=6:TP=-1.5:dual_mono=true";
}

function naturelleFilter() {
  return "highpass=f=75,lowpass=f=18000,afftdn=nr=8:nf=-52:tn=1,adeclick=t=2,acompressor=threshold=0.16:ratio=2.3:attack=8:release=120:makeup=1.12:knee=3:mix=1,loudnorm=I=-16:LRA=7:TP=-1.5:dual_mono=true";
}

async function processVariant(run, directory, profile, takePath, sourceDurationSeconds, takeAnalysis) {
  const variantState = { profile: profile.key, label: profile.label, state: "processing", fileName: `voix-${profile.key}.wav`, reportFile: `rapport-${profile.key}.json`, durationSeconds: null, durationDeltaMs: null, analysis: null, engine: "FFmpeg", warnings: [], fingerprint: null };
  try {
    const outputPath = path.join(directory, variantState.fileName);
    // Traitement direct par profil : pas d'empilement systématique FFmpeg +
    // RNNoise + DeepFilterNet. RNNoise / DeepFilterNet ne sont utilisés que si
    // leur disponibilité est confirmée (aucun binaire détecté par défaut sur
    // cette machine) ; sinon Secours utilise un traitement FFmpeg renforcé
    // et le rapport le signale.
    const filter = profile.key === "naturelle" ? naturelleFilter() : profile.key === "claire" ? claireFilter() : secoursFilter();
    const ffmpeg = resolveFfmpegCommand();
    await runLocalCommand(ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-i", takePath, "-map", "0:a:0", "-vn", "-af", filter, "-ar", "48000", "-ac", "1", "-c:a", "pcm_s24le", outputPath], {
      timeoutMs: 15 * 60 * 1000,
      maxStderrBytes: 12000,
      resources: { profile: "audio-variant", memoryMiB: 512, cpuThreads: 1, locks: [] },
    }).then((result) => {
      if (result.code !== 0) throw new Error(`FFmpeg a échoué pour la variante ${profile.label} : ${String(result.stderr || "").trim()}`);
    });
    const after = await measureVolume(ffmpeg, outputPath);
    const durationSeconds = await audioDurationSeconds(ffmpeg, outputPath);
    const durationDeltaMs = Math.round(Math.abs(durationSeconds - sourceDurationSeconds) * 1000);
    if (durationDeltaMs > MAX_DURATION_DELTA_MS) throw new Error(`La variante ${profile.label} a modifié la durée de la prise de ${durationDeltaMs} ms (max ${MAX_DURATION_DELTA_MS} ms).`);
    const warnings = [];
    if (after.clippingLikely) warnings.push("La variante atteint encore 0 dB : vérifier la saturation à l'écoute.");
    if (profile.key === "secours") warnings.push("RNNoise / DeepFilterNet indisponibles : traitement FFmpeg renforcé appliqué à la place (aucun empilement supplémentaire).");
    if (takeAnalysis.clippingLikely && profile.key !== "secours") warnings.push("La prise source est saturée : la variante Secours est recommandée.");
    const fingerprint = await fingerprintFile(outputPath);
    variantState.durationSeconds = Number(durationSeconds.toFixed(3));
    variantState.durationDeltaMs = durationDeltaMs;
    variantState.analysis = { before: takeAnalysis, after, saturationDetected: Boolean(after.clippingLikely), humDetected: takeAnalysis.humEvidence !== null };
    variantState.engine = `FFmpeg · profil ${profile.label}`;
    variantState.warnings = warnings;
    variantState.fingerprint = fingerprint;
    variantState.state = "ready";
    const report = {
      format: "track-content-audacity-take-variant-report",
      version: 1,
      profile: profile.key,
      label: profile.label,
      processedAt: now(),
      take: { durationSeconds: sourceDurationSeconds, analysis: takeAnalysis },
      filter,
      engine: variantState.engine,
      analysis: variantState.analysis,
      durationSeconds: variantState.durationSeconds,
      durationDeltaMs,
      warnings,
      limitations: ["Aucun silence supprimé, aucune vitesse modifiée : le timecode de début est conservé."],
    };
    await writeFile(path.join(directory, variantState.reportFile), `${JSON.stringify(report, null, 2)}\n`, "utf8");
  } catch (error) {
    variantState.state = "failed";
    variantState.warnings = [error instanceof Error ? error.message : "La variante a échoué."];
    throw error;
  }
  return variantState;
}

async function audioDurationSeconds(ffmpeg, filePath) {
  const result = await runLocalCommand(ffmpeg, ["-hide_banner", "-i", filePath, "-f", "null", process.platform === "win32" ? "NUL" : "/dev/null"], { timeoutMs: 60000, maxStderrBytes: 8000 });
  const match = String(result.stderr || "").match(/time=\s*(\d+):(\d+):(\d+(?:\.\d+)?)/);
  if (!match) throw new Error("La durée de la variante est illisible.");
  return Number(match[1]) * 3600 + Number(match[2]) * 60 + Number(match[3]);
}

function resolveWhisperEngine() {
  const candidates = [
    process.env.WHISPER_CPP_BIN || "",
    path.join(process.cwd(), "tools", "whisper", "Release", process.platform === "win32" ? "whisper-cli.exe" : "whisper-cli"),
    "whisper-cli",
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (candidate.includes(path.sep) ? existsSync(candidate) : true) return candidate;
  }
  return null;
}

function resolveWhisperModel() {
  for (const candidate of [
    process.env.WHISPER_MODEL_PATH || "",
    path.join(process.cwd(), "models", "ggml-base.bin"),
    path.join(process.cwd(), "models", "ggml-small.bin"),
  ].filter(Boolean)) {
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

function resolveVadModel() {
  for (const candidate of [
    process.env.WHISPER_VAD_MODEL_PATH || "",
    path.join(process.cwd(), "models", "ggml-silero-v6.2.0.bin"),
  ].filter(Boolean)) {
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

/** Transcription locale : conversion WAV contrôlée puis whisper.cpp avec VAD. */
async function transcribeTake(run, directory, takePath, sourceFingerprint) {
  setRunState(run, "transcribing");
  const engine = {
    command: resolveWhisperEngine(),
    model: resolveWhisperModel(),
    vadModel: resolveVadModel(),
  };
  if (!engine.command || !engine.model) {
    return {
      state: "unavailable",
      segmentCount: 0,
      cueCount: 0,
      wordTimecodesComplete: false,
      wordTimecodesMonotonic: false,
      language: "",
      sourceFingerprint,
      engine: "whisper.cpp indisponible",
      warnings: ["Whisper.cpp ou son modèle GGML est absent : la transcription est indisponible et l'écriture des textes CapCut reste bloquée."],
    };
  }
  const whisperInput = path.join(directory, "transcription-source.wav");
  const ffmpeg = resolveFfmpegCommand();
    await runLocalCommand(ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-i", takePath, "-ar", "16000", "-ac", "1", "-threads:a", "1", "-c:a", "pcm_s16le", whisperInput], {
      timeoutMs: 5 * 60 * 1000,
      maxStderrBytes: 6000,
      resources: { profile: "audio-prep", memoryMiB: 512, cpuThreads: 1, locks: [] },
    }).then((result) => {
    if (result.code !== 0) throw new Error(`La conversion WAV pour la transcription a échoué : ${String(result.stderr || "").trim()}`);
  });
  const outputPrefix = path.join(directory, "transcription");
  const args = [
    "-m", engine.model,
    "-f", whisperInput,
    "-ojf", "-of", outputPrefix,
    "-l", "auto",
    "-t", String(Math.min(4, Math.max(1, 2))),
    "-np", "-nf", "-sns", "-tp", "0.0", "-nth", "0.60",
  ];
  if (engine.vadModel) args.push("--vad-model", engine.vadModel);
  const result = await runLocalCommand(engine.command, args, {
    timeoutMs: 20 * 60 * 1000,
    maxStderrBytes: 8000,
    resources: { profile: "speech-inference", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] },
  });
  if (result.code !== 0) throw new Error(`whisper.cpp a échoué : ${String(result.stderr || "").trim()}`);
  const whisperJson = await readJson(`${outputPrefix}.json`);
  const segments = Array.isArray(whisperJson?.transcription) ? whisperJson.transcription : [];
  const cues = [];
  let monotonic = true;
  let previousEndUs = 0;
  for (const segment of segments) {
    const tokens = Array.isArray(segment?.tokens) ? segment.tokens : [];
    for (const token of tokens) {
      const offsets = Array.isArray(token?.offsets) ? token.offsets : [];
      const startMs = Number(offsets[0]);
      const endMs = Number(offsets[1]);
      const text = String(token?.text || "").trim();
      if (!Number.isFinite(startMs) || !Number.isFinite(endMs) || endMs <= startMs || !text) continue;
      if (text.startsWith("[_") || text.startsWith("<|")) continue;
      const startUs = Math.round(startMs * 1000);
      const durationUs = Math.round((endMs - startMs) * 1000);
      if (startUs < previousEndUs) monotonic = false;
      previousEndUs = startUs + durationUs;
      cues.push({ text, startUs, durationUs });
    }
  }
  let normalized = [];
  try {
    normalized = validateWordCues(cues);
  } catch {
    normalized = [];
    monotonic = false;
  }
  const warnings = [];
  const complete = normalized.length > 0 && monotonic;
  if (!complete) warnings.push("Les timecodes mot par mot sont incomplets ou incohérents : l'écriture des textes CapCut reste bloquée ; l'audio reste validable séparément.");
  await writeFile(path.join(directory, "word-cues.json"), `${JSON.stringify({ sourceFingerprint, complete, monotonic, cues: normalized }, null, 2)}\n`, "utf8");
  await writeFile(path.join(directory, "transcription.srt"), complete ? `${buildWordSrt(normalized)}\n` : "", "utf8");
  return {
    state: complete ? "ready" : "incomplete",
    segmentCount: segments.length,
    cueCount: normalized.length,
    wordTimecodesComplete: complete,
    wordTimecodesMonotonic: monotonic,
    language: String(whisperJson?.result?.language || ""),
    sourceFingerprint,
    engine: `whisper.cpp · ${path.basename(engine.model)}`,
    warnings,
  };
}

async function runAudacityPipeline(run, watcher, directory) {
  const command = resolveFfmpegCommand();
  const exported = await exportAudacityTake(run, directory);
  run.take.sourceFingerprint = exported.sourceFingerprint;
  setRunState(run, "analyzing");
  const takeAnalysis = await measureVolume(command, exported.outputPath);
  setRunState(run, "processing-variants");
  const tasks = Object.values(VARIANT_PROFILES).map((profile) => async () => {
    const variant = await processVariant(run, directory, profile, exported.outputPath, run.take.durationSeconds, takeAnalysis);
    run.variants = [...run.variants.filter((item) => item.profile !== profile.key), variant].sort((left, right) => left.profile.localeCompare(right.profile));
    await saveRun(run);
    emitState(run.projectId, { type: "variant-ready", runId: run.runId, profile: profile.key });
    return variant;
  });
  await variantLimit(tasks);
  const transcription = await transcribeTake(run, directory, exported.outputPath, exported.sourceFingerprint);
  run.transcription = transcription;
  // Manifeste de provenance : liens auditables entre la prise, les variantes
  // et la transcription.
  const manifest = {
    format: "track-content-audacity-run-manifest",
    version: 1,
    projectId: run.projectId,
    takeId: run.takeId,
    runId: run.runId,
    startedAt: run.startedAt,
    source: {
      projectPath: watcher.projectPath,
      title: watcher.title,
      fingerprint: run.sourceFingerprint,
      appVersion: run.appVersion,
      track: { id: run.take.trackId, name: run.take.trackName },
      take: { startSeconds: run.take.startSeconds, endSeconds: run.take.endSeconds, durationSeconds: run.take.durationSeconds },
    },
    variants: run.variants.map((variant) => ({ profile: variant.profile, fileName: variant.fileName, fingerprint: variant.fingerprint, durationSeconds: variant.durationSeconds, engine: variant.engine })),
    transcription: { complete: transcription.wordTimecodesComplete, cueCount: transcription.cueCount, engine: transcription.engine, sourceFingerprint: transcription.sourceFingerprint },
    constraints: { sampleRate: 48000, channels: 1, silenceRemoved: false, speedModified: false, startOffsetPreserved: true },
  };
  await writeFile(path.join(directory, "manifeste.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  // Le snapshot du watcher avance : la prise traitée devient la référence.
  watcher.snapshot = {
    fingerprint: run.sourceFingerprint,
    selectedTrackId: run.take.trackId,
    selectedTrackName: run.take.trackName,
    selectedTrackEndSeconds: run.take.endSeconds,
    snapshotKey: trackSnapshotKey([{ trackId: run.take.trackId, name: run.take.trackName, startSeconds: run.take.startSeconds, endSeconds: run.take.endSeconds }], run.take.trackId, run.take.trackName),
    capturedAt: now(),
  };
  watcher.state = "awaiting-validation";
  watcher.updatedAt = now();
  await persistWatchers();
  setRunState(run, "awaiting-validation");
  run.completedAt = now();
  await saveRun(run);
}

/** Validation humaine : choix d'une variante (audio) et de la transcription. */
export async function approveAudacityRun(runId, { variantProfile = null, audioApproved = false, transcriptionApproved = false } = {}) {
  await loadRegistry();
  const run = runs.get(String(runId || ""));
  if (!run) throw new Error("Le run audio est introuvable.");
  if (run.state !== "awaiting-validation") throw new Error("Ce run n'est pas en attente de validation.");
  if (!audioApproved) throw new Error("L'audio doit être écouté puis validé avant toute écriture CapCut.");
  if (variantProfile && !VARIANT_PROFILES[String(variantProfile)]) throw new Error("Variante sélectionnée inconnue.");
  if (transcriptionApproved && !run.transcription?.wordTimecodesComplete) throw new Error("La transcription est incomplète : les textes CapCut restent bloqués.");
  run.approval = {
    variantProfile: variantProfile || null,
    audioApproved: true,
    transcriptionApproved: Boolean(transcriptionApproved && run.transcription?.wordTimecodesComplete),
    approvedAt: now(),
  };
  setRunState(run, "approved");
  await saveRun(run);
  return publicRun(run);
}

function resolveRunFile(run, kind) {
  const directory = runRoot(run);
  if (kind === "manifest") return { file: path.join(directory, "manifeste.json"), name: "manifeste.json", mime: "application/json" };
  if (kind === "report") {
    const reportFile = run.variants[0]?.reportFile || "rapport-naturelle.json";
    return { file: path.join(directory, reportFile), name: reportFile, mime: "application/json" };
  }
  const reportMatch = /^report-([a-z]+)$/.exec(String(kind));
  if (reportMatch) {
    const variant = run.variants.find((item) => item.profile === reportMatch[1]);
    if (!variant?.reportFile) return null;
    return { file: path.join(directory, variant.reportFile), name: variant.reportFile, mime: "application/json" };
  }
  if (kind === "srt") return { file: path.join(directory, "transcription.srt"), name: "transcription-mot-par-mot.srt", mime: "application/x-subrip" };
  if (kind === "cues") return { file: path.join(directory, "word-cues.json"), name: "word-cues.json", mime: "application/json" };
  if (kind === "source") return { file: path.join(directory, "prise-source.wav"), name: "prise-source.wav", mime: "audio/wav" };
  const variantMatch = /^audio-([a-z]+)$/.exec(String(kind));
  if (variantMatch) {
    const variant = run.variants.find((item) => item.profile === variantMatch[1]);
    if (!variant) return null;
    return { file: path.join(directory, variant.fileName), name: variant.fileName, mime: "audio/wav" };
  }
  return null;
}

export function readAudacityRunFile(runId, kind) {
  const run = runs.get(String(runId || ""));
  if (!run) return null;
  const resolved = resolveRunFile(run, String(kind || ""));
  if (!resolved || !existsSync(resolved.file)) return null;
  return resolved;
}

export async function listAudacityRunFiles(runId) {
  await loadRegistry();
  const run = runs.get(String(runId || ""));
  if (!run) return null;
  const files = [{ kind: "source", name: "prise-source.wav" }, { kind: "manifest", name: "manifeste.json" }];
  if (run.variants.some((variant) => variant.reportFile)) {
    files.push({ kind: "report", name: "rapport-audio.json" });
    for (const variant of run.variants) {
      if (variant.reportFile && variant !== run.variants[0]) files.push({ kind: `report-${variant.profile}`, name: variant.reportFile });
    }
  }
  for (const variant of run.variants) files.push({ kind: `audio-${variant.profile}`, name: variant.fileName });
  if (run.transcription) {
    files.push({ kind: "srt", name: "transcription-mot-par-mot.srt" });
    files.push({ kind: "cues", name: "word-cues.json" });
  }
  return files;
}

export function pipelineStatus(projectId) {
  const watcher = watchers.get(String(projectId || ""));
  return {
    watcher: watcher ? publicWatcher(watcher) : null,
    runs: listAudacityRuns(projectId),
    states: [...PIPELINE_STATES],
    concurrencyLimit: MAX_VARIANT_CONCURRENCY,
  };
}

export async function appendRunLog(runId, entry) {
  const run = runs.get(String(runId || ""));
  if (!run) return;
  const directory = runRoot(run);
  await mkdir(directory, { recursive: true });
  await appendFile(path.join(directory, "pipeline.log"), `${JSON.stringify({ at: now(), ...entry })}\n`, "utf8");
}

export async function markRunCapcut(runId, payload) {
  await loadRegistry();
  const run = runs.get(String(runId || ""));
  if (!run) throw new Error("Le run audio est introuvable.");
  run.capcut = { ...(run.capcut || {}), ...payload };
  await saveRun(run);
  return publicRun(run);
}

export async function setRunCapcutState(runId, state, error = "") {
  await loadRegistry();
  const run = runs.get(String(runId || ""));
  if (!run) throw new Error("Le run audio est introuvable.");
  setRunState(run, state);
  if (error) run.error = error;
  await saveRun(run);
  return publicRun(run);
}

export function runApproval(runId) {
  const run = runs.get(String(runId || ""));
  return run?.approval || null;
}

export function runVariantDirectory(runId) {
  const run = runs.get(String(runId || ""));
  return run ? runRoot(run) : null;
}

export function getRunInternal(runId) {
  return runs.get(String(runId || "")) || null;
}
