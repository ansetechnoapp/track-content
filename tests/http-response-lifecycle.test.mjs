import assert from "node:assert/strict";
import test from "node:test";
import { isClientResponseClosed } from "../tools/http-response-lifecycle.mjs";

test("an aborted request or closed response is treated as a client disconnect", () => {
  assert.equal(isClientResponseClosed({ aborted: true }, { writable: true }), true);
  assert.equal(isClientResponseClosed({ aborted: false }, { destroyed: true }), true);
  assert.equal(isClientResponseClosed({ aborted: false }, { writableEnded: true }), true);
  assert.equal(isClientResponseClosed({ aborted: false }, { writable: false }), true);
});

test("an open response remains eligible for a server error response", () => {
  assert.equal(isClientResponseClosed({ aborted: false }, {
    destroyed: false,
    writableEnded: false,
    writable: true,
  }), false);
});
