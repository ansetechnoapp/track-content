import { ProductionError } from "../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../server/production-http";
import { requireRequestUser } from "../../server/request-user";

export const dynamic = "force-dynamic";
const LOCAL_AGENT_SCRIPTS_URL = "http://127.0.0.1:8788/api/agent-scripts";

async function proxy(request: Request, owner: string) {
  const sourceUrl = new URL(request.url);
  const target = new URL(LOCAL_AGENT_SCRIPTS_URL);
  const projectId = sourceUrl.searchParams.get("projectId");
  if (!projectId?.trim()) throw new ProductionError("Un projet Studio est obligatoire pour utiliser le gestionnaire de scripts.", 409);
  target.searchParams.set("projectId", projectId);
  const headers = new Headers({ "X-Track-Internal": "agent-scripts-v1", "X-Track-Owner": owner });
  let body: string | undefined;
  if (request.method === "POST") {
    body = await request.text();
    headers.set("Content-Type", "application/json");
  }
  try {
    return await fetch(target, { method: request.method, headers, body, cache: "no-store" });
  } catch {
    throw new ProductionError("Le gestionnaire local de scripts est indisponible. Relance le projet avec pnpm run dev.", 503);
  }
}

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const response = await proxy(request, user.userId);
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const response = await proxy(request, user.userId);
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error);
  }
}
