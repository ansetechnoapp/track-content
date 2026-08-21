import type { Platform } from "../domain/platform";

export type Snapshot = {
  id: number;
  ownerUserId: string;
  platform: Platform;
  channelId: string;
  capturedAt: string;
  subscriberCount: number | null;
  videoCount: number | null;
  totalViews: number | null;
  subscribers: string;
};

type SnapshotInput = Omit<Snapshot, "id" | "platform"> & { platform?: Platform; channelUrl?: string; channelName?: string };
type RuntimeEnv = { DB?: D1Database };
const memoryHistory = new Map<string, Snapshot[]>();
let nextId = 1;
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

function key(ownerUserId: string, platform: Platform, channelId: string): string {
  return `${ownerUserId}:${platform}:${channelId}`;
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS channel_snapshots_v2 (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT 'youtube',
      channel_id TEXT NOT NULL,
      channel_url TEXT,
      channel_name TEXT,
      subscribers TEXT NOT NULL,
      subscriber_count INTEGER,
      video_count INTEGER,
      total_views INTEGER,
      last_upload_at TEXT,
      captured_at TEXT NOT NULL,
      UNIQUE(owner_user_id, platform, channel_id, captured_at)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_channel_snapshots_v2_owner_channel_captured
      ON channel_snapshots_v2 (owner_user_id, platform, channel_id, captured_at DESC)`),
  ]);
  const columns = await db.prepare("PRAGMA table_info(channel_snapshots_v2)").all<{ name: string }>();
  if (!columns.results.some((column) => column.name === "platform")) await db.prepare("ALTER TABLE channel_snapshots_v2 ADD COLUMN platform TEXT NOT NULL DEFAULT 'youtube'").run();
  const uniqueIndexColumns = await db.prepare("PRAGMA index_info('idx_channel_snapshots_v2_unique_capture')").all<{ seqno: number; name: string }>();
  const expectedColumns = ["owner_user_id", "platform", "channel_id", "captured_at"];
  const actualColumns = uniqueIndexColumns.results.sort((a, b) => a.seqno - b.seqno).map((column) => column.name);
  if (actualColumns.length && actualColumns.join("|") !== expectedColumns.join("|")) await db.prepare("DROP INDEX IF EXISTS idx_channel_snapshots_v2_unique_capture").run();
  await db.prepare(`CREATE UNIQUE INDEX IF NOT EXISTS idx_channel_snapshots_v2_unique_capture
    ON channel_snapshots_v2 (owner_user_id, platform, channel_id, captured_at)`).run();
}

export async function saveSnapshot(input: SnapshotInput): Promise<Snapshot> {
  const platform = input.platform || "youtube";
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`INSERT INTO channel_snapshots_v2
      (owner_user_id, platform, channel_id, channel_url, channel_name, subscribers, subscriber_count, video_count, total_views, captured_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT(owner_user_id, platform, channel_id, captured_at) DO UPDATE SET
        subscribers = excluded.subscribers, subscriber_count = excluded.subscriber_count,
        video_count = excluded.video_count, total_views = excluded.total_views
      RETURNING id, owner_user_id as ownerUserId, platform, channel_id as channelId, captured_at as capturedAt,
        subscriber_count as subscriberCount, video_count as videoCount, total_views as totalViews, subscribers`)
      .bind(input.ownerUserId, platform, input.channelId, input.channelUrl || `https://www.youtube.com/channel/${input.channelId}`, input.channelName || (platform === "tiktok" ? "TikTok" : "YouTube"), input.subscribers, input.subscriberCount, input.videoCount, input.totalViews, input.capturedAt)
      .first<Omit<Snapshot, "platform"> & { platform: Platform | null }>();
    if (result) return { ...result, platform: result.platform || platform };
  }
  const snapshot: Snapshot = { ...input, platform, id: nextId++ };
  const historyKey = key(input.ownerUserId, platform, input.channelId);
  const history = memoryHistory.get(historyKey) || [];
  const existing = history.findIndex((item) => item.capturedAt === snapshot.capturedAt);
  if (existing >= 0) history[existing] = snapshot;
  else history.push(snapshot);
  memoryHistory.set(historyKey, history.slice(-365));
  return snapshot;
}

export async function getSnapshots(ownerUserId: string, channelId: string, platform: Platform = "youtube"): Promise<Snapshot[]> {
  const db = await database();
  if (db) {
    await ensureSchema(db);
    const result = await db.prepare(`SELECT id, owner_user_id as ownerUserId, platform, channel_id as channelId,
      captured_at as capturedAt, subscriber_count as subscriberCount, video_count as videoCount,
      total_views as totalViews, subscribers FROM channel_snapshots_v2
      WHERE owner_user_id = ? AND platform = ? AND channel_id = ? ORDER BY captured_at ASC, id ASC LIMIT 365`)
      .bind(ownerUserId, platform, channelId).all<Omit<Snapshot, "platform"> & { platform: Platform | null }>();
    return result.results.map((row) => ({ ...row, platform: row.platform || platform }));
  }
  return memoryHistory.get(key(ownerUserId, platform, channelId)) || [];
}

export async function getLatestSnapshot(ownerUserId: string, channelId: string, platform: Platform = "youtube"): Promise<Snapshot | null> {
  const snapshots = await getSnapshots(ownerUserId, channelId, platform);
  return snapshots.at(-1) || null;
}

export type SnapshotDelta = {
  subscriberDelta: number | null;
  viewDelta: number | null;
  videoDelta: number | null;
  daysSincePrevious: number | null;
};

export function compareSnapshots(previous: Snapshot | null, current: Snapshot): SnapshotDelta {
  if (!previous) return { subscriberDelta: null, viewDelta: null, videoDelta: null, daysSincePrevious: null };
  const days = (Date.parse(current.capturedAt) - Date.parse(previous.capturedAt)) / 86400000;
  return {
    subscriberDelta: previous.subscriberCount !== null && current.subscriberCount !== null ? current.subscriberCount - previous.subscriberCount : null,
    viewDelta: previous.totalViews !== null && current.totalViews !== null ? current.totalViews - previous.totalViews : null,
    videoDelta: previous.videoCount !== null && current.videoCount !== null ? current.videoCount - previous.videoCount : null,
    daysSincePrevious: Number.isFinite(days) ? Math.max(0, Math.round(days * 10) / 10) : null,
  };
}
