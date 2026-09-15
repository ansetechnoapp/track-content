import { ProductionError } from "../../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../../server/production-http";
import { requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const url = new URL(request.url);
    const projectId = url.searchParams.get("projectId")?.trim();
    if (!projectId) throw new ProductionError("Un projet Studio lié à CapCut est obligatoire.", 409);
    const response = await fetch(`http://127.0.0.1:8788/api/tools/artifacts/purge-motion-prompts?projectId=${encodeURIComponent(projectId)}`, {
      method: "POST",
      headers: { "X-Track-Internal": "tools-v1", "X-Track-Owner": user.userId },
      cache: "no-store",
    });
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
