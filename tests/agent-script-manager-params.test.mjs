import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { promisify } from "node:util";
import test from "node:test";

const execFileAsync = promisify(execFile);

test("agent-script-manager merges --inputs-file with --input overrides in plan", async (t) => {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-script-params-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const inputsFile = path.join(directory, "broll-params.json");
  await writeFile(inputsFile, JSON.stringify({
    projectId: "proj-test",
    compositionId: "comp-1",
    targetTrack: "track-v2",
    durationSeconds: 18,
    strategy: "cadence_us",
    cadenceSeconds: 1.5,
    sourceMediaPaths: ["C:\\media\\a.mp4", "C:\\media\\b.mp4"],
  }), "utf8");

  const { stdout } = await execFileAsync(process.execPath, [
    "tools/agent-script-manager.mjs",
    "plan",
    "studio.broll-assemble",
    "--inputs-file",
    inputsFile,
    "--input",
    "durationSeconds=24",
  ], { windowsHide: true });

  const plan = JSON.parse(stdout);
  assert.equal(plan.resolvedInputs.projectId, "proj-test");
  assert.equal(plan.resolvedInputs.durationSeconds, "24");
  assert.equal(plan.resolvedInputs.cadenceSeconds, "1.5");
  assert.equal(plan.resolvedInputs.sourceMediaPaths, "C:\\media\\a.mp4\nC:\\media\\b.mp4");
  assert.ok(plan.resolvedCommands[0].args.includes("24"));
});

test("agent-script-manager rejects invalid --inputs-file shapes cleanly", async (t) => {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-script-params-bad-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const inputsFile = path.join(directory, "bad.json");
  await writeFile(inputsFile, JSON.stringify(["not-an-object"]), "utf8");

  await assert.rejects(
    execFileAsync(process.execPath, [
      "tools/agent-script-manager.mjs",
      "plan",
      "studio.broll-assemble",
      "--inputs-file",
      inputsFile,
    ], { windowsHide: true }),
    (error) => /objet JSON/.test(error.stderr),
  );
});

test("agent-script-manager supports --json on list, search, commands and quick", async () => {
  const [listRes, searchRes, commandsRes, quickRes] = await Promise.all([
    execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "list", "--json"], { windowsHide: true }),
    execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "search", "broll", "--json"], { windowsHide: true }),
    execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "commands", "--json"], { windowsHide: true }),
    execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "quick", "--json"], { windowsHide: true }),
  ]);

  const list = JSON.parse(listRes.stdout);
  assert.ok(Array.isArray(list) && list.length > 50);
  const search = JSON.parse(searchRes.stdout);
  assert.equal(search.query, "broll");
  assert.ok(search.scripts.some((item) => item.id === "studio.broll-assemble"));
  const commands = JSON.parse(commandsRes.stdout);
  assert.ok(commands.some((item) => item.name === "agent:scripts"));
  const quick = JSON.parse(quickRes.stdout);
  assert.ok(quick.some((item) => item.id === "preflight"));
});
