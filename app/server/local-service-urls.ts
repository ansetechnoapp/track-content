type LocalService = "video" | "speech" | "dossier";

const DEFAULT_PORTS: Record<LocalService, number> = {
  video: 8788,
  speech: 8789,
  dossier: 8790,
};

const PORT_ENV: Record<LocalService, string> = {
  video: "TRACK_VIDEO_PORT",
  speech: "TRACK_SPEECH_PORT",
  dossier: "PROJECT_DOSSIER_PORT",
};

export function localServiceUrl(service: LocalService, pathname = "/"): string {
  const rawPort = process.env[PORT_ENV[service]];
  const port = rawPort ? Number(rawPort) : DEFAULT_PORTS[service];
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error(`Le port local ${PORT_ENV[service]} est invalide.`);
  }
  return new URL(pathname, `http://127.0.0.1:${port}`).toString();
}

export function localAppUrl(pathname = "/"): string {
  const rawPort = process.env.TRACK_APP_PORT;
  const port = rawPort ? Number(rawPort) : 3100;
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error("Le port local TRACK_APP_PORT est invalide.");
  }
  return new URL(pathname, `http://127.0.0.1:${port}`).toString();
}
