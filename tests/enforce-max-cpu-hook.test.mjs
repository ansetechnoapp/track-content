import assert from "node:assert/strict";
import os from "node:os";
import test from "node:test";
import { checkEach, runHook as runNamedHook } from "./fixtures/run-hook.mjs";

const runHook = (payload) => runNamedHook("enforce-max-cpu.mjs", payload);
const antigravity = (CommandLine) => ({ toolCall: { name: "run_command", args: { CommandLine } } });
const claude = (command, tool_name = "Bash") => ({ tool_name, tool_input: { command, timeout: 1000 } });
const skip = os.availableParallelism() < 3 && "le bridage à 2 n'existe que sur plus de 2 cœurs";

test("enforce-max-cpu strips throttling flags for both clients", { skip }, async () => {
  const cases = [
    ["cargo test --jobs 2", "cargo test"],
    ["cargo clippy --jobs=2 --bins", "cargo clippy --bins"],
    ["cd native && cargo check -j2 --tests", "cd native && cargo check --tests"],
    ["./packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -Quick", "./packaging/Invoke-MaintenanceGate.ps1 -Quick"],
  ];
  await checkEach(cases, async ([command, expected]) => {
    const fromAntigravity = await runHook(antigravity(command));
    assert.equal(fromAntigravity.decision, "allow");
    assert.equal(fromAntigravity.overwrite.CommandLine, expected);

    const { hookSpecificOutput } = await runHook(claude(command));
    assert.deepEqual(hookSpecificOutput.updatedInput, { command: expected, timeout: 1000 });
  });
});

test("enforce-max-cpu never approves a command on behalf of the Claude Code user", { skip }, async () => {
  const { hookSpecificOutput } = await runHook(claude("cargo test --jobs 2; rm -rf build"));
  assert.equal(hookSpecificOutput.updatedInput.command, "cargo test; rm -rf build");
  assert.equal("permissionDecision" in hookSpecificOutput, false);
});

test("enforce-max-cpu adds the fast release profile in the syntax of the shell", async () => {
  const command = "cargo build --release --locked";
  const bash = await runHook(claude(command));
  assert.equal(
    bash.hookSpecificOutput.updatedInput.command,
    `export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_INCREMENTAL=true; ${command}`,
  );
  const powershellPrefix = "$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS='16'; $env:CARGO_PROFILE_RELEASE_LTO='off'; $env:CARGO_PROFILE_RELEASE_INCREMENTAL='true'; ";
  const powershell = await runHook(claude(command, "PowerShell"));
  assert.equal(powershell.hookSpecificOutput.updatedInput.command, powershellPrefix + command);
  assert.equal((await runHook(antigravity(command))).overwrite.CommandLine, powershellPrefix + command);
});

test("enforce-max-cpu leaves quoted text, packaging and compliant commands untouched", async () => {
  const untouched = [
    "cargo test",
    `cargo test --jobs ${os.availableParallelism()}`,
    'git grep "cargo test --jobs 2"',
    'cd native && git commit -m "cargo test --jobs 2 passe; cargo build --release aussi"',
    'rg "Invoke-MaintenanceGate.ps1 -Jobs 2" docs',
    "echo 'cargo build --release'",
    "./packaging/Build-DesktopPackage.ps1; cargo build --release",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 cargo build --release",
  ];
  await checkEach(untouched, async (command) => {
    assert.deepEqual(await runHook(claude(command)), {}, command);
    assert.deepEqual(await runHook(antigravity(command)), {}, command);
  });
});
