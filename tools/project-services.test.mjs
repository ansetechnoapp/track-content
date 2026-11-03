import assert from "node:assert/strict";
import test from "node:test";

import { ensureProjectServices, projectServicesAutoStartAllowed } from "./project-services.mjs";

test("project service startup remains enabled by default", () => {
  assert.equal(projectServicesAutoStartAllowed({}), true);
  assert.equal(projectServicesAutoStartAllowed({ TRACK_CONTENT_PROJECT_SERVICES_NO_START: "0" }), true);
});

test("isolated registry checks can fail closed without starting local services", () => {
  assert.equal(projectServicesAutoStartAllowed({ TRACK_CONTENT_PROJECT_SERVICES_NO_START: "1" }), false);
});

test("a required pre-existing service stack fails closed before creating a start lock", async () => {
  const previousFetch = globalThis.fetch;
  const previousFlag = process.env.TRACK_CONTENT_PROJECT_SERVICES_NO_START;
  globalThis.fetch = async () => { throw new Error("fixture service unavailable"); };
  process.env.TRACK_CONTENT_PROJECT_SERVICES_NO_START = "1";
  try {
    await assert.rejects(ensureProjectServices(), /démarrage automatique est interdit/u);
  } finally {
    globalThis.fetch = previousFetch;
    if (previousFlag === undefined) delete process.env.TRACK_CONTENT_PROJECT_SERVICES_NO_START;
    else process.env.TRACK_CONTENT_PROJECT_SERVICES_NO_START = previousFlag;
  }
});
