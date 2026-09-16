import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { getStudioContentProject } from "../../../server/studio-content-project";
import { createHyperFramesRender } from "../../../../tools/hyperframes-render-service.mjs";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    assertProductionOrigin(request);
    const body = await request.json().catch(() => ({})) as { projectId?: string; quality?: string };
    const projectId = String(body.projectId || "").trim();
    if (!projectId || !(await getStudioContentProject(user.userId, projectId))) {
      throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
    }
    return Response.json({ render: await createHyperFramesRender({ ...body, projectId, ownerId: user.userId }) }, { status: 202 });
  } catch (error) {
    return productionFailure(error);
  }
}
