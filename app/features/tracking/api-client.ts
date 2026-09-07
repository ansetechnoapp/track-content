import type { ChannelData } from "../../domain/channel";
import type { Platform } from "../../domain/platform";
import type { TrackedChannel } from "../../lib/tracked-channels";
import type { Snapshot } from "../../lib/snapshots";

export type TrackChannelResponse = {
  channel: ChannelData;
  snapshot: Snapshot;
};

export async function fetchTrackedChannel(url: string): Promise<TrackChannelResponse> {
  const response = await fetch("/api/track", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ url }),
  });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "Impossible de lire cette chaîne."));
  if (!isRecord(payload) || !isRecord(payload.channel) || !isRecord(payload.snapshot)) {
    throw new Error("La réponse du serveur est incomplète.");
  }
  return payload as unknown as TrackChannelResponse;
}

export async function fetchChannelHistory(channelId: string, platform: Platform = "youtube"): Promise<Snapshot[]> {
  const response = await fetch(`/api/history?channelId=${encodeURIComponent(channelId)}&platform=${platform}`, { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "L’historique est indisponible."));
  if (!isRecord(payload) || !Array.isArray(payload.snapshots)) return [];
  return payload.snapshots.filter(isRecord) as unknown as Snapshot[];
}

export async function fetchTrackedChannels(): Promise<TrackedChannel[]> {
  const response = await fetch("/api/channels", { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La liste des chaînes est indisponible."));
  if (!isRecord(payload) || !Array.isArray(payload.channels)) return [];
  return payload.channels.filter(isRecord) as unknown as TrackedChannel[];
}

async function readJson(response: Response): Promise<unknown> {
  try {
    return await response.json();
  } catch {
    return null;
  }
}

function readError(payload: unknown, fallback: string): string {
  return isRecord(payload) && typeof payload.error === "string" ? payload.error : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object";
}
