import type { ChannelData } from "../domain/channel";
import type { AuditFlag, ChannelAudit, ChannelComparison, ComparisonRow } from "../domain/insights";
import type { Platform } from "../domain/platform";
import { getTrackedChannel } from "../lib/tracked-channels";
import { publicProfileToChannelData, trackPublicProfile } from "../lib/platform-adapters";
import { average } from "../lib/youtube-parsers";

const MAX_COMPARISON_CHANNELS = 10;
const STOP_WORDS = new Set([
  "avec", "dans", "pour", "plus", "sans", "sur", "une", "des", "les", "ces", "aux", "est", "qui", "que", "comment", "faire", "video", "vidéo", "youtube",
  "de", "du", "et", "en", "a", "à", "au", "aux", "le", "la", "un", "ce", "cette", "ces", "mes", "tes", "ses", "nos", "vos", "leur", "leurs", "vous", "votre", "notre", "son", "sont", "ils", "elles", "the", "and", "for", "with", "this", "that",
]);

export async function compareTrackedChannels(ownerUserId: string, channelIds: string[], platform: Platform = "youtube"): Promise<ChannelComparison> {
  const ids = [...new Set(channelIds.map((id) => id.trim()).filter(Boolean))];
  if (ids.length < 2) throw new Error("Sélectionnez au moins deux chaînes.");
  if (ids.length > MAX_COMPARISON_CHANNELS) throw new Error(`Limitez la comparaison à ${MAX_COMPARISON_CHANNELS} chaînes.`);

  const results: ComparisonRow[] = [];
  for (const channelId of ids) {
    const tracked = await getTrackedChannel(ownerUserId, channelId, platform);
    if (!tracked) {
      results.push(failedRow(channelId, "Cette chaîne n’appartient pas à votre watchlist."));
      continue;
    }
    try {
      results.push(toComparisonRow(publicProfileToChannelData(await trackPublicProfile(tracked.channelUrl, tracked.platform))));
    } catch (error) {
      results.push(failedRow(channelId, error instanceof Error ? error.message : "Lecture impossible."));
    }
  }

  return {
    capturedAt: new Date().toISOString(),
    requestedIds: ids,
    results,
    sourceNote: `Comparaison ${platform} basée sur les données publiques disponibles et les publications récentes. Les métriques privées, le CTR et la rétention des concurrents ne sont pas disponibles.`,
  };
}

export async function auditTrackedChannel(ownerUserId: string, channelId: string, platform: Platform = "youtube") {
  const tracked = await getTrackedChannel(ownerUserId, channelId, platform);
  if (!tracked) throw new Error("Ce profil n’appartient pas à votre watchlist.");
  const profile = publicProfileToChannelData(await trackPublicProfile(tracked.channelUrl, tracked.platform));
  return {
    platform: tracked.platform,
    channelId: profile.channelId,
    channelName: profile.name,
    handle: profile.handle,
    url: profile.url,
    capturedAt: profile.capturedAt,
    audit: buildChannelAudit(profile),
    sourceNote: "Audit basé sur les publications et métriques publiques disponibles. Les données privées du profil ne sont pas accessibles.",
  };
}

export function buildChannelAudit(channel: ChannelData): ChannelAudit {
  const videos = channel.videos;
  const titles = videos.map((video) => video.title).filter(Boolean);
  const titleLengths = titles.map((title) => title.length);
  const views = videos.map((video) => video.views).filter((value): value is number => value !== null && Number.isFinite(value));
  const sortedViews = [...views].sort((a, b) => a - b);
  const shortVideos = videos.filter((video) => video.isShort).length;
  const allTerms = videos.flatMap((video) => tokenize(`${video.title} ${video.description}`));
  const repeatedTerms = topTerms(allTerms, 6).map((item) => item.term);
  const flags: AuditFlag[] = [];
  if (channel.postsLast30Days >= 4) flags.push({ label: "Cadence régulière", detail: `${channel.postsLast30Days} publications sur les 30 derniers jours.`, tone: "positive" });
  else if (channel.postsLast30Days === 0) flags.push({ label: "Cadence à relancer", detail: "Aucune publication récente détectée dans l’échantillon public.", tone: "caution" });
  else flags.push({ label: "Cadence modérée", detail: `${channel.postsLast30Days} publication(s) sur les 30 derniers jours.`, tone: "neutral" });
  if (videos.some((video) => video.isShort) && videos.some((video) => !video.isShort)) flags.push({ label: "Formats mixtes", detail: "La chaîne alterne Shorts et vidéos longues dans l’échantillon.", tone: "positive" });
  if (titles.some((title) => title.includes("?") || title.includes("!"))) flags.push({ label: "Titres à accroche", detail: "Questions ou ponctuation forte détectées dans plusieurs titres.", tone: "neutral" });
  if (channel.themes.length >= 3) flags.push({ label: "Ligne éditoriale visible", detail: `${channel.themes.slice(0, 3).join(", ")}.`, tone: "positive" });

  const medianViews = median(sortedViews);
  const ranked = [...videos].filter((video) => video.views !== null).sort((left, right) => (right.views || 0) - (left.views || 0));
  const averageDurationSeconds = average(videos.map((video) => video.durationSeconds));
  const topPerformers = ranked.slice(0, 3).map((video) => video.title);
  const underperformers = ranked.slice(-3).reverse().map((video) => video.title);
  const opportunities = [];
  if (channel.postsLast30Days === 0) opportunities.push("Tester une cadence régulière sur 30 jours.");
  if (videos.length && shortVideos === videos.length) opportunities.push("Tester un format plus long pour approfondir les sujets.");
  if (videos.length && shortVideos === 0) opportunities.push("Tester quelques formats courts pour mesurer une nouvelle portée.");
  if (repeatedTerms.length < 3) opportunities.push("Clarifier les piliers éditoriaux avec des séries de sujets identifiables.");
  return {
    platform: channel.platform,
    titleAverageLength: titleLengths.length ? Math.round(titleLengths.reduce((sum, value) => sum + value, 0) / titleLengths.length) : null,
    titleQuestionShare: titles.length ? Math.round((titles.filter((title) => title.includes("?")).length / titles.length) * 100) : 0,
    titleNumberShare: titles.length ? Math.round((titles.filter((title) => /\d/.test(title)).length / titles.length) * 100) : 0,
    shortShare: videos.length ? Math.round((shortVideos / videos.length) * 100) : null,
    medianViews,
    viewsPerSubscriber: medianViews !== null && channel.subscriberCount ? Math.round((medianViews / channel.subscriberCount) * 1000) / 10 : null,
    recentThemes: channel.themes,
    repeatedTerms,
    flags,
    averageDurationSeconds,
    topPerformers,
    underperformers,
    opportunities,
  };
}

function toComparisonRow(channel: ChannelData): ComparisonRow {
  const views = channel.videos.map((video) => video.views).filter((value): value is number => value !== null && Number.isFinite(value));
  const medianViews = median([...views].sort((a, b) => a - b));
  return {
    platform: channel.platform,
    channelId: channel.channelId,
    channelName: channel.name,
    handle: channel.handle,
    url: channel.url,
    capturedAt: channel.capturedAt,
    subscriberCount: channel.subscriberCount,
    videoCount: channel.videoCount,
    totalViews: channel.totalViews,
    postsLast30Days: channel.postsLast30Days,
    postsLast90Days: channel.postsLast90Days,
    averageDaysBetweenUploads: channel.averageDaysBetweenUploads,
    medianViews,
    averageViews: channel.performance.averageViews,
    averageLikes: channel.performance.averageLikes,
    averageComments: channel.performance.averageComments,
    medianViewsPerSubscriber: medianViews !== null && channel.subscriberCount ? Math.round((medianViews / channel.subscriberCount) * 1000) / 10 : null,
    likeRate: channel.performance.likeRate,
    shortShare: channel.videos.length ? Math.round((channel.videos.filter((video) => video.isShort).length / channel.videos.length) * 100) : null,
    themes: channel.themes,
    latestVideoTitle: channel.videos[0]?.title || null,
    audit: buildChannelAudit(channel),
  };
}

function failedRow(channelId: string, error: string): ComparisonRow {
  return {
    channelId,
    channelName: channelId,
    handle: "",
    url: "",
    capturedAt: new Date().toISOString(),
    subscriberCount: null,
    videoCount: null,
    totalViews: null,
    postsLast30Days: 0,
    postsLast90Days: 0,
    averageDaysBetweenUploads: null,
    medianViews: null,
    medianViewsPerSubscriber: null,
    likeRate: null,
    shortShare: null,
    themes: [],
    latestVideoTitle: null,
    audit: emptyAudit(),
    error,
  };
}

function emptyAudit(): ChannelAudit {
  return { titleAverageLength: null, titleQuestionShare: 0, titleNumberShare: 0, shortShare: null, medianViews: null, viewsPerSubscriber: null, recentThemes: [], repeatedTerms: [], flags: [] };
}

export function tokenize(text: string): string[] {
  return text.toLocaleLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").match(/[a-z0-9À-ÿ]{2,}/gi)?.map((term) => term.toLocaleLowerCase()).filter((term) => !STOP_WORDS.has(term)) || [];
}

export function topTerms(terms: string[], limit = 10): Array<{ term: string; count: number }> {
  const counts = new Map<string, number>();
  for (const term of terms) counts.set(term, (counts.get(term) || 0) + 1);
  return [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, limit).map(([term, count]) => ({ term, count }));
}

function median(values: number[]): number | null {
  if (!values.length) return null;
  const middle = Math.floor(values.length / 2);
  return values.length % 2 ? values[middle] : Math.round((values[middle - 1] + values[middle]) / 2);
}
