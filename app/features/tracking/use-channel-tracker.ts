"use client";

import { useCallback, useEffect, useState } from "react";
import type { ChannelData } from "../../domain/channel";
import type { Snapshot } from "../../lib/snapshots";
import { useChannelHistoryQuery, useTrackChannelMutation, useTrackedChannelsQuery } from "../../store/api";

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
  const [channelUrl, setChannelUrl] = useState("");
  const [message, setMessage] = useState("Saisissez un lien pour analyser une chaîne");
  const { data: trackedChannels = [], refetch: refetchTrackedChannels } = useTrackedChannelsQuery();
  const [trackChannel, channelQuery] = useTrackChannelMutation();
  const historyQuery = useChannelHistoryQuery(
    { channelId: data.channelId, platform: data.platform || "youtube" },
    { skip: !data.channelId },
  );
  const reloadWatchlist = useCallback(async () => {
    await refetchTrackedChannels();
  }, [refetchTrackedChannels]);

  useEffect(() => {
    const result = channelQuery.data;
    if (!result) return;
    // The mutation result intentionally hydrates this local view model.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setData(result.channel);
    setChannelUrl(result.channel.url);
    setHistory([result.snapshot]);
    setMessage(`Mis à jour ${formatAgeFromNow(result.channel.capturedAt)} · source publique ${result.channel.platform === "tiktok" ? "TikTok" : "YouTube"}`);
    void reloadWatchlist();
  }, [channelQuery.data, reloadWatchlist]);

  useEffect(() => {
    const remote = historyQuery.data;
    if (!remote) return;
    // Remote history intentionally replaces the local view model after the query resolves.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setHistory((current) => remote.length ? remote : current);
  }, [historyQuery.data]);

  useEffect(() => {
    if (!channelQuery.error) return;
    // The error message is derived from an asynchronous query result.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setMessage(readQueryError(channelQuery.error));
  }, [channelQuery.error]);

  const refresh = useCallback(async (url: string) => {
    const trimmedUrl = url.trim();
    if (!trimmedUrl) {
      setMessage("Ajoutez une URL YouTube ou un @handle.");
      return;
    }

    setMessage("Lecture des informations publiques YouTube…");
    void trackChannel(trimmedUrl);
  }, [trackChannel]);

  return { data, history, trackedChannels, channelUrl, setChannelUrl, loading: channelQuery.isLoading, message, refresh, reloadWatchlist };
}

function readQueryError(error: unknown): string {
  if (typeof error === "object" && error && "data" in error) {
    const data = (error as { data?: { error?: string } }).data;
    if (data?.error) return data.error;
  }
  return "La mise à jour a échoué.";
}

function formatAgeFromNow(value: string): string {
  const timestamp = new Date(value).getTime();
  if (!Number.isFinite(timestamp)) return "à l’instant";
  const days = Math.max(0, Math.floor((Date.now() - timestamp) / 86400000));
  return days === 0 ? "à l’instant" : `il y a ${days} jour${days > 1 ? "s" : ""}`;
}
