import { ProductionError } from "../../../../../domain/production-workflow";
import { requireRequestUser } from "../../../../../server/request-user";
import { getContentProductionProject } from "../../../../../server/content-production-project-service";
import { productionDatabase } from "../../../../../server/production-database";
import {
  productionFailure,
  productionResponse,
} from "../../../../../server/production-http";
export const dynamic = "force-dynamic";
export async function GET(
  request: Request,
  context: { params: Promise<{ projectId: string }> },
) {
  try {
    const user = await requireRequestUser(),
      { projectId } = await context.params;
    if (!(await getContentProductionProject(user.userId, projectId)))
      throw new ProductionError("Projet introuvable.", 404);
    const db = await productionDatabase(),
      revision = new URL(request.url).searchParams.get("revision");
    if (revision !== null) {
      const row = await db
        .prepare(
          "SELECT document_json AS json FROM production_document_history WHERE owner_user_id=? AND kind='project' AND document_id=? AND revision=?",
        )
        .bind(user.userId, projectId, Number(revision))
        .first<{ json: string }>();
      if (!row)
        throw new ProductionError("Révision absente de l’historique.", 404);
      return productionResponse({ project: JSON.parse(row.json) });
    }
    const rows = await db
      .prepare(
        "SELECT revision,created_at AS createdAt FROM production_document_history WHERE owner_user_id=? AND kind='project' AND document_id=? ORDER BY revision DESC LIMIT 20",
      )
      .bind(user.userId, projectId)
      .all<{ revision: number; createdAt: string }>();
    return productionResponse({ revisions: rows.results });
  } catch (error) {
    return productionFailure(error);
  }
}
