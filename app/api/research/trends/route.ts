import { researchTrends } from "../../../server/research-service";
import type { Platform } from "../../../domain/platform";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as { query?: unknown; channelIds?: unknown; platform?: unknown; region?: unknown; language?: unknown };
    const query = typeof body.query === "string" ? body.query : "";
    const channelIds = Array.isArray(body.channelIds) ? body.channelIds.filter((value): value is string => typeof value === "string") : [];
    const platform: Platform = body.platform === "tiktok" ? "tiktok" : "youtube";
    return Response.json(await researchTrends(user.userId, query, channelIds, { platform, region: typeof body.region === "string" ? body.region : undefined, language: typeof body.language === "string" ? body.language : undefined }));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La recherche de tendances est indisponible." }, { status: 400 });
  }
}
