import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";

const now = "2026-09-20T12:00:00.000Z";
function treatment(name) {
  return { id: `traitement-${name}`, treatment: name, note: "", addedAt: now };
}

test("réinitialisation locale : refus d'agir hors d'une base Miniflare identifiée", () => {
  const scriptPath = path.join(process.cwd(), "tools", "reset-local-db.mjs");
  const tempDir = mkdtempSync(path.join(os.tmpdir(), "tc-reset-guard-"));
  try {
    const result = spawnSync(process.execPath, [scriptPath], { cwd: tempDir, encoding: "utf8", timeout: 20000 });
    assert.notEqual(result.status, 0, "le script doit échouer sans base Miniflare locale identifiable");
    const output = `${result.stderr || ""}${result.stdout || ""}`;
    assert.match(output, /D1 Miniflare|introuvable|Refus|aucune base/i);
  } finally {
    rmSync(tempDir, { recursive: true, force: true });
  }
});
