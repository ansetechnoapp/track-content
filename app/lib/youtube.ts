import type { ChannelData, Video } from "../domain/channel";
import { normalizeChannelUrl } from "../domain/youtube-url";
import {
  average,
  averageIntervalDays,
  cleanText,
  collectLinks,
  extractHandle,
  formatPostingFrequency,
  inferThemes,
  parseFirstNumber,
  parseHumanNumber,
  parseJoinedDate,
  parseKeywords,
  parseRssEntries,
  readObjectAfterKey,
} from "./youtube-parsers";
import type { AboutViewModel, ChannelMetadata } from "./youtube-parsers";

export type { ChannelData, LinkItem, Video } from "../domain/channel";

const USER_AGENT =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36";

export { normalizeChannelUrl } from "../domain/youtube-url";

export async function trackChannel(rawUrl: string): Promise<ChannelData> {
  const aboutUrl = normalizeChannelUrl(rawUrl);
  const channelPageUrl = new URL(aboutUrl);
  channelPageUrl.searchParams.set("hl", "en");
  const channelHtml = await fetchText(channelPageUrl.toString());
  const metadata = readObjectAfterKey<ChannelMetadata>(channelHtml, '"channelMetadataRenderer":');
  const about = readObjectAfterKey<AboutViewModel>(channelHtml, '"aboutChannelViewModel":');

  const channelId = about?.channelId || metadata?.externalId;
  if (!channelId) throw new Error("Impossible de trouver l’identifiant public de cette chaîne.");

  const rssUrl = metadata?.rssUrl || "https://www.youtube.com/feeds/videos.xml?channel_id=" + channelId;
  const rss = await fetchText(rssUrl);
  const rssEntries = parseRssEntries(rss).slice(0, 15);
  const videos = rssEntries.slice(0, 10).map((entry) => ({
    ...entry,
    comments: null,
    durationSeconds: null,
    isShort: entry.url.includes("/shorts/"),
  } satisfies Video));
  const description = cleanText(about?.description || metadata?.description || "");
  const keywords = parseKeywords(metadata?.keywords || "");
  const allText = [description, ...keywords, ...rssEntries.map((entry) => entry.title + " " + entry.description)].join(" ");
  const links = collectLinks(description, rssEntries, metadata ?? undefined);
  const subscriberText = cleanText(about?.subscriberCountText || "");
  const joinedText = cleanText(about?.joinedDateText?.content || "");
  const publishedDates = rssEntries
    .map((entry) => Date.parse(entry.publishedAt))
    .filter((date) => Number.isFinite(date))
    .sort((a, b) => b - a);
  const now = Date.now();
  const postsLast30Days = publishedDates.filter((date) => now - date <= 30 * 86400000).length;
  const postsLast90Days = publishedDates.filter((date) => now - date <= 90 * 86400000).length;
  const averageDaysBetweenUploads = averageIntervalDays(publishedDates);
  const performanceVideos = videos.filter((video) => video.views !== null || video.likes !== null || video.comments !== null);
  const averageViews = average(performanceVideos.map((video) => video.views));
  const averageLikes = average(performanceVideos.map((video) => video.likes));
  const averageComments = average(performanceVideos.map((video) => video.comments));

  return {
    channelId,
    url: metadata?.vanityChannelUrl?.replace(/^http:/, "https:") || about?.canonicalChannelUrl?.replace(/^http:/, "https:") || "https://www.youtube.com/channel/" + channelId,
    name: cleanText(metadata?.title || rssEntries[0]?.title || "Chaîne YouTube"),
    handle: extractHandle(metadata?.vanityChannelUrl || about?.canonicalChannelUrl || rawUrl),
    description,
    avatar: metadata?.avatar?.thumbnails?.at(-1)?.url || "https://yt3.googleusercontent.com/vi/" + channelId + "/maxresdefault.jpg",
    subscribers: subscriberText || "Compteur masqué",
    subscriberCount: parseHumanNumber(subscriberText),
    videoCount: parseFirstNumber(about?.videoCountText || ""),
    totalViews: parseHumanNumber(about?.viewCountText || ""),
    joinedDate: parseJoinedDate(joinedText),
    country: cleanText(about?.country || "Non indiqué"),
    lastUploadAt: rssEntries[0]?.publishedAt || null,
    postsLast30Days,
    postsLast90Days,
    averageDaysBetweenUploads,
    postingFrequency: formatPostingFrequency(postsLast30Days, averageDaysBetweenUploads, rssEntries.length),
    links,
    themes: inferThemes(allText),
    keywords,
    videos,
    performance: {
      sampleSize: performanceVideos.length,
      averageViews,
      averageLikes,
      averageComments,
      likeRate: averageViews && averageLikes ? (averageLikes / averageViews) * 100 : null,
    },
    capturedAt: new Date().toISOString(),
    sourceNote: "Données publiques YouTube : page About et flux RSS. Les abonnés sont affichés par YouTube sous forme arrondie ; les commentaires restent N/D quand le flux public ne les expose pas.",
  };
}

async function fetchText(url: string, timeoutMs = 20000): Promise<string> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(url, {
      headers: {
        "User-Agent": USER_AGENT,
        "Accept-Language": "en-US,en;q=0.9,fr;q=0.8",
        Accept: "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
      },
      signal: controller.signal,
    });
    if (!response.ok) throw new Error("YouTube a répondu avec le statut " + response.status + ".");
    return response.text();
  } finally {
    clearTimeout(timer);
  }
}
