import type { Platform, PublicProfile } from "../domain/platform";
import { recordChangeEvents, type ChangeEvent } from "../lib/change-events";
import { saveObservedVideos } from "../lib/observed-videos";
import { compareSnapshots, getLatestSnapshot, saveSnapshot } from "../lib/snapshots";
import { registerTrackedChannel } from "../lib/tracked-channels";
import { publicProfileToChannelData, trackPublicProfile } from "../lib/platform-adapters";

export type CollectionResult = {
  platform: Platform;
  profile: PublicProfile;
  channel: ReturnType<typeof publicProfileToChannelData>;
  snapshot: Awaited<ReturnType<typeof saveSnapshot>>;
  delta: ReturnType<typeof compareSnapshots>;
  events: Array<Omit<ChangeEvent, "id" | "createdAt" | "readAt">>;
};

export async function collectChannel(rawUrl: string, options: { register?: boolean; ownerUserId?: string; platform?: Platform } = {}): Promise<CollectionResult> {
  if (!options.ownerUserId) throw new Error("Un utilisateur authentifié est requis pour enregistrer une collecte.");
  const profile = await trackPublicProfile(rawUrl, options.platform);
  const previous = await getLatestSnapshot(options.ownerUserId, profile.profileId, profile.platform);
  const snapshot = await saveSnapshot({
    ownerUserId: options.ownerUserId,
    platform: profile.platform,
    channelId: profile.profileId,
    channelUrl: profile.profileUrl,
    channelName: profile.name,
    capturedAt: profile.capturedAt,
    subscriberCount: profile.followers,
    videoCount: profile.totalVideos,
    totalViews: profile.totalViews,
    subscribers: profile.followersText,
  });
  await saveObservedVideos(options.ownerUserId, profile.profileId, profile.contents, profile.platform, profile.capturedAt);

  if (options.register !== false) {
    await registerTrackedChannel(options.ownerUserId, {
      platform: profile.platform,
      channelId: profile.profileId,
      channelUrl: profile.profileUrl,
      channelName: profile.name,
    });
  }

  const delta = compareSnapshots(previous, snapshot);
  const events = buildEvents(options.ownerUserId, profile, previous, delta);
  await recordChangeEvents(events);
  return { platform: profile.platform, profile, channel: publicProfileToChannelData(profile), snapshot, delta, events };
}
function buildEvents(ownerUserId: string, profile: PublicProfile, previous: Awaited<ReturnType<typeof getLatestSnapshot>>, delta: ReturnType<typeof compareSnapshots>): Array<Omit<ChangeEvent, "id" | "createdAt" | "readAt">> {
  const base = { ownerUserId, platform: profile.platform, profileId: profile.profileId, profileName: profile.name };
  const events: Array<Omit<ChangeEvent, "id" | "createdAt" | "readAt">> = [];
  if (previous && delta.subscriberDelta !== null && Math.abs(delta.subscriberDelta) > 0) {
    events.push({ ...base, kind: "follower_change", title: "Évolution de l’audience", detail: `${delta.subscriberDelta > 0 ? "+" : ""}${delta.subscriberDelta} abonné(s) depuis la dernière capture.` });
  }
  if (previous && delta.viewDelta !== null && previous.totalViews && delta.viewDelta > previous.totalViews * 0.05) {
    events.push({ ...base, kind: "view_spike", title: "Hausse des vues cumulées", detail: `Environ +${delta.viewDelta.toLocaleString("fr-FR")} vue(s) depuis la dernière capture.` });
  }
  const newContents = previous ? profile.contents.filter((content) => content.publishedAt && Date.parse(content.publishedAt) > Date.parse(previous.capturedAt)) : [];
  for (const content of newContents.slice(0, 5)) {
    events.push({ ...base, kind: "new_content", title: "Nouvelle publication", detail: content.title });
  }
  if (previous && delta.videoDelta !== null && delta.videoDelta !== 0) {
    events.push({ ...base, kind: "format_change", title: "Nombre de publications modifié", detail: `${delta.videoDelta > 0 ? "+" : ""}${delta.videoDelta} vidéo(s) déclarée(s).` });
  }
  return events;
}
