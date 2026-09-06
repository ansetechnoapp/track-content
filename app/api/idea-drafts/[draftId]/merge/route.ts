import { requireRequestUser } from "../../../../server/request-user";
import { mergeIdeaDrafts } from "../../../../server/idea-draft-service";
import { productionFailure, productionResponse, readProductionJson } from "../../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request, context: { params: Promise<{ draftId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { draftId } = await context.params;
    const body = await readProductionJson(request);
    const ids = Array.isArray(body.ids) ? body.ids.filter((value: unknown): value is string => typeof value === "string") : [draftId];
    if (!ids.includes(draftId)) ids.unshift(draftId);
    const expectedRevisions = body.expectedRevisions && typeof body.expectedRevisions === "object"
      ? Object.fromEntries(Object.entries(body.expectedRevisions).filter(([, value]) => Number.isSafeInteger(value)).map(([key, value]) => [key, value as number]))
      : undefined;
    return productionResponse({ draft: await mergeIdeaDrafts(user.userId, ids, body.requestId, expectedRevisions) }, 201);
  } catch (error) {
    return productionFailure(error);
  }
}
