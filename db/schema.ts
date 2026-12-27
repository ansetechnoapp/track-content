import { sql } from "drizzle-orm";
import { index, integer, primaryKey, sqliteTable, text, uniqueIndex } from "drizzle-orm/sqlite-core";

export const productionDocumentHistory = sqliteTable("production_document_history", {
  ownerUserId: text("owner_user_id").notNull(),
  kind: text("kind").notNull(),
  documentId: text("document_id").notNull(),
  revision: integer("revision").notNull(),
  documentJson: text("document_json").notNull(),
  createdAt: text("created_at").notNull(),
}, table => ({ identity: uniqueIndex("idx_production_history_identity").on(table.ownerUserId,table.kind,table.documentId,table.revision) }));

export const productionWriteReceipts = sqliteTable("production_write_receipts", {
  ownerUserId: text("owner_user_id").notNull(),
  kind: text("kind").notNull(),
  documentId: text("document_id").notNull(),
  requestId: text("request_id").notNull(),
  payloadHash: text("payload_hash").notNull(),
  createdAt: text("created_at").notNull(),
}, table => ({ identity: uniqueIndex("idx_production_receipt_identity").on(table.ownerUserId,table.kind,table.documentId,table.requestId) }));

export const channelSnapshots = sqliteTable("channel_snapshots_v2", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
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
  ownerChannelCaptured: uniqueIndex("idx_channel_snapshots_v2_unique_capture").on(table.ownerUserId, table.platform, table.channelId, table.capturedAt),
  ownerChannelCapturedLookup: index("idx_channel_snapshots_v2_owner_channel_captured").on(table.ownerUserId, table.platform, table.channelId, table.capturedAt),
}));

export const trackedChannels = sqliteTable("tracked_channels_v2", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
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
  ownerChannelUnique: uniqueIndex("idx_tracked_channels_v2_owner_platform_channel").on(table.ownerUserId, table.platform, table.channelId),
  ownerEnabled: index("idx_tracked_channels_v2_owner_enabled").on(table.ownerUserId, table.enabled, table.updatedAt),
}));

export const observedVideos = sqliteTable("observed_videos", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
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
  hashtags: text("hashtags").notNull().default("[]"),
  firstSeenAt: text("first_seen_at").notNull(),
  lastSeenAt: text("last_seen_at").notNull(),
}, (table) => ({
  ownerVideoUnique: uniqueIndex("idx_observed_videos_owner_platform_video").on(table.ownerUserId, table.platform, table.videoId),
  ownerChannel: index("idx_observed_videos_owner_channel").on(table.ownerUserId, table.platform, table.channelId),
}));

export const videoMetricSnapshots = sqliteTable("video_metric_snapshots", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
  videoId: text("video_id").notNull(),
  capturedAt: text("captured_at").notNull(),
  views: integer("views"),
  likes: integer("likes"),
  comments: integer("comments"),
}, (table) => ({
  uniqueCapture: uniqueIndex("idx_video_metric_snapshots_unique_capture").on(table.ownerUserId, table.platform, table.videoId, table.capturedAt),
  ownerVideoCaptured: index("idx_video_metric_snapshots_owner_video_captured").on(table.ownerUserId, table.platform, table.videoId, table.capturedAt),
}));

export const changeEvents = sqliteTable("change_events", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
  profileId: text("profile_id").notNull(),
  profileName: text("profile_name").notNull(),
  kind: text("kind").notNull(),
  title: text("title").notNull(),
  detail: text("detail").notNull(),
  createdAt: text("created_at").notNull(),
  readAt: text("read_at"),
}, (table) => ({
  ownerCreated: index("idx_change_events_owner_created").on(table.ownerUserId, table.createdAt),
}));

export const researchQueries = sqliteTable("research_queries", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
  kind: text("kind").notNull(),
  query: text("query").notNull(),
  region: text("region"),
  language: text("language"),
  resultJson: text("result_json").notNull(),
  capturedAt: text("captured_at").notNull(),
}, (table) => ({
  ownerCaptured: index("idx_research_queries_owner_captured").on(table.ownerUserId, table.capturedAt),
}));

export const contentIdeas = sqliteTable("content_ideas", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
  title: text("title").notNull(),
  ideaJson: text("idea_json").notNull(),
  status: text("status").notNull().default("new"),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  ownerUpdated: index("idx_content_ideas_owner_updated").on(table.ownerUserId, table.updatedAt),
  ownerTree: uniqueIndex("idx_content_ideas_owner_tree")
    .on(table.ownerUserId, sql`json_extract(${table.ideaJson}, '$.tree.ideaId')`)
    .where(sql`json_extract(${table.ideaJson}, '$.tree.ideaId') IS NOT NULL`),
}));

export const videoAnalysisReports = sqliteTable("video_analysis_reports", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
  videoId: text("video_id").notNull(),
  videoUrl: text("video_url").notNull(),
  transcriptStatus: text("transcript_status").notNull(),
  reportJson: text("report_json").notNull(),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  ownerVideoUpdated: index("idx_video_reports_owner_video_updated").on(table.ownerUserId, table.videoId, table.updatedAt),
}));

export const studioProjects = sqliteTable("studio_projects", {
  ownerUserId: text("owner_user_id").notNull(),
  projectId: text("project_id").notNull(),
  planJson: text("plan_json").notNull(),
  status: text("status").notNull(),
  rightsStatus: text("rights_status").notNull(),
  sourceTitle: text("source_title").notNull(),
  sourceUrl: text("source_url").notNull(),
  niche: text("niche").notNull(),
  audience: text("audience").notNull(),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  ownerProject: uniqueIndex("idx_studio_projects_owner_project").on(table.ownerUserId, table.projectId),
  ownerUpdated: index("idx_studio_projects_owner_updated").on(table.ownerUserId, table.updatedAt),
}));

export const ideaDrafts = sqliteTable("idea_drafts", {
  ownerUserId: text("owner_user_id").notNull(),
  draftId: text("draft_id").notNull(),
  title: text("title").notNull(),
  draftJson: text("draft_json").notNull(),
  status: text("status").notNull().default("brut"),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
  archivedAt: text("archived_at"),
  deletedAt: text("deleted_at"),
}, (table) => ({
  ownerDraft: uniqueIndex("idx_idea_drafts_owner_draft").on(table.ownerUserId, table.draftId),
  ownerUpdated: index("idx_idea_drafts_owner_updated").on(table.ownerUserId, table.updatedAt),
  ownerStatus: index("idx_idea_drafts_owner_status").on(table.ownerUserId, table.status, table.updatedAt),
}));

export const contentProductionProjects = sqliteTable("content_production_projects", {
  ownerUserId: text("owner_user_id").notNull(),
  projectId: text("project_id").notNull(),
  title: text("title").notNull(),
  projectJson: text("project_json").notNull(),
  status: text("status").notNull().default("idee"),
  niche: text("niche").notNull().default(""),
  contentType: text("content_type").notNull().default(""),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  ownerProject: uniqueIndex("idx_content_production_projects_owner_project").on(table.ownerUserId, table.projectId),
  ownerUpdated: index("idx_content_production_projects_owner_updated").on(table.ownerUserId, table.updatedAt),
  uniqueOrigin: uniqueIndex("idx_production_origin")
    .on(
      table.ownerUserId,
      sql`json_extract(${table.projectJson}, '$.origin.ideaId')`,
      sql`json_extract(${table.projectJson}, '$.origin.variantId')`,
    )
    .where(sql`json_extract(${table.projectJson}, '$.origin.ideaId') IS NOT NULL`),
  uniqueCapCutDraft: uniqueIndex("idx_content_production_capcut_draft_owner")
    .on(table.ownerUserId, sql`json_extract(${table.projectJson}, '$.capcutDrafts[0].draftId')`)
    .where(sql`json_extract(${table.projectJson}, '$.capcutDrafts[0].draftId') IS NOT NULL AND json_extract(${table.projectJson}, '$.capcutDrafts[0].draftId') != ''`),
  uniqueAudacityPath: uniqueIndex("idx_content_production_audacity_path_owner")
    .on(table.ownerUserId, sql`json_extract(${table.projectJson}, '$.audacityLink.projectPath')`)
    .where(sql`json_extract(${table.projectJson}, '$.audacityLink.projectPath') IS NOT NULL AND json_extract(${table.projectJson}, '$.audacityLink.projectPath') != ''`),
}));

// Projection v4 par média : filtres rapides par origine, détail, traitement
// et statut de classification. Le JSON du projet reste l'autorité métier ;
// cette table est une projection reconstruite à chaque sauvegarde.
export const contentMediaProjection = sqliteTable("content_media_projection", {
  ownerUserId: text("owner_user_id").notNull(),
  projectId: text("project_id").notNull(),
  mediaId: text("media_id").notNull(),
  sourceRef: text("source_ref").notNull().default(""),
  label: text("label").notNull().default(""),
  kind: text("kind").notNull().default("other"),
  surface: text("surface").notNull().default("workflow"),
  classification: text("classification").notNull().default("unclassified"),
  originSummary: text("origin_summary").notNull().default("unclassified"),
  segmentKinds: text("segment_kinds").notNull().default(""),
  segmentDetails: text("segment_details").notNull().default(""),
  treatments: text("treatments").notNull().default(""),
  parentMediaId: text("parent_media_id").notNull().default(""),
  addedAt: text("added_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  identity: primaryKey({ columns: [table.ownerUserId, table.projectId, table.mediaId] }),
  ownerSummary: index("idx_content_media_projection_owner_summary").on(table.ownerUserId, table.originSummary, table.classification),
  ownerProject: index("idx_content_media_projection_owner_project").on(table.ownerUserId, table.projectId),
}));

export const nicheDefinitions = sqliteTable("niche_definitions_v1", {
  ownerUserId: text("owner_user_id").notNull(),
  nicheId: text("niche_id").notNull(),
  label: text("label").notNull(),
  description: text("description").notNull().default(""),
  promise: text("promise").notNull().default(""),
  pillarsJson: text("pillars_json").notNull().default("[]"),
  editorialFit: integer("editorial_fit").notNull().default(70),
  source: text("source").notNull().default("custom"),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  identity: primaryKey({ columns: [table.ownerUserId, table.nicheId] }),
  ownerUpdated: index("idx_niche_definitions_v1_owner_updated").on(table.ownerUserId, table.updatedAt),
}));

export const channelNicheLinks = sqliteTable("channel_niche_links_v1", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  ownerUserId: text("owner_user_id").notNull(),
  platform: text("platform").notNull().default("youtube"),
  channelId: text("channel_id").notNull(),
  nicheId: text("niche_id").notNull(),
  role: text("role").notNull().default("core"),
  sharePct: integer("share_pct").notNull().default(0),
  isPrimary: integer("is_primary").notNull().default(0),
  notes: text("notes").notNull().default(""),
  createdAt: text("created_at").notNull(),
  updatedAt: text("updated_at").notNull(),
}, (table) => ({
  uniqueLink: uniqueIndex("idx_channel_niche_links_v1_unique").on(
    table.ownerUserId,
    table.platform,
    table.channelId,
    table.nicheId,
  ),
  ownerChannel: index("idx_channel_niche_links_v1_owner_channel").on(
    table.ownerUserId,
    table.platform,
    table.channelId,
  ),
  ownerNiche: index("idx_channel_niche_links_v1_owner_niche").on(
    table.ownerUserId,
    table.nicheId,
  ),
}));

export const cronRuns = sqliteTable("cron_runs", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  startedAt: text("started_at").notNull(),
  finishedAt: text("finished_at").notNull(),
  platform: text("platform").notNull(),
  channelsChecked: integer("channels_checked").notNull().default(0),
  itemsIngested: integer("items_ingested").notNull().default(0),
  errorCount: integer("error_count").notNull().default(0),
  lastError: text("last_error"),
  status: text("status").notNull().default("ok"),
}, (table) => ({
  platformStarted: index("idx_cron_runs_platform_started").on(table.platform, table.startedAt),
}));
