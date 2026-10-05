import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { randomUUID } from "node:crypto";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { normalizeProjectRegistryAuditReport } from "./project-registry-contract.mjs";
import { desktopNodeExecutable } from "./desktop-data-root.mjs";

const execFileAsync = promisify(execFile);
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const AUDIT_SCRIPT = path.join(ROOT, "tools", "project-registry-audit.mjs");

/** @param {{ appUrl?: string; timeoutMs?: number }} options */
export async function readProjectRegistryAudit({ appUrl, timeoutMs = 25_000 } = {}) {
  const env = { ...process.env };
  if (appUrl) env.TRACK_APP_URL = appUrl;
  let stdout = "";
  try {
    ({ stdout } = await execFileAsync(desktopNodeExecutable(), [AUDIT_SCRIPT, "--json"], {
      cwd: ROOT,
      env,
      timeout: timeoutMs,
      maxBuffer: 2 * 1024 * 1024,
      windowsHide: true,
      encoding: "utf8",
    }));
  } catch (error) {
    // The audit intentionally exits 1 for both divergent and unverified
    // snapshots. Keep its structured report; other process failures are not
    // silently converted into a registry state.
    if (Number(error?.code) !== 1 || typeof error?.stdout !== "string") {
      const reason = error instanceof Error ? error.message : String(error);
      throw new Error(`L’audit du registre n’a pas pu être exécuté : ${reason}`);
    }
    stdout = error.stdout;
  }

  let report;
  try {
    report = JSON.parse(stdout);
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    throw new Error(`Le rapport JSON de l’audit est illisible : ${reason}`);
  }
  const normalized = normalizeProjectRegistryAuditReport(report);
  return {
    ...normalized,
    auditId: randomUUID(),
    action: "audit",
    operationId: null,
    mutationGate: {
      ready: false,
      creationReady: normalized.status === "in_sync",
      reasonCode: normalized.status === "in_sync" ? "CREATE_COORDINATOR_READY" : "REGISTRY_CHECK_REQUIRED",
      message: normalized.status === "in_sync"
        ? "La création passe par le gestionnaire commun, son journal de reprise et la vérification Desktop. Les autres changements d’identité nécessitent leur parcours dédié."
        : "La création attend la vérification des sources et la correction des écarts du registre.",
    },
  };
}
