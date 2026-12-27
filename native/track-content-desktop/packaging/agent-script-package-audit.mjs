import { createHash } from "node:crypto";
import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { AGENT_SCRIPTS } from "../../../tools/agent-script-registry.mjs";

const ENTRYPOINT_PATTERN = /(?:^|[\s"'`])((?:tools|native\/track-content-desktop|backend\/desktop)\/[A-Za-z0-9_./-]+\.(?:mjs|js|cjs|py|ps1|cmd|bat|exe))/g;

export function registeredAgentEntrypointPaths(scripts = AGENT_SCRIPTS) {
  const files = new Set();
  for (const script of scripts) {
    const fields = [script.entrypoint, script.command?.executable, ...(script.command?.args ?? [])]
      .filter((value) => typeof value === "string");
    for (const field of fields) {
      for (const [, candidate] of field.matchAll(ENTRYPOINT_PATTERN)) {
        const normalized = path.posix.normalize(candidate);
        if (!["tools/", "native/track-content-desktop/", "backend/desktop/"].some((prefix) => normalized.startsWith(prefix))) {
          throw new Error(`Chemin d’entrée agent hors périmètre : ${candidate}`);
        }
        files.add(normalized);
      }
    }
  }
  return [...files].sort();
}

function parseManifest(bytes) {
  const source = bytes.toString("utf8").replace(/^\uFEFF/, "");
  const manifest = JSON.parse(source);
  if (manifest.schemaVersion !== 1 || !Array.isArray(manifest.files)) {
    throw new Error("Manifeste du paquet absent ou de version inconnue.");
  }
  return manifest;
}

export async function verifyAgentScriptPackage(packageRoot) {
  const root = path.resolve(packageRoot);
  const manifest = parseManifest(await readFile(path.join(root, "desktop-package.json")));
  const hashes = new Map(manifest.files.map((item) => [String(item.path).replaceAll("\\", "/"), String(item.sha256).toLowerCase()]));
  const failures = [];
  const files = registeredAgentEntrypointPaths();
  for (const relative of files) {
    const absolute = path.resolve(root, ...relative.split("/"));
    if (!absolute.startsWith(`${root}${path.sep}`)) {
      failures.push({ path: relative, error: "path_escape" });
      continue;
    }
    if (!existsSync(absolute)) {
      failures.push({ path: relative, error: "missing_file" });
      continue;
    }
    const expected = hashes.get(relative);
    if (!expected) {
      failures.push({ path: relative, error: "missing_manifest_hash" });
      continue;
    }
    const actual = createHash("sha256").update(await readFile(absolute)).digest("hex");
    if (actual !== expected) failures.push({ path: relative, error: "hash_mismatch", expected, actual });
  }
  return { schemaVersion: 1, registeredScripts: AGENT_SCRIPTS.length, referencedFiles: files.length, verifiedFiles: files.length - failures.length, failures };
}

async function main(argv) {
  if (argv.length === 1 && argv[0] === "--paths") {
    process.stdout.write(`${JSON.stringify({ schemaVersion: 1, registeredScripts: AGENT_SCRIPTS.length, files: registeredAgentEntrypointPaths() })}\n`);
    return;
  }
  if (argv.length === 2 && argv[0] === "--verify") {
    const report = await verifyAgentScriptPackage(argv[1]);
    process.stdout.write(`${JSON.stringify(report)}\n`);
    if (report.failures.length > 0) process.exitCode = 1;
    return;
  }
  throw new Error("Usage: agent-script-package-audit.mjs --paths | --verify <package-root>");
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
