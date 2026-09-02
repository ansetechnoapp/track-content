import { ProductionError } from "../domain/production-workflow.ts";
import { RevisionConflict } from "./production-database.ts";
import { isUnauthorized } from "./request-user.ts";
export function assertProductionOrigin(request: Request) {
  const origin = request.headers.get("origin");
  if (
    request.headers.get("sec-fetch-site") === "cross-site" ||
    (origin && origin !== new URL(request.url).origin)
  ) {
    throw new ProductionError(
      "Cette écriture doit provenir de l’interface du projet.",
      403,
    );
  }
}
export function productionResponse(
  data: Record<string, unknown>,
  status = 200,
) {
  return Response.json(
    { ...data, persistence: { backend: "d1", durable: true } },
    { status, headers: { "Cache-Control": "no-store" } },
  );
}
export function productionFailure(error: unknown) {
  if (isUnauthorized(error))
    return Response.json(
      { error: "Authentification requise." },
      { status: 401 },
    );
  if (error instanceof RevisionConflict)
    return Response.json(
      { error: error.message, current: error.current },
      { status: 409 },
    );
  if (error instanceof ProductionError)
    return Response.json({ error: error.message }, { status: error.status });
  if (error instanceof SyntaxError)
    return Response.json(
      { error: "Le document n’est pas un JSON valide." },
      { status: 400 },
    );
  return Response.json(
    {
      error:
        "La sauvegarde durable est indisponible. Ton brouillon est conservé ; réessaie après le rétablissement du serveur.",
    },
    { status: 503 },
  );
}
export async function readProductionJson(request: Request) {
  assertProductionOrigin(request);
  if (Number(request.headers.get("content-length")) > 5 * 1024 * 1024)
    throw new ProductionError("Document trop volumineux.", 413);
  const text = await request.text();
  if (new TextEncoder().encode(text).length > 5 * 1024 * 1024)
    throw new ProductionError("Document trop volumineux.", 413);
  const body=JSON.parse(text);
  if(!body || typeof body!=="object" || Array.isArray(body))throw new ProductionError("Corps JSON invalide.");
  return body;
}
