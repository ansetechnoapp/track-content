import { parseContentProductionProject, type ContentProductionProject } from "../../../../domain/content-production";
import { getContentProductionProject, saveContentProductionProject } from "../../../../server/content-production-project-service";
import { isUnauthorized, requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";

type RouteContext = { params: Promise<{ projectId: string }> };

export async function GET(_request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { projectId } = await context.params;
    const project = await getContentProductionProject(user.userId, projectId);
    return project ? Response.json({ project }) : Response.json({ error: "Projet de production introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Le projet de production est indisponible." }, { status: 500 });
  }
}

export async function PUT(request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { projectId } = await context.params;
    const body = await request.json() as { project?: unknown };
    const project = readProject(body.project);
    if (project.projectId !== projectId) return Response.json({ error: "L’identifiant du projet ne correspond pas à l’URL." }, { status: 400 });
    return Response.json({ project: await saveContentProductionProject(user.userId, project) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "Le projet de production est invalide." }, { status: 400 });
  }
}

function readProject(value: unknown): ContentProductionProject {
  const project = parseContentProductionProject(value);
  if (!project) {
    throw new Error("Projet de production invalide.");
  }
  return project;
}
