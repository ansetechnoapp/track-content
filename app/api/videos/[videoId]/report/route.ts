import { getVideoReport } from "../../../../server/video-analysis-service";
import { isUnauthorized, requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";

type RouteContext = { params: Promise<{ videoId: string }> };

export async function GET(_request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { videoId } = await context.params;
    const platform = new URL(_request.url).searchParams.get("platform") === "tiktok" ? "tiktok" : "youtube";
    const report = await getVideoReport(user.userId, videoId, platform);
    return report ? Response.json({ report }) : Response.json({ error: "Rapport introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Le rapport est indisponible." }, { status: 500 });
  }
}
