import { requireRequestUser } from "../../../../server/request-user";
import { restoreIdeaDraft } from "../../../../server/idea-draft-service";
import { productionFailure, productionResponse, readProductionJson } from "../../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request, context: { params: Promise<{ draftId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { draftId } = await context.params;
    const body = await readProductionJson(request);
    return productionResponse({ draft: await restoreIdeaDraft(user.userId, draftId, Number(body.expectedRevision), body.requestId) });
  } catch (error) {
    return productionFailure(error);
  }
}

