import {
  applyProductionCommand,
  ProductionError,
  record,
} from "../../../../../domain/production-workflow";
import {
  getContentProductionProject,
  saveContentProductionProject,
} from "../../../../../server/content-production-project-service";
import { requireRequestUser } from "../../../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../../../server/production-http";
import { RevisionConflict } from "../../../../../server/production-database";
import { localMedia } from "../../../../../server/production-media";
export const dynamic = "force-dynamic";
export async function POST(
  request: Request,
  context: { params: Promise<{ projectId: string }> },
) {
  try {
    const user = await requireRequestUser();
    const { projectId } = await context.params;
    const body = await readProductionJson(request);
    const project = await getContentProductionProject(user.userId, projectId);
    if (!project) throw new ProductionError("Projet introuvable.", 404);
    if (!record(body.command)) throw new ProductionError("Action invalide.");
    if (project.workflow.events.some((e) => e.id === body.command.id))
      return productionResponse({
        project: applyProductionCommand(
          project,
          body.command,
          user.userId,
          new Date().toISOString(),
        ),
      });
    if (body.expectedRevision !== project.revision)
      throw new RevisionConflict(project);
    if (
      body.command.type === "review-media" &&
      body.command.decision === "accepted"
    ) {
      const media = project.workflow.media.find(
        (m) => m.id === body.command.mediaId,
      );
      if (!media) throw new ProductionError("Média introuvable.", 404);
      await localMedia(request, user.userId, projectId, "verify", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ media: [media] }),
      });
    }
    const next = applyProductionCommand(
      project,
      body.command,
      user.userId,
      new Date().toISOString(),
    );
    return productionResponse({
      project: await saveContentProductionProject(user.userId, next, {
        requestId: String(body.command.id),
        trustedWorkflow: true,
      }),
    });
  } catch (error) {
    return productionFailure(error);
  }
}
