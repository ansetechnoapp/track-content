CREATE UNIQUE INDEX `idx_channel_snapshots_v2_unique_capture` ON `channel_snapshots_v2` (`owner_user_id`,`channel_id`,`captured_at`);--> statement-breakpoint
CREATE INDEX `idx_channel_snapshots_v2_owner_channel_captured` ON `channel_snapshots_v2` (`owner_user_id`,`channel_id`,`captured_at`);--> statement-breakpoint
CREATE UNIQUE INDEX `idx_observed_videos_owner_video` ON `observed_videos` (`owner_user_id`,`video_id`);--> statement-breakpoint
CREATE INDEX `idx_observed_videos_owner_channel` ON `observed_videos` (`owner_user_id`,`channel_id`);--> statement-breakpoint
CREATE INDEX `idx_research_queries_owner_captured` ON `research_queries` (`owner_user_id`,`captured_at`);--> statement-breakpoint
CREATE UNIQUE INDEX `idx_tracked_channels_v2_owner_channel` ON `tracked_channels_v2` (`owner_user_id`,`channel_id`);--> statement-breakpoint
CREATE INDEX `idx_tracked_channels_v2_owner_enabled` ON `tracked_channels_v2` (`owner_user_id`,`enabled`,`updated_at`);--> statement-breakpoint
CREATE INDEX `idx_video_reports_owner_video_updated` ON `video_analysis_reports` (`owner_user_id`,`video_id`,`updated_at`);