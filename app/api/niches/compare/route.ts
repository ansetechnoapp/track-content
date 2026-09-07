import { compareReferenceChannels } from "../../../server/niche-analysis-service";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    await requireRequestUser();
    const body = await request.json() as { referenceIds?: unknown };
    const referenceIds = Array.isArray(body.referenceIds)
      ? body.referenceIds.filter((value): value is string => typeof value === "string")
      : [];
    return Response.json(await compareReferenceChannels(referenceIds));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    const message = error instanceof Error ? error.message : "La comparaison des références a échoué.";
    return Response.json({ error: message }, { status: 400 });
  }
}
