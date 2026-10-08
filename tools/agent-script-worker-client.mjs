import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const workerEntrypoint = fileURLToPath(new URL("./agent-script-run-worker.mjs", import.meta.url));
const workspaceRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const STARTUP_TIMEOUT_MS = 30_000;
const MAX_RESPONSE_BYTES = 2 * 1024 * 1024;

export function startAgentScriptWorker(request, { env = process.env, workerPath = workerEntrypoint } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [workerPath], {
      cwd: workspaceRoot,
      env,
      detached: true,
      stdio: ["pipe", "pipe", "ignore"],
      windowsHide: true,
    });
    child.unref();

    let settled = false;
    let responseText = "";
    const timeout = setTimeout(() => {
      fail(new Error(`Le worker de scripts n’a pas confirmé son démarrage après ${STARTUP_TIMEOUT_MS / 1000} secondes.`));
    }, STARTUP_TIMEOUT_MS);

    const finish = (callback, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      callback(value);
    };
    const fail = (error) => {
      if (settled) return;
      child.kill();
      finish(reject, error);
    };

    child.once("error", fail);
    child.once("close", (code) => {
      if (!settled) fail(new Error(`Le worker de scripts s’est arrêté avant de confirmer son démarrage (code ${code ?? "inconnu"}).`));
    });
    child.stdin.once("error", fail);
    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (chunk) => {
      responseText += chunk;
      if (Buffer.byteLength(responseText, "utf8") > MAX_RESPONSE_BYTES) {
        fail(new Error("La réponse de démarrage du worker dépasse la limite autorisée."));
        return;
      }
      const newline = responseText.indexOf("\n");
      if (newline < 0) return;
      let response;
      try {
        response = JSON.parse(responseText.slice(0, newline));
      } catch (error) {
        fail(new Error(`Réponse de démarrage du worker invalide : ${error.message}`));
        return;
      }
      if (!response?.run?.runId) {
        const error = new Error(response?.error || "Le worker n’a pas retourné le run démarré.");
        if (Number.isInteger(response?.status)) error.status = response.status;
        fail(error);
        return;
      }
      finish(resolve, response.run);
      child.stdin.destroy();
      child.stdout.destroy();
    });

    try {
      child.stdin.end(`${JSON.stringify(request)}\n`);
    } catch (error) {
      fail(error);
    }
  });
}
