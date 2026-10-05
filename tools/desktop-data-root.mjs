import path from "node:path";
import { existsSync } from "node:fs";

export function desktopNodeExecutable() {
  const bundled = process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR
    ? path.join(process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR, "node.exe") : "";
  return bundled && existsSync(bundled) ? bundled : process.versions.bun ? "node" : process.execPath;
}

/** Same physical profile as desktop_data.rs, outside AppX LocalAppData redirection. */
export function desktopDataRoot(env = process.env) {
  if (env.TRACK_CONTENT_DESKTOP_DATA_DIR?.trim()) {
    const root = env.TRACK_CONTENT_DESKTOP_DATA_DIR.trim();
    if (!path.isAbsolute(root) || path.basename(root) !== "Desktop" || path.basename(path.dirname(root)) !== "TrackContent") {
      throw new Error("TRACK_CONTENT_DESKTOP_DATA_DIR doit être absolu et finir par TrackContent/Desktop.");
    }
    return path.resolve(root);
  }
  if (!env.USERPROFILE) throw new Error("USERPROFILE est absent; le profil Desktop partagé est introuvable.");
  return path.join(env.USERPROFILE, ".track-content", "TrackContent", "Desktop");
}
