import assert from "node:assert/strict";
import test from "node:test";
import { buildAgentScriptCommandPlan, getAgentScript } from "../tools/agent-script-registry.mjs";
import { agentScriptExecutionTimeoutMs, agentScriptNeedsHumanApproval } from "../tools/agent-script-runner.mjs";

test("fixed HyperFrames validation renders are Desktop-approved and confined to work", () => {
  const expected = [
    ["video.codex-training-validation-render", "work/codex-training-hyperframes-validation", 3],
    ["video.stickman-demo-validation-render", "work/stickman-demo-hyperframes-validation", 2],
  ];

  for (const [scriptId, outputDirectory, cpuThreads] of expected) {
    const script = getAgentScript(scriptId);
    assert.ok(script, `${scriptId} is registered`);
    assert.equal(script.risk, "render");
    assert.equal(script.desktopApprovalOnly, true);
    assert.equal(script.gracefulCancellation, true);
    assert.equal(script.resources.cpuThreads, cpuThreads);
    assert.deepEqual(script.resources.locks, ["heavy-render"]);
    assert.equal(agentScriptNeedsHumanApproval(scriptId), true);
    assert.equal(script.timeoutSeconds, 5400);

    const [command] = buildAgentScriptCommandPlan(script, {});
    const outputIndex = command.args.indexOf("--output-dir");
    assert.ok(outputIndex >= 0, `${scriptId} passes an output directory`);
    assert.equal(command.args[outputIndex + 1], outputDirectory);
    assert.equal(command.args.includes("--reuse-voice"), scriptId === "video.codex-training-validation-render");
  }
});

test("heavy HyperFrames renders can use their registered 90 minute deadline", () => {
  const codexRender = getAgentScript("video.codex-training-validation-render");
  const stickmanRender = getAgentScript("video.stickman-demo-validation-render");

  assert.equal(agentScriptExecutionTimeoutMs(codexRender), 90 * 60 * 1000);
  assert.equal(agentScriptExecutionTimeoutMs(stickmanRender), 90 * 60 * 1000);
  assert.equal(agentScriptExecutionTimeoutMs({ risk: "render", timeoutSeconds: 5400 }), 30 * 60 * 1000);
  assert.equal(agentScriptExecutionTimeoutMs({ risk: "read", timeoutSeconds: 5400 }), 30 * 60 * 1000);
});
