import type { Platform } from "../domain/platform";

export type ChangeEventKind = "new_content" | "follower_change" | "view_spike" | "cadence_change" | "new_theme" | "format_change" | "collection_error";
export type ChangeEvent = {
  id: number;
  ownerUserId: string;
  platform: Platform;
  profileId: string;
  profileName: string;
  kind: ChangeEventKind;
  title: string;
  detail: string;
  createdAt: string;
  readAt: string | null;
};

type RuntimeEnv = { DB?: D1Database };
const memoryEvents = new Map<string, ChangeEvent[]>();
let nextId = 1;
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS change_events (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT 'youtube',
      profile_id TEXT NOT NULL,
      profile_name TEXT NOT NULL,
      kind TEXT NOT NULL,
      title TEXT NOT NULL,
      detail TEXT NOT NULL,
      created_at TEXT NOT NULL,
      read_at TEXT
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_change_events_owner_created
      ON change_events (owner_user_id, created_at DESC)`),
  ]);
}

export async function recordChangeEvents(events: Omit<ChangeEvent, "id" | "createdAt" | "readAt">[]): Promise<void> {
  if (!events.length) return;
  const now = new Date().toISOString();
  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.batch(events.slice(0, 50).map((event) => db.prepare(`INSERT INTO change_events
      (owner_user_id, platform, profile_id, profile_name, kind, title, detail, created_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?)`)
      .bind(event.ownerUserId, event.platform, event.profileId, event.profileName, event.kind, event.title, event.detail, now)));
    return;
  }
  for (const event of events.slice(0, 50)) {
    const list = memoryEvents.get(event.ownerUserId) || [];
    list.unshift({ ...event, id: nextId++, createdAt: now, readAt: null });
    memoryEvents.set(event.ownerUserId, list.slice(0, 100));
  }
}

export async function listChangeEvents(ownerUserId: string, options: { unreadOnly?: boolean; limit?: number } = {}): Promise<ChangeEvent[]> {
  const limit = Math.min(Math.max(options.limit || 50, 1), 100);
  const db = await database();
  if (!db) return (memoryEvents.get(ownerUserId) || []).filter((event) => !options.unreadOnly || !event.readAt).slice(0, limit);
  await ensureSchema(db);
  const result = await db.prepare(`SELECT id, owner_user_id as ownerUserId, platform, profile_id as profileId,
    profile_name as profileName, kind, title, detail, created_at as createdAt, read_at as readAt
    FROM change_events WHERE owner_user_id = ? AND (? = 0 OR read_at IS NULL)
    ORDER BY created_at DESC LIMIT ?`).bind(ownerUserId, options.unreadOnly ? 1 : 0, limit).all<ChangeEvent>();
  return result.results;
}

export async function markChangeEventsRead(ownerUserId: string, ids: number[] = []): Promise<void> {
  const db = await database();
  const now = new Date().toISOString();
  if (!db) {
    const current = memoryEvents.get(ownerUserId) || [];
    memoryEvents.set(ownerUserId, current.map((event) => !ids.length || ids.includes(event.id) ? { ...event, readAt: now } : event));
    return;
  }
  await ensureSchema(db);
  if (!ids.length) {
    await db.prepare("UPDATE change_events SET read_at = ? WHERE owner_user_id = ? AND read_at IS NULL").bind(now, ownerUserId).run();
    return;
  }
  await db.batch(ids.slice(0, 100).map((id) => db.prepare("UPDATE change_events SET read_at = ? WHERE owner_user_id = ? AND id = ?").bind(now, ownerUserId, id)));
}

