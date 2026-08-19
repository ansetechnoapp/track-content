import type { KeywordResearch, KeywordResult } from "../domain/insights";
import { listTrackedChannels } from "../lib/tracked-channels";
import { trackChannel } from "../lib/youtube";
import { tokenize } from "./public-analysis-service";

type RuntimeEnv = { DB?: D1Database };
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) {
    runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  }
  return (await runtimeEnvPromise).DB;
}

export async function researchKeywords(ownerUserId: string, query: string, selectedChannelIds: string[] = []): Promise<KeywordResearch> {
  const normalizedQuery = query.trim();
  if (!normalizedQuery) throw new Error("Saisissez un sujet ou un mot-clé.");
  const tracked = await listTrackedChannels(ownerUserId);
  const selected = selectedChannelIds.length ? tracked.filter((channel) => selectedChannelIds.includes(channel.channelId)) : tracked;
  if (!selected.length) throw new Error("Ajoutez au moins une chaîne à votre watchlist.");

  const termCounts = new Map<string, { frequency: number; recentFrequency: number; channels: Set<string>; source: "titres" | "descriptions" }>();
  for (const trackedChannel of selected) {
    try {
      const channel = await trackChannel(trackedChannel.channelUrl);
      for (const video of channel.videos) {
        const isRecent = Date.now() - Date.parse(video.publishedAt) <= 30 * 86400000;
        const titleTerms = tokenize(video.title);
        const descriptionTerms = tokenize(video.description);
        for (const term of [...titleTerms, ...descriptionTerms]) {
          if (!term.includes(normalizedQuery.toLocaleLowerCase()) && !normalizedQuery.toLocaleLowerCase().includes(term)) continue;
          const current = termCounts.get(term) || { frequency: 0, recentFrequency: 0, channels: new Set<string>(), source: titleTerms.includes(term) ? "titres" : "descriptions" as const };
          current.frequency += 1;
          if (isRecent) current.recentFrequency += 1;
          current.channels.add(channel.channelId);
          if (titleTerms.includes(term)) current.source = "titres";
          termCounts.set(term, current);
        }
      }
      for (const term of tokenize(`${channel.description} ${channel.keywords.join(" ")}`)) {
        if (!term.includes(normalizedQuery.toLocaleLowerCase()) && !normalizedQuery.toLocaleLowerCase().includes(term)) continue;
        const current = termCounts.get(term) || { frequency: 0, recentFrequency: 0, channels: new Set<string>(), source: "descriptions" as const };
        current.frequency += 1;
        current.channels.add(channel.channelId);
        current.source = "descriptions";
        termCounts.set(term, current);
      }
    } catch {
      // One unavailable public channel should not cancel the whole research.
    }
  }

  const suggestions = await fetchYouTubeSuggestions(normalizedQuery);
  const results: KeywordResult[] = [...termCounts.entries()]
    .sort((a, b) => b[1].frequency - a[1].frequency)
    .slice(0, 30)
    .map(([term, data]) => ({
      term,
      frequency: data.frequency,
      channelCount: data.channels.size,
      recentFrequency: data.recentFrequency,
      trend: data.recentFrequency > data.frequency / 2 ? "en hausse" : data.recentFrequency ? "stable" : "à surveiller",
      source: data.source,
    }));

  for (const suggestion of suggestions) {
    if (!results.some((result) => result.term === suggestion)) {
      results.push({ term: suggestion, frequency: 0, channelCount: 0, recentFrequency: 0, trend: "à surveiller", source: "suggestion YouTube" });
    }
  }

  const result: KeywordResearch = {
    query: normalizedQuery,
    capturedAt: new Date().toISOString(),
    results: results.slice(0, 40),
    suggestions,
    selectedChannelIds: selected.map((channel) => channel.channelId),
    googleTrendsUrl: `https://trends.google.com/trends/explore?hl=fr&q=${encodeURIComponent(normalizedQuery)}`,
    sourceNote: "Signaux relatifs calculés à partir des titres, descriptions, mots-clés publics et suggestions YouTube. Aucun volume de recherche exact n’est inventé.",
  };
  await saveResearch(ownerUserId, "keywords", result);
  return result;
}

export async function researchTrends(ownerUserId: string, query: string, selectedChannelIds: string[] = []): Promise<KeywordResearch> {
  const result = await researchKeywords(ownerUserId, query, selectedChannelIds);
  return { ...result, sourceNote: `${result.sourceNote} Google Trends est fourni comme exploration complémentaire et peut nécessiter une consultation directe.` };
}

async function fetchYouTubeSuggestions(query: string): Promise<string[]> {
  try {
    const response = await fetch(`https://suggestqueries.google.com/complete/search?client=youtube&ds=yt&q=${encodeURIComponent(query)}`, { signal: AbortSignal.timeout(8000) });
    if (!response.ok) return [];
    const text = await response.text();
    const jsonText = text.startsWith("(") ? text.slice(1, text.lastIndexOf(")")) : text;
    const payload = JSON.parse(jsonText) as unknown;
    if (!Array.isArray(payload) || !Array.isArray(payload[1])) return [];
    return payload[1].map((item) => Array.isArray(item) ? item[0] : null).filter((item): item is string => typeof item === "string").slice(0, 10);
  } catch {
    return [];
  }
}

async function saveResearch(ownerUserId: string, kind: string, result: KeywordResearch): Promise<void> {
  const db = await database();
  if (!db) return;
  await db.prepare(`CREATE TABLE IF NOT EXISTS research_queries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_user_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    query TEXT NOT NULL,
    region TEXT,
    language TEXT,
    result_json TEXT NOT NULL,
    captured_at TEXT NOT NULL
  )`).run();
  await db.prepare(`INSERT INTO research_queries (owner_user_id, kind, query, language, result_json, captured_at)
    VALUES (?, ?, ?, ?, ?, ?)`)
    .bind(ownerUserId, kind, result.query, "fr", JSON.stringify(result), result.capturedAt)
    .run();
}
