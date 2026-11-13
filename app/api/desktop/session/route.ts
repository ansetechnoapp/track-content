import { productionDatabase } from "../../../server/production-database";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { ProductionError } from "../../../domain/production-workflow";
import { isLocalDesktopHost } from "../../../../tools/desktop-session-protocol.mjs";

export const dynamic = "force-dynamic";

const sessionInstanceId = crypto.randomUUID();

function sessionFailure(code: string, message: string, status = 503) {
  return Response.json(
    { schema_version: 1, error: { code, message } },
    { status, headers: { "Cache-Control": "no-store" } },
  );
}

export async function GET(request: Request) {
  if (process.env.NODE_ENV !== "development" || !isLocalDesktopHost(request.headers.get("host"))) {
    return sessionFailure(
      "SESSION_ENVIRONMENT_MISMATCH",
      "La route Desktop est disponible uniquement en développement local.",
      404,
    );
  }

  let user: Awaited<ReturnType<typeof requireRequestUser>>;
  try {
    user = await requireRequestUser();
  } catch (error) {
    if (isUnauthorized(error)) {
      return sessionFailure(
        "SESSION_USER_UNAVAILABLE",
        "L’utilisateur de la session locale n’a pas pu être confirmé.",
      );
    }
    return sessionFailure(
      "SESSION_AUTH_CHECK_FAILED",
      "La vérification de la session utilisateur locale a échoué.",
    );
  }

  let database: D1Database;
  try {
    database = await productionDatabase();
  } catch (error) {
    return sessionFailure(
      error instanceof ProductionError && error.status === 503
        ? "D1_UNAVAILABLE"
        : "D1_INITIALIZATION_FAILED",
      error instanceof ProductionError && error.status === 503
        ? "La base D1 locale n’est pas disponible dans cette instance."
        : "L’initialisation de la base D1 locale a échoué.",
    );
  }

  let probe: { ready: number } | null;
  try {
    probe = await database.prepare("SELECT 1 AS ready").first<{ ready: number }>();
  } catch {
    return sessionFailure(
      "D1_PROBE_FAILED",
      "La vérification de disponibilité de D1 a échoué.",
    );
  }
  if (probe?.ready !== 1) {
    return sessionFailure(
      "D1_NOT_READY",
      "La base D1 locale n’a pas confirmé sa disponibilité.",
    );
  }

  return Response.json({
    schema_version: 1,
    service_id: "track-content-web-dev",
    protocol_version: 1,
    environment: "development",
    tools_path: "/tools",
    instance_id: process.env.TRACK_DESKTOP_SESSION_ID || sessionInstanceId,
    worktree_id: process.env.TRACK_WORKTREE_ID || null,
    owner_key: user.userId,
    persistence: { kind: "cloudflare-d1", ready: true, mode: "local-development" },
  }, { headers: { "Cache-Control": "no-store" } });
}
