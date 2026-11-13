import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { getStudioContentProject } from "../../../server/studio-content-project";
import { localServiceUrl } from "../../../server/local-service-urls";

const LOCAL_CAPCUT_URL = localServiceUrl("speech", "/api/capcut");

async function forwardLocal(path: string, userId: string, init: RequestInit = {}) {
  try {
    const response = await fetch(`${LOCAL_CAPCUT_URL}${path}`, {
      ...init,
      headers: { ...(init.headers || {}), "X-Track-Owner": userId },
      cache: "no-store",
    });
    const payload = await response.json().catch(() => ({ error: "Réponse invalide du moteur local de vectorisation." }));
    return Response.json(payload, { status: response.status });
  } catch {
    return Response.json({ error: "Le moteur local de vectorisation est indisponible. Redémarre le serveur local puis réessaie." }, { status: 503 });
  }
}

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const projectId = new URL(request.url).searchParams.get("projectId") || "";
    if (!projectId || !(await getStudioContentProject(user.userId, projectId))) {
      throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
    }
    return forwardLocal(`/vectorize/jobs?projectId=${encodeURIComponent(projectId)}`, user.userId);
  } catch (error) {
    return productionFailure(error);
  }
}

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    assertProductionOrigin(request);
    const body = await request.json().catch(() => ({})) as {
      projectId?: string; sourceId?: string; profile?: string; animate?: boolean; prompt?: string;
    };
    const projectId = String(body.projectId || "").trim();
    if (!projectId || !(await getStudioContentProject(user.userId, projectId))) {
      throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
    }
    return forwardLocal("/vectorize/jobs", user.userId, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        projectId,
        sourceId: String(body.sourceId || ""),
        profile: String(body.profile || "illustration-couleur"),
        animate: body.animate !== false,
        prompt: String(body.prompt || "").slice(0, 600),
      }),
    });
  } catch (error) {
    return productionFailure(error);
  }
}
