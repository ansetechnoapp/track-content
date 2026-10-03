import { analyzePublicVideo } from "../../../server/video-analysis-service";
import { requireRequestUser } from "../../../server/request-user";
import { productionFailure, readProductionJsonObject } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJsonObject(request);
    if (typeof body.url !== "string" || !body.url.trim()) return Response.json({ error: "url requis" }, { status: 400 });
    return Response.json({ report: await analyzePublicVideo(user.userId, body.url) });
  } catch (error) {
    const timedOut = error instanceof Error && (error.name === "TimeoutError" || /abort|timeout|timed out/i.test(error.message));
    if (timedOut) return Response.json({ error: "La source vidéo met trop de temps à répondre. Réessaie dans quelques instants." }, { status: 504 });
    return productionFailure(error, { unavailableMessage: "L’analyse vidéo est indisponible. Réessaie dans quelques instants." });
  }
}
