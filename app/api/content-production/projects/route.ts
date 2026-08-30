import { parseContentProductionProject, type ContentProductionProject } from "../../../domain/content-production";
import { listContentProductionProjects, saveContentProductionProject } from "../../../server/content-production-project-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    const user = await requireRequestUser();
    return Response.json({ projects: await listContentProductionProjects(user.userId) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Les projets de production sont indisponibles." }, { status: 500 });
  }
}

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await request.json() as { project?: unknown };
    const project = readProject(body.project);
    return Response.json({ project: await saveContentProductionProject(user.userId, project) }, { status: 201 });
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
