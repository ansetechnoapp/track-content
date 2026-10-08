const TERMINAL_RUN_STATUSES = new Set(["completed", "failed", "cancelled"]);

export const DEFAULT_AGENT_SCRIPT_WAIT_TIMEOUT_MS = 45 * 60 * 1_000;
export const DEFAULT_AGENT_SCRIPT_STATUS_READ_TIMEOUT_MS = 5 * 1_000;

function waitDelay(milliseconds) {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function jitteredPollDelay(intervalMs, random) {
  const sample = random();
  if (typeof sample !== "number" || !Number.isFinite(sample) || sample < 0 || sample > 1) {
    throw new RangeError("La source de jitter doit retourner un nombre entre 0 et 1.");
  }
  return Math.max(1, Math.floor(intervalMs * (0.5 + sample * 0.5)));
}

function resumeCommand(runId, projectId) {
  return `pnpm run agent:scripts -- status ${runId} --project-id ${projectId}`;
}

function waitTimeoutError({ runId, projectId, timeoutMs, lastStatus, readTimedOut = false }) {
  const message = readTimedOut
    ? `La lecture du run ${runId} n’a pas répondu dans le délai maximal. Le run peut continuer. Consulte son état avec « ${resumeCommand(runId, projectId)} ».`
    : `Délai d’attente de ${timeoutMs} ms dépassé pour le run ${runId} (dernier état : ${lastStatus}). Le run continue. Consulte son état avec « ${resumeCommand(runId, projectId)} ».`;
  return Object.assign(new Error(message), {
    code: readTimedOut ? "AGENT_RUN_STATUS_READ_TIMEOUT" : "AGENT_RUN_WAIT_TIMEOUT",
    runId,
    projectId,
    timeoutMs,
    lastStatus,
  });
}

export async function waitForAgentScriptRun(
  owner,
  projectId,
  runId,
  getAgentScriptRun,
  {
    timeoutMs = DEFAULT_AGENT_SCRIPT_WAIT_TIMEOUT_MS,
    statusReadTimeoutMs = DEFAULT_AGENT_SCRIPT_STATUS_READ_TIMEOUT_MS,
    initialPollIntervalMs = 250,
    maxPollIntervalMs = 2_000,
    random = Math.random,
  } = {},
) {
  if (!Number.isSafeInteger(timeoutMs) || timeoutMs < 1) throw new RangeError("Le délai d’attente doit être un entier positif.");
  if (!Number.isSafeInteger(statusReadTimeoutMs) || statusReadTimeoutMs < 1) throw new RangeError("Le délai de lecture doit être un entier positif.");
  if (!Number.isSafeInteger(initialPollIntervalMs) || initialPollIntervalMs < 1) throw new RangeError("L’intervalle de consultation doit être un entier positif.");
  if (!Number.isSafeInteger(maxPollIntervalMs) || maxPollIntervalMs < initialPollIntervalMs) throw new RangeError("L’intervalle maximal doit être supérieur ou égal à l’intervalle initial.");
  if (typeof random !== "function") throw new TypeError("La source de jitter doit être une fonction.");

  const deadline = Date.now() + timeoutMs;
  let pollIntervalMs = initialPollIntervalMs;
  let lastStatus = "inconnu";

  while (true) {
    const remainingMs = deadline - Date.now();
    if (remainingMs <= 0) throw waitTimeoutError({ runId, projectId, timeoutMs, lastStatus });
    const readDeadlineMs = Math.min(statusReadTimeoutMs, remainingMs);

    const readController = new AbortController();
    let readTimeoutId;
    const readTimeout = new Promise((resolve) => {
      readTimeoutId = setTimeout(() => {
        readController.abort();
        resolve({ timedOut: true, overallDeadline: remainingMs <= statusReadTimeoutMs });
      }, readDeadlineMs);
    });

    let observation;
    try {
      observation = await Promise.race([
        getAgentScriptRun({ owner, projectId, runId, signal: readController.signal }),
        readTimeout,
      ]);
    } finally {
      clearTimeout(readTimeoutId);
    }
    if (observation?.timedOut === true) {
      throw waitTimeoutError({
        runId,
        projectId,
        timeoutMs,
        lastStatus,
        readTimedOut: !observation.overallDeadline,
      });
    }
    if (!observation) throw new Error(`Le journal d’exécution du run ${runId} est introuvable.`);
    lastStatus = observation.status || "inconnu";
    if (TERMINAL_RUN_STATUSES.has(lastStatus)) return observation;

    const nextDelay = Math.min(jitteredPollDelay(pollIntervalMs, random), deadline - Date.now());
    if (nextDelay <= 0) throw waitTimeoutError({ runId, projectId, timeoutMs, lastStatus });
    await waitDelay(nextDelay);
    pollIntervalMs = Math.min(maxPollIntervalMs, pollIntervalMs * 2);
  }
}
