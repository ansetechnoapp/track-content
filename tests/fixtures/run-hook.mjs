import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

/** Lance un hook de `.agents/hooks/` avec une entrée brute ou un objet, et renvoie sa réponse JSON. */
export async function runHook(name, payload) {
  const child = spawn(process.execPath, [path.join(repoRoot, ".agents", "hooks", name)], {
    cwd: repoRoot,
    windowsHide: true,
    stdio: ["pipe", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
  child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
  const closed = once(child, "close");
  child.stdin.end(typeof payload === "string" ? payload : JSON.stringify(payload));
  const [code] = await closed;
  assert.equal(code, 0, `hook exited ${code}: ${stderr}`);
  return JSON.parse(stdout);
}

/** Exécute `check` sur chaque élément, huit à la fois : un hook coûte un démarrage de Node. */
export async function checkEach(items, check, limit = 8) {
  const queue = [...items];
  await Promise.all(Array.from({ length: limit }, async () => {
    while (queue.length > 0) await check(queue.shift());
  }));
}
