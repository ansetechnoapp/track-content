import { ProductionError } from "../../../domain/production-workflow";
import {
  listContentProductionProjects,
  saveContentProductionProject,
} from "../../../server/content-production-project-service";
import { readContentProductionProjectBody } from "../../../server/content-production-project-request";
import { requireRequestUser } from "../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../server/production-http";
export const dynamic = "force-dynamic";

const ORIGIN_FILTERS = new Set(["unclassified", "original", "reused", "hybrid"]);
const CLASSIFICATION_FILTERS = new Set(["unclassified", "classified"]);

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const params = new URL(request.url).searchParams;
    const origin = params.get("origin") || "";
    const classification = params.get("classification") || "";
    if (origin && !ORIGIN_FILTERS.has(origin)) throw new ProductionError("Filtre d'origine invalide.", 422);
    if (classification && !CLASSIFICATION_FILTERS.has(classification)) throw new ProductionError("Filtre de classification invalide.", 422);
    return productionResponse({
      projects: await listContentProductionProjects(user.userId, {
        includeArchived: params.get("includeArchived") === "true",
        origin: origin || undefined,
        classification: classification || undefined,
      }),
      ownerKey: user.userId,
    });
  } catch (error) {
    return productionFailure(error);
  }
}
export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJson(request);
    return productionResponse(
      {
        project: await saveContentProductionProject(
          user.userId,
          readContentProductionProjectBody(body),
          { requestId: body.requestId, coordinatorProof: body.coordinatorProof },
        ),
      },
      201,
    );
  } catch (error) {
    return productionFailure(error);
  }
}
