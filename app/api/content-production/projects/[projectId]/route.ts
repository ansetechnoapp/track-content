import {
  getContentProductionProject,
  saveContentProductionProject,
} from "../../../../server/content-production-project-service";
import { readContentProductionProjectBody } from "../../../../server/content-production-project-request";
import { requireRequestUser } from "../../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../../server/production-http";
import { ProductionError } from "../../../../domain/production-workflow";
export const dynamic = "force-dynamic";
type Context = { params: Promise<{ projectId: string }> };
export async function GET(_request: Request, context: Context) {
  try {
    const user = await requireRequestUser();
    const { projectId } = await context.params;
    const project = await getContentProductionProject(user.userId, projectId);
    if (!project) throw new ProductionError("Projet introuvable.", 404);
    return productionResponse({ project });
  } catch (error) {
    return productionFailure(error);
  }
}
export async function PUT(request: Request, context: Context) {
  try {
    const user = await requireRequestUser();
    const { projectId } = await context.params;
    const body = await readProductionJson(request);
    const project = readContentProductionProjectBody(body);
    if (project.projectId !== projectId)
      throw new ProductionError(
        "L’identifiant du projet ne correspond pas à l’URL.",
      );
    return productionResponse({
      project: await saveContentProductionProject(user.userId, project, {
        requestId: body.requestId,
      }),
    });
  } catch (error) {
    return productionFailure(error);
  }
}
