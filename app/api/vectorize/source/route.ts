import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    await requireRequestUser();
    assertProductionOrigin(request);
    throw new ProductionError("L’import externe est désactivé : sélectionne une ressource déjà présente dans le projet CapCut lié.", 410);
  } catch (error) {
    return productionFailure(error);
  }
}
