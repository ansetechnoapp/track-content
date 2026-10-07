import test from "node:test";
import assert from "node:assert/strict";
import { allowedOrigin, isAllowedOrigin, localCorsHeaders } from "../tools/local-security.mjs";

test("L9f-d: no-Origin loopback callers remain compatible without receiving CORS access", () => {
  assert.equal(allowedOrigin({}), null);
  assert.equal(isAllowedOrigin({}), true);
  assert.equal(localCorsHeaders({}, "GET, POST")["Access-Control-Allow-Origin"], undefined);
});

test("L9f-d: browser origins must exactly match the configured allowlist", () => {
  const allowed = { origin: "http://localhost:3100" };
  const foreign = { origin: "http://localhost.evil:3100" };

  assert.equal(allowedOrigin(allowed), "http://localhost:3100");
  assert.equal(isAllowedOrigin(allowed), true);
  assert.equal(isAllowedOrigin(foreign), false);
  assert.equal(allowedOrigin({ origin: "null" }), undefined);
});
