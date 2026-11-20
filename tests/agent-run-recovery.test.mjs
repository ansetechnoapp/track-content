import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import path from "node:path";
import test from "node:test";
import { recoverAgentRunSnapshot } from "../tools/agent-run-recovery.mjs";
const execFileAsync = promisify(execFile);

async function fixture(t) {
  const work = path.resolve("work");
  await mkdir(work, { recursive: true });
  const root = await mkdtemp(path.join(work, "test-run-recovery-"));
  t.after(async () => {
    const relative = path.relative(work, path.resolve(root));
    assert.ok(relative.startsWith("test-run-recovery-") && !relative.includes(path.sep));
    await rm(root, { recursive: true, force: true });
  });
  return root;
}
async function snapshot(root, owner, patch = {}) {
  const scope = createHash("sha256").update(owner).digest("hex");
  const file = path.join(root, scope, "project-a", "run-1.json");
  await mkdir(path.dirname(file), { recursive: true });
  await writeFile(file, JSON.stringify({ runId: "run-1", projectId: "project-a", scriptId: "fixture", status: "completed", ...patch }));
  return file;
}
function recover(roots, extra = {}) {
  return recoverAgentRunSnapshot({ roots, projectId: "project-a", runId: "run-1", ...extra });
}

test("offline recovery returns the persisted result without changing the journal", async (t) => {
  const root = await fixture(t);
  const file = await snapshot(root, "desktop-fixture");
  const before = await readFile(file, "utf8");
  const run = await recover([root]);
  assert.equal(run.status, "completed");
  assert.equal(run.recovery.liveVerified, false);
  assert.equal(run.recovery.ownerVerified, false);
  assert.equal(run.recovery.effectsVerified, false);
  assert.equal(run.recovery.effectVerificationRequired, true);
  assert.equal(await readFile(file, "utf8"), before);
});
test("an active snapshot never claims a live worker or a safe replay", async (t) => {
  const root = await fixture(t);
  await snapshot(root, "desktop-fixture", { status: "running", processId: process.pid });
  const run = await recover([root]);
  assert.equal(run.status, "running");
  assert.equal(run.recovery.liveVerified, false);
  assert.equal(run.recovery.effectVerificationRequired, true);
});
test("owner-specific lookup cannot adopt another scope", async (t) => {
  const root = await fixture(t);
  await snapshot(root, "owner-a");
  assert.equal(await recover([root], { owner: "owner-b" }), null);
  const own = await recover([root], { owner: "owner-a" });
  assert.equal(own.runId, "run-1");
  assert.equal(own.recovery.ownerVerified, true);
});
test("ambiguous journals are rejected instead of choosing an owner", async (t) => {
  const root = await fixture(t);
  await snapshot(root, "owner-a");
  await snapshot(root, "owner-b");
  await assert.rejects(recover([root]), /Plusieurs journaux/);
});
test("an unreadable journal is reported and kept", async (t) => {
  const root = await fixture(t);
  const file = await snapshot(root, "owner-a");
  await writeFile(file, "broken-json");
  await assert.rejects(recover([root]), /illisible/);
  assert.equal(await readFile(file, "utf8"), "broken-json");
});
test("project and run identity are checked inside the snapshot", async (t) => {
  const root = await fixture(t);
  await snapshot(root, "owner-a", { projectId: "project-b" });
  await assert.rejects(recover([root]), /incohérent/);
});
test("missing receipts stay missing and path traversal is rejected", async (t) => {
  const root = await fixture(t);
  assert.equal(await recover([root]), null);
  await assert.rejects(recover([root], { projectId: "../project-a" }), /identifiants/);
});
test("a project junction cannot redirect recovery outside its journal root", async (t) => {
  const root = await fixture(t);
  const runs = path.join(root, "runs");
  const scope = createHash("sha256").update("owner-a").digest("hex");
  const foreign = path.join(root, "foreign");
  await mkdir(foreign);
  await mkdir(path.join(runs, scope), { recursive: true });
  await writeFile(path.join(foreign, "run-1.json"), JSON.stringify({ runId: "run-1", projectId: "project-a", scriptId: "fixture", status: "completed" }));
  try { await symlink(foreign, path.join(runs, scope, "project-a"), process.platform === "win32" ? "junction" : "dir"); }
  catch (error) { if (error.code === "EPERM") { t.skip("Directory links are unavailable"); return; } throw error; }
  await assert.rejects(recover([runs]), /non admissible/);
});
test("the status CLI recovers an offline snapshot without claiming a session owner", async (t) => {
  const root = await fixture(t);
  const runs = path.join(root, "runs");
  const file = await snapshot(runs, "desktop-fixture", { status: "running" });
  const before = await readFile(file, "utf8");
  const server = createServer((_request, response) => {
    response.writeHead(503, { "content-type": "application/json" });
    response.end(JSON.stringify({ error: "fixture offline" }));
  });
  const port = await new Promise((resolve, reject) => {
    function tryPort(candidate) {
      const srv = createServer();
      srv.once("error", () => tryPort(candidate + 1));
      srv.listen(candidate, "127.0.0.1", () => {
        srv.close((error) => (error ? reject(error) : resolve(candidate)));
      });
    }
    tryPort(9200 + Math.floor(Math.random() * 500));
  });
  await new Promise((resolve) => server.listen(port, "127.0.0.1", resolve));
  t.after(() => new Promise((resolve) => server.close(resolve)));
  const result = await execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "status", "run-1", "--project-id", "project-a"], {
    windowsHide: true,
    env: { ...process.env, TRACK_APP_PORT: String(server.address().port), TRACK_AGENT_SCRIPT_RUNS_DIR: runs,
      TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(root, "TrackContent", "Desktop") },
  });
  const run = JSON.parse(result.stdout);
  assert.equal(run.runId, "run-1");
  assert.equal(run.status, "running");
  assert.equal(run.recovery.ownerVerified, false);
  assert.equal(run.recovery.effectsVerified, false);
  assert.match(result.stderr, /aucune reprise automatique/);
  assert.equal(await readFile(file, "utf8"), before);
});
