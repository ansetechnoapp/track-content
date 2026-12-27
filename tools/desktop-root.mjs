// Racine du logiciel Desktop dans le dépôt ou le paquet installé. Les deux
// dispositions sont acceptées le temps des checkouts et paquets existants.
import { existsSync } from "node:fs";
import path from "node:path";

export const DESKTOP_DIR_CANDIDATES = ["backend/desktop", "native/track-content-desktop"];

export function desktopRelative(repoRoot) {
  return DESKTOP_DIR_CANDIDATES.find((candidate) => existsSync(path.join(repoRoot, candidate, "script-bridge.mjs")))
    ?? DESKTOP_DIR_CANDIDATES[0];
}

export function desktopRoot(repoRoot) {
  return path.join(repoRoot, desktopRelative(repoRoot));
}

export function demosDirectory(repoRoot) {
  return path.join(desktopRoot(repoRoot), "resources", "demos");
}

export function uiRoot(repoRoot) {
  const moved = path.join(repoRoot, "frontend", "desktop-ui");
  return existsSync(path.join(moved, "package.json")) ? moved : path.join(desktopRoot(repoRoot), "resources", "ui-v2");
}
