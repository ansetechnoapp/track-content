import assert from "node:assert/strict";
import test from "node:test";
import vm from "node:vm";
import { TOOLS_BACKGROUND_STARTUP_SCRIPT } from "../app/features/studio/tools-background-startup";

function fixture() {
  const frames = new Map<number, (time: number) => void>();
  const timers = new Map<number, () => void>();
  const events = new Map<string, () => void>();
  let sequence = 0;
  const window = {
    requestAnimationFrame(callback: (time: number) => void) {
      const id = ++sequence;
      frames.set(id, callback);
      return id;
    },
    cancelAnimationFrame(id: number) { frames.delete(id); },
    addEventListener(name: string, callback: () => void) { events.set(name, callback); },
  };
  const document = { hidden: true, addEventListener: window.addEventListener };
  vm.runInNewContext(TOOLS_BACKGROUND_STARTUP_SCRIPT, {
    window, document, location: { origin: "http://127.0.0.1:3100", pathname: "/tools" },
    performance: { now: () => 123 },
    setTimeout(callback: () => void) {
      const id = ++sequence;
      timers.set(id, callback);
      return id;
    },
    clearTimeout(id: number) { timers.delete(id); },
  });
  return { window, frames, timers, events };
}

test("hidden startup progresses once without a browser animation frame", () => {
  const f = fixture();
  const received: number[] = [];
  f.window.requestAnimationFrame(time => received.push(time));
  const originalFrame = [...f.frames.values()][0];
  [...f.timers.values()][0]();
  originalFrame(456);
  assert.deepEqual(received, [123]);
  assert.equal(f.frames.size, 0);
  assert.equal(f.timers.size, 0);
});

test("cancelled startup work never executes and settled pages use native frames", () => {
  const f = fixture();
  const id = f.window.requestAnimationFrame(() => assert.fail("cancelled callback"));
  const timer = [...f.timers.values()][0];
  f.window.cancelAnimationFrame(id);
  timer();
  assert.equal(f.frames.size, 0);
  assert.equal(f.timers.size, 0);
  f.events.get("track-content:desktop-project-context-settled")!();
  const nativeId = f.window.requestAnimationFrame(() => {});
  assert.ok(nativeId > 0);
  assert.equal(f.timers.size, 0);
});
