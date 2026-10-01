import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import process from "node:process";
import { runLocalCommand } from "../tools/local-process.mjs";
import { isAllowedOrigin, localCorsHeaders } from "../tools/local-security.mjs";

test("local command runner aborts a process that exceeds its timeout", async () => {
  await assert.rejects(
    runLocalCommand(process.execPath, ["-e", "setTimeout(() => {}, 10000)"], { timeoutMs: 50 }),
    (error) => error?.code === "ETIMEDOUT",
  );
});

test("local runner lets an allowlisted job clean up through its cancellation marker", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-local-cancel-"));
  const marker = path.join(root, "cancel.child");
  const controller = new AbortController();
  const childCode = "const fs = require('node:fs/promises'); const timer = setInterval(async () => { try { await fs.readFile(process.env.TRACK_AGENT_CANCEL_FILE); clearInterval(timer); await fs.unlink(process.env.TRACK_AGENT_CANCEL_FILE).catch(() => {}); process.exit(0); } catch {} }, 10);";
  const abortTimer = setTimeout(() => controller.abort(), 80);
  try {
    await assert.rejects(runLocalCommand(process.execPath, ["-e", childCode], {
      signal: controller.signal,
      timeoutMs: 5000,
      gracefulCancel: true,
      additionalEnv: { TRACK_AGENT_CANCEL_FILE: marker },
    }), (error) => error?.code === "ABORT_ERR");
  } finally {
    clearTimeout(abortTimer);
    await rm(root, { recursive: true, force: true });
  }
});

test("local CORS accepts only the configured application origins", () => {
  const previous = process.env.TRACK_ALLOWED_ORIGINS;
  delete process.env.TRACK_ALLOWED_ORIGINS;
  try {
    assert.equal(isAllowedOrigin({ origin: "http://localhost:3100" }), true);
    assert.equal(isAllowedOrigin({ origin: "http://127.0.0.1:3100" }), true);
    assert.equal(isAllowedOrigin({ origin: "https://malicious.example" }), false);
    assert.deepEqual(localCorsHeaders({ origin: "https://malicious.example" }, "GET"), {
      "Access-Control-Allow-Methods": "GET",
      "Access-Control-Allow-Headers": "Content-Type",
    });
  } finally {
    if (previous === undefined) delete process.env.TRACK_ALLOWED_ORIGINS;
    else process.env.TRACK_ALLOWED_ORIGINS = previous;
  }
});
