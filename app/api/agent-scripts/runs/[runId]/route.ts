import { ProductionError } from "../../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../../server/production-http";
import { requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";
const LOCAL_AGENT_SCRIPTS_URL = "http://127.0.0.1:8788/api/agent-scripts/runs";

async function proxy(request: Request, owner: string, runId: string, action = "") {
  const sourceUrl = new URL(request.url);
  const projectId = sourceUrl.searchParams.get("projectId");
  if (!projectId?.trim()) throw new ProductionError("Un projet Studio est obligatoire pour consulter cette exécution.", 409);
  const target = new URL(LOCAL_AGENT_SCRIPTS_URL + "/" + encodeURIComponent(runId) + (action ? "/" + action : ""));
  target.searchParams.set("projectId", projectId);
  const headers = new Headers({ "X-Track-Internal": "agent-scripts-v1", "X-Track-Owner": owner });
  try {
    return await fetch(target, { method: request.method, headers, cache: "no-store" });
  } catch {
    throw new ProductionError("Le journal local de scripts est indisponible. Relance le projet avec pnpm run dev.", 503);
  }
}

export async function GET(request: Request, context: { params: Promise<{ runId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { runId } = await context.params;
    const response = await proxy(request, user.userId, runId);
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function POST(request: Request, context: { params: Promise<{ runId: string }> }) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { runId } = await context.params;
    const response = await proxy(request, user.userId, runId, "cancel");
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
