import { saveSnapshot } from "../lib/snapshots";
import { registerTrackedChannel } from "../lib/tracked-channels";
import { saveObservedVideos } from "../lib/observed-videos";
import { normalizeChannelUrl, trackChannel } from "../lib/youtube";

export async function collectChannel(rawUrl: string, options: { register?: boolean; ownerUserId?: string } = {}) {
  if (!options.ownerUserId) throw new Error("Un utilisateur authentifié est requis pour enregistrer une collecte.");
  const normalizedUrl = normalizeChannelUrl(rawUrl);
  const channel = await trackChannel(normalizedUrl);
  const snapshot = await saveSnapshot({
    ownerUserId: options.ownerUserId,
    channelId: channel.channelId,
    channelUrl: channel.url,
    channelName: channel.name,
    capturedAt: channel.capturedAt,
    subscriberCount: channel.subscriberCount,
    videoCount: channel.videoCount,
    totalViews: channel.totalViews,
    subscribers: channel.subscribers,
  });
  await saveObservedVideos(options.ownerUserId, channel.channelId, channel.videos);

  if (options.register !== false) {
    await registerTrackedChannel(options.ownerUserId, {
      channelId: channel.channelId,
      channelUrl: channel.url,
      channelName: channel.name,
    });
  }

  return { channel, snapshot };
}
