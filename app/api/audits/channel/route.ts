import type { Platform } from "../../../domain/platform";
import { auditTrackedChannel } from "../../../server/public-analysis-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const url = new URL(request.url);
    const channelId = url.searchParams.get("channelId") || "";
    const platform: Platform = url.searchParams.get("platform") === "tiktok" ? "tiktok" : "youtube";
    if (!channelId) return Response.json({ error: "channelId requis" }, { status: 400 });
    return Response.json(await auditTrackedChannel(user.userId, channelId, platform));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "L’audit est indisponible." }, { status: 400 });
  }
}

