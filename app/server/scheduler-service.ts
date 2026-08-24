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
  const trackedChannels = await listTrackedChannels();
  const summary: ScheduleRunSummary = {
    ranAt: new Date().toISOString(),
    attempted: trackedChannels.length,
    succeeded: 0,
    failed: 0,
    channels: [],
  };

  for (const tracked of trackedChannels) {
    try {
      const result = tracked.platform === "tiktok"
        ? await collectChannel(tracked.channelUrl, { register: false, ownerUserId: tracked.ownerUserId, platform: tracked.platform })
        : await collectChannel(tracked.channelUrl, { register: false, ownerUserId: tracked.ownerUserId });
      await markTrackedChannel(tracked.ownerUserId, tracked.channelId, undefined, tracked.platform);
      summary.succeeded += 1;
      summary.channels.push({ channelId: result.channel.channelId, ok: true, message: "capture enregistrée" });
    } catch (error) {
      const message = error instanceof Error ? error.message : "Erreur inconnue";
      await markTrackedChannel(tracked.ownerUserId, tracked.channelId, message, tracked.platform);
      summary.failed += 1;
      summary.channels.push({ channelId: tracked.channelId, ok: false, message });
    }
  }

  return summary;
}
