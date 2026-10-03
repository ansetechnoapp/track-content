import { listChangeEvents, markChangeEventsRead } from "../../lib/change-events";
import { parseAlertReadRequest } from "../../server/alert-request";
import { requireRequestUser } from "../../server/request-user";
import { productionFailure, readProductionJsonObject } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const url = new URL(request.url);
    return Response.json({ events: await listChangeEvents(user.userId, { unreadOnly: url.searchParams.get("unread") === "1" }) });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "La lecture des alertes est indisponible. Réessaie dans quelques instants." });
  }
}

export async function PATCH(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJsonObject(request);
    const ids = parseAlertReadRequest(body);
    await markChangeEventsRead(user.userId, ids);
    return Response.json({ ok: true });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "La mise à jour des alertes est indisponible. Réessaie dans quelques instants." });
  }
}

