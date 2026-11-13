import { ProductionError } from "../../../domain/production-workflow";
import { assertSameOriginProductionRequest, productionFailure, readProductionRequestText } from "../../../server/production-http";
import { requireOwnedContentProductionProject } from "../../../server/owned-content-production-project";
import { requireRequestUser } from "../../../server/request-user";
import { localServiceUrl } from "../../../server/local-service-urls";

export const dynamic = "force-dynamic";
const LOCAL_TOOLS_URL = localServiceUrl("video", "/api/tools/artifacts");

async function proxy(request: Request, owner: string, projectId: string) {
  const target = new URL(LOCAL_TOOLS_URL);
  target.searchParams.set("projectId", projectId);
  const headers = new Headers();
  headers.set("X-Track-Internal", "tools-v1");
  headers.set("X-Track-Owner", owner);
  let body: string | undefined;
  if (request.method === "POST") {
    body = await readProductionRequestText(request, {
      maxBytes: 48 * 1024 * 1024,
      tooLargeMessage: "Le résultat de l’outil dépasse 48 Mo.",
    });
    headers.set("Content-Type", "application/json");
  }
  try {
    return await fetch(target, { method: request.method, headers, body, cache: "no-store" });
  } catch {
    throw new ProductionError("Le registre local des résultats est indisponible. Relance le projet avec pnpm run dev.", 503);
  }
}
export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const projectId = new URL(request.url).searchParams.get("projectId")?.trim() || "";
    if (!projectId) throw new ProductionError("Un projet Studio est obligatoire pour accéder aux résultats.", 409);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const response = await proxy(request, user.userId, projectId);
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function POST(request: Request) {
  try {
    assertSameOriginProductionRequest(request);
    const user = await requireRequestUser();
    const projectId = new URL(request.url).searchParams.get("projectId")?.trim() || "";
    if (!projectId) throw new ProductionError("Un projet Studio est obligatoire pour enregistrer un résultat.", 409);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const response = await proxy(request, user.userId, projectId);
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
