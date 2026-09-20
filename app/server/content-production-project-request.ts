import { ProductionError } from "../domain/production-workflow.ts";
import { activeCapCutLinkRequirementError, audacityLinkInvariantError, capCutDraftLinkInvariantError, parseContentProductionProject, type ContentProductionProject } from "../domain/content-production.ts";

export class ContentProductionRequestError extends ProductionError {
  constructor(message = "Projet de production invalide.") {
    super(message);
    this.name = "ContentProductionRequestError";
  }
}

export function readContentProductionProjectBody(value: unknown): ContentProductionProject {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new ContentProductionRequestError("Corps de requête invalide.");
  }

  const rawProject = (value as { project?: unknown }).project;
  const invariantError = capCutDraftLinkInvariantError(rawProject);
  if (invariantError) throw new ProductionError(invariantError, 409);
  const audacityInvariantError = audacityLinkInvariantError(rawProject);
  if (audacityInvariantError) throw new ProductionError(audacityInvariantError, 409);
  const project = parseContentProductionProject(rawProject);
  if (!project) throw new ContentProductionRequestError();
  const activeLinkError = activeCapCutLinkRequirementError(project);
  if (activeLinkError) throw new ProductionError(activeLinkError, 409);
  return project;
}

export function isContentProductionRequestError(error: unknown): boolean {
  return error instanceof ContentProductionRequestError || error instanceof SyntaxError;
}
