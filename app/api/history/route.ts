import { getSnapshots } from "../../lib/snapshots";
import type { Platform } from "../../domain/platform";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  const url = new URL(request.url);
  const channelId = url.searchParams.get("channelId") || "";
  const platform: Platform = url.searchParams.get("platform") === "tiktok" ? "tiktok" : "youtube";
  if (!channelId) return Response.json({ error: "channelId requis" }, { status: 400 });
  try {
    const user = await requireRequestUser();
    const snapshots = platform === "tiktok"
      ? await getSnapshots(user.userId, channelId, platform)
      : await getSnapshots(user.userId, channelId);
    return Response.json({ snapshots });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "L’historique est indisponible." }, { status: 500 });
  }
}
