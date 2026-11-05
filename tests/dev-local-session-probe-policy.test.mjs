import assert from "node:assert/strict";
import test from "node:test";
import {
  DESKTOP_SESSION_PROBE_TIMEOUT_MS,
  desktopSessionProbeTimeoutMs,
} from "../tools/desktop-session-probe-policy.mjs";

test("the session probe allows the observed slow response while staying bounded", () => {
  assert.equal(DESKTOP_SESSION_PROBE_TIMEOUT_MS, 10_000);
  assert.equal(desktopSessionProbeTimeoutMs(), 10_000);
  assert.equal(desktopSessionProbeTimeoutMs(5_800), 5_800);
  assert.equal(desktopSessionProbeTimeoutMs(30_000), 10_000);
  assert.equal(desktopSessionProbeTimeoutMs(0), 1);
});
