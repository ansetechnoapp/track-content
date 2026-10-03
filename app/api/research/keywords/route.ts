import { researchKeywords } from "../../../server/research-service";
import { requireRequestUser } from "../../../server/request-user";
import { optionalStringArray, productionFailure, readPlatform, readProductionJsonObject } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJsonObject(request);
    const query = typeof body.query === "string" ? body.query : "";
    const channelIds = optionalStringArray(body.channelIds, "channelIds", 10);
    const platform = readPlatform(body.platform);
    return Response.json(await researchKeywords(user.userId, query, channelIds, { platform, region: typeof body.region === "string" ? body.region : undefined, language: typeof body.language === "string" ? body.language : undefined }));
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "Le service de recherche de mots-clés est indisponible. Réessaie dans quelques instants." });
  }
}
