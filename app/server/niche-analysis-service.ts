import type { ChannelData } from "../domain/channel";
import { referenceChannels } from "../features/niches/niche-analysis";
import type { ReferenceComparison, ReferenceComparisonRow, ReferenceMetrics } from "../features/niches/niche-api";
import { normalizeChannelUrl, trackChannel } from "../lib/youtube";

const MAX_REFERENCE_CHANNELS = 6;

export async function compareReferenceChannels(referenceIds: string[]): Promise<ReferenceComparison> {
  const ids = [...new Set(referenceIds.map((id) => id.trim()).filter(Boolean))];
  if (!ids.length) throw new Error("Sélectionnez au moins une chaîne de référence.");
  if (ids.length > MAX_REFERENCE_CHANNELS) throw new Error(`Limitez la comparaison à ${MAX_REFERENCE_CHANNELS} chaînes.`);

  const selected = ids.map((id) => referenceChannels.find((reference) => reference.id === id));
  if (selected.some((reference) => !reference)) throw new Error("Une référence sélectionnée n’existe pas dans le catalogue local.");

  const results: ReferenceComparisonRow[] = [];
  for (const reference of selected) {
    if (!reference) continue;
    try {
      const channel = await trackChannel(normalizeChannelUrl(reference.url));
      results.push({ referenceId: reference.id, ok: true, data: summarizeChannel(channel) });
    } catch (error) {
      results.push({
        referenceId: reference.id,
        ok: false,
        error: error instanceof Error ? error.message : "La lecture de cette chaîne a échoué.",
      });
    }
  }

  return {
    capturedAt: new Date().toISOString(),
    requestedIds: ids,
    results,
    sourceNote: "Comparaison ponctuelle basée sur la page publique About et le flux RSS YouTube. Les résultats sont un échantillon, pas une mesure officielle de popularité.",
  };
}

function summarizeChannel(channel: ChannelData): ReferenceMetrics {
  const views = channel.videos
    .map((video) => video.views)
    .filter((value): value is number => value !== null && Number.isFinite(value))
    .sort((a, b) => a - b);
  const shortVideos = channel.videos.filter((video) => video.isShort).length;

  return {
    name: channel.name,
    handle: channel.handle,
    url: channel.url,
    capturedAt: channel.capturedAt,
    subscribers: channel.subscribers,
    subscriberCount: channel.subscriberCount,
    videoCount: channel.videoCount,
    postsLast30Days: channel.postsLast30Days,
    averageDaysBetweenUploads: channel.averageDaysBetweenUploads,
    lastUploadAt: channel.lastUploadAt,
    sampleSize: channel.videos.length,
    averageViews: channel.performance.averageViews,
    medianViews: median(views),
    medianViewsPerSubscriber: medianViewsPerSubscriber(views, channel.subscriberCount),
    likeRate: channel.performance.likeRate,
    shortShare: channel.videos.length ? Math.round((shortVideos / channel.videos.length) * 100) : null,
    themes: channel.themes,
    latestVideoTitle: channel.videos[0]?.title || null,
  };
}

function medianViewsPerSubscriber(views: number[], subscriberCount: number | null): number | null {
  const medianValue = median(views);
  if (medianValue === null || !subscriberCount) return null;
  return Math.round((medianValue / subscriberCount) * 1000) / 10;
}

function median(values: number[]): number | null {
  if (!values.length) return null;
  const middle = Math.floor(values.length / 2);
  return values.length % 2 ? values[middle] : Math.round((values[middle - 1] + values[middle]) / 2);
}
