CREATE TABLE `content_production_projects` (
	`owner_user_id` text NOT NULL,
	`project_id` text NOT NULL,
	`title` text NOT NULL,
	`project_json` text NOT NULL,
	`status` text DEFAULT 'idee' NOT NULL,
	`niche` text DEFAULT '' NOT NULL,
	`content_type` text DEFAULT '' NOT NULL,
	`created_at` text NOT NULL,
	`updated_at` text NOT NULL
);
--> statement-breakpoint
CREATE UNIQUE INDEX `idx_content_production_projects_owner_project` ON `content_production_projects` (`owner_user_id`,`project_id`);--> statement-breakpoint
CREATE INDEX `idx_content_production_projects_owner_updated` ON `content_production_projects` (`owner_user_id`,`updated_at`);