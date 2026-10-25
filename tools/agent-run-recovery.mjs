// Read-only recovery of an existing journal. Never supplies an execution owner.
import { createHash } from "node:crypto";
import { lstat, readFile, readdir, realpath } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { desktopDataRoot } from "./desktop-data-root.mjs";

const repositoryRuns = fileURLToPath(new URL("../work/agent-script-runs", import.meta.url));
const safeIdentifier = /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/;
const scopePattern = /^[a-f0-9]{64}$/;

export function agentRunRecoveryRoots(env = process.env) {
  const roots = [env.TRACK_AGENT_SCRIPT_RUNS_DIR, repositoryRuns];
  if (env.USERPROFILE || env.TRACK_CONTENT_DESKTOP_DATA_DIR) {
    roots.push(path.join(desktopDataRoot(env), "agent-script-runs"));
  }
  return [...new Set(roots.filter(Boolean).map((root) => path.resolve(root)))];
}

/** A snapshot proves persisted state, not a live worker or an absent side effect. */
export async function recoverAgentRunSnapshot({ projectId, runId, owner, roots = agentRunRecoveryRoots() }) {
  if (typeof projectId !== "string" || typeof runId !== "string" || !safeIdentifier.test(projectId) || !safeIdentifier.test(runId)) {
    throw new Error("La récupération exige des identifiants explicites de projet et de run valides.");
  }
  const expectedScope = owner ? createHash("sha256").update(owner).digest("hex") : null;
  const matches = new Map();
  for (const root of roots) {
    let canonicalRoot;
    let entries;
    try {
      canonicalRoot = await realpath(root);
      entries = await readdir(canonicalRoot, { withFileTypes: true });
    } catch (error) {
      if (error.code === "ENOENT") continue;
      throw error;
    }
    for (const entry of entries) {
      if (!entry.isDirectory() || !scopePattern.test(entry.name) || (expectedScope && expectedScope !== entry.name)) continue;
      const file = path.join(canonicalRoot, entry.name, projectId, `${runId}.json`);
      let info;
      let canonicalFile;
      try {
        info = await lstat(file);
        canonicalFile = await realpath(file);
      } catch (error) {
        if (error.code === "ENOENT") continue;
        throw error;
      }
      const relative = path.relative(canonicalRoot, canonicalFile);
      const expectedRelative = path.join(entry.name, projectId, `${runId}.json`);
      const samePath = process.platform === "win32"
        ? relative.toLowerCase() === expectedRelative.toLowerCase() : relative === expectedRelative;
      if (info.isSymbolicLink() || !info.isFile() || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)
        || !samePath || info.size > 32 * 1024 * 1024) throw new Error(`Journal de récupération non admissible : ${file}`);
      let run;
      try { run = JSON.parse(await readFile(canonicalFile, "utf8")); }
      catch (error) { throw new Error(`Journal de récupération illisible : ${file}`, { cause: error }); }
      if (run.runId !== runId || run.projectId !== projectId || typeof run.scriptId !== "string"
        || !["queued", "running", "completed", "failed", "cancelled"].includes(run.status)) {
        throw new Error(`L’identité ou l’état du journal de récupération est incohérent : ${file}`);
      }
      matches.set(process.platform === "win32" ? canonicalFile.toLowerCase() : canonicalFile, {
        ...run,
        recovery: {
          source: "persisted-snapshot", journalPath: canonicalFile, ownerScope: entry.name,
          ownerVerified: Boolean(expectedScope), liveVerified: false, effectsVerified: false,
          effectVerificationRequired: true, evidence: "persisted-status-only",
        },
      });
    }
  }
  if (matches.size > 1) throw new Error("Plusieurs journaux correspondent à ce run. La récupération refuse de choisir un propriétaire ou un historique arbitrairement.");
  return matches.values().next().value || null;
}
