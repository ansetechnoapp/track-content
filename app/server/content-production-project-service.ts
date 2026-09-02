import {
  parseContentProductionProject,
  type ContentProductionProject,
} from "../domain/content-production.ts";
import {
  ProductionError,
  reconcileProduction,
  safeId,
} from "../domain/production-workflow.ts";
import {
  ensureProductionHistory,
  payloadHash,
  productionDatabase,
  receiptStatement,
  requestAlreadyApplied,
  RevisionConflict,
} from "./production-database.ts";

export function createProjectRepository(db: D1Database) {
  let schemaReady: Promise<void> | undefined;
  function ensureSchema() {
    schemaReady ??= (async () => {
      await db.batch([
        db.prepare(
          "CREATE TABLE IF NOT EXISTS content_production_projects (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,title TEXT NOT NULL,project_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'idee',niche TEXT NOT NULL DEFAULT '',content_type TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id))",
        ),
        db.prepare(
          "CREATE INDEX IF NOT EXISTS idx_content_production_projects_owner_updated ON content_production_projects(owner_user_id,updated_at DESC)",
        ),
        db.prepare(
          "CREATE UNIQUE INDEX IF NOT EXISTS idx_production_origin ON content_production_projects(owner_user_id,json_extract(project_json,'$.origin.ideaId'),json_extract(project_json,'$.origin.variantId')) WHERE json_extract(project_json,'$.origin.ideaId') IS NOT NULL",
        ),
      ]);
      await ensureProductionHistory(db);
    })().catch((error) => {
      schemaReady = undefined;
      throw error;
    });
    return schemaReady;
  }
  async function get(owner: string, id: string) {
    await ensureSchema();
    const row = await db
      .prepare(
        "SELECT project_json AS json FROM content_production_projects WHERE owner_user_id=? AND project_id=?",
      )
      .bind(owner, id)
      .first<{ json: string }>();
    if (!row) return null;
    const project = parseContentProductionProject(JSON.parse(row.json));
    if (!project)
      throw new ProductionError(
        "Ce projet utilise un format invalide ou plus récent. Sa version enregistrée a été conservée.",
        422,
      );
    return reconcileProduction(project);
  }
  async function list(owner: string, includeArchived = false) {
    await ensureSchema();
    const result = await db
      .prepare(
        "SELECT project_json AS json FROM content_production_projects WHERE owner_user_id=? " +
          (includeArchived
            ? ""
            : "AND (json_extract(project_json,'$.archivedAt') IS NULL OR json_extract(project_json,'$.archivedAt')='')") +
          " ORDER BY updated_at DESC",
      )
      .bind(owner)
      .all<{ json: string }>();
    return result.results.map((row) => {
      const project = parseContentProductionProject(JSON.parse(row.json));
      if (!project)
        throw new ProductionError(
          "Un projet est illisible. Aucun projet n’a été écrasé.",
          422,
        );
      return reconcileProduction(project);
    });
  }
  async function save(
    owner: string,
    input: ContentProductionProject,
    options: {
      requestId: string;
      trustedWorkflow?: boolean;
      expectedRevision?: number;
    },
  ) {
    await ensureSchema();
    const requestId = safeId(options.requestId),
      parsed = parseContentProductionProject(input);
    if (!parsed) throw new ProductionError("Projet invalide.");
    safeId(parsed.projectId);
    if (
      [parsed.title, parsed.niche, parsed.contentType].some(
        (v) => v.length > 1000,
      )
    )
      throw new ProductionError(
        "Titre ou classification trop long (1 000 caractères maximum).",
      );
    const hash = await payloadHash(input);
    if (
      await requestAlreadyApplied(
        db,
        owner,
        "project",
        parsed.projectId,
        requestId,
        hash,
      )
    )
      return (await get(owner, parsed.projectId))!;
    const existing = await get(owner, parsed.projectId),
      expected = options.expectedRevision ?? parsed.revision;
    if ((existing?.revision ?? 0) !== expected)
      throw new RevisionConflict(existing);
    if (existing && !options.trustedWorkflow) {
      parsed.workflow = existing.workflow;
      parsed.origin = existing.origin;
    }
    if (
      !existing &&
      !options.trustedWorkflow &&
      (parsed.workflow.media.length ||
        parsed.workflow.attempts.length ||
        parsed.workflow.reviews.length ||
        parsed.workflow.events.length ||
        parsed.workflow.packages.length ||
        parsed.workflow.learnings.length ||
        Object.keys(parsed.workflow.selectedClips).length ||
        parsed.origin)
    )
      throw new ProductionError(
        "Utilise la restauration contrôlée ou le transfert depuis une idée.",
      );
    const now = new Date().toISOString();
    const next = reconcileProduction(
      { ...parsed, revision: expected + 1, updatedAt: now },
      existing ?? undefined,
    );
    const json = JSON.stringify(next);
    if (new TextEncoder().encode(json).length > 1500000)
      throw new ProductionError(
        "Le dossier dépasse 1,5 Mo de métadonnées. Exporte une sauvegarde avant de répartir la production.",
        413,
      );
    const status =
      [...next.stages].reverse().find((s) => s.done)?.status ?? "idee";
    const statements: D1PreparedStatement[] = [];
    if (existing)
      statements.push(
        db
          .prepare(
            "INSERT OR IGNORE INTO production_document_history (owner_user_id,kind,document_id,revision,document_json,created_at) SELECT owner_user_id,'project',project_id,COALESCE(json_extract(project_json,'$.revision'),0),project_json,? FROM content_production_projects WHERE owner_user_id=? AND project_id=? AND COALESCE(json_extract(project_json,'$.revision'),0)=?",
          )
          .bind(now, owner, next.projectId, expected),
      );
    const updateIndex = statements.length;
    statements.push(
      existing
        ? db
            .prepare(
              "UPDATE content_production_projects SET title=?,project_json=?,status=?,niche=?,content_type=?,updated_at=? WHERE owner_user_id=? AND project_id=? AND COALESCE(json_extract(project_json,'$.revision'),0)=?",
            )
            .bind(
              next.title,
              json,
              status,
              next.niche,
              next.contentType,
              now,
              owner,
              next.projectId,
              expected,
            )
        : db
            .prepare(
              "INSERT INTO content_production_projects (owner_user_id,project_id,title,project_json,status,niche,content_type,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(owner_user_id,project_id) DO NOTHING",
            )
            .bind(
              owner,
              next.projectId,
              next.title,
              json,
              status,
              next.niche,
              next.contentType,
              now,
              now,
            ),
    );
    statements.push(
      receiptStatement(
        db,
        owner,
        "project",
        next.projectId,
        requestId,
        hash,
        now,
      ),
    );
    const results = await db.batch(statements);
    if (!results[updateIndex].meta.changes) {
      if (
        await requestAlreadyApplied(
          db,
          owner,
          "project",
          next.projectId,
          requestId,
          hash,
        )
      )
        return (await get(owner, next.projectId))!;
      throw new RevisionConflict(await get(owner, next.projectId));
    }
    // Twenty rolling autosave checkpoints; attempts, prompts and reviews are never trimmed.
    await db
      .prepare(
        "DELETE FROM production_document_history WHERE owner_user_id=? AND kind='project' AND document_id=? AND revision<?",
      )
      .bind(owner, next.projectId, Math.max(0, next.revision - 20))
      .run();
    return next;
  }
  return { get, list, save };
}
let repository: ReturnType<typeof createProjectRepository> | undefined;
async function repo() {
  repository ??= createProjectRepository(await productionDatabase());
  return repository;
}
export async function saveContentProductionProject(
  ownerUserId: string,
  project: ContentProductionProject,
  options: {
    requestId?: string;
    trustedWorkflow?: boolean;
    expectedRevision?: number;
  } = {},
) {
  return (await repo()).save(ownerUserId, project, {
    ...options,
    requestId: options.requestId ?? crypto.randomUUID(),
  });
}
export async function listContentProductionProjects(
  ownerUserId: string,
  options: { includeArchived?: boolean } = {},
) {
  return (await repo()).list(ownerUserId, options.includeArchived);
}
export async function getContentProductionProject(
  ownerUserId: string,
  projectId: string,
) {
  return (await repo()).get(ownerUserId, projectId);
}
