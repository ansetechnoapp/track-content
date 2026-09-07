import { listChangeEvents, markChangeEventsRead } from "../../lib/change-events";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";
import { assertProductionOrigin } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const url = new URL(request.url);
    return Response.json({ events: await listChangeEvents(user.userId, { unreadOnly: url.searchParams.get("unread") === "1" }) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "Les alertes sont indisponibles." }, { status: 500 });
  }
}

export async function PATCH(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as { ids?: unknown };
    const ids = Array.isArray(body.ids) ? body.ids.filter((value): value is number => typeof value === "number") : [];
    await markChangeEventsRead(user.userId, ids);
    return Response.json({ ok: true });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La mise à jour des alertes a échoué." }, { status: 400 });
  }
}

