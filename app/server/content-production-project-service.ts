import {
  activeCapCutLinkRequirementError,
  audacityLinkInvariantError,
  capCutDraftLinkInvariantError,
  parseContentProductionProject,
  type ContentProductionProject,
} from "../domain/content-production.ts";
import {
  ProductionError,
  reconcileProduction,
  safeId,
} from "../domain/production-workflow.ts";
import {
  mediaOriginSummary,
  type MediaProjectionRow,
} from "../domain/content-media.ts";
import {
  ensureProductionHistory,
  payloadHash,
  productionDatabase,
  receiptStatement,
  requestAlreadyApplied,
  RevisionConflict,
} from "./production-database.ts";
async function verifyCoordinatorProof(proof: unknown, project: ContentProductionProject) {
  if (process.env.NODE_ENV !== "development") throw new Error("Le coordinateur de création exige la session locale.");
  const response = await fetch("http://127.0.0.1:8790/registry/verify-create", {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ proof, project }),
    signal: AbortSignal.timeout(10000),
  });
  if (!response.ok) throw new Error("Le service local n’a pas confirmé le reçu de création.");
  const result = await response.json() as { verified?: boolean };
  if (result.verified !== true) throw new Error("Reçu de création non vérifié.");
}

function projectionStatements(db: D1Database, owner: string, project: ContentProductionProject, now: string): D1PreparedStatement[] {
  const statements: D1PreparedStatement[] = [
    db.prepare("DELETE FROM content_media_projection WHERE owner_user_id=? AND project_id=?").bind(owner, project.projectId),
  ];
  for (const media of project.media) {
    statements.push(
      db
        .prepare(
          "INSERT INTO content_media_projection (owner_user_id,project_id,media_id,source_ref,label,kind,surface,classification,origin_summary,segment_kinds,segment_details,treatments,parent_media_id,added_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(
          owner,
          project.projectId,
          media.mediaId.slice(0, 200),
          media.sourceRef.slice(0, 400),
          media.label.slice(0, 300),
          media.kind,
          media.surface,
          media.classification,
          mediaOriginSummary(media),
          [...new Set(media.segments.map((segment) => segment.kind))].join(",").slice(0, 200),
          [...new Set(media.segments.map((segment) => segment.detail))].join(",").slice(0, 400),
          [...new Set(media.treatments.map((step) => step.treatment))].join(",").slice(0, 400),
          (media.lineage?.parentMediaId || "").slice(0, 200),
          media.addedAt,
          media.updatedAt || now,
        ),
    );
  }
  return statements;
}

export function createProjectRepository(db: D1Database) {
  let schemaReady: Promise<void> | undefined;
  async function repairCapCutLinks() {
    const rows = await db
      .prepare(
        "SELECT owner_user_id AS owner,project_id,project_json AS json FROM content_production_projects",
      )
      .all<{ owner: string; project_id: string; json: string }>();
    const candidates = rows.results.flatMap((row) => {
      try {
        const raw = JSON.parse(row.json) as Record<string, unknown>;
        const title = typeof raw.title === "string" ? raw.title : "";
        const rawLinks = Array.isArray(raw.capcutDrafts) ? raw.capcutDrafts : [];
        const canMigrateComparisonOnly = raw.capcutDrafts === undefined || (Array.isArray(raw.capcutDrafts) && raw.capcutDrafts.length === 0);
        const exactLink = rawLinks.find((link) => {
          if (!link || typeof link !== "object" || Array.isArray(link)) return false;
          const item = link as Record<string, unknown>;
          return typeof item.draftId === "string" && item.draftId.trim() && item.label === title;
        }) as Record<string, unknown> | undefined;
        const comparison = raw.comparison && typeof raw.comparison === "object" && !Array.isArray(raw.comparison)
          ? raw.comparison as Record<string, unknown>
          : null;
        const comparisonDraftId = typeof comparison?.capcutDraftId === "string" ? comparison.capcutDraftId.trim() : "";
        const link = exactLink
          ? {
              draftId: String(exactLink.draftId).trim(),
              label: title,
              linkedAt: typeof exactLink.linkedAt === "string" ? exactLink.linkedAt : new Date(0).toISOString(),
              relation: exactLink.relation === "created" ? "created" : "linked",
            }
          : comparisonDraftId && canMigrateComparisonOnly
            ? {
                draftId: comparisonDraftId,
                label: title,
                linkedAt: typeof comparison?.capcutCreatedAt === "string" && comparison.capcutCreatedAt ? comparison.capcutCreatedAt : typeof raw.updatedAt === "string" ? raw.updatedAt : new Date(0).toISOString(),
                relation: "created",
              }
            : null;
        return [{ row, raw, title, comparison, link }];
      } catch {
        return [];
      }
    });
    const winners = new Map<string, (typeof candidates)[number]>();
    for (const candidate of candidates) {
      if (!candidate.link) continue;
      const key = `${candidate.row.owner}:${candidate.link.draftId}`;
      const current = winners.get(key);
      if (!current || `${candidate.link.linkedAt}:${candidate.row.project_id}` < `${current.link!.linkedAt}:${current.row.project_id}`) winners.set(key, candidate);
    }
    const repairNow = new Date().toISOString();
    const statements = candidates.flatMap((candidate) => {
      const draftId = candidate.link?.draftId || "";
      const winner = draftId ? winners.get(`${candidate.row.owner}:${draftId}`) === candidate : false;
      const capcutDrafts = winner && candidate.link ? [candidate.link] : [];
      const hasValidArchive = typeof candidate.raw.archivedAt === "string"
        && Number.isFinite(Date.parse(candidate.raw.archivedAt));
      const shouldArchive = !winner && !hasValidArchive;
      const next = {
        ...candidate.raw,
        capcutDrafts,
        // A current Studio dossier without a winning one-to-one CapCut link is
        // legacy data. This includes duplicate-link losers. Keep it
        // recoverable in Archives, but never expose it as an active target.
        ...(shouldArchive ? { archivedAt: repairNow, updatedAt: repairNow } : {}),
      } as Record<string, unknown>;
      const comparison = candidate.comparison;
      if (comparison) {
        const comparisonDraftId = typeof comparison.capcutDraftId === "string" ? comparison.capcutDraftId.trim() : "";
        if (comparisonDraftId && (!winner || comparisonDraftId !== candidate.link?.draftId)) {
          next.comparison = {
            ...comparison,
            planStatus: "brouillon",
            capcutProjectPath: "",
            capcutDraftId: "",
            capcutCreatedAt: "",
            capcutTimelineProfile: null,
          };
        }
      }
      const changed = JSON.stringify(candidate.raw) !== JSON.stringify(next);
      return changed
        ? [db.prepare("UPDATE content_production_projects SET project_json=?,updated_at=? WHERE owner_user_id=? AND project_id=?").bind(JSON.stringify(next), typeof next.updatedAt === "string" ? next.updatedAt : repairNow, candidate.row.owner, candidate.row.project_id)]
        : [];
    });
    if (statements.length) await db.batch(statements);
  }
  function ensureSchema() {
    schemaReady ??= (async () => {
      await db.batch([
        db.prepare(
          "CREATE TABLE IF NOT EXISTS content_production_projects (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,title TEXT NOT NULL,project_json TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'idee',niche TEXT NOT NULL DEFAULT '',content_type TEXT NOT NULL DEFAULT '',created_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id))",
        ),
        // Projection v4 par média : filtres rapides par origine, détail,
        // traitement et statut de classification sans relire tout le JSON.
        db.prepare(
          "CREATE TABLE IF NOT EXISTS content_media_projection (owner_user_id TEXT NOT NULL,project_id TEXT NOT NULL,media_id TEXT NOT NULL,source_ref TEXT NOT NULL DEFAULT '',label TEXT NOT NULL DEFAULT '',kind TEXT NOT NULL DEFAULT 'other',surface TEXT NOT NULL DEFAULT 'workflow',classification TEXT NOT NULL DEFAULT 'unclassified',origin_summary TEXT NOT NULL DEFAULT 'unclassified',segment_kinds TEXT NOT NULL DEFAULT '',segment_details TEXT NOT NULL DEFAULT '',treatments TEXT NOT NULL DEFAULT '',parent_media_id TEXT NOT NULL DEFAULT '',added_at TEXT NOT NULL,updated_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,project_id,media_id))",
        ),
        db.prepare(
          "CREATE INDEX IF NOT EXISTS idx_content_media_projection_owner_summary ON content_media_projection(owner_user_id,origin_summary,classification)",
        ),
        db.prepare(
          "CREATE INDEX IF NOT EXISTS idx_content_media_projection_owner_project ON content_media_projection(owner_user_id,project_id)",
        ),
        db.prepare(
          "CREATE INDEX IF NOT EXISTS idx_content_production_projects_owner_updated ON content_production_projects(owner_user_id,updated_at DESC)",
        ),
        db.prepare(
          "CREATE UNIQUE INDEX IF NOT EXISTS idx_production_origin ON content_production_projects(owner_user_id,json_extract(project_json,'$.origin.ideaId'),json_extract(project_json,'$.origin.variantId')) WHERE json_extract(project_json,'$.origin.ideaId') IS NOT NULL",
        ),
      ]);
      // Les bases locales créées avant `segment_details` reçoivent le
      // complément hors du batch : « duplicate column » est neutre une fois
      // la table déjà à jour, et n'interrompt pas les autres statements.
      try {
        await db.prepare("ALTER TABLE content_media_projection ADD COLUMN segment_details TEXT NOT NULL DEFAULT ''").run();
      } catch {
        /* colonne déjà présente */
      }
      await repairCapCutLinks();
      await db
        .prepare(
          "CREATE UNIQUE INDEX IF NOT EXISTS idx_content_production_capcut_draft_owner ON content_production_projects(owner_user_id,json_extract(project_json,'$.capcutDrafts[0].draftId')) WHERE json_extract(project_json,'$.capcutDrafts[0].draftId') IS NOT NULL AND json_extract(project_json,'$.capcutDrafts[0].draftId') != ''",
        )
        .run();
      // Unicité Audacity : un projet .aup3 (chemin exact) ne peut être lié
      // qu'à un seul projet Studio par propriétaire.
      await db
        .prepare(
          "CREATE UNIQUE INDEX IF NOT EXISTS idx_content_production_audacity_path_owner ON content_production_projects(owner_user_id,json_extract(project_json,'$.audacityLink.projectPath')) WHERE json_extract(project_json,'$.audacityLink.projectPath') IS NOT NULL AND json_extract(project_json,'$.audacityLink.projectPath') != ''",
        )
        .run();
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
  async function list(
    owner: string,
    includeArchived = false,
    filters: { origin?: string; classification?: string } = {},
  ) {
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
    const projects = result.results.map((row) => {
      const project = parseContentProductionProject(JSON.parse(row.json));
      if (!project)
        throw new ProductionError(
          "Un projet est illisible. Aucun projet n’a été écrasé.",
          422,
        );
      return reconcileProduction(project);
    });
    // v4 : les filtres de liste portent sur le résumé calculé en lecture seule
    // (classificationSummary), jamais sur une classification manuelle globale.
    // `classification` reprend l'axe par média : un projet est « classified »
    // dès qu'il porte au moins un média classé.
    if (!filters.origin && !filters.classification) return projects;
    return projects.filter((project) => {
      const summary = project.classificationSummary;
      if (filters.origin && summary.classification !== filters.origin) return false;
      if (filters.classification === "classified" && summary.classifiedCount === 0) return false;
      if (filters.classification === "unclassified" && summary.classifiedCount > 0) return false;
      return true;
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
    const invariantError = capCutDraftLinkInvariantError(input);
    if (invariantError) throw new ProductionError(invariantError, 409);
    const audacityInvariantError = audacityLinkInvariantError(input);
    if (audacityInvariantError) throw new ProductionError(audacityInvariantError, 409);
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
    if (existing && existing.title !== parsed.title && existing.capcutDrafts.length) {
      throw new ProductionError(
        "Le titre Studio ne peut pas changer tant qu’un projet CapCut est lié. Détachez explicitement la liaison, puis renommez le projet Studio.",
        409,
      );
    }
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
    const activeLinkError = activeCapCutLinkRequirementError(next);
    if (activeLinkError)
      throw new ProductionError(activeLinkError, 409);
    if (next.capcutDrafts.length > 1)
      throw new ProductionError("Un projet Studio ne peut être lié qu’à un seul projet CapCut.", 409);
    const link = next.capcutDrafts[0];
    if (link && link.label !== next.title)
      throw new ProductionError("Le titre du projet CapCut doit être exactement identique à celui du projet Studio.", 409);
    if (link) {
      const conflict = await db
        .prepare(
          "SELECT project_id AS projectId,title FROM content_production_projects WHERE owner_user_id=? AND project_id<>? AND json_extract(project_json,'$.capcutDrafts[0].draftId')=? LIMIT 1",
        )
        .bind(owner, next.projectId, link.draftId)
        .first<{ projectId: string; title: string }>();
      if (conflict)
        throw new ProductionError(`Ce projet CapCut est déjà lié au projet Studio « ${conflict.title} ».`, 409);
    }
    const audacityPath = next.audacityLink?.projectPath?.trim() || "";
    if (audacityPath) {
      const audacityConflict = await db
        .prepare(
          "SELECT project_id AS projectId,title FROM content_production_projects WHERE owner_user_id=? AND project_id<>? AND json_extract(project_json,'$.audacityLink.projectPath')=? LIMIT 1",
        )
        .bind(owner, next.projectId, audacityPath)
        .first<{ projectId: string; title: string }>();
      if (audacityConflict)
        throw new ProductionError(`Ce projet Audacity est déjà lié au projet Studio « ${audacityConflict.title} ».`, 409);
    }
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
    // Sauvegarde simultanée du document projet et de sa projection média.
    statements.push(...projectionStatements(db, owner, next, now));
    const results = await db.batch(statements).catch(async (error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      if (message.includes("UNIQUE constraint failed") || message.includes("idx_content_production_capcut_draft_owner")) {
        const conflict = link
          ? await db
              .prepare(
                "SELECT project_id AS projectId,title FROM content_production_projects WHERE owner_user_id=? AND project_id<>? AND json_extract(project_json,'$.capcutDrafts[0].draftId')=? LIMIT 1",
              )
              .bind(owner, next.projectId, link.draftId)
              .first<{ projectId: string; title: string }>()
          : null;
        if (conflict) throw new ProductionError("Ce projet CapCut est déjà lié à un autre projet Studio.", 409);
      }
      if (message.includes("idx_content_production_audacity_path_owner")) {
        throw new ProductionError("Ce projet Audacity est déjà lié à un autre projet Studio.", 409);
      }
      throw error;
    });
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
  async function listMedia(
    owner: string,
    filters: {
      projectId?: string;
      classification?: string;
      origin?: string;
      detail?: string;
      treatment?: string;
      surface?: string;
    } = {},
  ): Promise<MediaProjectionRow[]> {
    await ensureSchema();
    const conditions = ["owner_user_id=?"];
    const values: string[] = [owner];
    if (filters.projectId) { conditions.push("project_id=?"); values.push(filters.projectId); }
    if (filters.classification) { conditions.push("classification=?"); values.push(filters.classification); }
    if (filters.origin) { conditions.push("origin_summary=?"); values.push(filters.origin); }
    if (filters.detail) { conditions.push("INSTR(','||segment_details||',', ?)>0"); values.push(filters.detail); }
    if (filters.treatment) { conditions.push("INSTR(','||treatments||',', ?)>0"); values.push(filters.treatment); }
    if (filters.surface) { conditions.push("surface=?"); values.push(filters.surface); }
    const rows = await db
      .prepare(`SELECT owner_user_id AS ownerUserId,project_id AS projectId,media_id AS mediaId,source_ref AS sourceRef,label,kind,surface,classification,origin_summary AS originSummary,segment_kinds AS segmentKinds,segment_details AS segmentDetails,treatments,parent_media_id AS parentMediaId,added_at AS addedAt,updated_at AS updatedAt FROM content_media_projection WHERE ${conditions.join(" AND ")} ORDER BY project_id,added_at`)
      .bind(...values)
      .all<MediaProjectionRow>();
    return rows.results;
  }
  return { get, list, save, listMedia };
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
    coordinatorProof?: unknown;
  } = {},
) {
  const repository = await repo();
  const current = await repository.get(ownerUserId, project.projectId);
  if (!current) {
    try { await verifyCoordinatorProof(options.coordinatorProof, project); }
    catch (error) { throw new ProductionError(error instanceof Error ? error.message : "Reçu du coordinateur invalide.", 409); }
    return repository.save(ownerUserId, project, { ...options, requestId: options.requestId ?? crypto.randomUUID() });
  }
  const currentLinks = current.capcutDrafts
    .map((link) => `${link.draftId}\u0000${link.label}`)
    .sort();
  const nextLinks = project.capcutDrafts
    .map((link) => `${link.draftId}\u0000${link.label}`)
    .sort();
  const identityChanged = current.title !== project.title
    || Boolean(current.archivedAt) !== Boolean(project.archivedAt)
    || JSON.stringify(currentLinks) !== JSON.stringify(nextLinks)
    || (current.comparison?.capcutDraftId || "") !== (project.comparison?.capcutDraftId || "");
  if (identityChanged) {
    throw new ProductionError(
      "Changement d’identité suspendu : la demande doit passer par le coordinateur partagé et son audit doit être à jour avant toute écriture.",
      409,
    );
  }
  return repository.save(ownerUserId, project, {
    ...options,
    requestId: options.requestId ?? crypto.randomUUID(),
  });
}
export async function listContentProductionProjects(
  ownerUserId: string,
  options: { includeArchived?: boolean; origin?: string; classification?: string } = {},
) {
  return (await repo()).list(ownerUserId, options.includeArchived, {
    origin: options.origin,
    classification: options.classification,
  });
}
export async function getContentProductionProject(
  ownerUserId: string,
  projectId: string,
) {
  return (await repo()).get(ownerUserId, projectId);
}
export async function listContentProductionMedia(
  ownerUserId: string,
  filters: {
    projectId?: string;
    classification?: string;
    origin?: string;
    detail?: string;
    treatment?: string;
    surface?: string;
  } = {},
): Promise<MediaProjectionRow[]> {
  return (await repo()).listMedia(ownerUserId, filters);
}
