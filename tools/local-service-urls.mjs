import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

initializeWorktreeRuntime();

const SERVICES = Object.freeze({
  video: { env: "TRACK_VIDEO_PORT", fallback: 8788 },
  speech: { env: "TRACK_SPEECH_PORT", fallback: 8789 },
  dossier: { env: "PROJECT_DOSSIER_PORT", fallback: 8790 },
});

export function localServiceUrl(service, pathname = "/") {
  const config = SERVICES[service];
  if (!config) throw new Error(`Service local inconnu : ${service}`);
  const rawPort = process.env[config.env];
  const port = rawPort ? Number(rawPort) : config.fallback;
  if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error(`${config.env} est invalide.`);
  return new URL(pathname, `http://127.0.0.1:${port}`).toString();
}

export function localServiceOrigin(service) {
  return new URL(localServiceUrl(service)).origin;
}

export function localAppUrl(pathname = "/") {
  const rawPort = process.env.TRACK_APP_PORT || "3100";
  const port = Number(rawPort);
  if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error("TRACK_APP_PORT est invalide.");
  return new URL(pathname, `http://127.0.0.1:${port}`).toString();
}
