import assert from "node:assert/strict";
import test from "node:test";
import { checkEach, runHook as runNamedHook } from "./fixtures/run-hook.mjs";

const runHook = (payload) => runNamedHook("enforce-montage-workflows.mjs", payload);

/** Même appel, au format envoyé par Claude Code. */
function asClaudeCode({ toolCall: { name, args } }, shell = "Bash") {
  return name === "run_command"
    ? { tool_name: shell, tool_input: { command: args.CommandLine } }
    : { tool_name: "Write", tool_input: { file_path: args.Path, content: "" } };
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
  const variants = allowed.flatMap((payload) => [payload, asClaudeCode(payload), asClaudeCode(payload, "PowerShell")]);
  await checkEach(variants, async (variant) => {
    assert.deepEqual(await runHook(variant), {}, `expected allow for ${JSON.stringify(variant)}`);
  });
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
  await checkEach(denied, async ({ payload, match }) => {
    const out = await runHook(payload);
    assert.equal(out.decision, "deny", `expected deny for ${JSON.stringify(payload)}`);
    assert.match(out.reason, match);

    for (const variant of [asClaudeCode(payload), asClaudeCode(payload, "PowerShell")]) {
      const { hookSpecificOutput } = await runHook(variant);
      assert.equal(hookSpecificOutput?.hookEventName, "PreToolUse", JSON.stringify(variant));
      assert.equal(hookSpecificOutput.permissionDecision, "deny", JSON.stringify(variant));
      assert.match(hookSpecificOutput.permissionDecisionReason, match);
    }
  });
});

test("enforce-montage-workflows fails open on unknown tools and unreadable input", async () => {
  const ignored = [
    "",
    "pas du json",
    "null",
    { tool_name: "Edit", tool_input: { file_path: "C:\\repo\\project\\00000016\\ancien.mjs" } },
    { tool_name: "Read", tool_input: { file_path: "C:\\repo\\project\\00000016\\rogue.mjs" } },
    { tool_name: "Bash", tool_input: {} },
    { toolCall: { name: "view_file", args: { Path: "project/00000016/rogue.mjs" } } },
  ];
  await checkEach(ignored, async (payload) => {
    assert.deepEqual(await runHook(payload), {}, JSON.stringify(payload));
  });
});
