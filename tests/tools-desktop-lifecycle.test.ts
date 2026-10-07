import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import type { ContentProductionProject } from "../app/domain/content-production.ts";
import type { ThoughtTree } from "../app/domain/thought-tree.ts";
import type { LocalPersistenceRecord } from "../app/store/local-persistence-slice.ts";
import {
  createToolsDesktopLifecycleHandler,
  subscribeToolsDesktopLifecycle,
  TOOLS_DESKTOP_LIFECYCLE_EVENT,
} from "../app/features/studio/tools-desktop-lifecycle.ts";

test("Desktop keeps the authenticated Tools read error visible while workspace identity is unavailable", async () => {
  const source = await readFile(new URL("../app/features/studio/use-tools-desktop-lifecycle.ts", import.meta.url), "utf8");
  assert.match(source, /const ownsToolsState = Boolean\(ownerKey\) && latestState\.tools\.ownerKey === ownerKey/);
  assert.match(source, /const ownsWorkspace = Boolean\(ownerKey\) && latestState\.workspace\.owner === ownerKey/);
  assert.match(source, /const storageKey = ownsToolsState \? toolsStorageKey\(ownerKey\) : null/);
  assert.match(source, /toolsHydrated: ownsToolsState && ownsWorkspace && selectToolsHydrated\(latestState\)/);
  assert.match(source, /toolsPersistence: storageKey \? selectLocalPersistenceRecord\(latestState, storageKey\) : null/);
});

function makeLifecycleEvent(detail: unknown): Event {
  const event = new Event(TOOLS_DESKTOP_LIFECYCLE_EVENT);
  Object.defineProperty(event, "detail", { value: detail });
  return event;
}

function confirmedToolsPersistence(): LocalPersistenceRecord {
  return {
    attemptId: 1,
    operation: "read",
    status: "succeeded",
    error: null,
  };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((complete) => { resolve = complete; });
  return { promise, resolve };
}

function manualTimers() {
  const scheduled: Array<{ id: number; callback: () => void; delayMs: number; cancelled: boolean }> = [];
  let nextId = 1;
  return {
    scheduled,
    scheduleTimeout(callback: () => void, delayMs: number) {
      const item = { id: nextId++, callback, delayMs, cancelled: false };
      scheduled.push(item);
      return item.id;
    },
    clearScheduledTimeout(handle: unknown) {
      const timer = scheduled.find((item) => item.id === handle);
      if (timer) timer.cancelled = true;
    },
    fire(delayMs: number) {
      for (const timer of scheduled.filter((item) => item.delayMs === delayMs && !item.cancelled)) {
        timer.cancelled = true;
        timer.callback();
      }
    },
  };
}

function baseOptions(overrides: Partial<Parameters<typeof createToolsDesktopLifecycleHandler>[0]> = {}) {
  const timers = manualTimers();
  const messages: Array<Record<string, unknown>> = [];
  const notices: string[] = [];
  const busy: boolean[] = [];
  const options: Parameters<typeof createToolsDesktopLifecycleHandler>[0] = {
    projects: [],
    trees: [],
    toolRuns: [],
    toolsHydrated: true,
    toolsPersistence: confirmedToolsPersistence(),
    flushProjectDocument: async () => undefined,
    flushIdeaDrafts: async () => ({ pending: 0, conflicts: {}, phase: "synced" }),
    readWorkspaceSnapshot: async () => ({ pending: 0, conflicts: {}, phase: "synced" }),
    getBridge: () => ({ postMessage: (raw) => messages.push(JSON.parse(raw) as Record<string, unknown>) }),
    getLatestToolsBlock: () => null,
    setBusy: (value) => busy.push(value),
    setNotice: (value) => notices.push(value),
    savedReleaseTimeout: { current: undefined },
    scheduleTimeout: timers.scheduleTimeout,
    clearScheduledTimeout: timers.clearScheduledTimeout,
    ...overrides,
  };
  return { options, timers, messages, notices, busy };
}

const request = {
  schema_version: 1,
  session_id: "123e4567-e89b-42d3-a456-426614174000",
  request_id: "123e4567-e89b-42d3-b456-426614174001",
  operation: "reload",
};

test("Desktop lifecycle ignores malformed requests and requests without the native bridge", async () => {
  for (const invalidRequest of [
    { ...request, schema_version: 2 },
    { ...request, session_id: "" },
    { ...request, session_id: "session-1" },
    { ...request, request_id: "request-1" },
    { ...request, operation: "open" },
  ]) {
    const malformed = baseOptions();
    await createToolsDesktopLifecycleHandler(malformed.options)(makeLifecycleEvent(invalidRequest));
    assert.deepEqual(malformed.messages, []);
    assert.deepEqual(malformed.busy, []);
  }

  const noBridge = baseOptions({ getBridge: () => undefined });
  await createToolsDesktopLifecycleHandler(noBridge.options)(makeLifecycleEvent(request));
  assert.deepEqual(noBridge.messages, []);
  assert.deepEqual(noBridge.busy, []);
});

test("Desktop lifecycle accepts canonical RFC UUIDs across supported versions", async () => {
  const compatibleRequest = {
    ...request,
    session_id: "123e4567-e89b-12d3-a456-426614174000",
    request_id: "123e4567-e89b-12d3-a456-426614174001",
  };
  const setup = baseOptions();
  await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(compatibleRequest));

  assert.equal(setup.messages[0]?.status, "saved");
});

test("Desktop lifecycle fails closed before flushing when tools state is not hydrated", async () => {
  let flushCount = 0;
  const setup = baseOptions({
    toolsHydrated: false,
    toolsPersistence: undefined,
    flushProjectDocument: async () => { flushCount += 1; },
    flushIdeaDrafts: async () => { flushCount += 1; return { pending: 0, conflicts: {}, phase: "synced" }; },
    readWorkspaceSnapshot: async () => { flushCount += 1; return { pending: 0, conflicts: {}, phase: "synced" }; },
  });

  await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));

  assert.equal(flushCount, 0);
  assert.deepEqual(setup.messages, [{
    schema_version: 1,
    session_id: "123e4567-e89b-42d3-a456-426614174000",
    request_id: "123e4567-e89b-42d3-b456-426614174001",
    operation: "reload",
    status: "failed",
    pending_count: 1,
  }]);
  assert.match(setup.notices[0] || "", /état outils n’est pas encore fiable/i);
});

test("Desktop refuses to flush stale workspace rows when the authenticated owner differs", async () => {
  let flushCount = 0;
  const setup = baseOptions({
    projects: [{ projectId: "project-from-previous-owner" }] as unknown as ContentProductionProject[],
    toolsHydrated: true,
    getLatestToolsBlock: () => ({
      pendingCount: 1,
      notice: "L’identité du workspace ne correspond pas à la session /tools.",
    }),
    flushProjectDocument: async () => { flushCount += 1; },
    flushIdeaDrafts: async () => { flushCount += 1; return { pending: 0, conflicts: {}, phase: "synced" }; },
    readWorkspaceSnapshot: async () => { flushCount += 1; return { pending: 0, conflicts: {}, phase: "synced" }; },
  });

  await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));

  assert.equal(flushCount, 0);
  assert.equal(setup.messages[0]?.status, "failed");
  assert.equal(setup.messages[0]?.pending_count, 1);
  assert.match(setup.notices[0] || "", /ne correspond pas à la session \/tools/i);
});

test("Desktop lifecycle flushes projects and ideas before confirming a synced state", async () => {
  const ideaState = { pending: 0, conflicts: {}, cacheError: false, cacheRepairing: false, phase: "synced" };
  const workspaceState = { pending: 0, conflicts: {}, cacheError: false, cacheRepairing: false, phase: "synced" };
  const flushOrder: string[] = [];
  const setup = baseOptions({
    projects: [{ projectId: "project-1" }] as unknown as ContentProductionProject[],
    trees: [{ ideaId: "idea-1" }] as unknown as ThoughtTree[],
    flushProjectDocument: async (kind, id) => { flushOrder.push(`${kind}:${id}`); },
    flushIdeaDrafts: async () => { flushOrder.push("idea-drafts"); return ideaState; },
    readWorkspaceSnapshot: async () => { flushOrder.push("workspace-snapshot"); return workspaceState; },
  });

  await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));

  assert.deepEqual(flushOrder, ["project:project-1", "idea:idea-1", "idea-drafts", "workspace-snapshot"]);
  assert.equal(setup.messages.length, 1);
  assert.equal(setup.messages[0]?.status, "saved");
  assert.equal(setup.messages[0]?.pending_count, 0);
  assert.deepEqual(setup.busy, [true]);
  assert.ok(setup.notices.includes("Les documents sont synchronisés dans D1."));
  assert.equal(setup.timers.scheduled.find((timer) => timer.delayMs === 22_000)?.cancelled, true);

  setup.timers.fire(8_000);
  assert.deepEqual(setup.busy, [true, false]);
  assert.ok(!setup.notices.some((notice) => /changement d’interface n’a pas été confirmé/i.test(notice)));
});

test("Desktop lifecycle cancels an old release timer before a new request begins", async () => {
  const secondProjectFlush = deferred<undefined>();
  let flushCount = 0;
  const setup = baseOptions({
    projects: [{ projectId: "project-1" }] as unknown as ContentProductionProject[],
    flushProjectDocument: async () => {
      flushCount += 1;
      if (flushCount === 2) await secondProjectFlush.promise;
    },
  });
  const handler = createToolsDesktopLifecycleHandler(setup.options);
  await handler(makeLifecycleEvent(request));

  const oldReleaseTimer = setup.timers.scheduled.find((timer) => timer.delayMs === 8_000);
  assert.ok(oldReleaseTimer);
  const secondRequest = {
    ...request,
    request_id: "123e4567-e89b-42d3-b456-426614174002",
  };
  const secondHandler = createToolsDesktopLifecycleHandler(setup.options);
  const secondPending = secondHandler(makeLifecycleEvent(secondRequest));
  assert.equal(oldReleaseTimer.cancelled, true);
  assert.deepEqual(setup.busy, [true, false, true]);

  setup.timers.fire(8_000);
  assert.deepEqual(setup.busy, [true, false, true]);
  secondProjectFlush.resolve(undefined);
  await secondPending;

  assert.equal(setup.messages.length, 2);
  assert.equal(setup.messages[1]?.request_id, secondRequest.request_id);
  assert.equal(setup.messages[1]?.status, "saved");
});

test("Desktop lifecycle reports cached while D1 still has pending records", async () => {
  const ideaState = { pending: 1, conflicts: {}, cacheError: false, cacheRepairing: false, phase: "synced" };
  const workspaceState = { pending: 0, conflicts: {}, cacheError: false, cacheRepairing: false, phase: "synced" };
  const flushOrder: string[] = [];
  const setup = baseOptions({
    flushIdeaDrafts: async () => { flushOrder.push("idea-drafts"); return ideaState; },
    readWorkspaceSnapshot: async () => { flushOrder.push("workspace-snapshot"); return workspaceState; },
  });

  await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));

  assert.equal(setup.messages[0]?.status, "cached");
  assert.equal(setup.messages[0]?.pending_count, 1);
  assert.deepEqual(flushOrder, ["idea-drafts", "workspace-snapshot"]);
  assert.deepEqual(setup.busy, [true, false]);
  assert.match(setup.notices.at(-1) || "", /1 élément\(s\) restent en attente/i);
});

test("Desktop lifecycle reports project, idea-draft, and snapshot flush failures", async () => {
  const failures = [
    {
      options: {
        projects: [{ projectId: "project-1" }] as unknown as ContentProductionProject[],
        flushProjectDocument: async () => { throw new Error("project write rejected"); },
      },
      expected: /project write rejected/,
    },
    {
      options: { flushIdeaDrafts: async () => { throw new Error("draft write rejected"); } },
      expected: /draft write rejected/,
    },
    {
      options: { readWorkspaceSnapshot: async () => { throw new Error("snapshot read rejected"); } },
      expected: /snapshot read rejected/,
    },
  ];

  for (const failure of failures) {
    const setup = baseOptions(failure.options);
    await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));
    assert.equal(setup.messages[0]?.status, "failed");
    assert.match(setup.notices.at(-1) || "", failure.expected);
    assert.deepEqual(setup.busy, [true, false]);
  }
});

test("Desktop lifecycle fails closed when local recovery state has an error or is repairing", async () => {
  const localRecoveryStates = [
    { pending: 0, conflicts: {}, cacheError: true, phase: "synced" },
    { pending: 0, conflicts: {}, cacheRepairing: true, phase: "synced" },
  ];

  for (const localRecoveryState of localRecoveryStates) {
    const setup = baseOptions({
      flushIdeaDrafts: async () => localRecoveryState,
      readWorkspaceSnapshot: async () => ({ pending: 0, conflicts: {}, phase: "synced" }),
    });
    await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));
    assert.equal(setup.messages[0]?.status, "failed");
    assert.equal(setup.messages[0]?.pending_count, 1);
    assert.match(setup.notices.at(-1) || "", /copie locale de récupération/i);
  }
});

test("Desktop lifecycle surfaces a native bridge postMessage failure", async () => {
  const setup = baseOptions({
    getBridge: () => ({ postMessage: () => { throw new Error("native bridge unavailable"); } }),
  });
  await createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));

  assert.deepEqual(setup.messages, []);
  assert.deepEqual(setup.busy, [true, false]);
  assert.match(setup.notices.at(-1) || "", /native bridge unavailable/);
  assert.ok(!setup.timers.scheduled.some((timer) => timer.delayMs === 8_000));
});

test("Desktop lifecycle times out once and ignores a late successful flush", async () => {
  const firstFlush = deferred<undefined>();
  const ideaState = { pending: 0, conflicts: {}, cacheError: false, cacheRepairing: false, phase: "synced" };
  const workspaceState = { pending: 0, conflicts: {}, cacheError: false, cacheRepairing: false, phase: "synced" };
  let flushProjectCalls = 0;
  const setup = baseOptions({
    projects: [{ projectId: "project-1" }] as unknown as ContentProductionProject[],
    timeoutMs: 25,
    flushProjectDocument: async () => { flushProjectCalls += 1; await firstFlush.promise; },
    flushIdeaDrafts: async () => ideaState,
    readWorkspaceSnapshot: async () => workspaceState,
  });

  const pending = createToolsDesktopLifecycleHandler(setup.options)(makeLifecycleEvent(request));
  setup.timers.fire(25);
  assert.equal(setup.messages.length, 1);
  assert.equal(setup.messages[0]?.status, "failed");
  assert.match(setup.notices.at(-1) || "", /dépasse le délai prévu/i);
  firstFlush.resolve(undefined);
  await pending;

  assert.equal(flushProjectCalls, 1);
  assert.equal(setup.messages.length, 1);
  assert.equal(setup.messages[0]?.status, "failed");
});

test("Desktop lifecycle subscription removes its event listener on cleanup", () => {
  const target = new EventTarget();
  let calls = 0;
  const listener: EventListener = () => { calls += 1; };
  const unsubscribe = subscribeToolsDesktopLifecycle(target, listener);
  target.dispatchEvent(makeLifecycleEvent(request));
  assert.equal(calls, 1);

  unsubscribe();
  target.dispatchEvent(makeLifecycleEvent(request));
  assert.equal(calls, 1);
});
