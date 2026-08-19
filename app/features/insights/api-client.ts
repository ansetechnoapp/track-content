import type { ChannelComparison, KeywordResearch, VideoAnalysisReport } from "../../domain/insights";

export async function compareChannels(channelIds: string[]): Promise<ChannelComparison> {
  const response = await fetch("/api/compare", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ channelIds }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La comparaison est indisponible."));
  return payload as ChannelComparison;
}

export async function searchKeywords(query: string, channelIds: string[], kind: "keywords" | "trends" = "keywords"): Promise<KeywordResearch> {
  const response = await fetch(`/api/research/${kind}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ query, channelIds }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La recherche est indisponible."));
  return payload as KeywordResearch;
}

export async function analyzeVideo(url: string): Promise<VideoAnalysisReport> {
  const response = await fetch("/api/videos/analyze", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ url }), cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "L’analyse vidéo est indisponible."));
  if (!isRecord(payload) || !isRecord(payload.report)) throw new Error("Le rapport vidéo est incomplet.");
  return payload.report as VideoAnalysisReport;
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

