import { agentScriptAllowsConversationApproval, agentScriptNeedsHumanApproval, startAgentScript } from "./agent-script-runner.mjs";

const MAX_REQUEST_BYTES = 16 * 1024 * 1024;

async function readRequest() {
  const chunks = [];
  let size = 0;
  for await (const chunk of process.stdin) {
    size += chunk.length;
    if (size > MAX_REQUEST_BYTES) throw new Error("La requête interne du worker dépasse la limite autorisée.");
    chunks.push(chunk);
  }
  return JSON.parse(Buffer.concat(chunks).toString("utf8"));
}

async function reply(payload) {
  await new Promise((resolve, reject) => {
    process.stdout.write(`${JSON.stringify(payload)}\n`, (error) => error ? reject(error) : resolve());
  });
  process.stdout.end();
}

try {
  const request = await readRequest();
  const scriptId = typeof request?.scriptId === "string" ? request.scriptId : "";
  const dryRun = request?.dryRun === true;
  if (!dryRun && agentScriptNeedsHumanApproval(scriptId)
    && (!agentScriptAllowsConversationApproval(scriptId) || request.humanApproval?.approvalSource !== "conversation")) {
    throw new Error("Cette action exige une approbation Desktop ou une approbation de conversation autorisée par le registre.");
  }
  const run = await startAgentScript({
    owner: request.owner,
    projectId: request.projectId,
    scriptId,
    inputs: request.inputs,
    dryRun,
    humanApproval: request.humanApproval || null,
  });
  await reply({ run });
} catch (error) {
  try {
    await reply({
      error: error instanceof Error ? error.message : String(error),
      ...(Number.isInteger(error?.status) ? { status: error.status } : {}),
    });
  } catch {
    process.exitCode = 1;
  }
}
