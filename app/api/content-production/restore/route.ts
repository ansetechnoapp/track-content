import {
  capCutDraftLinkInvariantError,
  parseContentProductionProject,
} from "../../../domain/content-production";
import { parseThoughtTree } from "../../../domain/thought-tree";
import { ProductionError } from "../../../domain/production-workflow";
import { saveContentProductionProject } from "../../../server/content-production-project-service";
import { thoughtRepository } from "../../../server/thought-tree-service";
import { requireRequestUser } from "../../../server/request-user";
import {
  assertProductionOrigin,
  productionFailure,
  productionResponse,
} from "../../../server/production-http";
import { localMedia } from "../../../server/production-media";
export const dynamic = "force-dynamic";
export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser(),
      projectId = crypto.randomUUID();
    if (Number(request.headers.get("content-length")) > 512 * 1024 * 1024)
      throw new ProductionError("Sauvegarde supérieure à 512 Mo.", 413);
    const response = await localMedia(
      request,
      user.userId,
      projectId,
      "restore",
      { method: "POST", body: request.body },
    );
    const body = (await response.json()) as { project: unknown; tree: unknown };
    const invariantError = capCutDraftLinkInvariantError(body.project);
    if (invariantError) throw new ProductionError(invariantError, 409);
    let project = parseContentProductionProject(body.project);
    if (!project) throw new ProductionError("Projet sauvegardé invalide.");
    if (body.tree) {
      const tree = parseThoughtTree(body.tree);
      const newTree = {
        ...tree,
        ideaId: crypto.randomUUID(),
        revision: 0,
        ideaTitle: tree.ideaTitle + " · restaurée",
      };
      const saved = await (
        await thoughtRepository()
      ).save(user.userId, newTree, crypto.randomUUID());
      const v = saved.variants.find((v) => v.selected) ?? saved.variants[0];
      if (v)
        project.origin = {
          ideaId: saved.ideaId,
          ideaRevision: saved.revision,
          variantId: v.id,
          title: saved.ideaTitle,
          angle: v.angle,
          sourceIds: saved.sources.map((s) => s.id),
        };
    }
    if (!project.capcutDrafts.length && !project.archivedAt) {
      const archivedAt = new Date().toISOString();
      project = { ...project, archivedAt, updatedAt: archivedAt };
    }
    return productionResponse(
      {
        project: await saveContentProductionProject(user.userId, project, {
          requestId: crypto.randomUUID(),
          trustedWorkflow: true,
        }),
      },
      201,
    );
  } catch (error) {
    return productionFailure(error);
  }
}
