import { requireRequestUser } from "../../../server/request-user";
import {
  getIdeaDraft,
  removeIdeaDraft,
  saveIdeaDraft,
} from "../../../server/idea-draft-service";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../server/production-http";
import { ProductionError } from "../../../domain/production-workflow";

export const dynamic = "force-dynamic";
type Context = { params: Promise<{ draftId: string }> };

export async function GET(_request: Request, context: Context) {
  try {
    const user = await requireRequestUser();
    const { draftId } = await context.params;
    const draft = await getIdeaDraft(user.userId, draftId);
    if (!draft) throw new ProductionError("Brouillon introuvable.", 404);
    return productionResponse({ draft });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function PATCH(request: Request, context: Context) {
  try {
    const user = await requireRequestUser();
    const { draftId } = await context.params;
    const body = await readProductionJson(request);
    if (!body.draft || body.draft.draftId !== draftId) throw new ProductionError("L’identifiant de la carte ne correspond pas à l’URL.");
    return productionResponse({ draft: await saveIdeaDraft(user.userId, body.draft, { requestId: body.requestId, expectedRevision: body.expectedRevision ?? body.draft.revision }) });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function DELETE(request: Request, context: Context) {
  try {
    const user = await requireRequestUser();
    const { draftId } = await context.params;
    const body = await readProductionJson(request);
    return productionResponse({ draft: await removeIdeaDraft(user.userId, draftId, Number(body.expectedRevision), body.requestId) });
  } catch (error) {
    return productionFailure(error);
  }
}

