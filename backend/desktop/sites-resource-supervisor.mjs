#!/usr/bin/env node

import { spawn } from "node:child_process";
import { realpath } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  registerResourceProcess,
  resourceLeaseEnvironment,
  withResourceLease,
} from "../../tools/resource-scheduler.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const DESKTOP_ROOT = fileURLToPath(new URL("./", import.meta.url));
const JOB_ID = /^[0-9a-f-]{36}$/i;

function parseArgs(argv) {
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!value || !["--binary", "--job-id"].includes(flag) || values[flag]) throw new Error(`Argument de superviseur Sites refusé : ${flag || "(vide)"}.`);
    values[flag] = value;
  }
  if (!values["--binary"] || !JOB_ID.test(values["--job-id"] || "")) throw new Error("Le binaire Desktop et un job_id valide sont requis.");
  return values;
}

async function run() {
  const args = parseArgs(process.argv.slice(2));
  const binary = await realpath(args["--binary"]);
  const installBinary = path.resolve(DESKTOP_ROOT, "track-content-desktop.exe");
  const targetRoot = path.resolve(DESKTOP_ROOT, "target");
  const relative = path.relative(targetRoot, binary);
  const expectedName = process.platform === "win32" ? "track-content-desktop.exe" : "track-content-desktop";
  if (binary !== installBinary && (path.basename(binary) !== expectedName || !relative || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative))) {
    throw new Error("Le superviseur Sites accepte uniquement le binaire installé ou le binaire Desktop construit dans target/.");
  }
  await withResourceLease({ profile: "sites-media", memoryMiB: 512, cpuThreads: 1, locks: ["sites-media-session"] }, async () => {
    const child = spawn(binary, ["--sites-worker", args["--job-id"]], {
      cwd: ROOT,
      env: resourceLeaseEnvironment(),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    if (!child.pid) throw new Error("Windows n’a pas démarré le worker Sites.");
    child.stdout.pipe(process.stdout);
    child.stderr.pipe(process.stderr);
    const closed = new Promise((resolve, reject) => {
      child.once("error", reject);
      child.once("close", (code) => resolve(code ?? 1));
    });
    let unregister;
    try {
      unregister = await registerResourceProcess(child.pid);
    } catch (error) {
      child.kill();
      await closed.catch(() => undefined);
      throw error;
    }
    const exitCode = await closed.finally(unregister);
    if (exitCode !== 0) throw new Error(`Le worker Sites s’est terminé avec le code ${exitCode}.`);
  }, { onWaiting: () => process.stderr.write("Tâche Sites en attente du scheduler partagé…\n") });
}

run().catch((error) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
  process.exitCode = 2;
});
