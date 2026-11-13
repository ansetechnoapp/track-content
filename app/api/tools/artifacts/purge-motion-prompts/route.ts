import { ProductionError } from "../../../../domain/production-workflow";
import { assertSameOriginProductionRequest, productionFailure } from "../../../../server/production-http";
import { requireOwnedContentProductionProject } from "../../../../server/owned-content-production-project";
import { requireRequestUser } from "../../../../server/request-user";
import { localServiceUrl } from "../../../../server/local-service-urls";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    assertSameOriginProductionRequest(request);
    const user = await requireRequestUser();
    const url = new URL(request.url);
    const projectId = url.searchParams.get("projectId")?.trim();
    if (!projectId) throw new ProductionError("Un projet Studio lié à CapCut est obligatoire.", 409);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const response = await fetch(`${localServiceUrl("video", "/api/tools/artifacts/purge-motion-prompts")}?projectId=${encodeURIComponent(projectId)}`, {
      method: "POST",
      headers: { "X-Track-Internal": "tools-v1", "X-Track-Owner": user.userId },
      cache: "no-store",
    });
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
