import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";
const LOCAL_TOOLS_URL = "http://127.0.0.1:8788/api/tools/artifacts";

async function proxy(request: Request, owner: string) {
  const url = new URL(request.url);
  const target = new URL(LOCAL_TOOLS_URL);
  const projectId = url.searchParams.get("projectId");
  if (!projectId?.trim()) throw new ProductionError("Un projet Studio lié à CapCut est obligatoire pour accéder aux résultats.", 409);
  target.searchParams.set("projectId", projectId);
  const headers = new Headers();
  headers.set("X-Track-Internal", "tools-v1");
  headers.set("X-Track-Owner", owner);
  let body: string | undefined;
  if (request.method === "POST") {
    const contentLength = Number(request.headers.get("content-length") || 0);
    if (Number.isFinite(contentLength) && contentLength > 48 * 1024 * 1024) throw new ProductionError("Le résultat de l’outil dépasse 48 Mo.", 413);
    body = await request.text();
    if (new TextEncoder().encode(body).length > 48 * 1024 * 1024) throw new ProductionError("Le résultat de l’outil dépasse 48 Mo.", 413);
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
