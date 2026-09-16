import { activeCapCutLinkRequirementError } from "../domain/content-production";
import { ProductionError } from "../domain/production-workflow";
import { getContentProductionProject } from "./content-production-project-service";

export type StudioContentProjectRef = {
  projectId: string;
  ownerId: string;
  title: string;
  capcutDraftId: string;
};

/**
 * Résout un projet Studio de production (table D1 content_production_projects)
 * pour les outils /tools. C'est le seul magasin réel des projets actifs de
 * l'espace de travail ; l'ancienne table studio_projects (flux de plan Studio)
 * n'y est plus écrite, ce qui provoquait un 404 sur les outils.
 * Retourne null si le projet est introuvable ou n'appartient pas à
 * l'utilisateur, et lève 422 si le projet actif viole l'invariant de liaison
 * CapCut (règle projet : exactement un draftId, titre identique).
 */
export async function getStudioContentProject(
  ownerUserId: string,
  projectId: string,
): Promise<StudioContentProjectRef | null> {
  const requested = String(projectId || "").trim();
  if (!requested) return null;
  const project = await getContentProductionProject(ownerUserId, requested);
  if (!project) return null;
  const linkError = activeCapCutLinkRequirementError(project);
  if (linkError) throw new ProductionError(linkError, 422);
  return {
    projectId: project.projectId,
    ownerId: ownerUserId,
    title: project.title,
    capcutDraftId: project.capcutDrafts[0]?.draftId || "",
  };
}
