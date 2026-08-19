import { researchKeywords } from "../../../server/research-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await request.json() as { query?: unknown; channelIds?: unknown };
    const query = typeof body.query === "string" ? body.query : "";
    const channelIds = Array.isArray(body.channelIds) ? body.channelIds.filter((value): value is string => typeof value === "string") : [];
    return Response.json(await researchKeywords(user.userId, query, channelIds));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La recherche est indisponible." }, { status: 400 });
  }
}

