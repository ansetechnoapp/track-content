import { mkdir } from "node:fs/promises";
import path from "node:path";
import { resolvePrimaryWorktreeRoot } from "./worktree-runtime.mjs";

export const TEMPLATES_HUB_LOCK_NAME = "templates-hub-write";

export const TEMPLATES_HUB_SUBDIRS = Object.freeze([
  "manifests",
  "bricks",
  "playbooks",
  "skills",
  "references",
  "boards",
  "packs",
]);

function isInside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

export function getTemplatesHubRoot({ env = process.env, cwd = process.cwd(), primaryWorktreeRoot } = {}) {
  const primaryRoot = primaryWorktreeRoot ? path.resolve(primaryWorktreeRoot) : resolvePrimaryWorktreeRoot(cwd);
  const configured = String(env.TRACK_CONTENT_TEMPLATES_ROOT || "").trim();
  const hubRoot = configured
    ? (() => {
        if (!path.isAbsolute(configured)) {
          throw new Error("TRACK_CONTENT_TEMPLATES_ROOT doit être un chemin absolu partagé.");
        }
        return path.resolve(configured);
      })()
    : path.join(primaryRoot, "templates-hub");

  for (const forbidden of ["project", "work", "analysis", "public"]) {
    if (isInside(path.join(primaryRoot, forbidden), hubRoot)) {
      throw new Error(`TRACK_CONTENT_TEMPLATES_ROOT ne peut pas résider dans ${forbidden}/.`);
    }
  }
  return hubRoot;
}

export async function ensureTemplatesHubLayout(options = {}) {
  const hubRoot = getTemplatesHubRoot(options);
  await mkdir(hubRoot, { recursive: true });
  for (const subdir of TEMPLATES_HUB_SUBDIRS) {
    await mkdir(path.join(hubRoot, subdir), { recursive: true });
  }
  return {
    hubRoot,
    dbPath: path.join(hubRoot, "templates_catalog.db"),
    manifestsDir: path.join(hubRoot, "manifests"),
    bricksDir: path.join(hubRoot, "bricks"),
    playbooksDir: path.join(hubRoot, "playbooks"),
    skillsDir: path.join(hubRoot, "skills"),
    referencesDir: path.join(hubRoot, "references"),
    boardsDir: path.join(hubRoot, "boards"),
    packsDir: path.join(hubRoot, "packs"),
  };
}
