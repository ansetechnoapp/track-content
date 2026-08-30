import assert from "node:assert/strict";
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
