import { compareTrackedChannels } from "../../server/public-analysis-service";
import type { Platform } from "../../domain/platform";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";
import { assertProductionOrigin } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as { channelIds?: unknown; platform?: unknown };
    const channelIds = Array.isArray(body.channelIds) ? body.channelIds.filter((value): value is string => typeof value === "string") : [];
    const platform: Platform = body.platform === "tiktok" ? "tiktok" : "youtube";
    return Response.json(await compareTrackedChannels(user.userId, channelIds, platform));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La comparaison a échoué." }, { status: 400 });
  }
}
