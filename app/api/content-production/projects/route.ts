import { listContentProductionProjects, saveContentProductionProject } from "../../../server/content-production-project-service";
import { isContentProductionRequestError, readContentProductionProjectBody } from "../../../server/content-production-project-request";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const includeArchived = new URL(request.url).searchParams.get("includeArchived") === "true";
    return Response.json({ projects: await listContentProductionProjects(user.userId, { includeArchived }) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Les projets de production sont indisponibles." }, { status: 500 });
  }
}

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const project = readContentProductionProjectBody(await request.json());
    return Response.json({ project: await saveContentProductionProject(user.userId, project) }, { status: 201 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    if (isContentProductionRequestError(error)) return Response.json({ error: error instanceof Error ? error.message : "Le projet de production est invalide." }, { status: 400 });
    return Response.json({ error: "Les projets de production sont indisponibles." }, { status: 500 });
  }
}
