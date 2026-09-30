import { spawn } from "node:child_process";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

export const DEFAULT_COMMAND_TIMEOUT_MS = 10 * 60 * 1000;
const MAX_STDOUT_BYTES = 100_000;
const MAX_STDERR_BYTES = 20_000;

export function terminateProcessTree(child) {
  if (!child || !child.pid) return;
  if (process.platform === "win32") {
    const killer = spawn("taskkill", ["/PID", String(child.pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
    });
    killer.unref();
    return;
  }
  child.kill("SIGTERM");
}

function abortError(message, code) {
  const error = new Error(message);
  error.code = code;
  return error;
}

export function runLocalCommand(command, args, {
  cwd,
  timeoutMs = DEFAULT_COMMAND_TIMEOUT_MS,
  signal,
  maxStdoutBytes = MAX_STDOUT_BYTES,
  maxStderrBytes = MAX_STDERR_BYTES,
  resources = { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] },
  additionalEnv = {},
  waitTimeoutMs,
  onResourceWaiting,
  onResourceAcquired,
} = {}) {
  const safeTimeoutMs = Number.isFinite(timeoutMs) && timeoutMs > 0 ? timeoutMs : DEFAULT_COMMAND_TIMEOUT_MS;
  return withResourceLease(resources, () => new Promise((resolve, reject) => {
    let settled = false;
    let timeout = null;
    let terminationError = null;
    let unregisterChild = () => undefined;
    let stdout = "";
    let stderr = "";

    const cleanup = () => {
      if (timeout) clearTimeout(timeout);
      signal?.removeEventListener("abort", onAbort);
    };

    const finish = (callback, value) => {
      if (settled) return;
      settled = true;
      cleanup();
      callback(value);
    };

    const onAbort = () => {
      if (terminationError) return;
      terminationError = abortError(`${command} a été annulé.`, "ABORT_ERR");
      terminateProcessTree(child);
    };

    let child;
    try {
      child = spawn(command, args, {
        cwd,
        env: { ...resourceLeaseEnvironment(), ...additionalEnv },
        stdio: ["ignore", "pipe", "pipe"],
        windowsHide: true,
      });
    } catch (error) {
      finish(reject, error);
      return;
    }

    child.stdout?.on("data", (chunk) => {
      stdout = `${stdout}${chunk.toString()}`.slice(-maxStdoutBytes);
    });
    child.stderr?.on("data", (chunk) => {
      stderr = `${stderr}${chunk.toString()}`.slice(-maxStderrBytes);
    });
    child.once("error", (error) => {
      void unregisterChild();
      finish(reject, error);
    });
    child.once("close", (code, closeSignal) => {
      void unregisterChild();
      if (terminationError) finish(reject, terminationError);
      else finish(resolve, {
        code: code ?? -1,
        signal: closeSignal ?? null,
        stdout,
        stderr,
      });
    });

    if (child.pid) void registerResourceProcess(child.pid).then((release) => { unregisterChild = release; }).catch((error) => {
      terminationError = error;
      terminateProcessTree(child);
    });

    if (signal?.aborted) {
      onAbort();
      return;
    }
    signal?.addEventListener("abort", onAbort, { once: true });

    if (safeTimeoutMs > 0) {
      timeout = setTimeout(() => {
        terminationError = abortError(`${command} a dépassé le délai maximal de ${Math.round(safeTimeoutMs / 1000)} secondes.`, "ETIMEDOUT");
        terminateProcessTree(child);
      }, safeTimeoutMs);
    }
  }), { signal, waitTimeoutMs, onWaiting: onResourceWaiting, onAcquired: onResourceAcquired });
}
