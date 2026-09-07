import { collectChannel } from "../../server/tracking-service";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";
import { assertProductionOrigin } from "../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  const url = new URL(request.url);
  const rawChannelUrl = url.searchParams.get("url") || "";

  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    return Response.json(await collectChannel(rawChannelUrl, { ownerUserId: user.userId }));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    const message = error instanceof Error ? error.message : "La collecte YouTube a échoué.";
    const timedOut = error instanceof Error && (error.name === "TimeoutError" || /abort|timeout|timed out/i.test(error.message));
    return Response.json({ error: timedOut ? "YouTube met trop de temps à répondre. Réessayez dans quelques instants." : message }, { status: timedOut ? 504 : 400 });
  }
}

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const body = (await request.json()) as { url?: string };
    return Response.json(await collectChannel(body.url || "", { ownerUserId: user.userId }));
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    const message = error instanceof Error ? error.message : "Requête invalide.";
    const timedOut = error instanceof Error && (error.name === "TimeoutError" || /abort|timeout|timed out/i.test(error.message));
    return Response.json({ error: timedOut ? "YouTube met trop de temps à répondre. Réessayez dans quelques instants." : message }, { status: timedOut ? 504 : 400 });
  }
}
