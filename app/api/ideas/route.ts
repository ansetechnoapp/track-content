import type { Platform } from "../../domain/platform";
import { generateIdeas, listIdeas } from "../../server/ideas-service";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";
import { assertProductionOrigin } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const platform: Platform | undefined = new URL(request.url).searchParams.get("platform") === "tiktok" ? "tiktok" : new URL(request.url).searchParams.has("platform") ? "youtube" : undefined;
    return Response.json({ ideas: await listIdeas(user.userId, platform) });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "Les idées sont indisponibles." }, { status: 500 });
  }
}

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as { query?: unknown; channelIds?: unknown; platform?: unknown; audience?: unknown; channelKey?: unknown };
    const platform: Platform = body.platform === "tiktok" ? "tiktok" : "youtube";
    const channelIds = Array.isArray(body.channelIds) ? body.channelIds.filter((value): value is string => typeof value === "string").slice(0, 10) : [];
    return Response.json({ ideas: await generateIdeas(user.userId, { query: typeof body.query === "string" ? body.query : "", channelIds, platform, audience: typeof body.audience === "string" ? body.audience : undefined, channelKey: typeof body.channelKey === "string" ? body.channelKey : undefined }) }, { status: 201 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La génération d’idées a échoué." }, { status: 400 });
  }
}
