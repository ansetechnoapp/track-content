import type { ContentProductionProject } from "../domain/content-production";

export type ProjectDossierIdentity = { projectId: string; draftId: string };

export function readProjectDossierIdentity(info: unknown): ProjectDossierIdentity | null {
  if (typeof info !== "string") return null;
  const projectId = info.match(/^- Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`\s*$/m)?.[1]?.trim() || "";
  const draftId = info.match(/^- Identifiant CapCut \(`draftId`\)\s*:\s*`([^`]+)`\s*$/m)?.[1]?.trim() || "";
  return projectId ? { projectId, draftId } : null;
}

export function projectDossierMatchesOwnerProject(
  identity: ProjectDossierIdentity | null,
  project: ContentProductionProject | null | undefined,
): project is ContentProductionProject {
  if (!identity || !project || identity.projectId !== project.projectId) return false;
  if (!identity.draftId) return true;
  return project.capcutDrafts.length === 1 && project.capcutDrafts[0]?.draftId === identity.draftId;
}
