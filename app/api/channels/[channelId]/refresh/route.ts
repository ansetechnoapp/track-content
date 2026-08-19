import { getTrackedChannel } from "../../../../lib/tracked-channels";
import { collectChannel } from "../../../../server/tracking-service";
import { isUnauthorized, requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";

type RouteContext = { params: Promise<{ channelId: string }> };

export async function POST(_request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const tracked = await getTrackedChannel(user.userId, channelId);
    if (!tracked) return Response.json({ error: "Chaîne introuvable." }, { status: 404 });
    return Response.json(await collectChannel(tracked.channelUrl, { register: false, ownerUserId: user.userId }));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La collecte a échoué." }, { status: 400 });
  }
}
