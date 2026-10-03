import { ClientRequestError } from "./errors.ts";

const YOUTUBE_HOSTS = new Set(["youtube.com", "www.youtube.com", "m.youtube.com", "youtu.be"]);

export function normalizeVideoUrl(raw: string): { url: string; videoId: string } {
  let value = raw.trim();
  if (!value) throw new ClientRequestError("Ajoutez une URL de vidéo YouTube.");
  if (!/^https?:\/\//i.test(value)) value = "https://www.youtube.com/" + value.replace(/^\/+/, "");
  let parsed: URL;
  try { parsed = new URL(value); } catch { throw new ClientRequestError("Cette URL de vidéo n’est pas valide."); }
  if (!YOUTUBE_HOSTS.has(parsed.hostname.toLowerCase())) throw new ClientRequestError("Utilisez une URL YouTube publique.");
  const videoId = parsed.pathname === "/watch" ? parsed.searchParams.get("v") : parsed.pathname.startsWith("/shorts/") ? parsed.pathname.split("/")[2] : parsed.hostname === "youtu.be" ? parsed.pathname.slice(1) : null;
  if (!videoId || !/^[\w-]{6,20}$/.test(videoId)) throw new ClientRequestError("Impossible de trouver l’identifiant de cette vidéo YouTube.");
  return { videoId, url: `https://www.youtube.com/watch?v=${videoId}` };
}

export function isYouTubeUrl(raw: string): boolean {
  try {
    const value = raw.trim();
    const parsed = new URL(/^https?:\/\//i.test(value) ? value : `https://www.youtube.com/${value}`);
    return YOUTUBE_HOSTS.has(parsed.hostname.toLowerCase());
  } catch {
    return false;
  }
}

export function normalizeChannelUrl(raw: string): string {
  let value = raw.trim();
  if (!value) throw new ClientRequestError("Ajoutez une URL YouTube ou un @handle.");
  if (!/^https?:\/\//i.test(value)) value = "https://www.youtube.com/" + value.replace(/^\/+/, "");

  let parsed: URL;
  try {
    parsed = new URL(value);
  } catch {
    throw new ClientRequestError("Cette URL n’est pas valide.");
  }

  if (!YOUTUBE_HOSTS.has(parsed.hostname.toLowerCase())) {
    throw new ClientRequestError("Utilisez une URL de chaîne YouTube (youtube.com/@handle ou /channel/ID).");
  }
  if (parsed.pathname === "/watch" || parsed.pathname.startsWith("/shorts/")) {
    throw new ClientRequestError("Collez l’URL d’une chaîne, pas celle d’une vidéo.");
  }

  const path = parsed.pathname.replace(/\/about\/?$/i, "").replace(/\/+$/, "");
  if (!path || path === "/") throw new ClientRequestError("L’URL doit pointer vers une chaîne YouTube.");
  return "https://www.youtube.com" + path + "/about";
}
