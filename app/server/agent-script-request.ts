import { ProductionError } from "../domain/production-workflow.ts";

export function bindAgentScriptInputsToProject(
  body: Record<string, unknown>,
  projectId: string,
): Record<string, unknown> {
  const inputs = body.inputs;
  if (inputs === undefined) return body;
  if (!inputs || typeof inputs !== "object" || Array.isArray(inputs)) {
    throw new ProductionError("Les paramètres du script doivent former un objet.", 400);
  }

  const inputProjectId = (inputs as Record<string, unknown>).projectId;
  if (
    inputProjectId !== undefined &&
    (typeof inputProjectId !== "string" || inputProjectId.trim() !== projectId)
  ) {
    throw new ProductionError(
      "Le projet des paramètres ne correspond pas au projet Studio sélectionné.",
      409,
    );
  }
  return body;
}
