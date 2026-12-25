import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const hookPath = path.join(repoRoot, ".agents", "hooks", "enforce-montage-workflows.mjs");

async function runHook(payload) {
  const child = spawn(process.execPath, [hookPath], {
    cwd: repoRoot,
    windowsHide: true,
    stdio: ["pipe", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
  child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
  const closed = once(child, "close");
  child.stdin.end(JSON.stringify(payload));
  const [code] = await closed;
  assert.equal(code, 0, `hook exited ${code}: ${stderr}`);
  return JSON.parse(stdout);
}

test("enforce-montage-workflows allows compliant commands and paths", async () => {
  const allowed = [
    { toolCall: { name: "run_command", args: { CommandLine: "pnpm test" } } },
    { toolCall: { name: "run_command", args: { CommandLine: "cargo test --bin track-content-desktop" } } },
    { toolCall: { name: "run_command", args: { CommandLine: "ffmpeg -version" } } },
    { toolCall: { name: "run_command", args: { CommandLine: "ffmpeg -y -i a.png C:\\Temp\\out.mp4" } } },
    { toolCall: { name: "run_command", args: { CommandLine: 'git grep "npm install"' } } },
    { toolCall: { name: "run_command", args: { CommandLine: 'git grep "subject-mask-onnx.py"' } } },
    { toolCall: { name: "run_command", args: { CommandLine: "node -e \"console.log(1)\"" } } },
    { toolCall: { name: "run_command", args: { CommandLine: "python -c \"print(1)\"" } } },
    { toolCall: { name: "run_command", args: { CommandLine: "node --test tests/enforce-montage-workflows-hook.test.mjs" } } },
    { toolCall: { name: "write_file", args: { Path: "C:\\repo\\project\\00000016\\production\\code\\scene.mjs" } } },
    { toolCall: { name: "write_file", args: { Path: "C:\\repo\\project\\00000016\\production\\media\\routing.json" } } },
  ];
  for (const payload of allowed) {
    const out = await runHook(payload);
    assert.deepEqual(out, {}, `expected allow for ${JSON.stringify(payload)}`);
  }
});

test("enforce-montage-workflows denies forbidden bypasses with actionable reasons", async () => {
  const denied = [
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "npm install lodash" } } }, match: /pnpm/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "npx hyperframes render index.html" } } }, match: /NativeUnified/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "remotion render src/index.ts out.mp4" } } }, match: /NativeUnified/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "node tools/generate-voice-auditions.mjs --manifest m.json" } } }, match: /retiré/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "ffmpeg -y -i a.png project/00000016/production/out.mp4" } } }, match: /medias\/<folderId>/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "python tools/subject-mask-onnx.py --input a.png" } } }, match: /editing-studio subject-mask extract/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "node tools/studio-render.mjs --project p1" } } }, match: /editing-studio timeline preview/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "sqlite3 C:\\Users\\u\\AppData\\Local\\TrackContent\\Desktop\\studio.db \"SELECT 1\"" } } }, match: /track-content-desktop/i },
    { payload: { toolCall: { name: "run_command", args: { CommandLine: "python -c \"import sqlite3; sqlite3.connect('TrackContent/Desktop/studio.sqlite')\"" } } }, match: /track-content-desktop/i },
    { payload: { toolCall: { name: "write_file", args: { Path: "C:\\repo\\project\\00000016\\rogue.mjs" } } }, match: /production\/code/i },
    { payload: { toolCall: { name: "write_file", args: { Path: "C:\\repo\\project\\00000016\\production\\preview.png" } } }, match: /medias\/<folderId>/i },
  ];
  for (const { payload, match } of denied) {
    const out = await runHook(payload);
    assert.equal(out.decision, "deny", `expected deny for ${JSON.stringify(payload)}`);
    assert.match(out.reason, match);
  }
});
