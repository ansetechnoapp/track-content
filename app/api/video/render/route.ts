import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { localServiceUrl } from "../../../server/local-service-urls";

export const runtime = "edge";
export const dynamic = "force-dynamic";

const LOCAL_RENDERER_URL = localServiceUrl("video", "/api/video/render");

export async function POST(request: Request) {
  try {
    assertProductionOrigin(request);
    await requireRequestUser();
    let formData: FormData;
    try {
      formData = await request.formData();
    } catch {
      throw new ProductionError("Le formulaire de rendu vidéo est invalide.", 400);
    }
    let response: Response;
    try {
      response = await fetch(LOCAL_RENDERER_URL, { method: "POST", body: formData });
    } catch {
      throw new ProductionError("Le moteur vidéo local n’est pas démarré. Lancez le projet avec pnpm run dev.", 503);
    }
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "Le moteur vidéo local n’est pas démarré. Lancez le projet avec pnpm run dev." });
  }
}
