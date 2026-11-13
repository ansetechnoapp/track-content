import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { getStudioContentProject } from "../../../server/studio-content-project";
import { localServiceUrl } from "../../../server/local-service-urls";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

const LOCAL_CAPCUT_URL = localServiceUrl("speech", "/api/capcut");

/**
 * Importe une image déjà présente dans le brouillon CapCut lié au projet
 * Studio (ressource interne) : le chemin n'est jamais reçu du client, il est
 * résolu côté serveur depuis le brouillon CapCut par le service local. Aucune
 * importation externe n'est possible par construction.
 */
export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    assertProductionOrigin(request);
    const body = await request.json().catch(() => ({})) as {
      projectId?: string; mediaId?: string;
    };
    const projectId = String(body.projectId || "").trim();
    const mediaId = String(body.mediaId || "").trim();
    const project = await getStudioContentProject(user.userId, projectId);
    if (!project) {
      throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
    }
    if (!project.capcutDraftId) {
      throw new ProductionError("Ce projet n'est pas lié à un brouillon CapCut : lie d'abord le projet CapCut courant.", 409);
    }
    const response = await fetch(`${LOCAL_CAPCUT_URL}/vectorize/projects/${encodeURIComponent(project.capcutDraftId)}/source`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-Track-Internal": "tools-v1",
        "X-Track-Owner": user.userId,
      },
      body: JSON.stringify({ projectId, mediaId }),
      cache: "no-store",
    }).catch(() => null);
    if (!response) throw new ProductionError("Le service CapCut local est indisponible. Lance le projet avec pnpm run dev.", 503);
    const payload = await response.json().catch(() => ({})) as { error?: unknown; [key: string]: unknown };
    if (!response.ok) {
      const status = response.status >= 400 && response.status < 500 ? response.status : 503;
      throw new ProductionError(String(payload.error || "La lecture de l'image CapCut a échoué."), status);
    }
    return Response.json(payload, { status: 201, headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return productionFailure(error);
  }
}
