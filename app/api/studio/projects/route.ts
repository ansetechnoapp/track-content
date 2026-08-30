import { listStudioProjects } from "../../../server/studio-project-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    const user = await requireRequestUser();
    return Response.json({ projects: await listStudioProjects(user.userId) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Les projets Studio sont indisponibles." }, { status: 500 });
  }
}
