CREATE TABLE `channel_snapshots_v2` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`channel_id` text NOT NULL,
	`channel_url` text NOT NULL,
	`channel_name` text NOT NULL,
	`subscribers` text NOT NULL,
	`subscriber_count` integer,
	`video_count` integer,
	`total_views` integer,
	`last_upload_at` text,
	`captured_at` text NOT NULL
);
--> statement-breakpoint
CREATE TABLE `observed_videos` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`channel_id` text NOT NULL,
	`video_id` text NOT NULL,
	`title` text NOT NULL,
	`description` text,
	`published_at` text,
	`duration_seconds` integer,
	`views` integer,
	`likes` integer,
	`comments` integer,
	`thumbnail` text,
	`is_short` integer DEFAULT 0 NOT NULL,
	`first_seen_at` text NOT NULL,
	`last_seen_at` text NOT NULL
);
--> statement-breakpoint
CREATE TABLE `research_queries` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`kind` text NOT NULL,
	`query` text NOT NULL,
	`region` text,
	`language` text,
	`result_json` text NOT NULL,
	`captured_at` text NOT NULL
);
--> statement-breakpoint
CREATE TABLE `tracked_channels_v2` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`channel_id` text NOT NULL,
	`channel_url` text NOT NULL,
	`channel_name` text NOT NULL,
	`group_name` text,
	`notes` text,
	`tags` text DEFAULT '[]' NOT NULL,
	`enabled` integer DEFAULT 1 NOT NULL,
	`created_at` text NOT NULL,
	`updated_at` text NOT NULL,
	`last_tracked_at` text,
	`last_error` text
);
--> statement-breakpoint
CREATE TABLE `video_analysis_reports` (
	`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL,
	`owner_user_id` text NOT NULL,
	`video_id` text NOT NULL,
	`video_url` text NOT NULL,
	`transcript_status` text NOT NULL,
	`report_json` text NOT NULL,
	`created_at` text NOT NULL,
	`updated_at` text NOT NULL
);
