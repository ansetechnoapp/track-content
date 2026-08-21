import type { Platform, PublicContent } from "../domain/platform";
import type { Video } from "../domain/channel";

type RuntimeEnv = { DB?: D1Database };
export type VideoMetricSnapshot = {
  id: number;
  ownerUserId: string;
  platform: Platform;
  videoId: string;
  capturedAt: string;
  views: number | null;
  likes: number | null;
  comments: number | null;
};

const memoryVideos = new Map<string, PublicContent>();
const memoryMetrics = new Map<string, VideoMetricSnapshot[]>();
let nextMetricId = 1;
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

function videoKey(ownerUserId: string, platform: Platform, videoId: string): string {
  return `${ownerUserId}:${platform}:${videoId}`;
}

async function ensureSchema(db: D1Database): Promise<void> {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS observed_videos (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT 'youtube',
      channel_id TEXT NOT NULL,
      video_id TEXT NOT NULL,
      title TEXT NOT NULL,
      description TEXT,
      published_at TEXT,
      duration_seconds INTEGER,
      views INTEGER,
      likes INTEGER,
      comments INTEGER,
      thumbnail TEXT,
      is_short INTEGER NOT NULL DEFAULT 0,
      hashtags TEXT NOT NULL DEFAULT '[]',
      first_seen_at TEXT NOT NULL,
      last_seen_at TEXT NOT NULL,
      UNIQUE(owner_user_id, platform, video_id)
    )`),
    db.prepare(`CREATE TABLE IF NOT EXISTS video_metric_snapshots (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      owner_user_id TEXT NOT NULL,
      platform TEXT NOT NULL DEFAULT 'youtube',
      video_id TEXT NOT NULL,
      captured_at TEXT NOT NULL,
      views INTEGER,
      likes INTEGER,
      comments INTEGER,
      UNIQUE(owner_user_id, platform, video_id, captured_at)
    )`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_video_metrics_owner_video_captured
      ON video_metric_snapshots (owner_user_id, platform, video_id, captured_at DESC)`),
  ]);
  const columns = await db.prepare("PRAGMA table_info(observed_videos)").all<{ name: string }>();
  if (!columns.results.some((column) => column.name === "platform")) await db.prepare("ALTER TABLE observed_videos ADD COLUMN platform TEXT NOT NULL DEFAULT 'youtube'").run();
  if (!columns.results.some((column) => column.name === "hashtags")) await db.prepare("ALTER TABLE observed_videos ADD COLUMN hashtags TEXT NOT NULL DEFAULT '[]'").run();
  const uniqueIndexColumns = await db.prepare("PRAGMA index_info('idx_observed_videos_owner_platform_video')").all<{ seqno: number; name: string }>();
  const expectedColumns = ["owner_user_id", "platform", "video_id"];
  const actualColumns = uniqueIndexColumns.results.sort((a, b) => a.seqno - b.seqno).map((column) => column.name);
  if (actualColumns.length && actualColumns.join("|") !== expectedColumns.join("|")) await db.prepare("DROP INDEX IF EXISTS idx_observed_videos_owner_platform_video").run();
  await db.batch([
    db.prepare(`CREATE UNIQUE INDEX IF NOT EXISTS idx_observed_videos_owner_platform_video ON observed_videos (owner_user_id, platform, video_id)`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_observed_videos_owner_channel ON observed_videos (owner_user_id, platform, channel_id)`),
  ]);
}

function toPublicContent(video: Video, platform: Platform, channelId: string): PublicContent {
  return {
    id: video.id, platform, profileId: channelId, title: video.title, description: video.description,
    publishedAt: video.publishedAt || null, durationSeconds: video.durationSeconds, views: video.views,
    likes: video.likes, comments: video.comments, thumbnail: video.thumbnail || null, url: video.url,
    isShort: video.isShort, hashtags: [...`${video.title} ${video.description}`.matchAll(/#[\p{L}\p{N}_-]+/gu)].map((match) => match[0].toLocaleLowerCase()),
  };
}

export async function saveObservedVideos(ownerUserId: string, channelId: string, videos: Array<Video | PublicContent>, platform: Platform = "youtube", capturedAt = new Date().toISOString()): Promise<void> {
  if (!videos.length) return;
  const db = await database();
  const contents = videos.slice(0, 20).map((video) => "platform" in video ? video : toPublicContent(video, platform, channelId));
  if (!db) {
    for (const content of contents) {
      const key = videoKey(ownerUserId, platform, content.id);
      const previous = memoryVideos.get(key);
      memoryVideos.set(key, { ...content, firstSeenAt: previous?.firstSeenAt || capturedAt, lastSeenAt: capturedAt });
      const metricsKey = key;
      const metrics = memoryMetrics.get(metricsKey) || [];
      metrics.push({ id: nextMetricId++, ownerUserId, platform, videoId: content.id, capturedAt, views: content.views, likes: content.likes, comments: content.comments });
      memoryMetrics.set(metricsKey, metrics.slice(-365));
    }
    return;
  }
  await ensureSchema(db);
  await db.batch(contents.flatMap((video) => [
    db.prepare(`INSERT INTO observed_videos
      (owner_user_id, platform, channel_id, video_id, title, description, published_at, duration_seconds, views, likes, comments, thumbnail, is_short, hashtags, first_seen_at, last_seen_at)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT(owner_user_id, platform, video_id) DO UPDATE SET
        channel_id = excluded.channel_id, title = excluded.title, description = excluded.description,
        published_at = excluded.published_at, duration_seconds = excluded.duration_seconds, views = excluded.views,
        likes = excluded.likes, comments = excluded.comments, thumbnail = excluded.thumbnail, is_short = excluded.is_short,
        hashtags = excluded.hashtags, last_seen_at = excluded.last_seen_at`)
      .bind(ownerUserId, platform, channelId, video.id, video.title, video.description, video.publishedAt, video.durationSeconds, video.views, video.likes, video.comments, video.thumbnail, video.isShort ? 1 : 0, JSON.stringify(video.hashtags), capturedAt, capturedAt),
    db.prepare(`INSERT INTO video_metric_snapshots
      (owner_user_id, platform, video_id, captured_at, views, likes, comments)
      VALUES (?, ?, ?, ?, ?, ?, ?)
      ON CONFLICT(owner_user_id, platform, video_id, captured_at) DO UPDATE SET views = excluded.views, likes = excluded.likes, comments = excluded.comments`)
      .bind(ownerUserId, platform, video.id, capturedAt, video.views, video.likes, video.comments),
  ]));
}

export async function listObservedVideos(ownerUserId: string, platform: Platform, channelId?: string): Promise<PublicContent[]> {
  const db = await database();
  if (!db) return [...memoryVideos.values()].filter((video) => video.platform === platform && video.profileId === channelId && videoKey(ownerUserId, platform, video.id).startsWith(`${ownerUserId}:`));
  await ensureSchema(db);
  const result = await db.prepare(`SELECT video_id as id, platform, channel_id as profileId, title, description,
    published_at as publishedAt, duration_seconds as durationSeconds, views, likes, comments, thumbnail, is_short as isShort, hashtags, video_id as url
    FROM observed_videos WHERE owner_user_id = ? AND platform = ? AND (? IS NULL OR channel_id = ?)
    ORDER BY published_at DESC LIMIT 200`).bind(ownerUserId, platform, channelId ?? null, channelId ?? null).all<Record<string, unknown>>();
  return result.results.map((row) => ({
    id: String(row.id), platform, profileId: String(row.profileId), title: String(row.title || ""), description: String(row.description || ""),
    publishedAt: typeof row.publishedAt === "string" ? row.publishedAt : null, durationSeconds: typeof row.durationSeconds === "number" ? row.durationSeconds : null,
    views: typeof row.views === "number" ? row.views : null, likes: typeof row.likes === "number" ? row.likes : null, comments: typeof row.comments === "number" ? row.comments : null,
    thumbnail: typeof row.thumbnail === "string" ? row.thumbnail : null, url: typeof row.url === "string" ? row.url : "", isShort: row.isShort === 1,
    hashtags: parseTags(row.hashtags),
  }));
}

function parseTags(value: unknown): string[] {
  if (typeof value !== "string") return [];
  try { const parsed = JSON.parse(value); return Array.isArray(parsed) ? parsed.filter((item): item is string => typeof item === "string") : []; } catch { return []; }
}
