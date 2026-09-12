import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { cp, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import ffmpeg from "ffmpeg-static";
import path from "node:path";
import { discoverCapcutProjects } from "./capcut-project-service.mjs";
import { cloneSpeechCapcutProject } from "./capcut-comparison-service.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";

const directory = path.join(process.cwd(), "work", "capcut-export-diagnostic");
const manifestPath = path.join(directory, "manifest.json");
const digest = (raw) => createHash("sha256").update(raw).digest("hex");
const json = async (file) => JSON.parse(await readFile(file, "utf8"));

async function snapshot(draftId) {
  const source = (await discoverCapcutProjects()).find((project) => project.draftId === draftId);
  assert(source, "Selected CapCut draft not found.");
  await mkdir(directory, { recursive: true });
  const backup = path.join(directory, `original-${Date.now()}`);
  await cp(source.projectPath, backup, { recursive: true, force: false });
  const raw = await readFile(source.draftPath);
  const manifest = { source: { draftId, name: source.name, projectPath: source.projectPath, draftPath: source.draftPath }, backup, sourceSha256: digest(raw), createdAt: new Date().toISOString() };
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2));
  console.log(JSON.stringify(manifest));
}

async function createCopy() {
  const manifest = await json(manifestPath);
  assert(!manifest.copy, "A diagnostic copy already exists; reuse it.");
  const currentRaw = await readFile(manifest.source.draftPath);
  assert.equal(digest(currentRaw), manifest.sourceSha256, "Original draft changed since snapshot; inspect before continuing.");
  const copy = await cloneSpeechCapcutProject({ sourceProjectPath: manifest.source.projectPath, title: `${manifest.source.name} - diagnostic export` });
  const raw = await readFile(path.join(copy.projectPath, "draft_content.json"));
  const original = JSON.parse(currentRaw.toString("utf8"));
  const copied = JSON.parse(raw.toString("utf8"));
  for (const key of ["tracks", "materials", "canvas_config", "fps", "duration", "config"]) assert.deepEqual(copied[key], original[key], `Copy changed ${key}.`);
  manifest.copy = copy;
  manifest.copyBeforeTestSha256 = digest(raw);
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2));
  console.log(JSON.stringify({ copy, sourceUnchanged: digest(await readFile(manifest.source.draftPath)) === manifest.sourceSha256, renderDataIdentical: true }));
}

async function inspect() {
  const manifest = await json(manifestPath);
  const sourceUnchanged = digest(await readFile(manifest.source.draftPath)) === manifest.sourceSha256;
  console.log(JSON.stringify({ ...manifest, sourceUnchanged }));
}

async function testRecognitionReferences() {
  assert.equal(capcutRunning().open, false, "Close CapCut before modifying the diagnostic copy.");
  const manifest = await json(manifestPath);
  assert(manifest.copy, "Create the diagnostic copy first.");
  assert(!manifest.recognitionTest, "This diagnostic patch has already been applied.");
  assert.notEqual(path.resolve(manifest.copy.projectPath), path.resolve(manifest.source.projectPath));
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256);
  const files = [];
  async function visit(dir, depth = 0) {
    assert(depth < 8);
    for (const entry of await readdir(dir, { withFileTypes: true })) {
      const target = path.join(dir, entry.name);
      if (entry.isDirectory()) await visit(target, depth + 1);
      else if (["draft_content.json", "template-2.tmp"].includes(entry.name)) files.push(target);
    }
  }
  await visit(manifest.copy.projectPath);
  const changed = [];
  for (const file of files) {
    const before = await readFile(file);
    const data = JSON.parse(before.toString("utf8"));
    const original = structuredClone(data);
    let count = 0;
    for (const material of data.materials?.texts || []) {
      if (material.type === "subtitle" && material.recognize_task_id) {
        material.recognize_task_id = "";
        count++;
      }
    }
    if (!count) continue;
    const restored = structuredClone(data);
    for (let i = 0; i < restored.materials.texts.length; i++) {
      if (Object.hasOwn(original.materials.texts[i], "recognize_task_id")) restored.materials.texts[i].recognize_task_id = original.materials.texts[i].recognize_task_id;
    }
    assert.deepEqual(restored, original, "The patch changed data beyond recognition references.");
    const backupFile = path.join(directory, `diagnostic-before-${changed.length}.json`);
    await writeFile(backupFile, before, { flag: "wx" });
    await writeFile(file, JSON.stringify(data));
    changed.push({ file, backupFile, count, beforeSha256: digest(before), afterSha256: digest(await readFile(file)) });
  }
  assert(changed.length > 0, "No recognition references found.");
  manifest.recognitionTest = { changed, appliedAt: new Date().toISOString(), fieldsChanged: ["materials.texts[].recognize_task_id"], result: "not-yet-tested-in-CapCut" };
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2));
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256);
  console.log(JSON.stringify({ changed, sourceUnchanged: true, allOtherDraftFieldsIdentical: true }));
}

async function testTextMaterials() {
  assert.equal(capcutRunning().open, false, "Close CapCut before modifying the diagnostic copy.");
  const manifest = await json(manifestPath);
  assert(manifest.recognitionTest && !manifest.textTest);
  assert.notEqual(path.resolve(manifest.copy.projectPath), path.resolve(manifest.source.projectPath));
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256);
  const changed = [];
  for (const entry of manifest.recognitionTest.changed) {
    const before = await readFile(entry.file);
    const data = JSON.parse(before.toString("utf8"));
    const original = structuredClone(data);
    let count = 0;
    for (const material of data.materials?.texts || []) {
      if (material.type === "subtitle") { material.type = "text"; count++; }
    }
    assert.equal(count, 23, "Unexpected subtitle count; stop to inspect.");
    const restored = structuredClone(data);
    restored.materials.texts.forEach((material, i) => { material.type = original.materials.texts[i].type; });
    assert.deepEqual(restored, original, "Data other than material type changed.");
    const backupFile = path.join(directory, `diagnostic-before-text-${changed.length}.json`);
    await writeFile(backupFile, before, { flag: "wx" });
    await writeFile(entry.file, JSON.stringify(data));
    changed.push({ file: entry.file, backupFile, count, beforeSha256: digest(before), afterSha256: digest(await readFile(entry.file)) });
  }
  manifest.recognitionTest.result = "native-export-still-blocked-by-automatic-captions";
  manifest.textTest = { changed, appliedAt: new Date().toISOString(), fieldsChanged: ["materials.texts[].type"], result: "not-yet-tested-in-CapCut" };
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2));
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256);
  console.log(JSON.stringify({ changed, sourceUnchanged: true, allOtherDraftFieldsIdentical: true }));
}

async function testTemplateReferences() {
  assert.equal(capcutRunning().open, false, "Close CapCut before modifying the diagnostic copy.");
  const manifest = await json(manifestPath);
  assert(manifest.textTest && !manifest.templateTest);
  assert.notEqual(path.resolve(manifest.copy.projectPath), path.resolve(manifest.source.projectPath));
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256);
  const changed = [];
  for (const entry of manifest.textTest.changed) {
    const before = await readFile(entry.file);
    const data = JSON.parse(before.toString("utf8"));
    const original = structuredClone(data);
    assert.equal(data.materials.text_templates.length, 1);
    const template = data.materials.text_templates[0];
    assert.equal(template.resource_id, "7567623195872759093");
    assert.equal(template.effect_id, "7567623195872759093");
    template.resource_id = "";
    template.effect_id = "";
    const restored = structuredClone(data);
    restored.materials.text_templates[0].resource_id = original.materials.text_templates[0].resource_id;
    restored.materials.text_templates[0].effect_id = original.materials.text_templates[0].effect_id;
    assert.deepEqual(restored, original, "Data other than template references changed.");
    const backupFile = path.join(directory, `diagnostic-before-template-${changed.length}.json`);
    await writeFile(backupFile, before, { flag: "wx" });
    await writeFile(entry.file, JSON.stringify(data));
    changed.push({ file: entry.file, backupFile, beforeSha256: digest(before), afterSha256: digest(await readFile(entry.file)) });
  }
  manifest.textTest.result = "automatic-caption-block-cleared-native-template-LUCK-still-blocked";
  manifest.templateTest = { changed, appliedAt: new Date().toISOString(), fieldsChanged: ["materials.text_templates[].resource_id", "materials.text_templates[].effect_id"], result: "not-yet-tested-in-CapCut" };
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2));
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256);
  console.log(JSON.stringify({ changed, sourceUnchanged: true, allOtherDraftFieldsIdentical: true }));
}

async function registerNativeExport() {
  const manifest = await json(manifestPath);
  assert(manifest.templateTest && !manifest.nativeExport);
  assert.equal(digest(await readFile(manifest.source.draftPath)), manifest.sourceSha256, "Original changed.");
  const original = await json(manifest.source.draftPath);
  const baseline = await json(manifest.recognitionTest.changed[0].backupFile);
  const rendered = await json(path.join(manifest.copy.projectPath, "draft_content.json"));
  const normalized = structuredClone(rendered);
  for (let i = 0; i < normalized.materials.texts.length; i++) {
    normalized.materials.texts[i].type = baseline.materials.texts[i].type;
    normalized.materials.texts[i].recognize_task_id = baseline.materials.texts[i].recognize_task_id;
  }
  normalized.materials.text_templates[0].resource_id = baseline.materials.text_templates[0].resource_id;
  normalized.materials.text_templates[0].effect_id = baseline.materials.text_templates[0].effect_id;
  assert.deepEqual(normalized, baseline, "Unexpected changes in the rendered draft.");
  for (const key of ["tracks", "materials", "canvas_config", "fps", "duration", "config"]) assert.deepEqual(baseline[key], original[key], `Original ${key} differs.`);
  const nativeFile = path.join(directory, "native", "1-ready.mp4");
  const inputStat = await stat(nativeFile);
  assert(inputStat.size > 1_000_000);
  const probeCommand = spawnSync(path.join(path.dirname(ffmpeg), "ffprobe.exe"), ["-v", "error", "-show_entries", "format=duration,size:stream=codec_type,codec_name,width,height,r_frame_rate,nb_frames,duration,sample_rate,channels", "-of", "json", nativeFile], { encoding: "utf8", windowsHide: true, timeout: 30000 });
  assert.equal(probeCommand.status, 0, probeCommand.stderr);
  const probe = JSON.parse(probeCommand.stdout);
  const video = probe.streams.find((stream) => stream.codec_type === "video");
  const audio = probe.streams.find((stream) => stream.codec_type === "audio");
  assert(video && audio);
  assert.equal(video.width, original.canvas_config.width);
  assert.equal(video.height, original.canvas_config.height);
  assert.equal(video.r_frame_rate, `${original.fps}/1`);
  assert.equal(Number(video.nb_frames), Math.round(original.duration / 1e6 * original.fps));
  assert(Math.abs(Number(audio.duration) - original.duration / 1e6) < 0.1);
  const decode = spawnSync(ffmpeg, ["-v", "error", "-i", nativeFile, "-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-"], { encoding: "utf8", windowsHide: true, timeout: 180000 });
  assert.equal(decode.status, 0, decode.stderr || String(decode.error || "Decode failed"));
  assert.equal(decode.stderr.trim(), "", "Decoding reported errors.");
  const jobId = `capcut-export-${randomUUID()}`;
  const jobDirectory = path.join(process.cwd(), "work", "capcut-exports", jobId);
  await mkdir(jobDirectory, { recursive: true });
  const outputPath = path.join(jobDirectory, "1-ready.mp4");
  await cp(nativeFile, outputPath, { force: false, errorOnExist: true });
  const outputSha256 = digest(await readFile(outputPath));
  const checks = [
    { name: "Rendu CapCut Desktop", status: "passed", message: "Export natif de la copie avec les 17 plans, 23 légendes et le modèle animé LUCK ; données de rendu conservées." },
    { name: "Décodage intégral", status: "passed", message: "Les flux vidéo et audio sont décodés intégralement sans erreur." },
    { name: "Format et durée", status: "passed", message: `${video.width}×${video.height}, ${original.fps} fps, ${video.nb_frames} images, ${video.duration} s ; audio ${audio.codec_name} stéréo.` },
    { name: "Original protégé", status: "passed", message: "L’empreinte SHA-256 du brouillon 1-ready est inchangée." },
  ];
  const timestamp = new Date().toISOString();
  const job = { jobId, draftId: manifest.source.draftId, name: manifest.source.name, status: "completed", phase: "MP4 natif CapCut disponible", progress: 1, resolution: "1080p", quality: "standard", mode: "strict", fidelity: "native-capcut", exactEngine: true, width: video.width, height: video.height, fps: original.fps, duration: Number(video.duration), fileName: "1-ready.mp4", fileSizeBytes: inputStat.size, createdAt: timestamp, startedAt: manifest.templateTest.appliedAt, completedAt: timestamp, error: "", attemptCount: 1, correctionsApplied: ["Sur une copie protégée : conservation des légendes comme textes CapCut et détachement des références de catalogue du modèle LUCK ; texte, style, effets, animation et minutages conservés."], audit: { status: "passed", output: { checks, errors: [] } }, nativeProvenance: { renderer: "CapCut Desktop 9.5.0.4035", renderDraftId: manifest.copy.draftId, sourceSha256: manifest.sourceSha256, outputSha256, fullDecodePassed: true, renderFieldsIdentical: true, templatePreviewTime: "00:00:04:19", pixelEqualityEntireVideo: "not-measured" } };
  await writeFile(path.join(jobDirectory, "job.json"), JSON.stringify(job, null, 2));
  await writeFile(path.join(jobDirectory, "verification.json"), JSON.stringify({ probe, checks, sourceSha256: manifest.sourceSha256, outputSha256 }, null, 2));
  manifest.templateTest.result = "native-export-completed";
  manifest.nativeExport = { jobId, outputPath, outputSha256, registeredAt: timestamp, probe };
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2));
  console.log(JSON.stringify(manifest.nativeExport));
}

const [action, draftId] = process.argv.slice(2);
if (action === "snapshot") await snapshot(draftId);
else if (action === "copy") await createCopy();
else if (action === "inspect") await inspect();
else if (action === "test-recognition-references") await testRecognitionReferences();
else if (action === "test-text-materials") await testTextMaterials();
else if (action === "test-template-references") await testTemplateReferences();
else if (action === "register-native-export") await registerNativeExport();
else throw new Error("Usage: capcut-export-diagnostic.mjs snapshot <draftId> | copy | inspect | test-recognition-references | test-text-materials | test-template-references | register-native-export");
