import { ProductionError } from "../../domain/production-workflow";
import {
  assertSameOriginProductionRequest,
  productionFailure,
  readProductionJsonObject,
} from "../../server/production-http";
import { requireOwnedContentProductionProject } from "../../server/owned-content-production-project";
import { bindAgentScriptInputsToProject } from "../../server/agent-script-request";
import { requireRequestUser } from "../../server/request-user";
import { localServiceUrl } from "../../server/local-service-urls";

export const dynamic = "force-dynamic";
const LOCAL_AGENT_SCRIPTS_URL = localServiceUrl("video", "/api/agent-scripts");

async function proxy(request: Request, owner: string, projectId: string, body?: string) {
  const target = new URL(LOCAL_AGENT_SCRIPTS_URL);
  target.searchParams.set("projectId", projectId);
  const headers = new Headers({ "X-Track-Internal": "agent-scripts-v1", "X-Track-Owner": owner });
  if (body !== undefined) headers.set("Content-Type", "application/json");
  try {
    return await fetch(target, { method: request.method, headers, body, cache: "no-store" });
  } catch {
    throw new ProductionError("Le gestionnaire local de scripts est indisponible. Relance le projet avec pnpm run dev.", 503);
  }
}

function requestedProjectId(request: Request) {
  const projectId = new URL(request.url).searchParams.get("projectId")?.trim() || "";
  if (!projectId) throw new ProductionError("Un projet Studio est obligatoire pour utiliser le gestionnaire de scripts.", 409);
  return projectId;
}

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const projectId = requestedProjectId(request);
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
    const projectId = requestedProjectId(request);
    await requireOwnedContentProductionProject(user.userId, projectId, { allowArchived: false });
    const body = await readProductionJsonObject(request, {
      maxBytes: 512 * 1024,
      tooLargeMessage: "La demande de script dépasse 512 Ko.",
    });
    const scopedBody = bindAgentScriptInputsToProject(body, projectId);
    // A same-origin, authenticated POST is Web's explicit user start request.
    // Desktop-only and execution-disabled entries are rejected by the local runner.
    const response = await proxy(request, user.userId, projectId, JSON.stringify(scopedBody));
    return new Response(response.body, { status: response.status, statusText: response.statusText, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
