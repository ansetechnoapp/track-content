import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { initializeWorktreeRuntime } from "../tools/worktree-runtime.mjs";

const repositoryRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

function activeWorktreeRoots() {
  const output = execFileSync("git", ["-C", repositoryRoot, "worktree", "list", "--porcelain"], {
    encoding: "utf8",
    windowsHide: true,
  });
  const entries = [];
  let current = null;
  for (const line of output.split(/\r?\n/u)) {
    if (line.startsWith("worktree ")) {
      if (current) entries.push(current);
      current = { root: line.slice("worktree ".length), prunable: false };
    } else if (line.startsWith("prunable ") && current) {
      current.prunable = true;
    }
  }
  if (current) entries.push(current);
  return entries.filter((entry) => !entry.prunable && existsSync(entry.root)).map((entry) => entry.root);
}

test("all active worktrees use the primary project registry and isolated Desktop profiles", () => {
  const roots = activeWorktreeRoots();
  assert.ok(roots.length > 0, "Git must report at least the primary worktree");
  const primaryRoot = path.resolve(roots[0]);
  const projectRoots = new Set();
  const desktopRoots = new Set();

  for (const root of roots) {
    const env = { ...process.env };
    const runtime = initializeWorktreeRuntime({ cwd: root, env });
    assert.equal(path.resolve(runtime.projectRoot), path.join(primaryRoot, "project"));
    assert.equal(path.resolve(env.TRACK_CONTENT_PROJECT_ROOT), path.join(primaryRoot, "project"));
    assert.equal(path.resolve(runtime.mediaRoot), path.join(primaryRoot, "medias"));
    assert.equal(path.resolve(env.TRACK_CONTENT_MEDIA_ROOT), path.join(primaryRoot, "medias"));
    assert.equal(path.resolve(env.TRACK_CONTENT_DESKTOP_DATA_DIR), path.resolve(runtime.desktopDataDir));
    projectRoots.add(path.resolve(runtime.projectRoot).toLowerCase());
    desktopRoots.add(path.resolve(runtime.desktopDataDir).toLowerCase());
  }

  assert.equal(projectRoots.size, 1, "all worktrees must read one project identity source");
  assert.equal(desktopRoots.size, roots.length, "each worktree must keep its own Desktop profile");
});

test("a media-root override must be absolute and is shared by the runtime", () => {
  const roots = activeWorktreeRoots();
  const primaryRoot = path.resolve(roots[0]);
  const env = { ...process.env, TRACK_CONTENT_MEDIA_ROOT: path.join(primaryRoot, "shared-media-store") };
  const runtime = initializeWorktreeRuntime({ cwd: primaryRoot, env });
  assert.equal(path.resolve(runtime.mediaRoot), path.join(primaryRoot, "shared-media-store"));
  assert.equal(path.resolve(env.TRACK_CONTENT_MEDIA_ROOT), path.join(primaryRoot, "shared-media-store"));

  assert.throws(() => initializeWorktreeRuntime({ cwd: primaryRoot, env: { ...process.env, TRACK_CONTENT_MEDIA_ROOT: "relative-medias" } }), /doit être un chemin absolu/u);
});

test("a secondary worktree rejects a media-root override that differs from the primary root", () => {
  const roots = activeWorktreeRoots();
  const primaryRoot = path.resolve(roots[0]);
  const secondaryRoot = roots.map((root) => path.resolve(root)).find((root) => root.toLowerCase() !== primaryRoot.toLowerCase());
  if (!secondaryRoot) return;
  const divergentRoot = path.join(primaryRoot, "medias-secondary-only");
  assert.throws(
    () => initializeWorktreeRuntime({
      cwd: secondaryRoot,
      env: { ...process.env, TRACK_CONTENT_MEDIA_ROOT: divergentRoot },
    }),
    /même racine partagée que le worktree principal/u,
  );
});
