import { parseContentProductionProject, type ContentProductionProject } from "../domain/content-production";

type RuntimeEnv = { DB?: D1Database };
type ContentProductionProjectRecord = {
  ownerUserId: string;
  project: ContentProductionProject;
  createdAt: string;
  updatedAt: string;
};

const memoryProjects = new Map<string, Map<string, ContentProductionProjectRecord>>();
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) {
    runtimeEnvPromise = import("cloudflare:workers")
      .then((module) => module.env as unknown as RuntimeEnv)
      .catch(() => ({}));
  }
  return (await runtimeEnvPromise).DB;
}

export async function saveContentProductionProject(ownerUserId: string, project: ContentProductionProject): Promise<ContentProductionProject> {
  const normalizedProject = parseContentProductionProject(project);
  if (!normalizedProject) throw new Error("Projet de production invalide.");
  const updatedAt = normalizedProject.updatedAt || new Date().toISOString();
  const existing = memoryProjects.get(ownerUserId)?.get(normalizedProject.projectId);
  if (existing && isOlder(updatedAt, existing.updatedAt)) return existing.project;
  const record: ContentProductionProjectRecord = {
    ownerUserId,
    project: { ...normalizedProject, updatedAt },
    createdAt: existing?.createdAt || updatedAt,
    updatedAt,
  };
  const ownerProjects = memoryProjects.get(ownerUserId) || new Map<string, ContentProductionProjectRecord>();
  ownerProjects.set(normalizedProject.projectId, record);
  memoryProjects.set(ownerUserId, ownerProjects);

  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`INSERT INTO content_production_projects
      (owner_user_id, project_id, title, project_json, status, niche, content_type, created_at, updated_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT(owner_user_id, project_id) DO UPDATE SET
        title = excluded.title,
        project_json = excluded.project_json,
        status = excluded.status,
        niche = excluded.niche,
        content_type = excluded.content_type,
        updated_at = excluded.updated_at
        WHERE excluded.updated_at >= content_production_projects.updated_at`)
      .bind(ownerUserId, record.project.projectId, record.project.title, JSON.stringify(record.project), projectStatus(record.project), record.project.niche, record.project.contentType, record.createdAt, record.updatedAt)
      .run();
  }

  return record.project;
}

function isOlder(left: string, right: string): boolean {
  const leftTime = Date.parse(left);
  const rightTime = Date.parse(right);
  return Number.isFinite(leftTime) && Number.isFinite(rightTime) && leftTime < rightTime;
}

export async function listContentProductionProjects(ownerUserId: string, options: { includeArchived?: boolean } = {}): Promise<ContentProductionProject[]> {
  const includeArchived = options.includeArchived ?? false;
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`SELECT project_json as projectJson
      FROM content_production_projects WHERE owner_user_id = ?${includeArchived ? "" : " AND (json_extract(project_json, '$.archivedAt') IS NULL OR json_extract(project_json, '$.archivedAt') = '')"}
      ORDER BY updated_at DESC LIMIT 50`)
      .bind(ownerUserId)
      .all<{ projectJson: string }>();
    const projects: ContentProductionProject[] = [];
    for (const row of result.results) {
      const project = parseProject(row.projectJson);
      if (project) projects.push(project);
    }
    return projects;
  }

  return [...(memoryProjects.get(ownerUserId)?.values() || [])]
    .filter((record) => includeArchived || !record.project.archivedAt)
    .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))
    .slice(0, 50)
    .map((record) => record.project);
}

export async function getContentProductionProject(ownerUserId: string, projectId: string): Promise<ContentProductionProject | null> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const row = await db.prepare(`SELECT project_json as projectJson
      FROM content_production_projects WHERE owner_user_id = ? AND project_id = ? LIMIT 1`)
      .bind(ownerUserId, projectId)
      .first<{ projectJson: string }>();
    return row ? parseProject(row.projectJson) : null;
  }

  return memoryProjects.get(ownerUserId)?.get(projectId)?.project || null;
}

function projectStatus(project: ContentProductionProject): string {
  return [...project.stages].reverse().find((stage) => stage.done)?.status || project.stages[0]?.status || "idee";
}

function parseProject(value: string): ContentProductionProject | null {
  try {
    return parseContentProductionProject(JSON.parse(value));
  } catch {
    return null;
  }
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS content_production_projects (
      owner_user_id TEXT NOT NULL,
      project_id TEXT NOT NULL,
      title TEXT NOT NULL,
      project_json TEXT NOT NULL,
      status TEXT NOT NULL DEFAULT 'idee',
      niche TEXT NOT NULL DEFAULT '',
      content_type TEXT NOT NULL DEFAULT '',
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      PRIMARY KEY (owner_user_id, project_id)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_content_production_projects_owner_updated
      ON content_production_projects (owner_user_id, updated_at DESC)`),
  ]);
}
