import {
  createIdeaDraft,
  markdownToIdeaDraft,
  parseIdeaDraft,
  type DraftStatus,
  type IdeaDraft,
} from "../domain/idea-draft.ts";
import { newThoughtTree, type ThoughtTree } from "../domain/thought-tree.ts";
import { ProductionError, record, safeId } from "../domain/production-workflow.ts";
import {
  ensureProductionHistory,
  payloadHash,
  productionDatabase,
  receiptStatement,
  requestAlreadyApplied,
  RevisionConflict,
} from "./production-database.ts";
import { thoughtRepository } from "./thought-tree-service.ts";

type DraftSaveOptions = {
  requestId?: string;
  expectedRevision?: number;
  forceArchive?: boolean;
};

function meaningful(draft: IdeaDraft): boolean {
  return Boolean(
    (draft.title.trim() && !["Sans titre", "Nouvelle carte"].includes(draft.title.trim())) ||
      draft.description.trim() ||
      draft.bodyMarkdown.trim() ||
      draft.sources.length ||
      draft.tags.length ||
      draft.attachments.length ||
      draft.customFields.some((field) => String(field.value).trim()),
  );
}

function ensureArchivable(draft: IdeaDraft, previous: IdeaDraft | null, forceArchive = false) {
  if (!forceArchive && draft.status === "archivee" && (previous?.status === "brut" || !meaningful(draft)))
    throw new ProductionError("Mets la carte au propre avant de l’archiver.");
}

function parseStored(value: string): IdeaDraft {
  try {
    return parseIdeaDraft(JSON.parse(value));
  } catch {
    throw new ProductionError("Un brouillon enregistré est illisible. Sa copie originale est conservée.", 422);
  }
}

export function createIdeaDraftRepository(db: D1Database) {
  let schemaReady: Promise<void> | undefined;
  function ensureSchema() {
    schemaReady ??= (async () => {
      // The Drizzle migration is authoritative; this compatibility check keeps local Miniflare usable.
      await db.batch([
        db.prepare(
          "CREATE TABLE IF NOT EXISTS idea_drafts (owner_user_id TEXT NOT NULL,draft_id TEXT NOT NULL,title TEXT NOT NULL,draft_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'brut',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,archived_at TEXT,deleted_at TEXT,PRIMARY KEY(owner_user_id,draft_id))",
        ),
        db.prepare(
          "CREATE INDEX IF NOT EXISTS idx_idea_drafts_owner_updated ON idea_drafts(owner_user_id,updated_at DESC)",
        ),
        db.prepare(
          "CREATE INDEX IF NOT EXISTS idx_idea_drafts_owner_status ON idea_drafts(owner_user_id,status,updated_at DESC)",
        ),
      ]);
      await ensureProductionHistory(db);
    })().catch((error) => {
      schemaReady = undefined;
      throw error;
    });
    return schemaReady;
  }

  async function get(owner: string, draftId: string): Promise<IdeaDraft | null> {
    await ensureSchema();
    safeId(draftId);
    const row = await db
      .prepare("SELECT draft_json AS json FROM idea_drafts WHERE owner_user_id=? AND draft_id=?")
      .bind(owner, draftId)
      .first<{ json: string }>();
    return row ? parseStored(row.json) : null;
  }

  async function list(
    owner: string,
    options: { includeArchived?: boolean; includeDeleted?: boolean; query?: string; status?: DraftStatus; projectId?: string } = {},
  ): Promise<IdeaDraft[]> {
    await ensureSchema();
    const result = await db
      .prepare("SELECT draft_json AS json FROM idea_drafts WHERE owner_user_id=? ORDER BY updated_at DESC LIMIT 500")
      .bind(owner)
      .all<{ json: string }>();
    const query = options.query?.trim().toLocaleLowerCase();
    return result.results
      .map((row) => parseStored(row.json))
      .filter((draft) => options.includeDeleted || !draft.deletedAt)
      .filter((draft) => options.includeArchived || draft.status !== "archivee")
      .filter((draft) => !options.status || draft.status === options.status)
      .filter((draft) => !options.projectId || draft.projectIds.includes(options.projectId!))
      .filter((draft) => {
        if (!query) return true;
        const searchable = `${draft.title} ${draft.description} ${draft.bodyMarkdown} ${draft.tags.join(" ")} ${draft.sources.map((source) => `${source.title} ${source.url}`).join(" ")}`.toLocaleLowerCase();
        return searchable.includes(query);
      });
  }

  async function save(owner: string, value: unknown, options: DraftSaveOptions = {}): Promise<IdeaDraft> {
    await ensureSchema();
    const parsed = parseIdeaDraft(value);
    const requestId = safeId(options.requestId?.trim() || crypto.randomUUID());
    const hash = await payloadHash(value);

    // A retried request keeps its original expectedRevision while the first
    // attempt has already advanced the document. Check the receipt first so
    // retries remain idempotent instead of being rejected as stale writes.
    if (await requestAlreadyApplied(db, owner, "draft", parsed.draftId, requestId, hash)) {
      return (await get(owner, parsed.draftId))!;
    }

    const existing = await get(owner, parsed.draftId);
    const expected = options.expectedRevision ?? parsed.revision;
    if ((existing?.revision ?? 0) !== expected) throw new RevisionConflict(existing);
    ensureArchivable(parsed, existing, options.forceArchive);
    const now = new Date().toISOString();
    const next = parseIdeaDraft({
      ...parsed,
      revision: expected + 1,
      updatedAt: now,
      archivedAt: parsed.status === "archivee" ? (parsed.archivedAt || now) : null,
    });
    const json = JSON.stringify(next);
    if (new TextEncoder().encode(json).length > 1500000) throw new ProductionError("Cette carte dépasse 1,5 Mo de contenu. Exporte-la avant de continuer.", 413);
    const statements: D1PreparedStatement[] = [];
    if (existing) {
      statements.push(
        db.prepare(
          "INSERT OR IGNORE INTO production_document_history (owner_user_id,kind,document_id,revision,document_json,created_at) VALUES (?,?,?,?,?,?)",
        ).bind(owner, "draft", next.draftId, existing.revision, JSON.stringify(existing), now),
      );
    }
    const writeIndex = statements.length;
    statements.push(
      existing
        ? db.prepare("UPDATE idea_drafts SET title=?,draft_json=?,status=?,updated_at=?,archived_at=?,deleted_at=? WHERE owner_user_id=? AND draft_id=? AND COALESCE(json_extract(draft_json,'$.revision'),0)=?").bind(next.title, json, next.status, now, next.archivedAt, next.deletedAt, owner, next.draftId, expected)
        : db.prepare("INSERT INTO idea_drafts (owner_user_id,draft_id,title,draft_json,status,created_at,updated_at,archived_at,deleted_at) VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(owner_user_id,draft_id) DO NOTHING").bind(owner, next.draftId, next.title, json, next.status, next.createdAt, now, next.archivedAt, next.deletedAt),
    );
    statements.push(receiptStatement(db, owner, "draft", next.draftId, requestId, hash, now));
    const results = await db.batch(statements);
    if (!results[writeIndex].meta.changes) {
      if (await requestAlreadyApplied(db, owner, "draft", next.draftId, requestId, hash)) return (await get(owner, next.draftId))!;
      throw new RevisionConflict(await get(owner, next.draftId));
    }
    await db.prepare("DELETE FROM production_document_history WHERE owner_user_id=? AND kind='draft' AND document_id=? AND revision<?").bind(owner, next.draftId, Math.max(0, next.revision - 20)).run();
    return next;
  }

  async function archive(owner: string, draftId: string, expectedRevision: number, requestId?: string) {
    const draft = await get(owner, draftId);
    if (!draft) throw new ProductionError("Brouillon introuvable.", 404);
    return save(owner, { ...draft, status: "archivee", archivedAt: new Date().toISOString() }, { expectedRevision, requestId });
  }

  async function restore(owner: string, draftId: string, expectedRevision: number, requestId?: string) {
    const draft = await get(owner, draftId);
    if (!draft) throw new ProductionError("Brouillon introuvable.", 404);
    return save(owner, { ...draft, status: draft.deletedAt ? "a_developper" : "a_mettre_au_propre", archivedAt: null, deletedAt: null }, { expectedRevision, requestId });
  }

  async function remove(owner: string, draftId: string, expectedRevision: number, requestId?: string) {
    const draft = await get(owner, draftId);
    if (!draft) throw new ProductionError("Brouillon introuvable.", 404);
    return save(owner, { ...draft, deletedAt: new Date().toISOString() }, { expectedRevision, requestId });
  }

  async function merge(owner: string, ids: string[], requestId?: string, expectedRevisions?: Record<string, number>): Promise<IdeaDraft> {
    const uniqueIds = [...new Set(ids.map((id) => safeId(id)))].slice(0, 20);
    if (uniqueIds.length < 2) throw new ProductionError("Sélectionne au moins deux cartes à fusionner.");
    const drafts = (await Promise.all(uniqueIds.map((id) => get(owner, id)))).filter((draft): draft is IdeaDraft => Boolean(draft && !draft.deletedAt));
    if (drafts.length < 2) throw new ProductionError("Les cartes sélectionnées ne sont plus disponibles.");
    for (const draft of drafts) {
      const expected = expectedRevisions?.[draft.draftId];
      if (!Number.isSafeInteger(expected) || expected !== draft.revision) throw new RevisionConflict(draft);
    }
    const merged = createIdeaDraft("blank");
    const body = drafts.filter((draft) => draft.bodyMarkdown.trim()).map((draft) => `## ${draft.title}\n\n${draft.bodyMarkdown.trim()}`).join("\n\n");
    const sources = drafts.flatMap((draft) => draft.sources);
    const seenSources = new Set<string>();
    const uniqueSources = sources.filter((source) => {
      const key = `${source.url}|${source.title}`;
      if (seenSources.has(key)) return false;
      seenSources.add(key);
      return true;
    });
    const attachments = drafts.flatMap((draft) => draft.attachments).filter((attachment, index, all) => all.findIndex((item) => item.id === attachment.id) === index);
    const saved = await save(owner, { ...merged, title: drafts[0].title, description: [...new Set(drafts.map((draft) => draft.description).filter(Boolean))].join("\n\n"), bodyMarkdown: body, tags: [...new Set(drafts.flatMap((draft) => draft.tags))], sources: uniqueSources, customFields: drafts.flatMap((draft) => draft.customFields), attachments, projectIds: [...new Set(drafts.flatMap((draft) => draft.projectIds))], status: "a_developper" }, { requestId: requestId ? `${requestId}-merged` : undefined });
    for (const draft of drafts) {
      await save(owner, { ...draft, status: "archivee", archivedAt: new Date().toISOString(), mergedIntoDraftId: saved.draftId }, { expectedRevision: draft.revision, requestId: requestId ? `${requestId}-${draft.draftId}` : undefined, forceArchive: true });
    }
    return saved;
  }

  return { get, list, save, archive, restore, remove, merge };
}

let repository: ReturnType<typeof createIdeaDraftRepository> | undefined;
async function repo() {
  repository ??= createIdeaDraftRepository(await productionDatabase());
  return repository;
}

export async function listIdeaDrafts(owner: string, options?: Parameters<ReturnType<typeof createIdeaDraftRepository>["list"]>[1]) {
  return (await repo()).list(owner, options);
}
export async function getIdeaDraft(owner: string, id: string) { return (await repo()).get(owner, id); }
export async function saveIdeaDraft(owner: string, value: unknown, options?: DraftSaveOptions) { return (await repo()).save(owner, value, options); }
export async function archiveIdeaDraft(owner: string, id: string, expectedRevision: number, requestId?: string) { return (await repo()).archive(owner, id, expectedRevision, requestId); }
export async function restoreIdeaDraft(owner: string, id: string, expectedRevision: number, requestId?: string) { return (await repo()).restore(owner, id, expectedRevision, requestId); }
export async function removeIdeaDraft(owner: string, id: string, expectedRevision: number, requestId?: string) { return (await repo()).remove(owner, id, expectedRevision, requestId); }
export async function mergeIdeaDrafts(owner: string, ids: string[], requestId?: string, expectedRevisions?: Record<string, number>) { return (await repo()).merge(owner, ids, requestId, expectedRevisions); }

export async function promoteIdeaDraft(owner: string, draftId: string, options: { requestId?: string; expectedRevision?: number } = {}): Promise<{ draft: IdeaDraft; tree: ThoughtTree }> {
  const draft = await getIdeaDraft(owner, draftId);
  if (!draft) throw new ProductionError("Brouillon introuvable.", 404);
  if (!Number.isSafeInteger(options.expectedRevision) || options.expectedRevision !== draft.revision) throw new RevisionConflict(draft);
  if (draft.promotedIdeaId) {
    const existing = await (await thoughtRepository()).get(owner, draft.promotedIdeaId);
    if (existing) return { draft, tree: existing };
  }
  const ideaId = draft.promotedIdeaId || `draft-${draft.draftId}`;
  const tree = newThoughtTree(ideaId);
  tree.ideaTitle = draft.title || "Nouvelle idée";
  tree.ideaQuestion = draft.description;
  tree.niche = draft.tags.join(" · ");
  tree.thoughts = draft.bodyMarkdown.trim() ? [{ id: `thought-${draft.draftId}`, text: draft.bodyMarkdown.trim(), createdAt: new Date().toISOString().slice(0, 10) }] : [];
  tree.sources = draft.sources.map((source) => ({ id: source.id, title: source.title, platform: source.platform, channel: "Source capturée", url: source.url, status: source.role, note: source.note, image: null }));
  tree.variants = [{ id: `variant-${draft.draftId}`, title: "Angle à émerger", angle: "", audience: "", effort: "À estimer", difference: "", selected: true }];
  const savedTree = await (await thoughtRepository()).save(owner, tree, options.requestId ? `${options.requestId}-tree` : crypto.randomUUID());
  const savedDraft = await saveIdeaDraft(owner, { ...draft, status: "transformee", promotedIdeaId: savedTree.ideaId }, { expectedRevision: draft.revision, requestId: options.requestId ? `${options.requestId}-draft` : undefined });
  return { draft: savedDraft, tree: savedTree };
}

export function parseImportedDrafts(format: "json" | "md", content: string): IdeaDraft[] {
  if (format === "md") {
    const chunks = content
      .split(/\n\n---\n\n(?=---\n)/)
      .map((chunk) => chunk.trim())
      .filter(Boolean);
    return (chunks.length ? chunks : [content]).map((chunk) => markdownToIdeaDraft(chunk));
  }
  const parsed: unknown = JSON.parse(content);
  if (Array.isArray(parsed)) return parsed.map(parseIdeaDraft);
  if (record(parsed) && Array.isArray(parsed.drafts)) return parsed.drafts.map(parseIdeaDraft);
  return [parseIdeaDraft(parsed)];
}
