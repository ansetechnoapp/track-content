import type { Platform, PlatformAdapter, PublicContent, PublicProfile } from "../domain/platform";
import type { ChannelData, Video } from "../domain/channel";
import { ClientRequestError } from "../domain/errors";
import { isYouTubeUrl, normalizeChannelUrl, normalizeVideoUrl } from "../domain/youtube-url";
import { tiktokAdapter } from "./tiktok";
import { fetchPublicVideo } from "./youtube-video";
import { trackChannel } from "./youtube";
import { average, averageIntervalDays, formatPostingFrequency } from "./youtube-parsers";

const youtubeAdapter: PlatformAdapter = {
  platform: "youtube",
  normalizeProfileUrl: normalizeChannelUrl,
  normalizeContentUrl: (rawUrl) => {
    const normalized = normalizeVideoUrl(rawUrl);
    return { url: normalized.url, contentId: normalized.videoId };
  },
  fetchProfile: fetchYouTubeProfile,
  fetchContent: fetchYouTubeContent,
};

export function adapterForPlatform(platform: Platform): PlatformAdapter {
  return platform === "tiktok" ? tiktokAdapter : youtubeAdapter;
}

export function detectPlatform(rawUrl: string): Platform {
  if (isYouTubeUrl(rawUrl)) return "youtube";
  try {
    const hostname = new URL(/^https?:\/\//i.test(rawUrl.trim()) ? rawUrl.trim() : `https://${rawUrl.trim()}`).hostname.toLowerCase();
    if (hostname === "tiktok.com" || hostname.endsWith(".tiktok.com")) return "tiktok";
  } catch { /* validation happens in the adapter */ }
  throw new ClientRequestError("Utilisez une URL publique YouTube ou TikTok.");
}

export async function trackPublicProfile(rawUrl: string, platform?: Platform): Promise<PublicProfile> {
  const selected = platform || detectPlatform(rawUrl);
  return adapterForPlatform(selected).fetchProfile(rawUrl);
}

export async function fetchPublicContent(rawUrl: string, platform?: Platform): Promise<PublicContent & { captions: Array<{ startSeconds: number; text: string }> }> {
  const selected = platform || detectPlatform(rawUrl);
  return adapterForPlatform(selected).fetchContent(rawUrl);
}

export function publicProfileToChannelData(profile: PublicProfile): ChannelData {
  const now = Date.now();
  const videos: Video[] = profile.contents.map((content) => ({
    id: content.id,
    title: content.title,
    description: content.description,
    publishedAt: content.publishedAt || "",
    updatedAt: null,
    views: content.views,
    likes: content.likes,
    comments: content.comments,
    durationSeconds: content.durationSeconds,
    thumbnail: content.thumbnail || "",
    url: content.url,
    isShort: content.isShort,
  }));
  const dates = videos.map((video) => Date.parse(video.publishedAt)).filter(Number.isFinite).sort((a, b) => b - a);
  const postsLast30Days = dates.filter((date) => now - date <= 30 * 86400000).length;
  const postsLast90Days = dates.filter((date) => now - date <= 90 * 86400000).length;
  const averageDaysBetweenUploads = averageIntervalDays(dates);
  const averageViews = average(videos.map((video) => video.views));
  const averageLikes = average(videos.map((video) => video.likes));
  const averageComments = average(videos.map((video) => video.comments));
  return {
    platform: profile.platform,
    channelId: profile.profileId,
    url: profile.profileUrl,
    name: profile.name,
    handle: profile.handle,
    description: profile.description,
    avatar: profile.avatar || "",
    subscribers: profile.followersText,
    subscriberCount: profile.followers,
    videoCount: profile.totalVideos,
    totalViews: profile.totalViews,
    joinedDate: profile.joinedDate || "",
    country: profile.country || "Non indiqué",
    lastUploadAt: videos.find((video) => video.publishedAt)?.publishedAt || null,
    postsLast30Days,
    postsLast90Days,
    averageDaysBetweenUploads,
    postingFrequency: formatPostingFrequency(postsLast30Days, averageDaysBetweenUploads, videos.length),
    links: profile.links,
    themes: profile.themes,
    keywords: profile.keywords,
    videos,
    performance: {
      sampleSize: videos.filter((video) => video.views !== null || video.likes !== null || video.comments !== null).length,
      averageViews,
      averageLikes,
      averageComments,
      likeRate: averageViews && averageLikes ? (averageLikes / averageViews) * 100 : null,
    },
    capturedAt: profile.capturedAt,
    sourceNote: profile.sourceNote,
  };
}

async function fetchYouTubeProfile(rawUrl: string): Promise<PublicProfile> {
  const channel = await trackChannel(rawUrl);
  return {
    platform: "youtube",
    profileId: channel.channelId,
    profileUrl: channel.url,
    name: channel.name,
    handle: channel.handle,
    description: channel.description,
    avatar: channel.avatar || null,
    followers: channel.subscriberCount,
    followersText: channel.subscribers,
    totalViews: channel.totalViews,
    totalVideos: channel.videoCount,
    country: channel.country,
    joinedDate: channel.joinedDate || null,
    links: channel.links,
    keywords: channel.keywords,
    themes: channel.themes,
    contents: channel.videos.map((video) => ({
      id: video.id,
      platform: "youtube",
      profileId: channel.channelId,
      title: video.title,
      description: video.description,
      publishedAt: video.publishedAt,
      durationSeconds: video.durationSeconds,
      views: video.views,
      likes: video.likes,
      comments: video.comments,
      thumbnail: video.thumbnail,
      url: video.url,
      isShort: video.isShort,
      hashtags: [...video.title.matchAll(/#[\p{L}\p{N}_-]+/gu)].map((match) => match[0].toLocaleLowerCase()),
    })),
    capturedAt: channel.capturedAt,
    sourceNote: channel.sourceNote,
    capabilities: { profileStats: true, videoStats: true, captions: true, suggestions: true, hashtags: true },
  };
}

async function fetchYouTubeContent(rawUrl: string): Promise<PublicContent & { captions: Array<{ startSeconds: number; text: string }> }> {
  const video = await fetchPublicVideo(rawUrl);
  return {
    id: video.videoId,
    platform: "youtube",
    profileId: "",
    title: video.title,
    description: video.description,
    publishedAt: video.publishedAt,
    durationSeconds: video.durationSeconds,
    views: video.views,
    likes: video.likes,
    comments: null,
    thumbnail: video.thumbnail,
    url: video.url,
    isShort: video.url.includes("/shorts/"),
    hashtags: [...`${video.title} ${video.description}`.matchAll(/#[\p{L}\p{N}_-]+/gu)].map((match) => match[0].toLocaleLowerCase()),
    captions: video.captions,
  };
}
