import {
  capCutDraftLinkInvariantError,
  parseContentProductionProject,
} from "../../../domain/content-production";
import { parseThoughtTree } from "../../../domain/thought-tree";
import {
  emptyWorkflow,
  ProductionError,
} from "../../../domain/production-workflow";
import { saveContentProductionProject } from "../../../server/content-production-project-service";
import { thoughtRepository } from "../../../server/thought-tree-service";
import { requireRequestUser } from "../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../server/production-http";
export const dynamic = "force-dynamic";
export async function POST(request: Request) {
  try {
    const user = await requireRequestUser(),
      body = await readProductionJson(request);
    const raw: unknown[] = Array.isArray(body.projects)
      ? body.projects
      : body.project
        ? [body.project]
        : body.projectId
          ? [body]
          : [];
    const rawTrees: unknown[] = Array.isArray(body.trees)
      ? body.trees
      : body.ideaId
        ? [body]
        : [];
    if (raw.length + rawTrees.length === 0 || raw.length + rawTrees.length > 50)
      throw new ProductionError(
        "Ce JSON doit contenir entre 1 et 50 dossiers.",
      );
    // Parse the complete input before creating anything; never overwrite an existing identity.
    const projects = raw.map((p: unknown) => {
        const invariantError = capCutDraftLinkInvariantError(p);
        if (invariantError) throw new ProductionError(invariantError, 409);
        const v = parseContentProductionProject(p);
        if (!v) throw new ProductionError("Projet illisible.");
        return v;
      }),
      trees = rawTrees.map((t: unknown) => parseThoughtTree(t));
    const idMap = new Map<string, string>(),
      savedTrees = [];
    for (const t of trees) {
      const id = crypto.randomUUID();
      idMap.set(t.ideaId, id);
      savedTrees.push(
        await (
          await thoughtRepository()
        ).save(
          user.userId,
          {
            ...t,
            ideaId: id,
            revision: 0,
            ideaTitle: t.ideaTitle + " · secours",
          },
          crypto.randomUUID(),
        ),
      );
    }
    const savedProjects = [];
    for (const p of projects) {
      const id = crypto.randomUUID(),
        origin =
          p.origin && idMap.has(p.origin.ideaId)
            ? { ...p.origin, ideaId: idMap.get(p.origin.ideaId)! }
            : null;
      const restoredAt = new Date().toISOString();
      const next = {
        ...p,
        projectId: id,
        revision: 0,
        title: p.title + " · secours textes",
        origin,
        // A text-only restore has no CapCut identity. Keep it recoverable in
        // Archives until the user explicitly creates or selects the exact
        // matching CapCut project.
        archivedAt: restoredAt,
        workflow: emptyWorkflow(),
        stages: p.stages.map((s) => ({
          ...s,
          done: false,
          humanValidated: false,
        })),
        // This route creates a new text-only Studio copy with a new title.
        // It must never inherit a CapCut relationship whose exact title no
        // longer matches the new Studio project.
        capcutDrafts: [],
        comparison: p.comparison
          ? {
              ...p.comparison,
              planStatus: "brouillon" as const,
              capcutProjectPath: "",
              capcutDraftId: "",
              capcutCreatedAt: "",
              capcutTimelineProfile: undefined,
            }
          : null,
        assets: p.assets.map((a) => ({
          ...a,
          status: "à documenter" as const,
        })),
      };
      next.workflow.events.push({
        id: crypto.randomUUID(),
        type: "text-restored",
        detail:
          "Textes restaurés sans fichiers, sans validations actives ni liaison CapCut. Dossier archivé jusqu’à la création ou la liaison explicite d’un projet CapCut portant le même titre.",
        actor: user.userId,
        createdAt: restoredAt,
      });
      savedProjects.push(
        await saveContentProductionProject(user.userId, next, {
          requestId: crypto.randomUUID(),
          trustedWorkflow: true,
        }),
      );
    }
    return productionResponse(
      { projects: savedProjects, trees: savedTrees },
      201,
    );
  } catch (error) {
    return productionFailure(error);
  }
}
