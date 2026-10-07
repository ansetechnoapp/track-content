import { ProductionError } from "../domain/production-workflow.ts";
import { getContentProductionProject } from "./content-production-project-service.ts";

type ContentProductionProjectLookup = typeof getContentProductionProject;

export async function requireOwnedContentProductionProject(
  ownerUserId: string,
  projectId: string,
  options: { allowArchived?: boolean } = {},
  lookup: ContentProductionProjectLookup = getContentProductionProject,
) {
  const id = String(projectId || "").trim();
  if (!id) throw new ProductionError("Un projet Studio est obligatoire.", 409);

  const project = await lookup(ownerUserId, id);
  if (!project) {
    throw new ProductionError(
      "Le projet Studio demandé est introuvable ou ne vous appartient pas.",
      404,
    );
  }
  if (!options.allowArchived && project.archivedAt) {
    throw new ProductionError(
      "Un nouveau script ne peut pas être lancé sur un projet archivé.",
      409,
    );
  }
  return project;
}
