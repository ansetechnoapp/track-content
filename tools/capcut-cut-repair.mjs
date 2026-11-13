#!/usr/bin/env node
import { createHash, randomUUID } from "node:crypto";
import { cp, mkdir, readFile, readdir, rename, writeFile } from "node:fs/promises";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { ensureProjectServices } from "./project-services.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";
import { localAppUrl } from "./local-service-urls.mjs";

const execFileAsync = promisify(execFile);
const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const TIMELINE_FILES = new Set(["draft_content.json", "draft_info.json", "template-2.tmp"]);
const sha256 = bytes => createHash("sha256").update(bytes).digest("hex");

function parseArgs(argv) {
  const result = {};
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!flag.startsWith("--") || !argv[index + 1] || argv[index + 1].startsWith("--")) {
      throw new Error(`Argument invalide près de ${flag}.`);
    }
    result[flag] = argv[++index];
  }
  const action = result["--action"];
  if (!["preflight", "apply"].includes(action)) throw new Error("--action doit être preflight ou apply.");
  for (const flag of ["--folder", "--project-id", "--manifest"]) {
    if (!result[flag]) throw new Error(`${flag} est obligatoire.`);
  }
  if (!/^\d{8,}$/.test(result["--folder"])) throw new Error("Identifiant de dossier invalide.");
  return { action, folderId: result["--folder"], projectId: result["--project-id"], manifestPath: result["--manifest"] };
}

function inside(parent, child) {
  const relative = path.relative(parent, child);
  return relative !== "" && !relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative);
}

function infoValue(info, prefix) {
  const line = info.split(/\r?\n/u).find(item => item.startsWith(prefix));
  return line?.match(/:\s*`([^`]+)`\s*$/u)?.[1] || "";
}

function closed() {
  const state = capcutRunning();
  if (state.detectable === false || state.open) throw new Error("CapCut doit être fermé et sa fermeture vérifiable.");
}

async function scanTimelineFiles(directory, depth = 0) {
  if (depth > 3) return [];
  const result = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isFile() && TIMELINE_FILES.has(entry.name)) {
      try {
        const data = JSON.parse(await readFile(file, "utf8"));
        if (Array.isArray(data.tracks) && data.materials && typeof data.materials === "object") result.push(file);
      } catch {
        // Non-timeline files with a shared filename are ignored; valid mirrors are checked below.
      }
    } else if (entry.isDirectory()) {
      result.push(...await scanTimelineFiles(file, depth + 1));
    }
  }
  return result.sort((left, right) => left.toLowerCase().localeCompare(right.toLowerCase()));
}

async function adapterFor(project) {
  const { stdout } = await execFileAsync("python", ["tools/capcut_split.py", "adapters", "--json"], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 1024 * 1024,
  });
  const specs = JSON.parse(stdout);
  const prefix = String(project.appVersion).split(".").slice(0, 2).join(".");
  const matches = specs.filter(spec => spec.app_source === project.appSource
    && String(spec.operating_system).toLowerCase() === String(project.operatingSystem).toLowerCase()
    && spec.schema_versions.includes(project.schemaVersion)
    && spec.min_app_version === prefix
    && spec.max_app_version === prefix
    && spec.operations.includes("cut-repair"));
  if (matches.length !== 1) throw new Error(`Aucun adaptateur CapCut unique ne déclare cut-repair pour ${project.appVersion}, schéma ${project.schemaVersion}.`);
  return matches[0];
}

async function inspectProject(projectPath) {
  const { stdout } = await execFileAsync("python", ["tools/capcut_split.py", "inspect", projectPath, "--json"], {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 4 * 1024 * 1024,
  });
  return JSON.parse(stdout);
}

function range(segment, name) {
  const value = segment?.[name];
  if (!value || !Number.isSafeInteger(value.start) || !Number.isSafeInteger(value.duration) || value.duration <= 0) {
    throw new Error(`Timerange ${name} invalide.`);
  }
  return value;
}

function assertTracks(data, manifest, { applied = false } = {}) {
  if (!Array.isArray(data.tracks) || data.tracks.length !== manifest.expectedTracks.length) {
    throw new Error("Le nombre de pistes ne correspond plus au manifeste.");
  }
  for (const expected of manifest.expectedTracks) {
    const track = data.tracks[expected.index];
    if (!track || track.type !== "video" || track.id !== expected.id) throw new Error(`La piste vidéo ${expected.index} ne correspond plus au manifeste.`);
    const wantedSegments = applied && expected.index === manifest.split.trackIndex ? 2 : 1;
    if (!Array.isArray(track.segments) || track.segments.length !== wantedSegments) {
      throw new Error(`La piste ${expected.index} ne contient pas le nombre attendu de segments.`);
    }
  }
  if (data.tracks.some(track => track.type !== "video")) throw new Error("Le montage contient une piste non vidéo; le recalage global est refusé.");
}

function assertOriginal(data, manifest, mirrorHash) {
  if (mirrorHash !== manifest.expectedMirrorSha256) throw new Error("L’empreinte du brouillon ne correspond pas au précontrôle; aucune coupe n’est écrite.");
  if (data.version !== manifest.capcut.schemaVersion || data.fps !== manifest.capcut.fps || data.duration !== manifest.expectedDurationUs) {
    throw new Error("La version, la cadence ou la durée initiale ne correspond plus au manifeste.");
  }
  assertTracks(data, manifest);
  for (const edit of manifest.rangeEdits) {
    const segment = data.tracks[edit.trackIndex].segments[0];
    if (segment.id !== edit.segmentId || segment.material_id !== edit.materialId) throw new Error(`Le segment de la piste ${edit.trackIndex} a changé.`);
    const source = range(segment, "source_timerange");
    const target = range(segment, "target_timerange");
    if (source.start !== edit.before.sourceStartUs || source.duration !== edit.before.sourceDurationUs
      || target.start !== edit.before.targetStartUs || target.duration !== edit.before.targetDurationUs) {
      throw new Error(`Les coupes existantes de la piste ${edit.trackIndex} ne correspondent plus au relevé.`);
    }
    if (Number(segment.speed ?? 1) !== 1 || segment.keyframe_refs?.length || segment.common_keyframes?.length
      || Number(segment.render_timerange?.duration || 0) !== 0) {
      throw new Error(`La piste ${edit.trackIndex} comporte une vitesse, animation ou plage de rendu non prise en charge.`);
    }
  }
  const splitTrack = data.tracks[manifest.split.trackIndex];
  const splitSegment = splitTrack.segments[0];
  const splitSource = range(splitSegment, "source_timerange");
  const splitTarget = range(splitSegment, "target_timerange");
  if (splitSegment.id !== manifest.split.segmentId
    || splitSource.start !== manifest.split.expectedSourceStartUs
    || splitSource.duration !== manifest.split.expectedSourceDurationUs
    || splitTarget.start !== manifest.split.expectedTargetStartUs
    || splitTarget.duration !== manifest.split.expectedTargetDurationUs
    || Number(splitSegment.speed ?? 1) !== 1
    || splitSegment.keyframe_refs?.length
    || splitSegment.common_keyframes?.length
    || Number(splitSegment.render_timerange?.duration || 0) !== 0) {
    throw new Error("Le segment à séparer à 01:50 ne correspond plus au relevé.");
  }
  const sequence = data.tracks.map((track, index) => ({ index, segment: track.segments[0] }));
  for (let index = 1; index < sequence.length; index += 1) {
    const previous = range(sequence[index - 1].segment, "target_timerange");
    const current = range(sequence[index].segment, "target_timerange");
    const gap = current.start - (previous.start + previous.duration);
    const expectedGap = index === manifest.allowedGap.beforeTrackIndex ? manifest.allowedGap.durationUs : 0;
    if (gap !== expectedGap) throw new Error(`La jonction entre les pistes ${index - 1} et ${index} a changé.`);
  }
}

function assertApplied(data, manifest) {
  assertTracks(data, manifest, { applied: true });
  const first = data.tracks[manifest.rangeEdits[0].trackIndex].segments[0];
  const second = data.tracks[manifest.rangeEdits[1].trackIndex].segments[0];
  const firstSource = range(first, "source_timerange");
  const secondSource = range(second, "source_timerange");
  if (first.id !== manifest.rangeEdits[0].segmentId || firstSource.start !== manifest.rangeEdits[0].after.sourceStartUs
    || firstSource.duration !== manifest.rangeEdits[0].after.sourceDurationUs) throw new Error("La première nouvelle limite n’est pas confirmée.");
  if (second.id !== manifest.rangeEdits[1].segmentId || secondSource.start !== manifest.rangeEdits[1].after.sourceStartUs
    || secondSource.duration !== manifest.rangeEdits[1].after.sourceDurationUs) throw new Error("La coupe du ballon n’est pas confirmée.");
  const splitSegments = data.tracks[manifest.split.trackIndex].segments;
  const expected = [
    [manifest.split.expectedSourceStartUs, manifest.split.sourceTimeUs - manifest.split.expectedSourceStartUs],
    [manifest.split.sourceTimeUs, manifest.split.expectedSourceStartUs + manifest.split.expectedSourceDurationUs - manifest.split.sourceTimeUs],
  ];
  for (let index = 0; index < splitSegments.length; index += 1) {
    const source = range(splitSegments[index], "source_timerange");
    if (source.start !== expected[index][0] || source.duration !== expected[index][1]) throw new Error("La coupe Mirinda à 01:50 n’est pas confirmée.");
  }
  let cursor = 0;
  for (const track of data.tracks) {
    for (const segment of track.segments) {
      const target = range(segment, "target_timerange");
      if (target.start !== cursor) throw new Error("Une lacune ou un chevauchement subsiste dans la timeline.");
      cursor += target.duration;
    }
  }
  if (data.duration !== cursor) throw new Error("La durée du brouillon ne correspond pas à la fin de la timeline.");
  for (const omitted of manifest.remainOmitted) {
    for (const track of data.tracks) for (const segment of track.segments) {
      const source = range(segment, "source_timerange");
      if (source.start < omitted.endUs && source.start + source.duration > omitted.startUs) {
        throw new Error(`La plage marquée à conserver supprimée ${omitted.label} a été réintroduite.`);
      }
    }
  }
  return cursor;
}

function splitAtSource(segment, sourceTimeUs) {
  const source = range(segment, "source_timerange");
  const target = range(segment, "target_timerange");
  if (!(source.start < sourceTimeUs && sourceTimeUs < source.start + source.duration)) throw new Error("Le timecode de séparation n’est pas à l’intérieur du segment.");
  if (Math.abs(source.duration - target.duration) > 1) throw new Error("La durée cible et la durée source diffèrent; la vitesse n’est pas 1:1.");
  const leftSourceDuration = sourceTimeUs - source.start;
  const leftTargetDuration = Math.round(target.duration * leftSourceDuration / source.duration);
  const left = structuredClone(segment);
  const right = structuredClone(segment);
  left.id = randomUUID().toUpperCase();
  right.id = randomUUID().toUpperCase();
  left.source_timerange = { ...source, duration: leftSourceDuration };
  right.source_timerange = { ...source, start: sourceTimeUs, duration: source.start + source.duration - sourceTimeUs };
  left.target_timerange = { ...target, duration: leftTargetDuration };
  right.target_timerange = { ...target, start: target.start + leftTargetDuration, duration: target.duration - leftTargetDuration };
  return [left, right];
}

function createEditedTimeline(original, manifest) {
  const data = structuredClone(original);
  for (const edit of manifest.rangeEdits) {
    const segment = data.tracks[edit.trackIndex].segments[0];
    segment.source_timerange = { start: edit.after.sourceStartUs, duration: edit.after.sourceDurationUs };
    segment.target_timerange = { ...segment.target_timerange, duration: edit.after.sourceDurationUs };
  }
  const splitTrack = data.tracks[manifest.split.trackIndex];
  splitTrack.segments = splitAtSource(splitTrack.segments[0], manifest.split.sourceTimeUs);
  let cursor = 0;
  for (const track of data.tracks) {
    for (const segment of track.segments) {
      const target = range(segment, "target_timerange");
      segment.target_timerange = { ...target, start: cursor };
      cursor += target.duration;
    }
  }
  data.duration = cursor;
  assertApplied(data, manifest);
  return data;
}

async function verifyContext(options) {
  const projectDirectory = path.join(ROOT, "project", options.folderId);
  const manifestPath = path.resolve(ROOT, options.manifestPath);
  if (!inside(projectDirectory, manifestPath)) throw new Error("Le manifeste doit rester dans le dossier du projet canonique.");
  const info = await readFile(path.join(projectDirectory, "Info.md"), "utf8");
  const identity = {
    title: infoValue(info, "- Titre exact du projet"),
    projectId: infoValue(info, "- Identifiant Studio"),
    draftId: infoValue(info, "- Identifiant CapCut"),
  };
  if (!identity.title || identity.projectId !== options.projectId || !identity.draftId) throw new Error("Info.md ne confirme pas l’identité demandée.");
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  if (manifest.schemaVersion !== 1 || manifest.title !== identity.title
    || manifest.projectId !== identity.projectId || manifest.draftId !== identity.draftId) {
    throw new Error("Le manifeste ne correspond pas exactement à Info.md.");
  }
  const sourcePath = path.resolve(ROOT, manifest.sourcePath);
  const projectApi = await fetch(localAppUrl("/api/content-production/projects?includeArchived=true"), { signal: AbortSignal.timeout(20_000) });
  if (!projectApi.ok) throw new Error("Studio/D1 ne peut pas vérifier le projet.");
  const studioRows = (await projectApi.json()).projects.filter(project => project.projectId === identity.projectId);
  if (studioRows.length !== 1 || studioRows[0].title !== identity.title
    || studioRows[0].capcutDrafts?.length !== 1 || studioRows[0].capcutDrafts[0].draftId !== identity.draftId) {
    throw new Error("Studio/D1 ne confirme pas l’unique liaison projectId/draftId.");
  }
  const matches = (await discoverCapcutProjects(defaultCapcutRoots())).filter(project => project.draftId === identity.draftId);
  if (matches.length !== 1 || matches[0].name !== identity.title) throw new Error("L’inventaire CapCut ne confirme pas un brouillon unique au titre exact.");
  const project = matches[0];
  if (project.schemaVersion !== manifest.capcut.schemaVersion || project.appVersion !== manifest.capcut.appVersion
    || project.fps !== manifest.capcut.fps || project.appSource !== "cc" || project.operatingSystem !== "windows") {
    throw new Error("La version, le schéma, la cadence ou la plateforme CapCut ne correspond pas au contrat enregistré.");
  }
  const materialPaths = new Set(project.materials.map(material => path.resolve(material.path).toLowerCase()));
  if (materialPaths.size !== 1 || !materialPaths.has(sourcePath.toLowerCase())) throw new Error("Les segments ne pointent plus tous vers la source déclarée.");
  const draftMetadataPath = path.join(project.projectPath, "draft_meta_info.json");
  const rootMetadataPath = path.join(path.dirname(project.projectPath), "root_meta_info.json");
  const draftMetadataBytes = await readFile(draftMetadataPath);
  const rootMetadataBytes = await readFile(rootMetadataPath);
  const metadata = JSON.parse(draftMetadataBytes.toString("utf8"));
  const expectedDurations = [manifest.expectedDurationUs, manifest.appliedDurationUs];
  if (metadata.draft_id !== identity.draftId || metadata.draft_name !== identity.title
    || !expectedDurations.includes(metadata.tm_duration)) throw new Error("Les métadonnées du brouillon ne confirment pas son identité et une durée attendue.");
  const rootMetadata = JSON.parse(rootMetadataBytes.toString("utf8"));
  const rootRows = rootMetadata.all_draft_store?.filter(row => row.draft_id === identity.draftId) || [];
  if (rootRows.length !== 1 || rootRows[0].draft_name !== identity.title
    || !expectedDurations.includes(rootRows[0].tm_duration)) throw new Error("L’index CapCut ne confirme pas un brouillon unique, son titre et une durée attendue.");
  closed();
  const adapter = await adapterFor(project);
  const inspection = await inspectProject(project.projectPath);
  if (inspection.validation_errors?.length || inspection.mirrors_in_sync !== true
    || inspection.adapter !== adapter.adapter_id || inspection.adapter_decision?.supported !== true) {
    throw new Error("L’inspection CapCut signale un miroir divergent, une structure invalide ou un adaptateur non pris en charge.");
  }
  const files = await scanTimelineFiles(project.projectPath);
  if (files.length !== manifest.expectedMirrorCount) throw new Error(`Nombre inattendu de miroirs de timeline : ${files.length}.`);
  const mirrors = await Promise.all(files.map(async file => ({ file, bytes: await readFile(file) })));
  const hashes = new Set(mirrors.map(item => sha256(item.bytes)));
  if (hashes.size !== 1) throw new Error("Les miroirs de timeline divergent.");
  const data = JSON.parse(mirrors[0].bytes.toString("utf8"));
  return {
    identity, manifest, manifestPath, project, adapter, files, mirrors, mirrorHash: [...hashes][0], data,
    draftMetadataPath, draftMetadataBytes, draftMetadata: metadata,
    rootMetadataPath, rootMetadataBytes, rootMetadata,
  };
}

async function apply(context) {
  const { identity, manifest, project, files, mirrors, data, mirrorHash } = context;
  const updated = createEditedTimeline(data, manifest);
  const afterTimeline = Buffer.from(JSON.stringify(updated));
  const nextDraftMetadata = structuredClone(context.draftMetadata);
  nextDraftMetadata.tm_duration = updated.duration;
  const nextRootMetadata = structuredClone(context.rootMetadata);
  const nextRootRow = nextRootMetadata.all_draft_store.find(row => row.draft_id === identity.draftId);
  if (!nextRootRow) throw new Error("L’entrée CapCut du brouillon a disparu avant l’écriture.");
  nextRootRow.tm_duration = updated.duration;

  const beforeByFile = new Map(mirrors.map(item => [item.file, item.bytes]));
  beforeByFile.set(context.draftMetadataPath, context.draftMetadataBytes);
  beforeByFile.set(context.rootMetadataPath, context.rootMetadataBytes);
  const afterByFile = new Map(files.map(file => [file, afterTimeline]));
  afterByFile.set(context.draftMetadataPath, Buffer.from(JSON.stringify(nextDraftMetadata)));
  afterByFile.set(context.rootMetadataPath, Buffer.from(JSON.stringify(nextRootMetadata)));
  const allFiles = [...files, context.draftMetadataPath, context.rootMetadataPath];
  const afterHashes = new Map([...afterByFile].map(([file, bytes]) => [file, sha256(bytes)]));

  const backupDirectory = path.join(ROOT, "work", "capcut-cut-repair", identity.draftId, randomUUID());
  await mkdir(path.dirname(backupDirectory), { recursive: true });
  await cp(project.projectPath, backupDirectory, { recursive: true, errorOnExist: true, force: false });
  const externalBackup = path.join(backupDirectory, "_external");
  await mkdir(externalBackup, { recursive: true });
  await writeFile(path.join(externalBackup, "root_meta_info.json"), context.rootMetadataBytes, { flag: "wx" });
  await writeFile(path.join(backupDirectory, "cut-repair-manifest.json"), JSON.stringify({
    createdAt: new Date().toISOString(),
    folderId: context.options.folderId,
    projectId: identity.projectId,
    draftId: identity.draftId,
    title: identity.title,
    sourceTimelineSha256: mirrorHash,
    timelineFiles: files.map(file => path.relative(project.projectPath, file)),
    metadataFiles: [path.relative(project.projectPath, context.draftMetadataPath), "_external/root_meta_info.json"],
    durationBeforeUs: data.duration,
    durationAfterUs: updated.duration,
    manifestPath: context.manifestPath,
  }, null, 2), { flag: "wx" });

  const written = [];
  try {
    for (const file of allFiles) {
      closed();
      const expectedBefore = beforeByFile.get(file);
      if (sha256(await readFile(file)) !== sha256(expectedBefore)) throw new Error("Un fichier CapCut a changé depuis le précontrôle.");
      const temporary = `${file}.${randomUUID()}.pending`;
      await writeFile(temporary, afterByFile.get(file), { flag: "wx" });
      await rename(temporary, file);
      written.push(file);
    }
    const verifiedMirrors = await Promise.all(files.map(async file => ({ file, bytes: await readFile(file) })));
    if (new Set(verifiedMirrors.map(item => sha256(item.bytes))).size !== 1
      || sha256(verifiedMirrors[0].bytes) !== afterHashes.get(files[0])) throw new Error("Les miroirs CapCut ne confirment pas la nouvelle timeline.");
    const verified = JSON.parse(verifiedMirrors[0].bytes.toString("utf8"));
    const durationUs = assertApplied(verified, manifest);
    const verifiedDraftMetadata = JSON.parse((await readFile(context.draftMetadataPath)).toString("utf8"));
    const verifiedRootMetadata = JSON.parse((await readFile(context.rootMetadataPath)).toString("utf8"));
    const verifiedRootRow = verifiedRootMetadata.all_draft_store.find(row => row.draft_id === identity.draftId);
    if (verifiedDraftMetadata.tm_duration !== durationUs || verifiedRootRow?.tm_duration !== durationUs
      || verifiedDraftMetadata.draft_name !== identity.title || verifiedRootRow?.draft_name !== identity.title) {
      throw new Error("Les métadonnées CapCut ne confirment pas la nouvelle durée et le titre exact.");
    }
    const postInspection = await inspectProject(project.projectPath);
    if (postInspection.validation_errors?.length || postInspection.mirrors_in_sync !== true
      || postInspection.adapter !== context.adapter.adapter_id || postInspection.adapter_decision?.supported !== true) {
      throw new Error("L’inspection post-écriture n’a pas validé la structure CapCut.");
    }
    closed();
    const reread = (await discoverCapcutProjects(defaultCapcutRoots())).filter(item => item.draftId === identity.draftId);
    if (reread.length !== 1 || reread[0].name !== identity.title || Math.abs(reread[0].duration * 1_000_000 - durationUs) > 1) {
      throw new Error("La relecture de l’inventaire CapCut ne confirme pas le brouillon corrigé.");
    }
    return {
      status: "applied",
      projectId: identity.projectId,
      draftId: identity.draftId,
      title: identity.title,
      adapter: context.adapter.adapter_id,
      backup: backupDirectory,
      timelineFilesUpdated: files.length,
      metadataFilesUpdated: 2,
      beforeSha256: mirrorHash,
      afterSha256: afterHashes.get(files[0]),
      durationSeconds: durationUs / 1_000_000,
      sourceBoundaries: { spongeEndAndBalloonStart: 17.3, mirindaSplit: 110 },
      omittedRangesPreserved: manifest.remainOmitted.map(item => item.label),
    };
  } catch (error) {
    closed();
    for (const file of written.reverse()) {
      const current = await readFile(file);
      if (sha256(current) !== afterHashes.get(file)) throw new Error(`${error.message} Restauration suspendue : un fichier CapCut a changé; sauvegarde ${backupDirectory}.`);
      const temporary = `${file}.${randomUUID()}.restore.pending`;
      await writeFile(temporary, beforeByFile.get(file), { flag: "wx" });
      await rename(temporary, file);
    }
    throw error;
  }
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  await ensureProjectServices();
  const resources = options.action === "apply"
    ? { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] }
    : { profile: "light", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-control"] };
  await withResourceLease(resources, async () => {
    const context = await verifyContext(options);
    context.options = options;
    try {
      assertOriginal(context.data, context.manifest, context.mirrorHash);
      if (options.action === "preflight") {
        const planned = createEditedTimeline(context.data, context.manifest);
        console.log(JSON.stringify({
          status: "ready",
          projectId: context.identity.projectId,
          draftId: context.identity.draftId,
          title: context.identity.title,
          adapter: context.adapter.adapter_id,
          timelineFiles: context.files.map(file => path.relative(ROOT, file)),
          beforeSha256: context.mirrorHash,
          plannedDurationSeconds: planned.duration / 1_000_000,
          edits: ["prolonger l’essai éponge jusqu’au changement à 00:17.300", "démarrer le ballon à 00:17.300", "fermer les raccords de timeline", "séparer pochette et Mirinda à 01:50.000"],
          omittedRangesPreserved: context.manifest.remainOmitted.map(item => item.label),
          writePerformed: false,
        }, null, 2));
        return;
      }
      console.log(JSON.stringify(await apply(context), null, 2));
    } catch (error) {
      if (options.action === "apply") throw error;
      // Idempotent preflight after a completed repair: report the current good state without writing.
      const mirrorHash = context.mirrorHash;
      const already = context.data;
      try {
        assertApplied(already, context.manifest);
        console.log(JSON.stringify({ status: "already-applied", projectId: context.identity.projectId, draftId: context.identity.draftId, title: context.identity.title, currentSha256: mirrorHash, writePerformed: false }, null, 2));
      } catch {
        throw error;
      }
    }
  });
}

main().catch(error => { console.error(error instanceof Error ? error.message : String(error)); process.exitCode = 1; });
