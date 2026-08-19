import { getSnapshots } from "../../lib/snapshots";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  const url = new URL(request.url);
  const channelId = url.searchParams.get("channelId") || "";
  if (!channelId) return Response.json({ error: "channelId requis" }, { status: 400 });
  try {
    const user = await requireRequestUser();
    return Response.json({ snapshots: await getSnapshots(user.userId, channelId) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "L’historique est indisponible." }, { status: 500 });
  }
}
