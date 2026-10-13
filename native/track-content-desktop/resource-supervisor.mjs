#!/usr/bin/env node

import { spawn } from "node:child_process";
import { realpath } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";
import {
  registerResourceProcess,
  resourceLeaseEnvironment,
  withResourceLease,
} from "../../tools/resource-scheduler.mjs";

const REPOSITORY_ROOT = fileURLToPath(new URL("../../", import.meta.url));
const RUN_ID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

function parseArguments(argv) {
  const options = { locks: [], args: [] };
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (flag === "--arg") {
      const value = argv[++index];
      if (value === undefined) throw new Error("Valeur manquante après --arg.");
      if (value.length > 32_768) throw new Error("Un argument de média dépasse 32 Kio.");
      options.args.push(value);
      continue;
    }
    const value = argv[++index];
    if (!value) throw new Error(`Valeur manquante après ${flag}.`);
    if (flag === "--binary") options.binary = value;
    else if (flag === "--process") options.process = value;
    else if (flag === "--run-id") options.runId = value;
    else if (flag === "--memory-mib") options.memoryMiB = Number(value);
    else if (flag === "--cpu-threads") options.cpuThreads = Number(value);
    else if (flag === "--max-output-bytes") options.maxOutputBytes = Number(value);
    else if (flag === "--lock") options.locks.push(value);
    else throw new Error(`Option refusée par le superviseur natif : ${flag}.`);
  }
  if (Boolean(options.binary) === Boolean(options.process)) throw new Error("Déclarez soit un worker natif, soit un processus média supervisé.");
  if (options.binary && !RUN_ID_PATTERN.test(options.runId || "")) throw new Error("Identifiant d’exécution invalide.");
  if (options.process && !["ffmpeg", "ffprobe"].includes(options.process)) throw new Error("Le superviseur média n’accepte que ffmpeg et ffprobe.");
  if (!Number.isInteger(options.memoryMiB) || options.memoryMiB < 1 || options.memoryMiB > 65_536) {
    throw new Error("Le budget RAM doit être compris entre 1 et 65 536 Mio.");
  }
  if (!Number.isInteger(options.cpuThreads) || options.cpuThreads < 1 || options.cpuThreads > 64) {
    throw new Error("Le budget CPU doit être compris entre 1 et 64 threads.");
  }
  if (options.process && (!Number.isSafeInteger(options.maxOutputBytes) || options.maxOutputBytes < 1 || options.maxOutputBytes > 536_870_912)) {
    throw new Error("La limite de sortie média doit être comprise entre 1 octet et 512 Mio.");
  }
  if (options.locks.some((lock) => lock.length > 120 || /[\r\n]/.test(lock))) {
    throw new Error("Nom de verrou natif invalide.");
  }
  options.locks = [...new Set(options.locks)].sort();
  return options;
}

async function run() {
  const options = parseArguments(process.argv.slice(2));
  if (options.process) return runProcessWithLease(options);
  options.binary = await realpath(options.binary);
  const installedBinary = path.resolve(REPOSITORY_ROOT, "native/track-content-desktop/track-content-desktop.exe");
  if (options.binary === installedBinary) {
    return runWithLease(options);
  }
  const targetRoot = await realpath(path.resolve(REPOSITORY_ROOT, "native/track-content-desktop/target"));
  const relativeBinary = path.relative(targetRoot, options.binary);
  const expectedName = process.platform === "win32" ? "track-content-desktop.exe" : "track-content-desktop";
  if (path.basename(options.binary) !== expectedName || !relativeBinary || relativeBinary.startsWith(`..${path.sep}`) || path.isAbsolute(relativeBinary)) {
    throw new Error("Le superviseur n’accepte que le binaire Track Content installé à côté de lui ou construit sous native/track-content-desktop/target.");
  }
  return runWithLease(options);
}

async function runProcessWithLease(options) {
  let result;
  await withResourceLease({
    profile: "native-editing-studio-media",
    memoryMiB: options.memoryMiB,
    cpuThreads: options.cpuThreads,
    locks: options.locks,
  }, async () => {
    const child = spawn(options.process, options.args, {
      cwd: REPOSITORY_ROOT,
      env: resourceLeaseEnvironment(),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    const stdout = [];
    const stderr = [];
    let outputBytes = 0;
    let outputLimitExceeded = false;
    const collect = (target) => (chunk) => {
      outputBytes += chunk.length;
      if (outputBytes > options.maxOutputBytes) {
        outputLimitExceeded = true;
        child.kill();
        return;
      }
      target.push(chunk);
    };
    child.stdout.on("data", collect(stdout));
    child.stderr.on("data", collect(stderr));
    const childExit = new Promise((resolve, reject) => {
      child.once("error", reject);
      child.once("close", (code) => resolve(code ?? 1));
    });
    if (!child.pid) {
      await childExit.catch(() => undefined);
      throw new Error(`Impossible de démarrer ${options.process}.`);
    }
    let unregister;
    try {
      unregister = await registerResourceProcess(child.pid);
    } catch (error) {
      child.kill();
      await childExit.catch(() => undefined);
      throw error;
    }
    const status = await childExit.finally(unregister);
    result = {
      status,
      stdout: Buffer.concat(stdout).toString("base64"),
      stderr: Buffer.concat(stderr).toString("base64"),
      output_limit_exceeded: outputLimitExceeded,
    };
  }, {
    onWaiting: () => process.stderr.write("En attente du budget RAM/CPU et du verrou média du scheduler partagé…\n"),
  });
  process.stdout.write(JSON.stringify(result));
}

async function runWithLease(options) {
  await withResourceLease({
    profile: "native-read-checks",
    memoryMiB: options.memoryMiB,
    cpuThreads: options.cpuThreads,
    locks: options.locks,
  }, async () => {
    const child = spawn(options.binary, ["--native-worker-checks", options.runId], {
      cwd: REPOSITORY_ROOT,
      env: resourceLeaseEnvironment(),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    if (!child.pid) throw new Error("Windows n’a pas démarré le worker natif.");
    child.stdout.pipe(process.stdout);
    child.stderr.pipe(process.stderr);
    const childExit = new Promise((resolve, reject) => {
      child.once("error", reject);
      child.once("close", (code) => resolve(code ?? 1));
    });
    let unregister;
    try {
      unregister = await registerResourceProcess(child.pid);
    } catch (error) {
      child.kill();
      await childExit.catch(() => undefined);
      throw error;
    }
    const exitCode = await childExit.finally(unregister);
    if (exitCode !== 0) throw new Error(`Le worker natif s’est terminé avec le code ${exitCode}.`);
  }, {
    onWaiting: () => process.stderr.write("En attente du budget RAM/CPU et des verrous du scheduler partagé…\n"),
  });
}

run().catch((error) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
  process.exitCode = 2;
});
