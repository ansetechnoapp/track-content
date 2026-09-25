import { ProductionError } from "../../../domain/production-workflow";
import {
  listContentProductionMedia,
} from "../../../server/content-production-project-service";
import type { MediaSurface } from "../../../domain/content-media";
import { requireRequestUser } from "../../../server/request-user";
import { productionFailure, productionResponse } from "../../../server/production-http";

export const dynamic = "force-dynamic";

const ORIGINS = new Set(["unclassified", "original", "reused", "hybrid"]);
const CLASSIFICATIONS = new Set(["unclassified", "classified"]);
const SURFACES = new Set(["asset", "workflow", "tool", "capcut"]);

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const params = new URL(request.url).searchParams;
    const origin = params.get("origin") || "";
    const classification = params.get("classification") || "";
    const detail = params.get("detail") || "";
    const treatment = params.get("treatment") || "";
    const surface = params.get("surface") || "";
    if (origin && !ORIGINS.has(origin)) throw new ProductionError("Filtre d'origine invalide.", 422);
    if (classification && !CLASSIFICATIONS.has(classification)) throw new ProductionError("Filtre de classification invalide.", 422);
    if (surface && !SURFACES.has(surface)) throw new ProductionError("Filtre de surface invalide.", 422);
    const media = await listContentProductionMedia(user.userId, {
      projectId: params.get("projectId")?.trim() || undefined,
      classification: classification || undefined,
      origin: origin || undefined,
      detail: detail.trim() || undefined,
      treatment: treatment.trim() || undefined,
      surface: (surface || undefined) as MediaSurface | undefined,
    });
    return productionResponse({ media });
  } catch (error) {
    return productionFailure(error);
  }
}
