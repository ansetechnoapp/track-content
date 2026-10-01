import path from "node:path";

/** Resolve the bundled Chromium runtime used by the native offline package. */
export function resolveRemotionBrowserOptions(env = process.env) {
  const configured = typeof env.TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH === "string"
    ? env.TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH.trim()
    : "";
  if (configured) {
    if (!path.isAbsolute(configured)) throw new Error("Le chemin Chromium de Track Content Desktop doit être absolu.");
    return { browserExecutable: configured, chromeMode: "headless-shell" };
  }

  if (env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || env.TRACK_CONTENT_DESKTOP_RESOURCES_DIR) {
    throw new Error("Runtime Desktop incomplet : TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH est absent.");
  }

  // Preserve the existing web/development behavior outside the packaged desktop runtime.
  return {};
}
