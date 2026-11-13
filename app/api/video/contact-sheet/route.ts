import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";
import { localServiceUrl } from "../../../server/local-service-urls";

export const runtime = "edge";
export const dynamic = "force-dynamic";

const LOCAL_RENDERER_URL = localServiceUrl("video", "/api/video/contact-sheet");

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    await requireRequestUser();
    const formData = await request.formData();
    const response = await fetch(LOCAL_RENDERER_URL, { method: "POST", body: formData });
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Le moteur vidéo local n’est pas démarré. Lancez le projet avec pnpm run dev." }, { status: 503 });
  }
}
