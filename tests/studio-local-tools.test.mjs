import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";
import test from "node:test";

const execFileAsync = promisify(execFile);
const root = fileURLToPath(new URL("..", import.meta.url));
const prepare = path.join(root, "tools", "studio-prepare.mjs");
const render = path.join(root, "tools", "studio-render.mjs");

function manifest(rights) {
  return {
    format: "track-content-studio-manifest",
    version: 1,
    projectId: "studio-test",
    rights,
    source: { title: "Référence test", url: "https://example.com/video", channelName: "Test", publishedAt: null, durationSeconds: 10, captionsAvailable: false },
    brief: { niche: "éducation", audience: "débutants", originalAngle: "expliquer", promise: "comprendre", differentiator: "preuve" },
    strategy: { methodName: "Source → preuve → transformation → contrôle", objective: "test", cadence: "test", pillars: [], steps: [], nonNegotiables: [] },
    script: "Script de test.",
    storyboard: [{ timecode: "00:00–00:05", purpose: "accroche", visual: "fond", narration: "voix" }],
    assetChecklist: ["Utiliser un asset autorisé."],
    checks: [{ label: "Droits", detail: "Vérifier", required: true }],
    nextActions: ["Relire"],
    sourcePolicy: "La source sert à comprendre le sujet.",
  };
}

test("studio-prepare creates a local production tree for cleared rights", async () => {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-prepare-"));
  const manifestPath = path.join(temp, "manifest.json");
  const output = path.join(temp, "production");
  const valid = manifest({ status: "licensed", note: "Licence locale de test", blockingReasons: [] });
  await writeFile(manifestPath, JSON.stringify(valid), "utf8");
  await execFileAsync(process.execPath, [prepare, "--manifest", manifestPath, "--output", output]);
  const entries = await readdir(output);
  assert.ok(entries.includes("00_rights"));
  assert.ok(entries.includes("03_storyboard"));
  assert.match(await readFile(path.join(output, "00_rights", "rights-check.json"), "utf8"), /"cleared": true/);
  assert.match(await readFile(path.join(output, "03_storyboard", "storyboard.csv"), "utf8"), /timecode,purpose/);
});

test("studio-prepare creates a preparation tree but exits blocked for unknown rights", async () => {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-blocked-"));
  const manifestPath = path.join(temp, "manifest.json");
  const output = path.join(temp, "production");
  const blocked = manifest({ status: "unknown", note: "", blockingReasons: ["Droits inconnus."] });
  await writeFile(manifestPath, JSON.stringify(blocked), "utf8");
  await assert.rejects(execFileAsync(process.execPath, [prepare, "--manifest", manifestPath, "--output", output]), (error) => {
    assert.equal(error.code, 2);
    return true;
  });
  assert.match(await readFile(path.join(output, "README.md"), "utf8"), /Production média autorisée : \*\*non\*\*/);
});

test("studio-render exposes a local FFmpeg command and rights gate", async () => {
  const help = await execFileAsync(process.execPath, [render, "--help"]);
  assert.match(help.stdout, /1080x1920/);
  const source = await readFile(render, "utf8");
  assert.match(source, /CLEARED_RIGHTS/);
  assert.match(source, /Rendu bloqué/);
  assert.match(source, /spawn\(command/);
});

test("studio-render checks rights before requiring an executable", async () => {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-render-blocked-"));
  const manifestPath = path.join(temp, "manifest.json");
  await writeFile(manifestPath, JSON.stringify(manifest({ status: "unknown", note: "", blockingReasons: ["Droits inconnus."] })), "utf8");
  await assert.rejects(execFileAsync(process.execPath, [render, "--manifest", manifestPath, "--image", path.join(temp, "none.png"), "--audio", path.join(temp, "none.wav"), "--output", path.join(temp, "out.mp4")]), (error) => {
    assert.match(error.stderr, /Rendu bloqué/);
    return true;
  });
});
