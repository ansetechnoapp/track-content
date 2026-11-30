import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, stat, utimes, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { cleanSpeechProjects } from "../tools/speech-projects-clean.mjs";

test("cleanSpeechProjects targets expired projects in dry-run and preserves active and fresh ones", async () => {
  const tempRoot = await mkdtemp(path.join(os.tmpdir(), "speech-clean-test-"));
  try {
    const expiredDir = path.join(tempRoot, "expired-project");
    const activeDir = path.join(tempRoot, "active-project");
    const freshDir = path.join(tempRoot, "fresh-project");
    await Promise.all([
      mkdir(expiredDir, { recursive: true }),
      mkdir(activeDir, { recursive: true }),
      mkdir(freshDir, { recursive: true }),
    ]);

    const nowMs = Date.now();
    const twentyDaysAgo = new Date(nowMs - 20 * 86_400_000);
    await writeFile(path.join(expiredDir, "source.mp4"), Buffer.alloc(1024));
    await writeFile(path.join(activeDir, "source.mp4"), Buffer.alloc(2048));
    await writeFile(path.join(freshDir, "source.mp4"), Buffer.alloc(512));
    await writeFile(path.join(tempRoot, "active-project.json"), JSON.stringify({ projectId: "active-project" }));

    await utimes(path.join(expiredDir, "source.mp4"), twentyDaysAgo, twentyDaysAgo);
    await utimes(expiredDir, twentyDaysAgo, twentyDaysAgo);
    await utimes(path.join(activeDir, "source.mp4"), twentyDaysAgo, twentyDaysAgo);
    await utimes(activeDir, twentyDaysAgo, twentyDaysAgo);

    const dryRun = await cleanSpeechProjects({ root: tempRoot, ttlDays: 14, dryRun: true, nowMs });
    assert.deepEqual(dryRun.deleted.map((entry) => entry.projectId), ["expired-project"]);
    assert.equal(dryRun.reclaimableBytes, 1024);
    assert.ok(await stat(expiredDir));

    const realRun = await cleanSpeechProjects({ root: tempRoot, ttlDays: 14, dryRun: false, nowMs });
    assert.deepEqual(realRun.deleted.map((entry) => entry.projectId), ["expired-project"]);
    await assert.rejects(() => stat(expiredDir));
    assert.ok(await stat(activeDir));
    assert.ok(await stat(freshDir));
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});
