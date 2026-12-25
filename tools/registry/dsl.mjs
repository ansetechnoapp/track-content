import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../../", import.meta.url)));

export const input = (id, label, type = "text", options = {}) => ({ id, label, type, ...options });
export const arg = (id, options = {}) => ({ input: id, ...options });

export const VALID_SCRIPT_TYPES = Object.freeze(["task", "workflow", "template", "utility"]);

function hydrateExecutable(executable) {
  if (executable === "$node") return process.execPath;
  if (executable === "$python_kokoro") {
    return process.platform === "win32"
      ? path.join(PROJECT_ROOT, ".venv-kokoro", "Scripts", "python.exe")
      : path.join(PROJECT_ROOT, ".venv-kokoro", "bin", "python");
  }
  return executable;
}

export function loadRegistryJson(relativeFile) {
  const entries = JSON.parse(readFileSync(new URL(relativeFile, import.meta.url), "utf8"));
  return Object.freeze(entries.map((entry) => {
    if (entry?.command?.executable) {
      entry.command.executable = hydrateExecutable(entry.command.executable);
    }
    return entry;
  }));
}
