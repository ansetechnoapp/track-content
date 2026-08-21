import { normalizeVideoUrl } from "../domain/youtube-url";
import { cleanText, readObjectAfterKey } from "./youtube-parsers";

export type TranscriptSegment = { startSeconds: number; text: string };

export type PublicVideoData = {
  videoId: string;
  url: string;
  title: string;
  description: string;
  publishedAt: string | null;
  durationSeconds: number | null;
  thumbnail: string;
  views: number | null;
  likes: number | null;
  channelName: string | null;
  captions: TranscriptSegment[];
};

type PlayerResponse = {
  videoDetails?: {
    videoId?: string;
    title?: string;
    shortDescription?: string;
    lengthSeconds?: string;
    viewCount?: string;
    author?: string;
    thumbnail?: { thumbnails?: Array<{ url?: string }> };
  };
  microformat?: { playerMicroformatRenderer?: { uploadDate?: string; publishDate?: string; category?: string } };
  captions?: { playerCaptionsTracklistRenderer?: { captionTracks?: Array<{ baseUrl?: string; languageCode?: string }> } };
};

type OEmbedResponse = {
  title?: string;
  author_name?: string;
  thumbnail_url?: string;
};

const USER_AGENT = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36";

export async function fetchPublicVideo(rawUrl: string): Promise<PublicVideoData> {
  const normalized = normalizeVideoUrl(rawUrl);
  let html: string;
  try {
    html = await fetchText(normalized.url, 10000);
  } catch (error) {
    const fallback = await fetchOEmbed(normalized.url);
    if (!fallback?.title) throw error;
    return {
      videoId: normalized.videoId,
      url: normalized.url,
      title: cleanText(fallback.title),
      description: "",
      publishedAt: null,
      durationSeconds: null,
      thumbnail: fallback.thumbnail_url || `https://i.ytimg.com/vi/${normalized.videoId}/hqdefault.jpg`,
      views: null,
      likes: null,
      channelName: cleanText(fallback.author_name || ""),
      captions: [],
    };
  }
  const player = readObjectAfterKey<PlayerResponse>(html, "ytInitialPlayerResponse =") || readObjectAfterKey<PlayerResponse>(html, "ytInitialPlayerResponse");
  const details = player?.videoDetails;
  if (!details?.videoId) throw new Error("La vidéo n’est pas accessible publiquement ou sa structure n’a pas pu être lue.");
  const captions = await fetchCaptions(player?.captions?.playerCaptionsTracklistRenderer?.captionTracks?.[0]?.baseUrl);
  const thumbnails = details.thumbnail?.thumbnails || [];
  return {
    videoId: details.videoId,
    url: normalized.url,
    title: cleanText(details.title || "Vidéo YouTube"),
    description: cleanText(details.shortDescription || ""),
    publishedAt: player?.microformat?.playerMicroformatRenderer?.publishDate || player?.microformat?.playerMicroformatRenderer?.uploadDate || null,
    durationSeconds: details.lengthSeconds ? Number(details.lengthSeconds) : null,
    thumbnail: thumbnails.at(-1)?.url || `https://i.ytimg.com/vi/${details.videoId}/hqdefault.jpg`,
    views: details.viewCount ? Number(details.viewCount) : null,
    likes: null,
    channelName: cleanText(details.author || ""),
    captions,
  };
}

async function fetchOEmbed(url: string): Promise<OEmbedResponse | null> {
  try {
    const endpoint = `https://www.youtube.com/oembed?url=${encodeURIComponent(url)}&format=json`;
    const response = await fetch(endpoint, {
      headers: { "User-Agent": USER_AGENT, Accept: "application/json" },
      signal: AbortSignal.timeout(8000),
    });
    if (!response.ok) return null;
    return await response.json() as OEmbedResponse;
  } catch {
    return null;
  }
}

async function fetchCaptions(baseUrl?: string): Promise<TranscriptSegment[]> {
  if (!baseUrl) return [];
  try {
    const response = await fetch(baseUrl, { headers: { "User-Agent": USER_AGENT }, signal: AbortSignal.timeout(12000) });
    if (!response.ok) return [];
    const xml = await response.text();
    const segments: TranscriptSegment[] = [];
    for (const match of xml.matchAll(/<text\s+([^>]*)>([\s\S]*?)<\/text>/gi)) {
      const start = Number(match[1].match(/start="([\d.]+)"/)?.[1] || 0);
      const text = cleanText(match[2]);
      if (text) segments.push({ startSeconds: Number.isFinite(start) ? start : 0, text });
    }
    return segments;
  } catch {
    return [];
  }
}

async function fetchText(url: string, timeoutMs = 20000): Promise<string> {
  const response = await fetch(url, {
    headers: { "User-Agent": USER_AGENT, "Accept-Language": "fr-FR,fr;q=0.9,en;q=0.8", Accept: "text/html,application/xhtml+xml" },
    signal: AbortSignal.timeout(timeoutMs),
  });
  if (!response.ok) throw new Error(`YouTube a répondu avec le statut ${response.status}.`);
  return response.text();
}
