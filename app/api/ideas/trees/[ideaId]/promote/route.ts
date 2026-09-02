import { requireRequestUser } from "../../../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../../../server/production-http";
import { promoteThought } from "../../../../../server/thought-tree-service";
export const dynamic = "force-dynamic";
export async function POST(
  request: Request,
  context: { params: Promise<{ ideaId: string }> },
) {
  try {
    const user = await requireRequestUser();
    const { ideaId } = await context.params;
    const body = await readProductionJson(request);
    return productionResponse({
      project: await promoteThought(
        user.userId,
        ideaId,
        body.variantId,
        body.expectedRevision,
        body.targetProjectId,
      ),
    });
  } catch (error) {
    return productionFailure(error);
  }
}
