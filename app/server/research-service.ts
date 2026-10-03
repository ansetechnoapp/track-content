import type { KeywordResearch, KeywordResult } from "../domain/insights";
import type { Platform } from "../domain/platform";
import { ClientRequestError } from "../domain/errors";
import { listTrackedChannels } from "../lib/tracked-channels";
import { trackPublicProfile } from "../lib/platform-adapters";
import { tokenize } from "./public-analysis-service";

type RuntimeEnv = { DB?: D1Database };
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

type ResearchOptions = { platform?: Platform; region?: string; language?: string; mode?: "keywords" | "trends" };

export async function researchKeywords(ownerUserId: string, query: string, selectedChannelIds: string[] = [], options: ResearchOptions = {}): Promise<KeywordResearch> {
  return research(ownerUserId, query, selectedChannelIds, { ...options, mode: "keywords" });
}

export async function researchTrends(ownerUserId: string, query: string, selectedChannelIds: string[] = [], options: ResearchOptions = {}): Promise<KeywordResearch> {
  return research(ownerUserId, query, selectedChannelIds, { ...options, mode: "trends" });
}

export async function listResearchHistory(ownerUserId: string, platform?: Platform): Promise<KeywordResearch[]> {
  const db = await database();
  if (!db) return [];
  await ensureSchema(db);
  const result = await db.prepare(`SELECT result_json as resultJson FROM research_queries WHERE owner_user_id = ? AND (? IS NULL OR platform = ?) ORDER BY captured_at DESC LIMIT 50`)
    .bind(ownerUserId, platform ?? null, platform ?? null).all<{ resultJson: string }>();
  return result.results.flatMap((row) => { try { return [JSON.parse(row.resultJson) as KeywordResearch]; } catch { return []; } });
}

async function research(ownerUserId: string, rawQuery: string, selectedChannelIds: string[], options: ResearchOptions): Promise<KeywordResearch> {
  const query = rawQuery.trim();
  if (!query) throw new ClientRequestError("Saisissez un sujet ou un mot-clé.");
  const platform = options.platform || "youtube";
  const tracked = (await listTrackedChannels(ownerUserId)).filter((channel) => channel.platform === platform && (!selectedChannelIds.length || selectedChannelIds.includes(channel.channelId)));
  if (!tracked.length) throw new ClientRequestError("Ajoutez au moins un profil de la plateforme sélectionnée à votre watchlist.", 422);
  const profiles = await Promise.all(tracked.slice(0, 10).map(async (trackedChannel) => {
    try { return await trackPublicProfile(trackedChannel.channelUrl, platform); } catch { return null; }
  }));
  const available = profiles.filter((profile): profile is NonNullable<typeof profile> => Boolean(profile));
  if (!available.length) throw new Error("Aucun profil public n’a pu être lu pour cette recherche.");
  const normalizedQuery = query.toLocaleLowerCase();
  const buckets = new Map<string, { frequency: number; recentFrequency: number; profileIds: Set<string>; source: KeywordResult["source"] }>();
  for (const profile of available) {
    for (const content of profile.contents) {
      const recent = content.publishedAt ? Date.now() - Date.parse(content.publishedAt) <= 30 * 86400000 : false;
      const titleTerms = collectPhrases(content.title);
      const descriptionTerms = collectPhrases(content.description);
      const hashtags = content.hashtags;
      const entries: Array<{ terms: string[]; source: KeywordResult["source"] }> = [
        { terms: titleTerms, source: "titres" },
        { terms: descriptionTerms, source: "descriptions" },
        { terms: hashtags, source: "hashtags" },
      ];
      for (const entry of entries) {
        for (const candidate of entry.terms) {
          if (!candidate.includes(normalizedQuery) && !normalizedQuery.includes(candidate)) continue;
          const current = buckets.get(candidate) || { frequency: 0, recentFrequency: 0, profileIds: new Set<string>(), source: entry.source };
          current.frequency += 1;
          if (recent) current.recentFrequency += 1;
          current.profileIds.add(profile.profileId);
          if (entry.source === "titres" || current.source === "suggestion YouTube") current.source = entry.source;
          buckets.set(candidate, current);
        }
      }
    }
    for (const candidate of collectPhrases(`${profile.description} ${profile.keywords.join(" ")} ${profile.themes.join(" ")}`)) {
      if (!candidate.includes(normalizedQuery) && !normalizedQuery.includes(candidate)) continue;
      const current = buckets.get(candidate) || { frequency: 0, recentFrequency: 0, profileIds: new Set<string>(), source: "descriptions" as const };
      current.frequency += 1;
      current.profileIds.add(profile.profileId);
      buckets.set(candidate, current);
    }
  }
  const suggestions = platform === "youtube" ? await fetchYouTubeSuggestions(query) : [];
  for (const suggestion of suggestions) {
    if (!buckets.has(suggestion)) buckets.set(suggestion, { frequency: 0, recentFrequency: 0, profileIds: new Set(), source: "suggestion YouTube" });
  }
  const results = [...buckets.entries()].sort((left, right) => {
    const leftScore = left[1].recentFrequency * 2 + left[1].frequency;
    const rightScore = right[1].recentFrequency * 2 + right[1].frequency;
    return rightScore - leftScore;
  }).slice(0, 40).map(([term, data]) => {
    const trend: KeywordResult["trend"] = options.mode === "trends"
      ? data.recentFrequency > 0 && data.recentFrequency >= Math.max(1, data.frequency / 2) ? "en hausse" : data.recentFrequency ? "stable" : "à surveiller"
      : data.recentFrequency > data.frequency / 2 ? "en hausse" : data.recentFrequency ? "stable" : "à surveiller";
    return { term, frequency: data.frequency, channelCount: data.profileIds.size, recentFrequency: data.recentFrequency, trend, source: data.source, profileIds: [...data.profileIds], confidence: data.profileIds.size >= 3 ? "forte" : data.profileIds.size >= 2 ? "moyenne" : "faible", phraseType: classifyPhrase(term) } satisfies KeywordResult;
  });
  const capturedAt = new Date().toISOString();
  const result: KeywordResearch = {
    platform, mode: options.mode || "keywords", query, capturedAt, results, suggestions,
    selectedChannelIds: available.map((profile) => profile.profileId),
    googleTrendsUrl: `https://trends.google.com/trends/explore?hl=${encodeURIComponent(options.language || "fr")}&q=${encodeURIComponent(query)}`,
    sourceNote: `${options.mode === "trends" ? "Tendance relative" : "Recherche de signaux"} calculée à partir des publications publiques, thèmes, mots-clés, hashtags et suggestions disponibles. Aucun volume exact n’est inventé.`,
    region: options.region || null,
    language: options.language || "fr",
  };
  await saveResearch(ownerUserId, result);
  return result;
}

function collectPhrases(text: string): string[] {
  const words = tokenize(text).filter((word) => word.length >= 3);
  const phrases = [...words];
  for (let size = 2; size <= 3; size += 1) for (let index = 0; index <= words.length - size; index += 1) phrases.push(words.slice(index, index + size).join(" "));
  return [...new Set(phrases)].filter((phrase) => phrase.length >= 3);
}

function classifyPhrase(term: string): KeywordResult["phraseType"] {
  if (/comment|pourquoi|guide|tutoriel|apprendre|débutant/i.test(term)) return "intention";
  if (/short|shorts|astuce|comparatif|test|liste|erreur/i.test(term)) return "format";
  if (/meilleur|réussir|éviter|gagner|comprendre|résultat/i.test(term)) return "promesse";
  return "sujet";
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
  } catch { return []; }
}

async function saveResearch(ownerUserId: string, result: KeywordResearch): Promise<void> {
  const db = await database();
  if (!db) return;
  await ensureSchema(db);
  await db.prepare(`INSERT INTO research_queries (owner_user_id, platform, kind, query, region, language, result_json, captured_at)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?)`)
    .bind(ownerUserId, result.platform || "youtube", result.mode || "keywords", result.query, result.region, result.language, JSON.stringify(result), result.capturedAt).run();
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.prepare(`CREATE TABLE IF NOT EXISTS research_queries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_user_id TEXT NOT NULL,
    platform TEXT NOT NULL DEFAULT 'youtube',
    kind TEXT NOT NULL,
    query TEXT NOT NULL,
    region TEXT,
    language TEXT,
    result_json TEXT NOT NULL,
    captured_at TEXT NOT NULL
  )`).run();
  const columns = await db.prepare("PRAGMA table_info(research_queries)").all<{ name: string }>();
  if (!columns.results.some((column) => column.name === "platform")) await db.prepare("ALTER TABLE research_queries ADD COLUMN platform TEXT NOT NULL DEFAULT 'youtube'").run();
  await db.prepare("CREATE INDEX IF NOT EXISTS idx_research_queries_owner_captured ON research_queries (owner_user_id, captured_at DESC)").run();
}
