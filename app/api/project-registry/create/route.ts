import { isLocalDesktopHost } from "../../../../tools/desktop-session-protocol.mjs";
import { requireRequestUser } from "../../../server/request-user";
import { getContentProductionProject } from "../../../server/content-production-project-service";
import { createProductionIntent } from "../../../domain/production-intent";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { localServiceUrl } from "../../../server/local-service-urls";

export const dynamic = "force-dynamic";
export const runtime = "nodejs";

export async function POST(request: Request) {
  if (process.env.NODE_ENV !== "development" || !isLocalDesktopHost(request.headers.get("host"))) {
    return Response.json({ error: "Session locale Desktop requise." }, { status: 404 });
  }
  try {
    assertProductionOrigin(request);
  } catch (error) {
    return productionFailure(error);
  }
  try {
    const user = await requireRequestUser();
    const body: unknown = await request.json();
    if (!body || typeof body !== "object" || Array.isArray(body)) throw new Error("Requête de création invalide.");
    const input = body as Record<string, unknown>;
    if (!input || typeof input.title !== "string" || input.title !== input.title.trim() || !input.title || input.title.length > 120) {
      return Response.json({ error: "Un titre exact de 1 à 120 caractères est requis." }, { status: 422 });
    }
    if (input.productionIntent) input.productionIntent = createProductionIntent(input.productionIntent as Parameters<typeof createProductionIntent>[0]);
    const response = await fetch(localServiceUrl("dossier", "/registry/create"), {
      method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input),
      signal: AbortSignal.timeout(300_000),
    });
    const receipt = await response.json() as { projectId?: string; status?: string; error?: string };
    if (!response.ok || !receipt.projectId) throw new Error(receipt.error || "Création sans reçu confirmé.");
    const project = await getContentProductionProject(user.userId, receipt.projectId);
    if (!project) throw new Error("Le reçu n’a pas de projet Studio relisible.");
    return Response.json({ project, receipt }, { status: receipt.status === "already-complete" ? 200 : 201 });
  } catch (error) {
    const detail = error as Error & { stderr?: string };
    return Response.json({ error: detail.stderr?.trim() || detail.message || "Création interrompue; reprendre la même demande." }, { status: 409 });
  }
}
