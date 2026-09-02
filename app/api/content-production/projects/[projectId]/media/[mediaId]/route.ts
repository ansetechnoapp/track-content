import { ProductionError } from "../../../../../../domain/production-workflow";
import { getContentProductionProject } from "../../../../../../server/content-production-project-service";
import { requireRequestUser } from "../../../../../../server/request-user";
import { productionFailure } from "../../../../../../server/production-http";
import { localMedia } from "../../../../../../server/production-media";
export const dynamic = "force-dynamic";
export async function GET(
  request: Request,
  context: { params: Promise<{ projectId: string; mediaId: string }> },
) {
  try {
    const user = await requireRequestUser(),
      { projectId, mediaId } = await context.params;
    const project = await getContentProductionProject(user.userId, projectId);
    if (!project?.workflow.media.some((m) => m.id === mediaId))
      throw new ProductionError("Média introuvable dans ce projet.", 404);
    const response = await localMedia(
      request,
      user.userId,
      projectId,
      `file/${encodeURIComponent(mediaId)}${new URL(request.url).searchParams.has("download") ? "?download=1" : ""}`,
      {
        headers: request.headers.has("range")
          ? { Range: request.headers.get("range")! }
          : {},
      },
    );
    return new Response(response.body, {
      status: response.status,
      headers: response.headers,
    });
  } catch (error) {
    return productionFailure(error);
  }
}
