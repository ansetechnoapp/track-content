"use client";

import { useCallback, useState } from "react";
import type { ChannelData } from "../../domain/channel";
import type { TrackedChannel } from "../../lib/tracked-channels";
import type { Snapshot } from "../../lib/snapshots";
import { fetchChannelHistory, fetchTrackedChannel, fetchTrackedChannels } from "./api-client";

const EMPTY_CHANNEL: ChannelData = {
  platform: "youtube",
  channelId: "",
  url: "",
  name: "Aucune chaîne sélectionnée",
  handle: "",
  description: "Saisissez une URL YouTube ou TikTok pour commencer.",
  avatar: "",
  subscribers: "—",
  subscriberCount: null,
  videoCount: null,
  totalViews: null,
  joinedDate: "",
  country: "",
  lastUploadAt: null,
  postsLast30Days: 0,
  postsLast90Days: 0,
  averageDaysBetweenUploads: null,
  postingFrequency: "—",
  links: [],
  themes: [],
  keywords: [],
  videos: [],
  performance: { sampleSize: 0, averageViews: null, averageLikes: null, averageComments: null, likeRate: null },
  capturedAt: "",
  sourceNote: "Aucune chaîne analysée.",
};

export function useChannelTracker() {
  const [data, setData] = useState<ChannelData>(EMPTY_CHANNEL);
  const [history, setHistory] = useState<Snapshot[]>([]);
  const [trackedChannels, setTrackedChannels] = useState<TrackedChannel[]>([]);
  const [channelUrl, setChannelUrl] = useState("");
  const [loading, setLoading] = useState(false);
  const [message, setMessage] = useState("Saisissez un lien pour analyser une chaîne");

  const reloadWatchlist = useCallback(async () => {
    try { setTrackedChannels(await fetchTrackedChannels()); } catch { /* The current channel can still be used offline. */ }
  }, []);

  const refresh = useCallback(async (url: string) => {
    const trimmedUrl = url.trim();
    if (!trimmedUrl) {
      setMessage("Ajoutez une URL YouTube ou un @handle.");
      return;
    }

    setLoading(true);
    setMessage("Lecture des informations publiques YouTube…");
    try {
      const result = await fetchTrackedChannel(trimmedUrl);
      setData(result.channel);
      setChannelUrl(result.channel.url);
      setMessage(`Mis à jour ${formatAgeFromNow(result.channel.capturedAt)} · source publique YouTube`);

      try {
        const remote = await fetchChannelHistory(result.channel.channelId, result.channel.platform || "youtube");
        setHistory(remote.length ? remote : [result.snapshot]);
      } catch {
        setHistory((current) => current.some((item) => item.capturedAt === result.snapshot.capturedAt) ? current : [...current, result.snapshot].slice(-90));
      }
      try {
        await reloadWatchlist();
      } catch {
        setTrackedChannels((current) => current.some((item) => item.channelId === result.channel.channelId) ? current : [...current, {
          id: 0,
          ownerUserId: "local",
          platform: result.channel.platform || "youtube",
          channelId: result.channel.channelId,
          channelUrl: result.channel.url,
          channelName: result.channel.name,
          groupName: null,
          notes: null,
          tags: [],
          enabled: true,
          createdAt: result.channel.capturedAt,
          updatedAt: result.channel.capturedAt,
          lastTrackedAt: result.channel.capturedAt,
          lastError: null,
        }]);
      }
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "La mise à jour a échoué.");
    } finally {
      setLoading(false);
    }
  }, [reloadWatchlist]);

  return { data, history, trackedChannels, channelUrl, setChannelUrl, loading, message, refresh, reloadWatchlist };
}

function formatAgeFromNow(value: string): string {
  const timestamp = new Date(value).getTime();
  if (!Number.isFinite(timestamp)) return "à l’instant";
  const days = Math.max(0, Math.floor((Date.now() - timestamp) / 86400000));
  return days === 0 ? "à l’instant" : `il y a ${days} jour${days > 1 ? "s" : ""}`;
}
