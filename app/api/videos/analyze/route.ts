import { analyzePublicVideo } from "../../../server/video-analysis-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as { url?: unknown };
    if (typeof body.url !== "string" || !body.url.trim()) return Response.json({ error: "url requis" }, { status: 400 });
    return Response.json({ report: await analyzePublicVideo(user.userId, body.url) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    const timedOut = error instanceof Error && (error.name === "TimeoutError" || /abort|timeout|timed out/i.test(error.message));
    return Response.json({ error: timedOut ? "YouTube met trop de temps à répondre. Réessayez dans quelques instants." : error instanceof Error ? error.message : "L’analyse vidéo a échoué." }, { status: timedOut ? 504 : 400 });
  }
}
