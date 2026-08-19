export type TrackedChannel = {
  id: number;
  ownerUserId: string;
  channelId: string;
  channelUrl: string;
  channelName: string;
  groupName: string | null;
  notes: string | null;
  tags: string[];
  enabled: boolean;
  createdAt: string;
  updatedAt: string;
  lastTrackedAt: string | null;
  lastError: string | null;
};

type TrackedChannelInput = Pick<TrackedChannel, "channelId" | "channelUrl" | "channelName">;
type RuntimeEnv = { DB?: D1Database };
type TrackedChannelRow = {
  id: number;
  ownerUserId: string;
  channelId: string;
  channelUrl: string;
  channelName: string;
  groupName: string | null;
  notes: string | null;
  tags: string | null;
  enabled: number;
  createdAt: string;
  updatedAt: string;
  lastTrackedAt: string | null;
  lastError: string | null;
};

const memoryChannels = new Map<string, TrackedChannel>();
let nextMemoryId = 1;
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) {
    runtimeEnvPromise = import("cloudflare:workers")
      .then((module) => module.env as unknown as RuntimeEnv)
      .catch(() => ({}));
  }
  return (await runtimeEnvPromise).DB;
}

function fromRow(row: TrackedChannelRow): TrackedChannel {
  let tags: string[] = [];
  try {
    const parsed = row.tags ? JSON.parse(row.tags) : [];
    if (Array.isArray(parsed)) tags = parsed.filter((tag): tag is string => typeof tag === "string");
  } catch {
    tags = [];
  }
  return { ...row, tags, enabled: row.enabled === 1 };
}

function memoryKey(ownerUserId: string, channelId: string): string {
  return `${ownerUserId}:${channelId}`;
}

async function ensureSchema(db: D1Database) {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS tracked_channels_v2 (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      channel_id TEXT NOT NULL,
      channel_url TEXT NOT NULL,
      channel_name TEXT NOT NULL,
      group_name TEXT,
      notes TEXT,
      tags TEXT NOT NULL DEFAULT '[]',
      enabled INTEGER NOT NULL DEFAULT 1,
      created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
      updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
      last_tracked_at TEXT,
      last_error TEXT,
      UNIQUE(owner_user_id, channel_id)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_tracked_channels_v2_owner_enabled
      ON tracked_channels_v2 (owner_user_id, enabled, updated_at DESC)`),
    db.prepare(`CREATE TABLE IF NOT EXISTS channel_snapshots_v2 (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      channel_id TEXT NOT NULL,
      channel_url TEXT,
      channel_name TEXT,
      subscribers TEXT NOT NULL,
      subscriber_count INTEGER,
      video_count INTEGER,
      total_views INTEGER,
      last_upload_at TEXT,
      captured_at TEXT NOT NULL
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_channel_snapshots_v2_owner_channel_captured
      ON channel_snapshots_v2 (owner_user_id, channel_id, captured_at DESC)`),
    db.prepare(`CREATE UNIQUE INDEX IF NOT EXISTS idx_channel_snapshots_v2_unique_capture
      ON channel_snapshots_v2 (owner_user_id, channel_id, captured_at)`),
  ]);

  // The first version used globally unique tables. Copying legacy rows into a
  // quarantined owner keeps them from leaking into any authenticated account.
  const legacyTables = await db.prepare(`SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('tracked_channels', 'channel_snapshots')`).all<{ name: string }>();
  const legacyNames = new Set(legacyTables.results.map((row) => row.name));
  const migrationStatements = [];
  if (legacyNames.has("tracked_channels")) {
    migrationStatements.push(db.prepare(`INSERT OR IGNORE INTO tracked_channels_v2
      (owner_user_id, channel_id, channel_url, channel_name, tags)
      SELECT 'legacy', channel_id, channel_url, channel_name, '[]'
      FROM tracked_channels`));
  }
  if (legacyNames.has("channel_snapshots")) {
    migrationStatements.push(db.prepare(`INSERT INTO channel_snapshots_v2
      (owner_user_id, channel_id, channel_url, channel_name, subscribers,
       subscriber_count, video_count, total_views, last_upload_at, captured_at)
      SELECT 'legacy', channel_id, channel_url, channel_name, subscribers,
       subscriber_count, video_count, total_views, last_upload_at, captured_at
      FROM channel_snapshots AS legacy
      WHERE NOT EXISTS (
        SELECT 1 FROM channel_snapshots_v2 AS current
        WHERE current.owner_user_id = 'legacy'
          AND current.channel_id = legacy.channel_id
          AND current.captured_at = legacy.captured_at
      )`));
  }
  if (migrationStatements.length) await db.batch(migrationStatements);
}

export async function registerTrackedChannel(ownerUserId: string, input: TrackedChannelInput): Promise<TrackedChannel> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`INSERT INTO tracked_channels_v2
      (owner_user_id, channel_id, channel_url, channel_name, enabled, updated_at, last_error)
      VALUES (?, ?, ?, ?, 1, CURRENT_TIMESTAMP, NULL)
      ON CONFLICT(owner_user_id, channel_id) DO UPDATE SET
        channel_url = excluded.channel_url,
        channel_name = excluded.channel_name,
        enabled = 1,
        updated_at = CURRENT_TIMESTAMP,
        last_error = NULL`)
      .bind(ownerUserId, input.channelId, input.channelUrl, input.channelName || "YouTube")
      .run();
    const row = await db.prepare(`SELECT id, channel_id as channelId,
      owner_user_id as ownerUserId,
      channel_url as channelUrl, channel_name as channelName, enabled,
      group_name as groupName, notes, tags,
      created_at as createdAt, updated_at as updatedAt,
      last_tracked_at as lastTrackedAt, last_error as lastError
      FROM tracked_channels_v2 WHERE owner_user_id = ? AND channel_id = ?`)
      .bind(ownerUserId, input.channelId)
      .first<TrackedChannelRow>();
    if (row) return fromRow(row);
  }

  const key = memoryKey(ownerUserId, input.channelId);
  const current = memoryChannels.get(key);
  const now = new Date().toISOString();
  const result: TrackedChannel = {
    id: current?.id ?? nextMemoryId++,
    ownerUserId,
    channelId: input.channelId,
    channelUrl: input.channelUrl,
    channelName: input.channelName || "YouTube",
    groupName: current?.groupName ?? null,
    notes: current?.notes ?? null,
    tags: current?.tags ?? [],
    enabled: true,
    createdAt: current?.createdAt ?? now,
    updatedAt: now,
    lastTrackedAt: current?.lastTrackedAt ?? null,
    lastError: null,
  };
  memoryChannels.set(key, result);
  return result;
}

export async function listTrackedChannels(ownerUserId?: string): Promise<TrackedChannel[]> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`SELECT id, owner_user_id as ownerUserId,
      channel_id as channelId,
      channel_url as channelUrl, channel_name as channelName, enabled,
      group_name as groupName, notes, tags,
      created_at as createdAt, updated_at as updatedAt,
      last_tracked_at as lastTrackedAt, last_error as lastError
      FROM tracked_channels_v2
      WHERE enabled = 1 AND owner_user_id != 'legacy'
        AND (? IS NULL OR owner_user_id = ?)
      ORDER BY id ASC`)
      .bind(ownerUserId ?? null, ownerUserId ?? null)
      .all<TrackedChannelRow>();
    return result.results.map(fromRow);
  }

  return [...memoryChannels.values()].filter((channel) =>
    channel.enabled && channel.ownerUserId !== "legacy" && (!ownerUserId || channel.ownerUserId === ownerUserId));
}

export async function getTrackedChannel(ownerUserId: string, channelId: string): Promise<TrackedChannel | null> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const row = await db.prepare(`SELECT id, owner_user_id as ownerUserId,
      channel_id as channelId, channel_url as channelUrl, channel_name as channelName,
      enabled, group_name as groupName, notes, tags,
      created_at as createdAt, updated_at as updatedAt,
      last_tracked_at as lastTrackedAt, last_error as lastError
      FROM tracked_channels_v2 WHERE owner_user_id = ? AND channel_id = ?`)
      .bind(ownerUserId, channelId)
      .first<TrackedChannelRow>();
    return row ? fromRow(row) : null;
  }
  return memoryChannels.get(memoryKey(ownerUserId, channelId)) ?? null;
}

export async function updateTrackedChannel(ownerUserId: string, channelId: string, input: { channelName?: string; groupName?: string | null; notes?: string | null; tags?: string[]; enabled?: boolean }): Promise<TrackedChannel | null> {
  const current = await getTrackedChannel(ownerUserId, channelId);
  if (!current) return null;
  const next = { ...current, ...input, tags: input.tags ?? current.tags, updatedAt: new Date().toISOString() };
  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`UPDATE tracked_channels_v2 SET
      channel_name = ?, group_name = ?, notes = ?, tags = ?, enabled = ?, updated_at = CURRENT_TIMESTAMP
      WHERE owner_user_id = ? AND channel_id = ?`)
      .bind(next.channelName, next.groupName, next.notes, JSON.stringify(next.tags), next.enabled ? 1 : 0, ownerUserId, channelId)
      .run();
    return getTrackedChannel(ownerUserId, channelId);
  }
  memoryChannels.set(memoryKey(ownerUserId, channelId), next);
  return next;
}

export async function removeTrackedChannel(ownerUserId: string, channelId: string): Promise<boolean> {
  const current = await getTrackedChannel(ownerUserId, channelId);
  if (!current) return false;
  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`UPDATE tracked_channels_v2 SET enabled = 0, updated_at = CURRENT_TIMESTAMP WHERE owner_user_id = ? AND channel_id = ?`)
      .bind(ownerUserId, channelId)
      .run();
    return true;
  }
  memoryChannels.set(memoryKey(ownerUserId, channelId), { ...current, enabled: false, updatedAt: new Date().toISOString() });
  return true;
}

export async function markTrackedChannel(ownerUserId: string, channelId: string, error?: string): Promise<void> {
  const now = new Date().toISOString();
  const db = await database();
  if (db) {
    await ensureSchema(db);
    await db.prepare(`UPDATE tracked_channels_v2
      SET last_tracked_at = ?, last_error = ?, updated_at = CURRENT_TIMESTAMP
      WHERE owner_user_id = ? AND channel_id = ?`)
      .bind(now, error || null, ownerUserId, channelId)
      .run();
    return;
  }

  const current = memoryChannels.get(memoryKey(ownerUserId, channelId));
  if (current) {
    memoryChannels.set(memoryKey(ownerUserId, channelId), { ...current, updatedAt: now, lastTrackedAt: now, lastError: error || null });
  }
}
