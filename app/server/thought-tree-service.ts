import { parseThoughtTree, type ThoughtTree } from "../domain/thought-tree.ts";
import {
  makeBlankProductionProject,
  type ContentProductionProject,
} from "../domain/content-production.ts";
import { ProductionError, safeId } from "../domain/production-workflow.ts";
import {
  ensureProductionHistory,
  payloadHash,
  productionDatabase,
  receiptStatement,
  requestAlreadyApplied,
  RevisionConflict,
} from "./production-database.ts";
import {
  getContentProductionProject,
  listContentProductionProjects,
  saveContentProductionProject,
} from "./content-production-project-service.ts";

export function createThoughtRepository(db: D1Database) {
  let ready: Promise<void> | undefined;
  function schema() {
    ready ??= (async () => {
      await db.batch([
        db.prepare(
          "CREATE TABLE IF NOT EXISTS content_ideas (id INTEGER PRIMARY KEY AUTOINCREMENT,owner_user_id TEXT NOT NULL,platform TEXT NOT NULL DEFAULT 'youtube',title TEXT NOT NULL,idea_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'new',created_at TEXT NOT NULL,updated_at TEXT NOT NULL)",
        ),
        db.prepare(
          "CREATE UNIQUE INDEX IF NOT EXISTS idx_content_ideas_owner_tree ON content_ideas(owner_user_id,json_extract(idea_json,'$.tree.ideaId')) WHERE json_extract(idea_json,'$.tree.ideaId') IS NOT NULL",
        ),
      ]);
      await ensureProductionHistory(db);
    })().catch((e) => {
      ready = undefined;
      throw e;
    });
    return ready;
  }
  async function list(owner: string) {
    await schema();
    const rows = await db
      .prepare(
        "SELECT idea_json AS json FROM content_ideas WHERE owner_user_id=? AND json_extract(idea_json,'$.tree.ideaId') IS NOT NULL ORDER BY updated_at DESC",
      )
      .bind(owner)
      .all<{ json: string }>();
    return rows.results.map((r) => parseThoughtTree(JSON.parse(r.json).tree));
  }
  async function get(owner: string, id: string) {
    await schema();
    const row = await db
      .prepare(
        "SELECT idea_json AS json FROM content_ideas WHERE owner_user_id=? AND json_extract(idea_json,'$.tree.ideaId')=?",
      )
      .bind(owner, id)
      .first<{ json: string }>();
    return row ? parseThoughtTree(JSON.parse(row.json).tree) : null;
  }
  async function save(owner: string, input: ThoughtTree, requestId: string) {
    await schema();
    safeId(requestId);
    const tree = parseThoughtTree(input),
      hash = await payloadHash(input);
    if (
      await requestAlreadyApplied(
        db,
        owner,
        "idea",
        tree.ideaId,
        requestId,
        hash,
      )
    )
      return (await get(owner, tree.ideaId))!;
    const old = await get(owner, tree.ideaId);
    if ((old?.revision ?? 0) !== tree.revision) throw new RevisionConflict(old);
    const now = new Date().toISOString();
    const next = { ...tree, revision: tree.revision + 1, updatedAt: now };
    const selected = tree.variants.find((v) => v.selected);
    const idea = {
      id: null,
      platform: "youtube",
      title: tree.ideaTitle,
      angle: selected?.angle ?? tree.ideaQuestion,
      audience: tree.audience,
      promise: selected?.angle ?? "",
      format: "À définir",
      hook: "",
      structure: [],
      reason: tree.ideaQuestion,
      sourceProfileIds: [],
      sourceVideoIds: [],
      keywords: [],
      competition: "inconnue",
      originalityRisk: "à vérifier",
      status: "new",
      createdAt: old?.updatedAt ?? now,
      updatedAt: now,
      tree: next,
    };
    const json = JSON.stringify(idea);
    if (new TextEncoder().encode(json).length > 1000000)
      throw new ProductionError(
        "Arbre trop volumineux : exporte-le avant de le répartir.",
        413,
      );
    const queries: D1PreparedStatement[] = [];
    if (old)
      queries.push(
        db
          .prepare(
            "INSERT OR IGNORE INTO production_document_history (owner_user_id,kind,document_id,revision,document_json,created_at) SELECT owner_user_id,'idea',?,COALESCE(json_extract(idea_json,'$.tree.revision'),0),json_extract(idea_json,'$.tree'),? FROM content_ideas WHERE owner_user_id=? AND json_extract(idea_json,'$.tree.ideaId')=? AND COALESCE(json_extract(idea_json,'$.tree.revision'),0)=?",
          )
          .bind(tree.ideaId, now, owner, tree.ideaId, tree.revision),
      );
    const index = queries.length;
    queries.push(
      old
        ? db
            .prepare(
              "UPDATE content_ideas SET title=?,idea_json=?,updated_at=? WHERE owner_user_id=? AND json_extract(idea_json,'$.tree.ideaId')=? AND COALESCE(json_extract(idea_json,'$.tree.revision'),0)=?",
            )
            .bind(tree.ideaTitle, json, now, owner, tree.ideaId, tree.revision)
        : db
            .prepare(
              "INSERT INTO content_ideas (owner_user_id,platform,title,idea_json,status,created_at,updated_at) VALUES (?,'youtube',?,?,'new',?,?) ON CONFLICT DO NOTHING",
            )
            .bind(owner, tree.ideaTitle, json, now, now),
    );
    queries.push(
      receiptStatement(db, owner, "idea", tree.ideaId, requestId, hash, now),
    );
    const result = await db.batch(queries);
    if (!result[index].meta.changes) {
      if (
        await requestAlreadyApplied(
          db,
          owner,
          "idea",
          tree.ideaId,
          requestId,
          hash,
        )
      )
        return (await get(owner, tree.ideaId))!;
      throw new RevisionConflict(await get(owner, tree.ideaId));
    }
    await db
      .prepare(
        "DELETE FROM production_document_history WHERE owner_user_id=? AND kind='idea' AND document_id=? AND revision<?",
      )
      .bind(owner, tree.ideaId, Math.max(0, next.revision - 20))
      .run();
    return next;
  }
  return { get, list, save };
}
let repository: ReturnType<typeof createThoughtRepository> | undefined;
export async function thoughtRepository() {
  repository ??= createThoughtRepository(await productionDatabase());
  return repository;
}

export async function promoteThought(
  owner: string,
  ideaId: string,
  variantId: string,
  expectedRevision: number,
  targetProjectId?: string,
): Promise<ContentProductionProject> {
  const tree = await (await thoughtRepository()).get(owner, ideaId);
  if (!tree) throw new ProductionError("Idée introuvable.", 404);
  if (tree.revision !== expectedRevision) throw new RevisionConflict(tree);
  const variant = tree.variants.find((v) => v.id === variantId);
  if (!variant || !variant.angle.trim())
    throw new ProductionError(
      "Renseigne l’angle de la variante avant de la préparer.",
    );
  const linked = (
    await listContentProductionProjects(owner, { includeArchived: true })
  ).find(
    (p) => p.origin?.ideaId === ideaId && p.origin.variantId === variantId,
  );
  if (linked) return linked;
  const projectId = targetProjectId
    ? safeId(targetProjectId)
    : `idea-${ideaId}-${variantId}`;
  const existing = await getContentProductionProject(owner, projectId);
  if (
    existing?.origin &&
    (existing.origin.ideaId !== ideaId ||
      existing.origin.variantId !== variantId)
  )
    throw new ProductionError(
      "Ce projet est déjà lié à une autre variante.",
      409,
    );
  if (targetProjectId && !existing)
    throw new ProductionError("Projet cible introuvable.", 404);
  const project =
    existing ?? makeBlankProductionProject(projectId, tree.ideaTitle);
  const next = {
    ...project,
    origin: {
      ideaId,
      variantId,
      ideaRevision: tree.revision,
      title: tree.ideaTitle,
      angle: variant.angle,
      sourceIds: tree.sources.map((s) => s.id),
    },
  };
  if (!existing) {
    next.audience = variant.audience || tree.audience;
    next.promise = variant.angle;
    next.niche = tree.niche;
    next.editorialLine = variant.title;
    next.publicationChannel = tree.destination;
    // The legacy idea-to-production route cannot choose a real CapCut draft.
    // Keep the promoted content recoverable, but never create an active Studio
    // project that violates the mandatory Studio/CapCut relationship.
    next.archivedAt = new Date().toISOString();
    next.updatedAt = next.archivedAt;
  }
  try {
    return await saveContentProductionProject(owner, next, {
      trustedWorkflow: true,
      requestId: `promote-${ideaId}-${variantId}`,
    });
  } catch (error) {
    const current = (
      await listContentProductionProjects(owner, { includeArchived: true })
    ).find(
      (p) => p.origin?.ideaId === ideaId && p.origin.variantId === variantId,
    );
    if (current) return current;
    throw error;
  }
}
