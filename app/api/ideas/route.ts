import type { Platform } from "../../domain/platform";
import { ClientRequestError } from "../../domain/errors";
import { generateIdeas, listIdeas } from "../../server/ideas-service";
import { requireRequestUser } from "../../server/request-user";
import { optionalStringArray, productionFailure, readPlatform, readProductionJsonObject } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const platform: Platform | undefined = new URL(request.url).searchParams.get("platform") === "tiktok" ? "tiktok" : new URL(request.url).searchParams.has("platform") ? "youtube" : undefined;
    return Response.json({ ideas: await listIdeas(user.userId, platform) });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "La lecture des idées est indisponible. Réessaie dans quelques instants." });
  }
}

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJsonObject(request);
    if (body.query !== undefined && typeof body.query !== "string") throw new ClientRequestError("Le sujet des idées doit être un texte.");
    if (body.audience !== undefined && typeof body.audience !== "string") throw new ClientRequestError("Le public visé doit être un texte.");
    if (body.channelKey !== undefined && typeof body.channelKey !== "string") throw new ClientRequestError("La clé de format doit être un texte.");
    const platform = readPlatform(body.platform);
    const channelIds = optionalStringArray(body.channelIds, "channelIds", 10);
    return Response.json({ ideas: await generateIdeas(user.userId, { query: typeof body.query === "string" ? body.query : "", channelIds, platform, audience: typeof body.audience === "string" ? body.audience : undefined, channelKey: typeof body.channelKey === "string" ? body.channelKey : undefined }) }, { status: 201 });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "La génération d’idées est indisponible. Réessaie dans quelques instants." });
  }
}
