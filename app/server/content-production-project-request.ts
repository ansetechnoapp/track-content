import { ProductionError } from "../domain/production-workflow";
import { parseContentProductionProject, type ContentProductionProject } from "../domain/content-production";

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

  const project = parseContentProductionProject((value as { project?: unknown }).project);
  if (!project) throw new ContentProductionRequestError();
  return project;
}

export function isContentProductionRequestError(error: unknown): boolean {
  return error instanceof ContentProductionRequestError || error instanceof SyntaxError;
}
