import { getStudioProject } from "../../../../server/studio-project-service";
import { isUnauthorized, requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";

type RouteContext = { params: Promise<{ projectId: string }> };

export async function GET(_request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { projectId } = await context.params;
    const plan = await getStudioProject(user.userId, projectId);
    return plan ? Response.json({ plan }) : Response.json({ error: "Projet Studio introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Le projet Studio est indisponible." }, { status: 500 });
  }
}
