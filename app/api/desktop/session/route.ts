import { productionDatabase } from "../../../server/production-database";
import { requireRequestUser } from "../../../server/request-user";
import { isLocalDesktopHost } from "../../../../tools/desktop-session-protocol.mjs";

export const dynamic = "force-dynamic";

const sessionInstanceId = crypto.randomUUID();

export async function GET(request: Request) {
  if (process.env.NODE_ENV !== "development" || !isLocalDesktopHost(request.headers.get("host"))) {
    return Response.json({ error: "Session Desktop disponible uniquement en développement local." }, { status: 404 });
  }

  try {
    const user = await requireRequestUser();
    const database = await productionDatabase();
    const probe = await database.prepare("SELECT 1 AS ready").first<{ ready: number }>();
    if (probe?.ready !== 1) {
      return Response.json({ error: "La base D1 locale n’a pas confirmé sa disponibilité." }, { status: 503 });
    }

    return Response.json({
      schema_version: 1,
      service_id: "track-content-web-dev",
      protocol_version: 1,
      environment: "development",
      tools_path: "/tools",
      instance_id: process.env.TRACK_DESKTOP_SESSION_ID || sessionInstanceId,
      owner_key: user.userId,
      persistence: { kind: "cloudflare-d1", ready: true, mode: "local-development" },
    }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    const message = error instanceof Error ? error.message : "Session Desktop indisponible.";
    return Response.json({ error: message }, { status: 503, headers: { "Cache-Control": "no-store" } });
  }
}
