import type { Platform } from "../domain/platform";
import { resolveOptionalD1Database } from "../server/d1-runtime";

export type CronRunStatus = "ok" | "degraded" | "error";

export type CronRunRecord = {
  id: number;
  startedAt: string;
  finishedAt: string;
  platform: Platform;
  channelsChecked: number;
  itemsIngested: number;
  errorCount: number;
  lastError: string | null;
  status: CronRunStatus;
};

export type CronHealthSummary = {
  status: "ok" | "degraded" | "unknown";
  degradedPlatforms: Platform[];
  recentRuns: CronRunRecord[];
};

const memoryCronRuns: CronRunRecord[] = [];
let nextMemoryId = 1;

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS cron_runs (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      started_at TEXT NOT NULL,
      finished_at TEXT NOT NULL,
      platform TEXT NOT NULL,
      channels_checked INTEGER NOT NULL DEFAULT 0,
      items_ingested INTEGER NOT NULL DEFAULT 0,
      error_count INTEGER NOT NULL DEFAULT 0,
      last_error TEXT,
      status TEXT NOT NULL DEFAULT 'ok'
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_cron_runs_platform_started
      ON cron_runs (platform, started_at DESC)`),
  ]);
}

export function isPlatformDegradedFromRuns(runs: Array<Pick<CronRunRecord, "platform" | "channelsChecked" | "itemsIngested">>, platform: Platform): boolean {
  const platformRuns = runs.filter((run) => run.platform === platform);
  if (platformRuns.length < 2) return false;
  const [latest, previous] = platformRuns;
  return (
    latest.channelsChecked > 0 &&
    latest.itemsIngested === 0 &&
    previous.channelsChecked > 0 &&
    previous.itemsIngested === 0
  );
}

export async function listRecentCronRuns(limit = 20): Promise<CronRunRecord[]> {
  const db = await resolveOptionalD1Database();
  if (!db) {
    return memoryCronRuns.slice(0, limit);
  }
  await ensureSchema(db);
  const result = await db
    .prepare(
      `SELECT id, started_at as startedAt, finished_at as finishedAt, platform,
        channels_checked as channelsChecked, items_ingested as itemsIngested,
        error_count as errorCount, last_error as lastError, status
       FROM cron_runs
       ORDER BY started_at DESC, id DESC
       LIMIT ?`,
    )
    .bind(limit)
    .all<CronRunRecord>();
  return result.results;
}

export async function recordCronRun(
  input: Omit<CronRunRecord, "id" | "status"> & { status?: CronRunStatus },
): Promise<CronRunRecord> {
  const recent = await listRecentCronRuns(20);
  const syntheticLatest = {
    platform: input.platform,
    channelsChecked: input.channelsChecked,
    itemsIngested: input.itemsIngested,
  };
  const degraded = isPlatformDegradedFromRuns([syntheticLatest, ...recent], input.platform);
  const status: CronRunStatus =
    input.status ??
    (degraded ? "degraded" : input.errorCount > 0 && input.itemsIngested === 0 ? "error" : "ok");

  const db = await resolveOptionalD1Database();
  if (!db) {
    const record: CronRunRecord = {
      id: nextMemoryId++,
      startedAt: input.startedAt,
      finishedAt: input.finishedAt,
      platform: input.platform,
      channelsChecked: input.channelsChecked,
      itemsIngested: input.itemsIngested,
      errorCount: input.errorCount,
      lastError: input.lastError,
      status,
    };
    memoryCronRuns.unshift(record);
    if (memoryCronRuns.length > 100) memoryCronRuns.length = 100;
    return record;
  }

  await ensureSchema(db);
  const inserted = await db
    .prepare(
      `INSERT INTO cron_runs
        (started_at, finished_at, platform, channels_checked, items_ingested, error_count, last_error, status)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?)
       RETURNING id, started_at as startedAt, finished_at as finishedAt, platform,
         channels_checked as channelsChecked, items_ingested as itemsIngested,
         error_count as errorCount, last_error as lastError, status`,
    )
    .bind(
      input.startedAt,
      input.finishedAt,
      input.platform,
      input.channelsChecked,
      input.itemsIngested,
      input.errorCount,
      input.lastError,
      status,
    )
    .first<CronRunRecord>();

  if (!inserted) {
    throw new Error("Impossible d’enregistrer l’exécution cron dans cron_runs.");
  }
  return inserted;
}

export async function getCronHealthSummary(): Promise<CronHealthSummary> {
  const recentRuns = await listRecentCronRuns(20);
  if (!recentRuns.length) {
    return { status: "unknown", degradedPlatforms: [], recentRuns: [] };
  }
  const platforms: Platform[] = ["youtube", "tiktok"];
  const degradedPlatforms = platforms.filter((platform) =>
    isPlatformDegradedFromRuns(recentRuns, platform),
  );
  return {
    status: degradedPlatforms.length > 0 ? "degraded" : "ok",
    degradedPlatforms,
    recentRuns,
  };
}
