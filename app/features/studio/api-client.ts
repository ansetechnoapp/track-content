import type { ContentIdea } from "../../domain/ideas";
import type { RightsStatus, StudioPlan, StudioProjectSummary } from "../../domain/studio";

export async function createStudioPlan(input: { url: string; rightsStatus: RightsStatus; rightsNote: string; niche: string; audience: string; ideaContext?: Pick<ContentIdea, "title" | "angle" | "promise" | "format"> }): Promise<StudioPlan> {
  const response = await fetch("/api/studio/plan", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(input),
    cache: "no-store",
  });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La préparation du projet est indisponible."));
  if (!isRecord(payload) || !isRecord(payload.plan)) throw new Error("Le projet généré est incomplet.");
  return payload.plan as StudioPlan;
}

export async function listStudioProjects(): Promise<StudioProjectSummary[]> {
  const response = await fetch("/api/studio/projects", { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "La bibliothèque Studio est indisponible."));
  if (!isRecord(payload) || !Array.isArray(payload.projects)) throw new Error("La bibliothèque Studio est incomplète.");
  return payload.projects as StudioProjectSummary[];
}

export async function getStudioProject(projectId: string): Promise<StudioPlan> {
  const response = await fetch(`/api/studio/projects/${encodeURIComponent(projectId)}`, { cache: "no-store" });
  const payload = await readJson(response);
  if (!response.ok) throw new Error(readError(payload, "Le projet Studio est indisponible."));
  if (!isRecord(payload) || !isRecord(payload.plan)) throw new Error("Le projet Studio est incomplet.");
  return payload.plan as StudioPlan;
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
