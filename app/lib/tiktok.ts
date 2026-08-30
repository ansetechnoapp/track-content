import type { PlatformAdapter, PublicContent, PublicProfile } from "../domain/platform";
import { normalizeTikTokProfileUrl, normalizeTikTokVideoUrl } from "../domain/tiktok-url";
import { cleanText, inferThemes, parseHumanNumber } from "./youtube-parsers";

const USER_AGENT = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36";

type UnknownRecord = Record<string, unknown>;

export const tiktokAdapter: PlatformAdapter = {
  platform: "tiktok",
  normalizeProfileUrl: normalizeTikTokProfileUrl,
  normalizeContentUrl: normalizeTikTokVideoUrl,
  fetchProfile: fetchTikTokProfile,
  fetchContent: fetchTikTokContent,
};

export async function fetchTikTokProfile(rawUrl: string): Promise<PublicProfile> {
  const profileUrl = normalizeTikTokProfileUrl(rawUrl);
  const html = await fetchText(profileUrl);
  const roots = readStateRoots(html);
  const user = findRecord(roots, (value) => Boolean(value.uniqueId || value.nickname) && Boolean(value.id || value.secUid));
  const stats = findRecord(roots, (value) => Boolean(value.followerCount || value.followingCount) && Boolean(value.videoCount || value.heartCount));
  const profileId = stringValue(user?.id) || stringValue(user?.secUid) || profileUrl.split("/@")[1] || profileUrl;
  const handle = stringValue(user?.uniqueId) || profileUrl.split("/@")[1] || profileId;
  const name = cleanText(stringValue(user?.nickname) || handle);
  const description = cleanText(stringValue(user?.signature) || "");
  const contents = collectVideos(roots, profileId, handle).slice(0, 15);
  const tags = contents.flatMap((content) => content.hashtags);
  const keywords = unique([...tags, ...contents.flatMap((content) => tokenize(content.title))]).slice(0, 20);
  const profileThemes = inferThemes([description, ...contents.map((content) => content.title), ...tags].join(" "));
  const followerText = stringValue(stats?.followerCount) || "";
  const totalViews = parseNumeric(stats?.heartCount) ?? null;
  return {
    platform: "tiktok",
    profileId,
    profileUrl,
    name,
    handle: handle.startsWith("@") ? handle : `@${handle}`,
    description,
    avatar: stringValue(user?.avatarLarger) || stringValue(user?.avatarMedium) || null,
    followers: parseNumeric(stats?.followerCount) ?? parseHumanNumber(followerText),
    followersText: followerText || "Compteur indisponible",
    totalViews,
    totalVideos: parseNumeric(stats?.videoCount),
    country: null,
    joinedDate: null,
    links: [],
    keywords,
    themes: profileThemes,
    contents,
    capturedAt: new Date().toISOString(),
    sourceNote: "Données publiques TikTok détectées dans la page de profil. TikTok peut masquer ou modifier certains champs sans connexion.",
    capabilities: { profileStats: true, videoStats: contents.some((content) => content.views !== null), captions: false, suggestions: false, hashtags: tags.length > 0 },
  };
}

export async function fetchTikTokContent(rawUrl: string): Promise<PublicContent & { captions: Array<{ startSeconds: number; text: string }> }> {
  const normalized = normalizeTikTokVideoUrl(rawUrl);
  const html = await fetchText(normalized.url);
  const roots = readStateRoots(html);
  const content = collectVideos(roots, "", "").find((item) => item.id === normalized.contentId);
  const title = content?.title || cleanText(stringValue(findRecord(roots, (value) => isRecord(value.video) && value.video.id === normalized.contentId)?.desc) || "Vidéo TikTok");
  return {
    ...(content || {
      id: normalized.contentId,
      platform: "tiktok" as const,
      profileId: "",
      title,
      description: title,
      publishedAt: null,
      durationSeconds: null,
      views: null,
      likes: null,
      comments: null,
      thumbnail: null,
      url: normalized.url,
      isShort: true,
      hashtags: extractHashtags(title),
    }),
    url: normalized.url,
    captions: [],
  };
}

function readStateRoots(html: string): unknown[] {
  const roots: unknown[] = [];
  for (const key of ["__UNIVERSAL_DATA_FOR_REHYDRATION__", "SIGI_STATE", "__NEXT_DATA__"]) {
    const marker = `<script id="${key}" type="application/json">`;
    const start = html.indexOf(marker);
    if (start < 0) continue;
    const jsonStart = start + marker.length;
    const jsonEnd = html.indexOf("</script>", jsonStart);
    if (jsonEnd < 0) continue;
    try { roots.push(JSON.parse(html.slice(jsonStart, jsonEnd))); } catch { /* page changed */ }
  }
  for (const match of html.matchAll(/<script[^>]*>(\{[\s\S]*?\})<\/script>/gi)) {
    try {
      const parsed = JSON.parse(match[1]);
      if (parsed && typeof parsed === "object") roots.push(parsed);
    } catch { /* ignore unrelated scripts */ }
  }
  return roots;
}

function collectVideos(roots: unknown[], profileId: string, handle: string): PublicContent[] {
  const results: PublicContent[] = [];
  const handlePath = handle ? `@${handle.replace(/^@/, "")}` : "";
  walk(roots, (value) => {
    const video = isRecord(value.video) ? value.video : {};
    const id = stringValue(value.id) || stringValue(video.id);
    const desc = stringValue(value.desc) || stringValue(video.desc);
    if (!id || !/^\d{8,25}$/.test(id) || desc === null) return;
    const videoStats = isRecord(video.stats) ? video.stats : {};
    const stats = isRecord(value.stats) ? value.stats : videoStats;
    const cover = stringValue(video.cover) || stringValue(video.originCover) || stringValue(video.dynamicCover) || stringValue(value.cover);
    const content: PublicContent = {
      id,
      platform: "tiktok",
      profileId,
      title: cleanText(desc || "Vidéo TikTok"),
      description: cleanText(desc || ""),
      publishedAt: parseDate(value.createTime || video.createTime),
      durationSeconds: parseNumeric(video.duration) ?? parseNumeric(value.duration),
      views: parseNumeric(stats.playCount ?? value.playCount),
      likes: parseNumeric(stats.diggCount ?? value.diggCount),
      comments: parseNumeric(stats.commentCount ?? value.commentCount),
      thumbnail: cover || null,
      url: `https://www.tiktok.com/${handlePath}/video/${id}`,
      isShort: true,
      hashtags: extractHashtags(desc || ""),
    };
    if (!results.some((item) => item.id === id)) results.push(content);
  });
  return results;
}

function walk(value: unknown, callback: (record: UnknownRecord) => void): void {
  if (Array.isArray(value)) { for (const item of value) walk(item, callback); return; }
  if (!isRecord(value)) return;
  callback(value);
  for (const child of Object.values(value)) walk(child, callback);
}

function findRecord(roots: unknown[], predicate: (value: UnknownRecord) => boolean): UnknownRecord | null {
  let found: UnknownRecord | null = null;
  for (const root of roots) {
    walk(root, (value) => { if (!found && predicate(value)) found = value; });
    if (found) break;
  }
  return found;
}

function isRecord(value: unknown): value is UnknownRecord {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function stringValue(value: unknown): string | null {
  return typeof value === "string" && value.trim() ? value : typeof value === "number" ? String(value) : null;
}

function parseNumeric(value: unknown): number | null {
  if (typeof value === "number" && Number.isFinite(value)) return value;
  if (typeof value === "string") {
    const parsed = Number(value.replace(/,/g, ""));
    if (Number.isFinite(parsed)) return parsed;
    return parseHumanNumber(value);
  }
  return null;
}

function parseDate(value: unknown): string | null {
  const parsed = typeof value === "number" ? new Date(value * 1000) : typeof value === "string" ? new Date(value) : null;
  return parsed && Number.isFinite(parsed.getTime()) ? parsed.toISOString() : null;
}

function extractHashtags(text: string): string[] {
  return unique([...text.matchAll(/#[\p{L}\p{N}_-]+/gu)].map((match) => match[0].toLocaleLowerCase()));
}

function tokenize(text: string): string[] {
  return text.toLocaleLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").match(/[a-z0-9À-ÿ]{3,}/gi) || [];
}

function unique(items: string[]): string[] {
  return [...new Set(items.filter(Boolean))];
}

async function fetchText(url: string): Promise<string> {
  const response = await fetch(url, {
    headers: { "User-Agent": USER_AGENT, "Accept-Language": "fr-FR,fr;q=0.9,en;q=0.8", Accept: "text/html,application/xhtml+xml" },
    signal: AbortSignal.timeout(20000),
  });
  if (!response.ok) throw new Error(`TikTok a répondu avec le statut ${response.status}.`);
  return response.text();
}
