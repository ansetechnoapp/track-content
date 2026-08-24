import type { Platform } from "../../../domain/platform";
import { listResearchHistory } from "../../../server/research-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const value = new URL(request.url).searchParams.get("platform");
    const platform: Platform | undefined = value === "youtube" || value === "tiktok" ? value : undefined;
    return Response.json({ searches: await listResearchHistory(user.userId, platform) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "L’historique de recherche est indisponible." }, { status: 500 });
  }
}

