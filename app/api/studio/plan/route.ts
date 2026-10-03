import type { RightsStatus } from "../../../domain/studio";
import { createStudioPlan } from "../../../server/studio-service";
import { saveStudioProject } from "../../../server/studio-project-service";
import { requireRequestUser } from "../../../server/request-user";
import { productionFailure, readProductionJsonObject } from "../../../server/production-http";

const RIGHTS: RightsStatus[] = ["owned", "licensed", "public-domain", "permission-pending", "unknown"];

export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJsonObject(request);
    if (typeof body.url !== "string" || !body.url.trim()) return Response.json({ error: "url requis" }, { status: 400 });
    if (typeof body.rightsStatus !== "string" || !RIGHTS.includes(body.rightsStatus as RightsStatus)) return Response.json({ error: "statut des droits requis" }, { status: 400 });
    const ideaContext = isIdeaContext(body.ideaContext) ? body.ideaContext : undefined;
    const plan = await createStudioPlan({
      rawUrl: body.url,
      rightsStatus: body.rightsStatus as RightsStatus,
      rightsNote: typeof body.rightsNote === "string" ? body.rightsNote : "",
      niche: typeof body.niche === "string" ? body.niche : undefined,
      audience: typeof body.audience === "string" ? body.audience : undefined,
      ideaContext,
    });
    await saveStudioProject(user.userId, plan);
    return Response.json({ plan });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "La préparation du plan est indisponible. Réessaie dans quelques instants." });
  }
}

function isIdeaContext(value: unknown): value is { title: string; angle: string; promise: string; format: string } {
  if (!value || typeof value !== "object") return false;
  const item = value as Record<string, unknown>;
  return ["title", "angle", "promise", "format"].every((key) => typeof item[key] === "string" && item[key].trim().length > 0 && item[key].length <= 500);
}
