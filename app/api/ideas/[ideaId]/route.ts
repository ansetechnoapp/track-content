import type { IdeaStatus } from "../../../domain/ideas";
import { updateIdeaStatus } from "../../../server/ideas-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";

export const dynamic = "force-dynamic";
type RouteContext = { params: Promise<{ ideaId: string }> };

export async function PATCH(request: Request, context: RouteContext) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { ideaId } = await context.params;
    const body = await request.json() as { status?: unknown };
    if (typeof body.status !== "string") return Response.json({ error: "status requis" }, { status: 400 });
    const numericIdeaId = Number(ideaId);
    if (!Number.isSafeInteger(numericIdeaId)) return Response.json({ error: "ideaId invalide" }, { status: 400 });
    const idea = await updateIdeaStatus(user.userId, numericIdeaId, body.status as IdeaStatus);
    return idea ? Response.json({ idea }) : Response.json({ error: "Idée introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La modification de l’idée a échoué." }, { status: 400 });
  }
}

