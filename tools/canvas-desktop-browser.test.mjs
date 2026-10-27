import test from "node:test";
import assert from "node:assert/strict";
import { compactCdpDiagnosticEvent } from "./canvas-desktop-browser.mjs";

test("CDP diagnostics keep only bounded metadata and redact render tokens", () => {
  const event = compactCdpDiagnosticEvent({
    method: "Network.requestWillBeSent",
    params: {
      requestId: "request-1",
      request: {
        url: "http://127.0.0.1:32100/render-upload/0123456789abcdef0123456789abcdef0123456789abcdef/start?token=secret",
        postData: "x".repeat(2_000_000),
      },
    },
  });

  assert.deepEqual(event, {
    method: "Network.requestWillBeSent",
    params: {
      requestId: "request-1",
      request: { url: "http://127.0.0.1:32100/render-upload/[redacted]/start" },
    },
  });
  assert.equal(JSON.stringify(event).includes("secret"), false);
  assert.equal(compactCdpDiagnosticEvent({ method: "Network.dataReceived", params: { dataLength: 2_000_000 } }), null);
});

test("CDP log diagnostics truncate text and remove query credentials", () => {
  const event = compactCdpDiagnosticEvent({
    method: "Log.entryAdded",
    params: { entry: {
      url: "http://127.0.0.1:32100/render?token=secret",
      text: `failure token=secret ${"x".repeat(500)}`,
      level: "error",
      source: { type: "javascript" },
    } },
  });

  assert.equal(event.params.entry.url, "http://127.0.0.1:32100/render");
  assert.equal(event.params.entry.text.length, 300);
  assert.equal(event.params.entry.text.includes("secret"), false);
});
