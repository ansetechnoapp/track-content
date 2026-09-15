import { ProductionError } from "../../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../../server/production-http";
import { requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";
const LOCAL_TOOLS_URL = "http://127.0.0.1:8788/api/tools/artifacts";

async function proxy(request: Request, owner: string, artifactId: string) {
  const url = new URL(request.url);
  const target = new URL(LOCAL_TOOLS_URL + "/" + encodeURIComponent(artifactId));
  const projectId = url.searchParams.get("projectId");
  if (!projectId?.trim()) throw new ProductionError("Un projet Studio lié à CapCut est obligatoire pour accéder aux résultats.", 409);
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
    const { artifactId } = await context.params;
    const response = await proxy(request, user.userId, artifactId);
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function DELETE(request: Request, context: { params: Promise<{ artifactId: string }> }) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { artifactId } = await context.params;
    const response = await proxy(request, user.userId, artifactId);
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
