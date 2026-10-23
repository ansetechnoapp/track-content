import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { tmpdir } from "node:os";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { getAgentScript, resolveAgentCommand } from "../tools/agent-script-registry.mjs";

const execFileAsync = promisify(execFile);
const root = fileURLToPath(new URL("..", import.meta.url));
const cli = path.join(root, "tools", "voice-transform.mjs");

test("voice-transform is a registered, local write action with fixed output paths", () => {
  const script = getAgentScript("audio.voice-transform");
  assert.ok(script);
  assert.equal(script.risk, "write");
  assert.equal(script.reversible, true);
  assert.equal(script.resources.memoryMiB, 3072);
  const command = resolveAgentCommand(script, {
    inputAudio: "C:\\audio\\source.mp4",
    graveOutput: "C:\\audio\\source-voix-grave.mp3",
    claireOutput: "C:\\audio\\source-voix-claire.mp3",
    reportPath: "C:\\audio\\source-profils-voix-rapport.json",
  });
  assert.equal(command.args[0], "tools/voice-transform.mjs");
  assert.ok(command.args.includes("--output-grave"));
  assert.ok(command.args.includes("--output-claire"));
  assert.ok(command.args.includes("--report"));
});

test("voice-transform help describes both output profiles", async () => {
  const help = await execFileAsync(process.execPath, [cli, "--help"], { cwd: root });
  assert.match(help.stdout, /output-grave/);
  assert.match(help.stdout, /output-claire/);
  assert.match(help.stdout, /30 minutes/);
  assert.match(await readFile(path.join(root, "package.json"), "utf8"), /"voice:transform"/);
});

test("voice-transform refuses an existing output before starting audio work", async () => {
  const directory = await mkdtemp(path.join(tmpdir(), "track-content-voice-transform-collision-"));
  try {
    const input = path.join(directory, "source.mp4");
    const grave = path.join(directory, "source-voix-grave.mp3");
    const claire = path.join(directory, "source-voix-claire.mp3");
    const report = path.join(directory, "source-profils-voix-rapport.json");
    const original = Buffer.from("sortie existante à préserver");
    await writeFile(input, Buffer.alloc(2048, 0x41));
    await writeFile(grave, original);

    await assert.rejects(
      execFileAsync(process.execPath, [
        cli, "--input", input, "--output-grave", grave, "--output-claire", claire, "--report", report,
      ], { cwd: root }),
      /aucun fichier n’a été remplacé/,
    );
    assert.deepEqual(await readFile(grave), original);
    await assert.rejects(stat(claire), { code: "ENOENT" });
    await assert.rejects(stat(report), { code: "ENOENT" });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
