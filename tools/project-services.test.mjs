import assert from "node:assert/strict";
import test from "node:test";

import { ensureProjectServices } from "./project-services.mjs";

test("a missing required stack never starts a detached supervisor", async () => {
  const previousFetch = globalThis.fetch;
  globalThis.fetch = async () => { throw new Error("fixture service unavailable"); };
  try {
    await assert.rejects(ensureProjectServices(), /Terminal intégré/u);
  } finally {
    globalThis.fetch = previousFetch;
  }
});
