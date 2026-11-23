import assert from "node:assert/strict";
import test from "node:test";
import { startDevelopmentRuntime } from "../tools/dev-local-startup.mjs";

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}

function fixture(overrides = {}) {
  const events = [];
  const options = {
    startApp: () => events.push("app"),
    inspectServices: async () => { events.push("inspect"); return { attached: true }; },
    startServices: async () => { events.push("services"); },
    isStopping: () => false,
    ...overrides,
  };
  return { events, options };
}

test("terminal startup waits for discovery and service readiness before the app", async () => {
  const probe = deferred();
  const ready = deferred();
  const { events, options } = fixture({
    inspectServices: () => probe.promise,
    startServices: () => { events.push("services"); return ready.promise; },
  });
  const startup = startDevelopmentRuntime(options);
  assert.deepEqual(events, []);
  probe.resolve({ attached: true });
  await Promise.resolve();
  assert.deepEqual(events, ["services"]);
  ready.resolve();
  await startup;
  assert.deepEqual(events, ["services", "app"]);
});

test("shutdown during discovery prevents optional services from starting", async () => {
  const probe = deferred();
  let stopping = false;
  const { events, options } = fixture({ inspectServices: () => probe.promise, isStopping: () => stopping });
  const startup = startDevelopmentRuntime(options);
  stopping = true;
  probe.resolve({ attached: false });
  await startup;
  assert.deepEqual(events, []);
});

test("terminal shutdown during readiness prevents a late app launch", async () => {
  const ready = deferred();
  let stopping = false;
  const { events, options } = fixture({
    startServices: () => { events.push("services"); return ready.promise; },
    isStopping: () => stopping,
  });
  const startup = startDevelopmentRuntime(options);
  await Promise.resolve();
  stopping = true;
  ready.resolve();
  await startup;
  assert.deepEqual(events, ["inspect", "services"]);
});

test("terminal discovery failure remains fatal and does not launch the app", async () => {
  const { events, options } = fixture({
    inspectServices: async () => { throw new Error("health unavailable"); },
  });
  await assert.rejects(startDevelopmentRuntime(options), /health unavailable/);
  assert.deepEqual(events, []);
});

test("an aborted discovery during shutdown is quiet and creates no children", async () => {
  const probe = deferred();
  let stopping = false;
  const { events, options } = fixture({ inspectServices: () => probe.promise, isStopping: () => stopping });
  const startup = startDevelopmentRuntime(options);
  stopping = true;
  probe.reject(new Error("aborted"));
  await startup;
  assert.deepEqual(events, []);
});

test("no startup work begins if shutdown has already started", async () => {
  const { events, options } = fixture({ isStopping: () => true });
  await startDevelopmentRuntime(options);
  assert.deepEqual(events, []);
});
