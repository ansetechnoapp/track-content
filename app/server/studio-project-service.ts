import type { StudioPlan, StudioProjectSummary } from "../domain/studio";

type RuntimeEnv = { DB?: D1Database };
type StudioProjectRecord = {
  ownerUserId: string;
  plan: StudioPlan;
  createdAt: string;
  updatedAt: string;
};

const memoryProjects = new Map<string, Map<string, StudioProjectRecord>>();
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) {
    runtimeEnvPromise = import("cloudflare:workers")
      .then((module) => module.env as unknown as RuntimeEnv)
      .catch(() => ({}));
  }
  return (await runtimeEnvPromise).DB;
}

export async function saveStudioProject(ownerUserId: string, plan: StudioPlan): Promise<StudioProjectSummary> {
  const updatedAt = new Date().toISOString();
  const record: StudioProjectRecord = { ownerUserId, plan, createdAt: plan.createdAt, updatedAt };
  const ownerProjects = memoryProjects.get(ownerUserId) || new Map<string, StudioProjectRecord>();
  ownerProjects.set(plan.projectId, record);
  memoryProjects.set(ownerUserId, ownerProjects);

  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`INSERT INTO studio_projects
      (owner_user_id, project_id, plan_json, status, rights_status, source_title, source_url, niche, audience, created_at, updated_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT(owner_user_id, project_id) DO UPDATE SET
        plan_json = excluded.plan_json,
        status = excluded.status,
        rights_status = excluded.rights_status,
        source_title = excluded.source_title,
        source_url = excluded.source_url,
        niche = excluded.niche,
        audience = excluded.audience,
        updated_at = excluded.updated_at`)
      .bind(ownerUserId, plan.projectId, JSON.stringify(plan), plan.status, plan.rightsStatus, plan.source.title, plan.source.url, plan.brief.niche, plan.brief.audience, plan.createdAt, updatedAt)
      .run();
  }

  return toSummary(record);
}

export async function listStudioProjects(ownerUserId: string): Promise<StudioProjectSummary[]> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`SELECT project_id as projectId, status, rights_status as rightsStatus,
      created_at as createdAt, updated_at as updatedAt, source_title as sourceTitle,
      source_url as sourceUrl, niche, audience
      FROM studio_projects WHERE owner_user_id = ? ORDER BY updated_at DESC LIMIT 50`)
      .bind(ownerUserId)
      .all<StudioProjectSummary>();
    return result.results;
  }

  return [...(memoryProjects.get(ownerUserId)?.values() || [])]
    .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))
    .slice(0, 50)
    .map(toSummary);
}

export async function getStudioProject(ownerUserId: string, projectId: string): Promise<StudioPlan | null> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const row = await db.prepare(`SELECT plan_json as planJson FROM studio_projects
      WHERE owner_user_id = ? AND project_id = ? LIMIT 1`)
      .bind(ownerUserId, projectId)
      .first<{ planJson: string }>();
    if (!row) return null;
    return parsePlan(row.planJson);
  }

  return memoryProjects.get(ownerUserId)?.get(projectId)?.plan || null;
}

function toSummary(record: StudioProjectRecord): StudioProjectSummary {
  return {
    projectId: record.plan.projectId,
    status: record.plan.status,
    rightsStatus: record.plan.rightsStatus,
    createdAt: record.createdAt,
    updatedAt: record.updatedAt,
    sourceTitle: record.plan.source.title,
    sourceUrl: record.plan.source.url,
    niche: record.plan.brief.niche,
    audience: record.plan.brief.audience,
  };
}

function parsePlan(value: string): StudioPlan | null {
  try {
    const plan = JSON.parse(value) as StudioPlan;
    return plan && typeof plan.projectId === "string" ? plan : null;
  } catch {
    return null;
  }
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS studio_projects (
      owner_user_id TEXT NOT NULL,
      project_id TEXT NOT NULL,
      plan_json TEXT NOT NULL,
      status TEXT NOT NULL,
      rights_status TEXT NOT NULL,
      source_title TEXT NOT NULL,
      source_url TEXT NOT NULL,
      niche TEXT NOT NULL,
      audience TEXT NOT NULL,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      PRIMARY KEY (owner_user_id, project_id)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_studio_projects_owner_updated
      ON studio_projects (owner_user_id, updated_at DESC)`),
  ]);
}
