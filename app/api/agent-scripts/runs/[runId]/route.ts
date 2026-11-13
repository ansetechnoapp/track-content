import { ProductionError } from "../../../../domain/production-workflow";
import {
  assertSameOriginProductionRequest,
  productionFailure,
} from "../../../../server/production-http";
import { requireOwnedContentProductionProject } from "../../../../server/owned-content-production-project";
import { requireRequestUser } from "../../../../server/request-user";
import { localServiceUrl } from "../../../../server/local-service-urls";

export const dynamic = "force-dynamic";
const LOCAL_AGENT_SCRIPTS_URL = localServiceUrl("video", "/api/agent-scripts/runs");

async function proxy(request: Request, owner: string, projectId: string, runId: string, action = "") {
  const target = new URL(LOCAL_AGENT_SCRIPTS_URL + "/" + encodeURIComponent(runId) + (action ? "/" + action : ""));
  target.searchParams.set("projectId", projectId);
  const headers = new Headers({ "X-Track-Internal": "agent-scripts-v1", "X-Track-Owner": owner });
  try {
    return await fetch(target, { method: request.method, headers, cache: "no-store" });
  } catch {
    throw new ProductionError("Le journal local de scripts est indisponible. Relance le projet avec pnpm run dev.", 503);
  }
}

function requestedProjectId(request: Request) {
  const projectId = new URL(request.url).searchParams.get("projectId")?.trim() || "";
  if (!projectId) throw new ProductionError("Un projet Studio est obligatoire pour consulter cette exécution.", 409);
  return projectId;
}

export async function GET(request: Request, context: { params: Promise<{ runId: string }> }) {
  try {
    const user = await requireRequestUser();
    const projectId = requestedProjectId(request);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const { runId } = await context.params;
    const response = await proxy(request, user.userId, projectId, runId);
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function POST(request: Request, context: { params: Promise<{ runId: string }> }) {
  try {
    assertSameOriginProductionRequest(request);
    const user = await requireRequestUser();
    const projectId = requestedProjectId(request);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: true });
    const { runId } = await context.params;
    const response = await proxy(request, user.userId, projectId, runId, "cancel");
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
