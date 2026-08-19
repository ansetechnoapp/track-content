import { index, integer, sqliteTable, text, uniqueIndex } from "drizzle-orm/sqlite-core";

export const channelSnapshots = sqliteTable("channel_snapshots_v2", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  channelId: text("channel_id").notNull(),
  channelUrl: text("channel_url").notNull(),
  channelName: text("channel_name").notNull(),
  subscribers: text("subscribers").notNull(),
  subscriberCount: integer("subscriber_count"),
  videoCount: integer("video_count"),
  totalViews: integer("total_views"),
  lastUploadAt: text("last_upload_at"),
  capturedAt: text("captured_at").notNull(),
}, (table) => ({
  ownerChannelCaptured: uniqueIndex("idx_channel_snapshots_v2_unique_capture").on(table.ownerUserId, table.channelId, table.capturedAt),
  ownerChannelCapturedLookup: index("idx_channel_snapshots_v2_owner_channel_captured").on(table.ownerUserId, table.channelId, table.capturedAt),
}));

export const trackedChannels = sqliteTable("tracked_channels_v2", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  channelId: text("channel_id").notNull(),
  channelUrl: text("channel_url").notNull(),
  channelName: text("channel_name").notNull(),
  groupName: text("group_name"),
  notes: text("notes"),
  tags: text("tags").notNull().default("[]"),
  enabled: integer("enabled").notNull().default(1),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
  lastTrackedAt: text("last_tracked_at"),
  lastError: text("last_error"),
}, (table) => ({
  ownerChannelUnique: uniqueIndex("idx_tracked_channels_v2_owner_channel").on(table.ownerUserId, table.channelId),
  ownerEnabled: index("idx_tracked_channels_v2_owner_enabled").on(table.ownerUserId, table.enabled, table.updatedAt),
}));

export const observedVideos = sqliteTable("observed_videos", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  channelId: text("channel_id").notNull(),
  videoId: text("video_id").notNull(),
  title: text("title").notNull(),
  description: text("description"),
  publishedAt: text("published_at"),
  durationSeconds: integer("duration_seconds"),
  views: integer("views"),
  likes: integer("likes"),
  comments: integer("comments"),
  thumbnail: text("thumbnail"),
  isShort: integer("is_short").notNull().default(0),
  firstSeenAt: text("first_seen_at").notNull(),
  lastSeenAt: text("last_seen_at").notNull(),
}, (table) => ({
  ownerVideoUnique: uniqueIndex("idx_observed_videos_owner_video").on(table.ownerUserId, table.videoId),
  ownerChannel: index("idx_observed_videos_owner_channel").on(table.ownerUserId, table.channelId),
}));

export const researchQueries = sqliteTable("research_queries", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  kind: text("kind").notNull(),
  query: text("query").notNull(),
  region: text("region"),
  language: text("language"),
  resultJson: text("result_json").notNull(),
  capturedAt: text("captured_at").notNull(),
}, (table) => ({
  ownerCaptured: index("idx_research_queries_owner_captured").on(table.ownerUserId, table.capturedAt),
}));

export const videoAnalysisReports = sqliteTable("video_analysis_reports", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  videoId: text("video_id").notNull(),
  videoUrl: text("video_url").notNull(),
  transcriptStatus: text("transcript_status").notNull(),
  reportJson: text("report_json").notNull(),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  ownerVideoUpdated: index("idx_video_reports_owner_video_updated").on(table.ownerUserId, table.videoId, table.updatedAt),
}));
