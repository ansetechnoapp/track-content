/**
 * Chemins du runtime Desktop partagés par les outils Node : moteur de templates,
 * navigateur, FFmpeg/FFprobe embarqués et dossier de données de l’utilisateur.
 * Ce module ne lance aucun processus et n’écrit rien.
 */
import { existsSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { desktopDataRoot } from "./desktop-data-root.mjs";
import { relativePathOnDisk, samePathOnDisk } from "./canonical-paths.mjs";
import { desktopRoot } from "./desktop-root.mjs";

const SOURCE_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const RESOURCE_ROOT = path.resolve(process.env.TRACK_CONTENT_DESKTOP_RESOURCES_DIR || path.join(desktopRoot(SOURCE_ROOT), "resources"));
const PACKAGED_RUNTIME_ROOT = path.join(desktopRoot(SOURCE_ROOT), "runtime");

export function resolveRuntime({
  resourcesRoot = RESOURCE_ROOT,
  runtimeRoot = process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR,
  env = process.env,
  platform = process.platform,
  packagedRuntimeRoot = PACKAGED_RUNTIME_ROOT,
} = {}) {
  const configuredRuntimeRoot = String(runtimeRoot || "");
  const hasEnginePackage = (root) => Boolean(root) && existsSync(path.join(root, "hyperframes", "node_modules", "hyperframes", "package.json"));
  const resolvedRuntimeRoot = hasEnginePackage(configuredRuntimeRoot)
    ? configuredRuntimeRoot
    : hasEnginePackage(packagedRuntimeRoot)
      ? String(packagedRuntimeRoot)
      : configuredRuntimeRoot;
  const packagedHyperFramesRoot = path.join(resolvedRuntimeRoot, "hyperframes");
  const resourcesHyperFramesRoot = path.join(resourcesRoot, "hyperframes");
  const hasPackagedEngine = hasEnginePackage(resolvedRuntimeRoot);
  const hyperFramesRoot = hasPackagedEngine ? packagedHyperFramesRoot : resourcesHyperFramesRoot;
  const engineRoot = path.join(hyperFramesRoot, "node_modules", "hyperframes");
  const enginePackage = path.join(engineRoot, "package.json");
  const engineEntry = path.join(engineRoot, "bin", "hyperframes.mjs");
  const browserName = platform === "win32" ? "chrome-headless-shell.exe" : "chrome-headless-shell";
  const browser = String(env.HYPERFRAMES_BROWSER_PATH || path.join(hyperFramesRoot, "chrome", browserName));
  const node = String(env.TRACK_CONTENT_DESKTOP_NODE || process.execPath);
  const runtimeFfmpeg = path.join(resolvedRuntimeRoot, platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
  const resourcesFfmpeg = path.join(resourcesRoot, "runtime", platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
  const bundledFfmpeg = existsSync(runtimeFfmpeg) ? runtimeFfmpeg : resourcesFfmpeg;
  const ffmpeg = String(env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || (existsSync(bundledFfmpeg) ? bundledFfmpeg : (platform === "win32" ? "ffmpeg.exe" : "ffmpeg")));
  const runtimeFfprobe = path.join(resolvedRuntimeRoot, platform === "win32" ? "ffprobe.exe" : "ffprobe");
  const resourcesFfprobe = path.join(resourcesRoot, "runtime", platform === "win32" ? "ffprobe.exe" : "ffprobe");
  const bundledFfprobe = existsSync(runtimeFfprobe) ? runtimeFfprobe : resourcesFfprobe;
  const ffprobe = String(env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || (existsSync(bundledFfprobe) ? bundledFfprobe : (platform === "win32" ? "ffprobe.exe" : "ffprobe")));
  return { engineRoot, enginePackage, engineEntry, browser, node, ffmpeg, ffprobe };
}

export function resolveDesktopDataRoot(env = process.env) {
  let expected;
  try {
    const userProfile = env.USERPROFILE || env.HOME || (env === process.env ? os.homedir() : "");
    const primary = path.resolve(desktopDataRoot({ USERPROFILE: userProfile }));
    const configured = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
    expected = primary;
    // Rust canonicalize() may pass a Win32 \\?\ path. Compare both paths in the same namespace.
    const configuredIsPrimary = configured && samePathOnDisk(configured, primary);
    if (env.TRACK_WORKTREE_IS_PRIMARY === "0" && configuredIsPrimary) {
      throw new Error("Un worktree secondaire doit utiliser son profil Desktop isolé.");
    }
    if (env.TRACK_WORKTREE_IS_PRIMARY === "1" && configured && !configuredIsPrimary) {
      throw new Error("Le worktree principal doit utiliser son profil Desktop configuré.");
    }
    if (configured && !configuredIsPrimary) {
      const worktreeRoot = path.join(userProfile, ".track-content", "worktrees");
      const relative = relativePathOnDisk(worktreeRoot, configured);
      const parts = relative.split(path.sep);
      const validSecondary = parts.length === 3
        && /^[0-9a-f]{16}$/iu.test(parts[0])
        && parts[1] === "TrackContent"
        && parts[2] === "Desktop"
        && (!env.TRACK_WORKTREE_ID || parts[0].toLowerCase() === String(env.TRACK_WORKTREE_ID).toLowerCase());
      if (!validSecondary) throw new Error(`Le dossier de données partagé doit être le profil primaire ${primary} ou un profil isolé de worktree.`);
      expected = path.resolve(configured);
    }
  } catch (error) {
    return { path: "", ready: false, reason: error instanceof Error ? error.message : String(error) };
  }
  const configured = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || expected).trim();
  if (!path.isAbsolute(configured) || !samePathOnDisk(configured, expected)) {
    return { path: expected, ready: false, reason: `Le dossier de données partagé doit être ${expected}.` };
  }
  return { path: expected, ready: true, reason: expected };
}
