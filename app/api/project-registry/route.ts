import { isLocalDesktopHost } from "../../../tools/desktop-session-protocol.mjs";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";
import { localServiceUrl } from "../../server/local-service-urls";

export const dynamic = "force-dynamic";
export const runtime = "nodejs";

function failure(code: string, message: string, status: number) {
  return Response.json(
    { schemaVersion: 2, error: { code, message } },
    { status, headers: { "Cache-Control": "no-store" } },
  );
}

export async function GET(request: Request) {
  if (process.env.NODE_ENV !== "development" || !isLocalDesktopHost(request.headers.get("host"))) {
    return failure("LOCAL_DESKTOP_REQUIRED", "Le registre partagé est consultable uniquement depuis la session locale de Desktop.", 404);
  }
  try {
    await requireRequestUser();
  } catch (error) {
    return failure(
      isUnauthorized(error) ? "SESSION_USER_UNAVAILABLE" : "SESSION_CHECK_FAILED",
      isUnauthorized(error) ? "La session locale ne peut pas être confirmée." : "La vérification de session a échoué.",
      isUnauthorized(error) ? 401 : 503,
    );
  }

  try {
    const response = await fetch(localServiceUrl("dossier", "/registry/audit"), { signal: AbortSignal.timeout(30000), cache: "no-store" });
    if (!response.ok) throw new Error("Service du registre indisponible.");
    const report = await response.json();
    return Response.json(report, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    console.error("[project-registry] audit failed", error);
    return failure("REGISTRY_AUDIT_FAILED", "Le contrôle du registre a échoué. Consulte le journal local pour le diagnostic; aucun changement de projet n’a été autorisé.", 503);
  }
}
