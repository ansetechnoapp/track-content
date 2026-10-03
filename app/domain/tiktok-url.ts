import { ClientRequestError } from "./errors.ts";

const TIKTOK_HOSTS = new Set(["tiktok.com", "www.tiktok.com", "m.tiktok.com"]);

export function normalizeTikTokProfileUrl(raw: string): string {
  let value = raw.trim();
  if (!value) throw new ClientRequestError("Ajoutez une URL de profil TikTok ou un @handle.");
  if (!/^https?:\/\//i.test(value)) value = "https://www.tiktok.com/" + value.replace(/^\/+/, "");
  let parsed: URL;
  try { parsed = new URL(value); } catch { throw new ClientRequestError("Cette URL TikTok n’est pas valide."); }
  if (!TIKTOK_HOSTS.has(parsed.hostname.toLowerCase())) throw new ClientRequestError("Utilisez une URL de profil TikTok publique.");
  if (!parsed.pathname.startsWith("/@")) throw new ClientRequestError("L’URL doit pointer vers un profil TikTok.");
  const handle = parsed.pathname.split("/")[1];
  if (!handle || !/^@[A-Za-z0-9._-]{2,50}$/.test(handle)) throw new ClientRequestError("Le profil TikTok est invalide.");
  return `https://www.tiktok.com/${handle}`;
}

export function normalizeTikTokVideoUrl(raw: string): { url: string; contentId: string } {
  let value = raw.trim();
  if (!value) throw new ClientRequestError("Ajoutez une URL de vidéo TikTok.");
  if (!/^https?:\/\//i.test(value)) value = "https://www.tiktok.com/" + value.replace(/^\/+/, "");
  let parsed: URL;
  try { parsed = new URL(value); } catch { throw new ClientRequestError("Cette URL TikTok n’est pas valide."); }
  if (!TIKTOK_HOSTS.has(parsed.hostname.toLowerCase())) throw new ClientRequestError("Utilisez une URL TikTok publique.");
  const match = parsed.pathname.match(/\/video\/(\d+)/);
  if (!match) throw new ClientRequestError("Impossible de trouver l’identifiant de cette vidéo TikTok.");
  return { url: `https://www.tiktok.com${parsed.pathname}`, contentId: match[1] };
}

