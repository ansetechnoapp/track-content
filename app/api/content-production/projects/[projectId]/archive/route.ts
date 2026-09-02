import {
  acceptedClip,
  applyProductionCommand,
  packageSnapshot,
  ProductionError,
  stageReadiness,
} from "../../../../../domain/production-workflow";
import {
  getContentProductionProject,
  saveContentProductionProject,
} from "../../../../../server/content-production-project-service";
import { thoughtRepository } from "../../../../../server/thought-tree-service";
import { requireRequestUser } from "../../../../../server/request-user";
import {
  productionFailure,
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
    const user = await requireRequestUser(),
      { projectId } = await context.params,
      body = await readProductionJson(request);
    const project = await getContentProductionProject(user.userId, projectId);
    if (!project) throw new ProductionError("Projet introuvable.", 404);
    if (body.expectedRevision !== project.revision)
      throw new RevisionConflict(project);
    const mode = body.mode === "backup" ? "backup" : "capcut",
      partial = body.partial === true;
    const mediaIds = project.scenes
      .map((s) => acceptedClip(project, s.id)?.id)
      .filter(Boolean);
    if (
      mode === "capcut" &&
      (!stageReadiness(project).rights ||
        !mediaIds.length ||
        (!partial && mediaIds.length !== project.scenes.length))
    )
      throw new ProductionError(
        "Vérifie les droits et accepte un clip actuel par scène. Un pack partiel doit être demandé explicitement.",
      );
    const tree = project.origin
      ? await (
          await thoughtRepository()
        ).get(user.userId, project.origin.ideaId)
      : null;
    const response = await localMedia(
      request,
      user.userId,
      projectId,
      "archive",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ project, tree, mode, mediaIds, partial }),
      },
    );
    if (mode === "capcut") {
      const now = new Date().toISOString(),
        id = crypto.randomUUID();
      const next = applyProductionCommand(
        project,
        {
          id,
          type: "record-package",
          package: {
            id,
            fileName: `${projectId}-capcut.zip`,
            mediaIds,
            partial,
            createdAt: now,
            inputSnapshot: packageSnapshot(project),
          },
        },
        user.userId,
        now,
        { allowPackage: true },
      );
      await saveContentProductionProject(user.userId, next, {
        requestId: id,
        trustedWorkflow: true,
      });
    }
    return new Response(response.body, {
      status: response.status,
      headers: response.headers,
    });
  } catch (error) {
    return productionFailure(error);
  }
}
