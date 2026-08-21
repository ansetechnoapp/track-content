import type { ChannelComparison, KeywordResearch, VideoAnalysisReport } from "../../domain/insights";
import type { Platform } from "../../domain/platform";
import type { ContentIdea, IdeaStatus } from "../../domain/ideas";
import type { ChangeEvent } from "../../lib/change-events";

export async function compareChannels(channelIds: string[], platform: Platform = "youtube"): Promise<ChannelComparison> {
  const response = await fetch("/api/compare", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ channelIds, platform }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La comparaison est indisponible."));
  return payload as ChannelComparison;
}

export async function searchKeywords(query: string, channelIds: string[], kind: "keywords" | "trends" = "keywords", platform: Platform = "youtube"): Promise<KeywordResearch> {
  const response = await fetch(`/api/research/${kind}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ query, channelIds, platform, language: "fr" }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La recherche est indisponible."));
  return payload as KeywordResearch;
}

export async function generateContentIdeas(query: string, channelIds: string[], platform: Platform, audience = "", channelKey?: string): Promise<ContentIdea[]> {
  const response = await fetch("/api/ideas", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ query, channelIds, platform, audience, channelKey }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La génération d’idées est indisponible."));
  if (!isRecord(payload) || !Array.isArray(payload.ideas)) throw new Error("La réponse des idées est incomplète.");
  return payload.ideas as ContentIdea[];
}

export async function fetchContentIdeas(platform?: Platform): Promise<ContentIdea[]> {
  const response = await fetch(`/api/ideas${platform ? `?platform=${platform}` : ""}`, { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "Les idées sont indisponibles."));
  return isRecord(payload) && Array.isArray(payload.ideas) ? payload.ideas as ContentIdea[] : [];
}

export async function updateContentIdeaStatus(ideaId: number, status: IdeaStatus): Promise<ContentIdea> {
  const response = await fetch(`/api/ideas/${ideaId}`, { method: "PATCH", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ status }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok || !isRecord(payload) || !isRecord(payload.idea)) throw new Error(readError(payload, "La mise à jour de l’idée a échoué."));
  return payload.idea as ContentIdea;
}

export async function fetchResearchHistory(platform?: Platform): Promise<KeywordResearch[]> {
  const response = await fetch(`/api/research/history${platform ? `?platform=${platform}` : ""}`, { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok || !isRecord(payload) || !Array.isArray(payload.searches)) throw new Error(readError(payload, "L’historique est indisponible."));
  return payload.searches as KeywordResearch[];
}

export async function analyzeVideo(url: string): Promise<VideoAnalysisReport> {
  const response = await fetch("/api/videos/analyze", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ url }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "L’analyse vidéo est indisponible."));
  if (!isRecord(payload) || !isRecord(payload.report)) throw new Error("Le rapport vidéo est incomplet.");
  return payload.report as VideoAnalysisReport;
}

export type ChannelAuditResponse = {
  platform: Platform;
  channelId: string;
  channelName: string;
  handle: string;
  url: string;
  capturedAt: string;
  audit: {
    titleAverageLength: number | null;
    titleQuestionShare: number;
    titleNumberShare: number;
    shortShare: number | null;
    medianViews: number | null;
    viewsPerSubscriber: number | null;
    recentThemes: string[];
    repeatedTerms: string[];
    flags: Array<{ label: string; detail: string; tone: string }>;
    averageDurationSeconds?: number | null;
    topPerformers?: string[];
    underperformers?: string[];
    opportunities?: string[];
  };
  sourceNote: string;
};

export async function fetchChannelAudit(channelId: string, platform: Platform): Promise<ChannelAuditResponse> {
  const response = await fetch(`/api/audits/channel?channelId=${encodeURIComponent(channelId)}&platform=${platform}`, { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok || !isRecord(payload)) throw new Error(readError(payload, "L’audit est indisponible."));
  return payload as ChannelAuditResponse;
}

export async function fetchAlerts(): Promise<ChangeEvent[]> {
  const response = await fetch("/api/alerts", { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok || !isRecord(payload) || !Array.isArray(payload.events)) throw new Error(readError(payload, "Les alertes sont indisponibles."));
  return payload.events as ChangeEvent[];
}

export async function markAlertsRead(ids: number[] = []): Promise<void> {
  await fetch("/api/alerts", { method: "PATCH", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ ids }), cache: "no-store" });
}

async function readJson(response: Response): Promise<unknown> {
  try { return await response.json(); } catch { return null; }
}

function readError(payload: unknown, fallback: string): string {
  return isRecord(payload) && typeof payload.error === "string" ? payload.error : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object";
}
