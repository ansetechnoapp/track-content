export type Snapshot = {
  id: number;
  ownerUserId: string;
  channelId: string;
  capturedAt: string;
  subscriberCount: number | null;
  videoCount: number | null;
  totalViews: number | null;
  subscribers: string;
};

type SnapshotInput = Omit<Snapshot, "id"> & { channelUrl?: string; channelName?: string };

type RuntimeEnv = { DB?: D1Database };
const memoryHistory = new Map<string, Snapshot[]>();
let nextId = 1;
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) {
    runtimeEnvPromise = import("cloudflare:workers")
      .then((module) => module.env as unknown as RuntimeEnv)
      .catch(() => ({}));
  }
  return (await runtimeEnvPromise).DB;
}

async function ensureSchema(db: D1Database) {
  await db.batch([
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

  const legacyTables = await db.prepare(`SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'channel_snapshots'`).all<{ name: string }>();
  if (legacyTables.results.length) {
    await db.prepare(`INSERT INTO channel_snapshots_v2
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
      )`).run();
  }
}

export async function saveSnapshot(input: SnapshotInput): Promise<Snapshot> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`INSERT INTO channel_snapshots_v2
      (owner_user_id, channel_id, channel_url, channel_name, subscribers, subscriber_count, video_count, total_views, captured_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT(owner_user_id, channel_id, captured_at) DO UPDATE SET
        subscribers = excluded.subscribers,
        subscriber_count = excluded.subscriber_count,
        video_count = excluded.video_count,
        total_views = excluded.total_views
      RETURNING id, owner_user_id as ownerUserId, channel_id as channelId, captured_at as capturedAt,
        subscriber_count as subscriberCount, video_count as videoCount,
        total_views as totalViews, subscribers`)
      .bind(input.ownerUserId, input.channelId, input.channelUrl || `https://www.youtube.com/channel/${input.channelId}`, input.channelName || "YouTube", input.subscribers, input.subscriberCount, input.videoCount, input.totalViews, input.capturedAt)
      .first<Snapshot>();
    if (result) return result;
  }

  const snapshot = { ...input, id: nextId++ };
  const historyKey = `${input.ownerUserId}:${input.channelId}`;
  const history = memoryHistory.get(historyKey) || [];
  if (!history.some((item) => item.capturedAt === snapshot.capturedAt)) history.push(snapshot);
  memoryHistory.set(historyKey, history.slice(-365));
  return snapshot;
}

export async function getSnapshots(ownerUserId: string, channelId: string): Promise<Snapshot[]> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`SELECT id, owner_user_id as ownerUserId, channel_id as channelId,
      captured_at as capturedAt, subscriber_count as subscriberCount,
      video_count as videoCount, total_views as totalViews, subscribers
      FROM channel_snapshots_v2 WHERE owner_user_id = ? AND channel_id = ?
      ORDER BY captured_at ASC, id ASC LIMIT 365`).bind(ownerUserId, channelId).all<Snapshot>();
    return result.results;
  }
  return memoryHistory.get(`${ownerUserId}:${channelId}`) || [];
}
