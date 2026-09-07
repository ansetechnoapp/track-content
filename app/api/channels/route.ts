import { listTrackedChannels } from "../../lib/tracked-channels";
import { collectChannel } from "../../server/tracking-service";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";
import { assertProductionOrigin } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    const user = await requireRequestUser();
    return Response.json({ channels: await listTrackedChannels(user.userId) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "La watchlist est indisponible." }, { status: 500 });
  }
}

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as { url?: unknown };
    if (typeof body.url !== "string" || !body.url.trim()) {
      return Response.json({ error: "url requis" }, { status: 400 });
    }
    const result = await collectChannel(body.url, { ownerUserId: user.userId });
    return Response.json(result, { status: 201 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "L’ajout de la chaîne a échoué." }, { status: 400 });
  }
}
