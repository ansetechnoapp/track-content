import type { Video } from "../domain/channel";

type RuntimeEnv = { DB?: D1Database };
let runtimeEnvPromise: Promise<RuntimeEnv> | null = null;

async function database(): Promise<D1Database | undefined> {
  if (!runtimeEnvPromise) runtimeEnvPromise = import("cloudflare:workers").then((module) => module.env as unknown as RuntimeEnv).catch(() => ({}));
  return (await runtimeEnvPromise).DB;
}

export async function saveObservedVideos(ownerUserId: string, channelId: string, videos: Video[]): Promise<void> {
  const db = await database();
  if (!db || !videos.length) return;
  await db.prepare(`CREATE TABLE IF NOT EXISTS observed_videos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_user_id TEXT NOT NULL,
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
    first_seen_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    UNIQUE(owner_user_id, video_id)
  )`).run();
  const now = new Date().toISOString();
  await db.batch(videos.slice(0, 20).map((video) => db.prepare(`INSERT INTO observed_videos
    (owner_user_id, channel_id, video_id, title, description, published_at,
     duration_seconds, views, likes, comments, thumbnail, is_short, first_seen_at, last_seen_at)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(owner_user_id, video_id) DO UPDATE SET
      title = excluded.title,
      description = excluded.description,
      duration_seconds = excluded.duration_seconds,
      views = excluded.views,
      likes = excluded.likes,
      comments = excluded.comments,
      thumbnail = excluded.thumbnail,
      last_seen_at = excluded.last_seen_at`)
    .bind(ownerUserId, channelId, video.id, video.title, video.description, video.publishedAt, video.durationSeconds, video.views, video.likes, video.comments, video.thumbnail, video.isShort ? 1 : 0, now, now)));
}

