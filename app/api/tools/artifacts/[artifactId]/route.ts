import { ProductionError } from "../../../../domain/production-workflow";
import { assertSameOriginProductionRequest, productionFailure } from "../../../../server/production-http";
import { requireOwnedContentProductionProject } from "../../../../server/owned-content-production-project";
import { requireRequestUser } from "../../../../server/request-user";
import { localServiceUrl } from "../../../../server/local-service-urls";

export const dynamic = "force-dynamic";
const LOCAL_TOOLS_URL = localServiceUrl("video", "/api/tools/artifacts");

async function proxy(request: Request, owner: string, projectId: string, artifactId: string) {
  const target = new URL(LOCAL_TOOLS_URL + "/" + encodeURIComponent(artifactId));
  target.searchParams.set("projectId", projectId);
  const headers = new Headers({
    "X-Track-Internal": "tools-v1",
    "X-Track-Owner": owner,
  });
  try {
    return await fetch(target, { method: request.method, headers, cache: "no-store" });
  } catch {
    throw new ProductionError("Le registre local des résultats est indisponible. Relance le projet avec pnpm run dev.", 503);
  }
}

export async function GET(request: Request, context: { params: Promise<{ artifactId: string }> }) {
  try {
    const user = await requireRequestUser();
    const projectId = new URL(request.url).searchParams.get("projectId")?.trim() || "";
    if (!projectId) throw new ProductionError("Un projet Studio est obligatoire pour accéder aux résultats.", 409);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const { artifactId } = await context.params;
    const response = await proxy(request, user.userId, projectId, artifactId);
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function DELETE(request: Request, context: { params: Promise<{ artifactId: string }> }) {
  try {
    assertSameOriginProductionRequest(request);
    const user = await requireRequestUser();
    const projectId = new URL(request.url).searchParams.get("projectId")?.trim() || "";
    if (!projectId) throw new ProductionError("Un projet Studio est obligatoire pour supprimer un résultat.", 409);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const { artifactId } = await context.params;
    const response = await proxy(request, user.userId, projectId, artifactId);
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
