import type { Platform } from "../domain/platform";
import { recordCronRun } from "../lib/cron-runs";
import { collectChannel } from "./tracking-service";
import { listTrackedChannels, markTrackedChannel } from "../lib/tracked-channels";

export type ScheduleRunSummary = {
  ranAt: string;
  attempted: number;
  succeeded: number;
  failed: number;
  channels: Array<{ channelId: string; ok: boolean; message: string }>;
};

export async function trackAllChannels(): Promise<ScheduleRunSummary> {
  const startedAt = new Date().toISOString();
  const trackedChannels = await listTrackedChannels();
  const summary: ScheduleRunSummary = {
    ranAt: startedAt,
    attempted: trackedChannels.length,
    succeeded: 0,
    failed: 0,
    channels: [],
  };

  const platformStats = new Map<Platform, { channelsChecked: number; itemsIngested: number; errorCount: number; lastError: string | null }>();

  for (const tracked of trackedChannels) {
    const platform: Platform = tracked.platform === "tiktok" ? "tiktok" : "youtube";
    const stats = platformStats.get(platform) ?? { channelsChecked: 0, itemsIngested: 0, errorCount: 0, lastError: null };
    stats.channelsChecked += 1;
    try {
      const result = platform === "tiktok"
        ? await collectChannel(tracked.channelUrl, { register: false, ownerUserId: tracked.ownerUserId, platform })
        : await collectChannel(tracked.channelUrl, { register: false, ownerUserId: tracked.ownerUserId });
      await markTrackedChannel(tracked.ownerUserId, tracked.channelId, undefined, tracked.platform);
      summary.succeeded += 1;
      stats.itemsIngested += result.profile.contents.length;
      summary.channels.push({ channelId: result.channel.channelId, ok: true, message: "capture enregistrée" });
    } catch (error) {
      const message = error instanceof Error ? error.message : "Erreur inconnue";
      await markTrackedChannel(tracked.ownerUserId, tracked.channelId, message, tracked.platform);
      summary.failed += 1;
      stats.errorCount += 1;
      stats.lastError = message;
      summary.channels.push({ channelId: tracked.channelId, ok: false, message });
    }
    platformStats.set(platform, stats);
  }

  const finishedAt = new Date().toISOString();
  const entries = platformStats.size
    ? [...platformStats.entries()]
    : ([["youtube", { channelsChecked: 0, itemsIngested: 0, errorCount: 0, lastError: null }]] as Array<[Platform, { channelsChecked: number; itemsIngested: number; errorCount: number; lastError: string | null }]>);

  for (const [platform, stats] of entries) {
    await recordCronRun({
      startedAt,
      finishedAt,
      platform,
      channelsChecked: stats.channelsChecked,
      itemsIngested: stats.itemsIngested,
      errorCount: stats.errorCount,
      lastError: stats.lastError,
    });
  }

  return summary;
}
