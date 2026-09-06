import { requireRequestUser } from "../../../../server/request-user";
import { promoteIdeaDraft } from "../../../../server/idea-draft-service";
import { productionFailure, productionResponse, readProductionJson } from "../../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request, context: { params: Promise<{ draftId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { draftId } = await context.params;
    const body = await readProductionJson(request);
    return productionResponse({ ...(await promoteIdeaDraft(user.userId, draftId, { requestId: body.requestId, expectedRevision: body.expectedRevision })) });
  } catch (error) {
    return productionFailure(error);
  }
}
