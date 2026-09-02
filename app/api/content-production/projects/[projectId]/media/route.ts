import {
  applyProductionCommand,
  ProductionError,
  safeId,
} from "../../../../../domain/production-workflow";
import {
  getContentProductionProject,
  saveContentProductionProject,
} from "../../../../../server/content-production-project-service";
import { requireRequestUser } from "../../../../../server/request-user";
import {
  assertProductionOrigin,
  productionFailure,
  productionResponse,
} from "../../../../../server/production-http";
import { RevisionConflict } from "../../../../../server/production-database";
import { localMedia } from "../../../../../server/production-media";
export const dynamic = "force-dynamic";
export async function POST(
  request: Request,
  context: { params: Promise<{ projectId: string }> },
) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser(),
      { projectId } = await context.params,
      params = new URL(request.url).searchParams;
    const project = await getContentProductionProject(user.userId, projectId);
    if (!project) throw new ProductionError("Projet introuvable.", 404);
    const id = safeId(params.get("id")),
      kind = params.get("kind"),
      attemptId = params.get("attemptId"),
      sceneId = params.get("sceneId");
    if (project.workflow.media.some((m) => m.id === id))
      return productionResponse({ project });
    if (Number(params.get("revision")) !== project.revision)
      throw new RevisionConflict(project);
    if (
      kind === "clip" &&
      !project.workflow.attempts.some((a) => a.id === attemptId)
    )
      throw new ProductionError("Essai introuvable.");
    if (kind === "image" && !project.scenes.some((s) => s.id === sceneId))
      throw new ProductionError("Scène introuvable.");
    if (!["image", "clip", "final"].includes(kind || ""))
      throw new ProductionError("Type invalide.");
    if (Number(request.headers.get("content-length")) > 256 * 1024 * 1024)
      throw new ProductionError("Fichier supérieur à 256 Mo.", 413);
    const response = await localMedia(
      request,
      user.userId,
      projectId,
      `upload?${params}`,
      {
        method: "POST",
        body: request.body,
        headers: {
          "X-File-Name": request.headers.get("x-file-name") || "media",
        },
      },
    );
    const { media } = (await response.json()) as { media: unknown };
    const next = applyProductionCommand(
      project,
      { id, type: "attach-media", media, sceneId },
      user.userId,
      new Date().toISOString(),
      { allowMedia: true },
    );
    return productionResponse(
      {
        project: await saveContentProductionProject(user.userId, next, {
          requestId: id,
          trustedWorkflow: true,
        }),
      },
      201,
    );
  } catch (error) {
    return productionFailure(error);
  }
}
