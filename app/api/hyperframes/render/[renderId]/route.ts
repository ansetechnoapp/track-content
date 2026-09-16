import { productionFailure } from "../../../../server/production-http";
import { requireRequestUser } from "../../../../server/request-user";
import { getHyperFramesRender } from "../../../../../tools/hyperframes-render-service.mjs";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function GET(_request: Request, context: { params: Promise<{ renderId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { renderId } = await context.params;
    const render = await getHyperFramesRender(decodeURIComponent(renderId), user.userId);
    return render ? Response.json({ render }) : Response.json({ error: "Rendu HyperFrames introuvable." }, { status: 404 });
  } catch (error) {
    return productionFailure(error);
  }
}
