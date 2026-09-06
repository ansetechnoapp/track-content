import { requireRequestUser } from "../../../server/request-user";
import { getIdeaDraft, parseImportedDrafts, saveIdeaDraft } from "../../../server/idea-draft-service";
import { productionFailure, productionResponse, readProductionJson } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJson(request);
    const format = body.format === "md" ? "md" : "json";
    const drafts = parseImportedDrafts(format, typeof body.content === "string" ? body.content : "");
    const saved = await Promise.all(drafts.map(async (draft, index) => {
      const existing = await getIdeaDraft(user.userId, draft.draftId);
      const imported = existing
        ? { ...draft, draftId: `import-${crypto.randomUUID()}`, revision: 0, promotedIdeaId: null, mergedIntoDraftId: null, archivedAt: null, deletedAt: null }
        : draft;
      return saveIdeaDraft(user.userId, imported, { requestId: body.requestId ? `${body.requestId}-${index}` : undefined, expectedRevision: 0 });
    }));
    return productionResponse({ drafts: saved }, 201);
  } catch (error) {
    return productionFailure(error);
  }
}
