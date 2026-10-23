import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const bridgePath = path.join(projectRoot, "native", "track-content-desktop", "script-bridge.mjs");
const disabledIds = [
  "capcut.split-apply",
  "capcut.remove-apply",
  "capcut.overlay-insert",
];

async function queryBridge(requests) {
  const child = spawn(process.execPath, [bridgePath], {
    cwd: projectRoot,
    windowsHide: true,
    stdio: ["pipe", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
  child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
  const closed = once(child, "close");
  child.stdin.end(`${requests.map((request) => JSON.stringify(request)).join("\n")}\n`);
  const [code, signal] = await closed;
  assert.equal(code, 0, `script bridge exited with ${signal || code}: ${stderr}`);
  return stdout.trim().split(/\r?\n/u).map((line) => JSON.parse(line));
}

test("native script bridge hides unbound CapCut writes and rejects direct plans, approvals, and runs", async () => {
  const requests = [{ id: "catalog", command: "catalog" }];
  for (const scriptId of disabledIds) {
    for (const command of ["plan", "approve", "run"]) {
      requests.push({
        id: `${command}:${scriptId}`,
        command,
        script_id: scriptId,
        project_id: "studio-project-1",
        inputs: {},
      });
    }
  }

  const responses = await queryBridge(requests);
  assert.equal(responses.length, requests.length);
  const catalog = responses.find((response) => response.id === "catalog");
  assert.ok(catalog?.result);
  const catalogIds = new Set(catalog.result.scripts.map((script) => script.id));
  for (const scriptId of disabledIds) assert.equal(catalogIds.has(scriptId), false, scriptId);

  for (const scriptId of disabledIds) {
    for (const command of ["plan", "approve", "run"]) {
      const response = responses.find((item) => item.id === `${command}:${scriptId}`);
      assert.match(response?.error || "", /désactivée/u, `${command} ${scriptId}`);
      assert.equal(response?.result, undefined, `${command} ${scriptId} must not start`);
    }
  }
});

test("native bridge exposes canonical production export only as an approval-gated action", async () => {
  const inputs = {
    projectId: "studio-project-1",
    manifestPath: "project/00000008/production/capcut-manifest.json",
  };
  const responses = await queryBridge([
    { id: "catalog", command: "catalog" },
    { id: "plan", command: "plan", script_id: "capcut.production-export", project_id: inputs.projectId, inputs },
    { id: "run", command: "run", script_id: "capcut.production-export", project_id: inputs.projectId, inputs },
  ]);
  const catalog = responses.find((response) => response.id === "catalog");
  const plan = responses.find((response) => response.id === "plan");
  const run = responses.find((response) => response.id === "run");
  assert.ok(catalog.result.scripts.some((script) => script.id === "capcut.production-export"));
  assert.equal(plan.result.requires_human_approval, true);
  assert.match(run.error, /confirmation humaine récente dans Track Content Desktop/u);
  assert.equal(run.result, undefined, "aucune écriture n’est lancée sans reçu d’approbation");
});
