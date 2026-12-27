import process from "node:process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { verifyResourceLease } from "../../../tools/resource-scheduler.mjs";
import { resolvePackageBuildResources } from "./build-desktop-package.mjs";

const values = new Map();
for (let index = 2; index < process.argv.length; index += 1) {
  if (process.argv[index] !== "--cpu-threads" || values.has("cpuThreads") || !process.argv[index + 1]) {
    throw new Error("Usage interne : verify-package-build-lease.mjs --cpu-threads <entier>");
  }
  values.set("cpuThreads", process.argv[index + 1]);
  index += 1;
}

export async function verifyPackageBuildLease(cpuThreads) {
  if (!Number.isInteger(cpuThreads) || cpuThreads < 1) {
    throw new Error("Le budget CPU demandé au build Desktop est invalide.");
  }
  return verifyResourceLease({ ...resolvePackageBuildResources(), cpuThreads });
}

async function main() {
  const cpuThreads = Number(values.get("cpuThreads"));
  await verifyPackageBuildLease(cpuThreads);
  process.stdout.write(`Bail partagé vérifié pour l’assemblage Desktop : 4096 Mio, ${cpuThreads} thread(s), heavy-render et cible Cargo.\n`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
