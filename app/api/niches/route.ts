import {
  listChannelNicheLinks,
  listNicheDefinitions,
  upsertNicheDefinition,
} from "../../lib/channel-niches";
import { assertProductionOrigin } from "../../server/production-http";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    const user = await requireRequestUser();
    const [niches, links] = await Promise.all([
      listNicheDefinitions(user.userId),
      listChannelNicheLinks(user.userId),
    ]);
    return Response.json({ niches, links });
  } catch (error) {
    if (isUnauthorized(error)) {
      return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    }
    return Response.json({ error: "Le catalogue de niches est indisponible." }, { status: 500 });
  }
}

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = await request.json() as {
      id?: unknown;
      label?: unknown;
      description?: unknown;
      promise?: unknown;
      pillars?: unknown;
      editorialFit?: unknown;
      source?: unknown;
    };
    if (typeof body.label !== "string" || !body.label.trim()) {
      return Response.json({ error: "label requis" }, { status: 400 });
    }
    const niche = await upsertNicheDefinition(user.userId, {
      id: typeof body.id === "string" ? body.id : undefined,
      label: body.label,
      description: typeof body.description === "string" ? body.description : undefined,
      promise: typeof body.promise === "string" ? body.promise : undefined,
      pillars: Array.isArray(body.pillars)
        ? body.pillars.filter((item): item is string => typeof item === "string")
        : undefined,
      editorialFit: typeof body.editorialFit === "number" ? body.editorialFit : undefined,
      source: body.source === "desktop" ? "desktop" : "custom",
    });
    return Response.json({ niche }, { status: 201 });
  } catch (error) {
    if (isUnauthorized(error)) {
      return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    }
    const message = error instanceof Error ? error.message : "La création de la niche a échoué.";
    return Response.json({ error: message }, { status: 400 });
  }
}
