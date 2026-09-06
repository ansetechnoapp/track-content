import { requireRequestUser } from "../../server/request-user";
import {
  listIdeaDrafts,
  saveIdeaDraft,
} from "../../server/idea-draft-service";
import type { DraftStatus } from "../../domain/idea-draft";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const search = new URL(request.url).searchParams;
    const requestedStatus = search.get("status");
    const status = ["brut", "a_developper", "a_mettre_au_propre", "pret_pour_angle", "transformee", "archivee"].includes(requestedStatus || "")
      ? requestedStatus as DraftStatus
      : undefined;
    return productionResponse({
      drafts: await listIdeaDrafts(user.userId, {
        includeArchived: search.get("includeArchived") === "true",
        includeDeleted: search.get("includeDeleted") === "true",
        query: search.get("q") || undefined,
        status,
        projectId: search.get("projectId") || undefined,
      }),
      ownerKey: user.userId,
    });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJson(request);
    return productionResponse(
      { draft: await saveIdeaDraft(user.userId, body.draft, { requestId: body.requestId, expectedRevision: 0 }) },
      201,
    );
  } catch (error) {
    return productionFailure(error);
  }
}
