CREATE TABLE `change_events` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`platform` text DEFAULT 'youtube' NOT NULL,
	`profile_id` text NOT NULL,
	`profile_name` text NOT NULL,
	`kind` text NOT NULL,
	`title` text NOT NULL,
	`detail` text NOT NULL,
	`created_at` text NOT NULL,
	`read_at` text
);
--> statement-breakpoint
CREATE INDEX `idx_change_events_owner_created` ON `change_events` (`owner_user_id`,`created_at`);--> statement-breakpoint
CREATE TABLE `content_ideas` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`platform` text DEFAULT 'youtube' NOT NULL,
	`title` text NOT NULL,
	`idea_json` text NOT NULL,
	`status` text DEFAULT 'new' NOT NULL,
	`created_at` text NOT NULL,
	`updated_at` text NOT NULL
);
--> statement-breakpoint
CREATE INDEX `idx_content_ideas_owner_updated` ON `content_ideas` (`owner_user_id`,`updated_at`);--> statement-breakpoint
CREATE TABLE `studio_projects` (
	`owner_user_id` text NOT NULL,
	`project_id` text NOT NULL,
	`plan_json` text NOT NULL,
	`status` text NOT NULL,
	`rights_status` text NOT NULL,
	`source_title` text NOT NULL,
	`source_url` text NOT NULL,
	`niche` text NOT NULL,
	`audience` text NOT NULL,
	`created_at` text NOT NULL,
	`updated_at` text NOT NULL
);
--> statement-breakpoint
CREATE UNIQUE INDEX `idx_studio_projects_owner_project` ON `studio_projects` (`owner_user_id`,`project_id`);--> statement-breakpoint
CREATE INDEX `idx_studio_projects_owner_updated` ON `studio_projects` (`owner_user_id`,`updated_at`);--> statement-breakpoint
CREATE TABLE `video_metric_snapshots` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`platform` text DEFAULT 'youtube' NOT NULL,
	`video_id` text NOT NULL,
	`captured_at` text NOT NULL,
	`views` integer,
	`likes` integer,
	`comments` integer
);
--> statement-breakpoint
CREATE UNIQUE INDEX `idx_video_metric_snapshots_unique_capture` ON `video_metric_snapshots` (`owner_user_id`,`platform`,`video_id`,`captured_at`);--> statement-breakpoint
CREATE INDEX `idx_video_metric_snapshots_owner_video_captured` ON `video_metric_snapshots` (`owner_user_id`,`platform`,`video_id`,`captured_at`);--> statement-breakpoint
DROP INDEX `idx_observed_videos_owner_video`;--> statement-breakpoint
DROP INDEX `idx_observed_videos_owner_channel`;--> statement-breakpoint
ALTER TABLE `observed_videos` ADD `platform` text DEFAULT 'youtube' NOT NULL;--> statement-breakpoint
ALTER TABLE `observed_videos` ADD `hashtags` text DEFAULT '[]' NOT NULL;--> statement-breakpoint
CREATE UNIQUE INDEX `idx_observed_videos_owner_platform_video` ON `observed_videos` (`owner_user_id`,`platform`,`video_id`);--> statement-breakpoint
CREATE INDEX `idx_observed_videos_owner_channel` ON `observed_videos` (`owner_user_id`,`platform`,`channel_id`);--> statement-breakpoint
DROP INDEX `idx_tracked_channels_v2_owner_channel`;--> statement-breakpoint
ALTER TABLE `tracked_channels_v2` ADD `platform` text DEFAULT 'youtube' NOT NULL;--> statement-breakpoint
CREATE UNIQUE INDEX `idx_tracked_channels_v2_owner_platform_channel` ON `tracked_channels_v2` (`owner_user_id`,`platform`,`channel_id`);--> statement-breakpoint
DROP INDEX `idx_channel_snapshots_v2_unique_capture`;--> statement-breakpoint
DROP INDEX `idx_channel_snapshots_v2_owner_channel_captured`;--> statement-breakpoint
ALTER TABLE `channel_snapshots_v2` ADD `platform` text DEFAULT 'youtube' NOT NULL;--> statement-breakpoint
CREATE UNIQUE INDEX `idx_channel_snapshots_v2_unique_capture` ON `channel_snapshots_v2` (`owner_user_id`,`platform`,`channel_id`,`captured_at`);--> statement-breakpoint
CREATE INDEX `idx_channel_snapshots_v2_owner_channel_captured` ON `channel_snapshots_v2` (`owner_user_id`,`platform`,`channel_id`,`captured_at`);--> statement-breakpoint
ALTER TABLE `video_analysis_reports` ADD `platform` text DEFAULT 'youtube' NOT NULL;