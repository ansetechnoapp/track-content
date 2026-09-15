import { randomUUID } from "node:crypto";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

const LOCAL_RENDERER_URL = "http://127.0.0.1:8788/api/dynamic-text/render";
const LOCAL_RENDER_TIMEOUT_MS = 15 * 60 * 1000;

function errorResponse(error: string, status: number, requestId: string) {
  return Response.json({ error, requestId }, { status, headers: { "X-Track-Request-Id": requestId } });
}

export async function POST(request: Request) {
  const requestId = "dynamic-text-" + randomUUID();
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.text();
    if (new TextEncoder().encode(body).byteLength > 4 * 1024 * 1024) return errorResponse("La configuration du texte dépasse 4 Mo.", 413, requestId);
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), LOCAL_RENDER_TIMEOUT_MS);
    try {
      const response = await fetch(LOCAL_RENDERER_URL, {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Track-Internal": "tools-v1", "X-Track-Owner": user.userId, "X-Track-Request-Id": requestId },
        body,
        cache: "no-store",
        signal: controller.signal,
      });
      const headers = new Headers(response.headers);
      headers.set("X-Track-Request-Id", requestId);
      return new Response(response.body, { status: response.status, headers });
    } finally {
      clearTimeout(timeout);
    }
  } catch (error) {
    if (isUnauthorized(error)) return errorResponse("Authentification requise pour accéder à cet espace.", 401, requestId);
    if (error instanceof DOMException && error.name === "AbortError") return errorResponse("Le rendu local a dépassé le délai de 15 minutes. Vérifiez le service puis relancez le rendu.", 504, requestId);
    return errorResponse(error instanceof Error ? error.message : "Le moteur Remotion local n’est pas démarré. Lancez le projet avec pnpm run dev.", 503, requestId);
  }
}
