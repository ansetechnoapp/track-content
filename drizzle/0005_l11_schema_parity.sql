-- Keep these unique guards first. If existing rows conflict, migration fails before
-- adding tables or columns; inspect and resolve conflicts through the owning workflow.
CREATE UNIQUE INDEX IF NOT EXISTS `idx_content_ideas_owner_tree`
  ON `content_ideas` (`owner_user_id`, json_extract(`idea_json`, '$.tree.ideaId'))
  WHERE json_extract(`idea_json`, '$.tree.ideaId') IS NOT NULL;
--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS `idx_production_origin`
  ON `content_production_projects` (`owner_user_id`, json_extract(`project_json`, '$.origin.ideaId'), json_extract(`project_json`, '$.origin.variantId'))
  WHERE json_extract(`project_json`, '$.origin.ideaId') IS NOT NULL;
--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS `idx_content_production_capcut_draft_owner`
  ON `content_production_projects` (`owner_user_id`, json_extract(`project_json`, '$.capcutDrafts[0].draftId'))
  WHERE json_extract(`project_json`, '$.capcutDrafts[0].draftId') IS NOT NULL AND json_extract(`project_json`, '$.capcutDrafts[0].draftId') != '';
--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS `idx_content_production_audacity_path_owner`
  ON `content_production_projects` (`owner_user_id`, json_extract(`project_json`, '$.audacityLink.projectPath'))
  WHERE json_extract(`project_json`, '$.audacityLink.projectPath') IS NOT NULL AND json_extract(`project_json`, '$.audacityLink.projectPath') != '';
--> statement-breakpoint
CREATE TABLE `content_media_projection` (
	`owner_user_id` text NOT NULL,
	`project_id` text NOT NULL,
	`media_id` text NOT NULL,
	`source_ref` text DEFAULT '' NOT NULL,
	`label` text DEFAULT '' NOT NULL,
	`kind` text DEFAULT 'other' NOT NULL,
	`surface` text DEFAULT 'workflow' NOT NULL,
	`classification` text DEFAULT 'unclassified' NOT NULL,
	`origin_summary` text DEFAULT 'unclassified' NOT NULL,
	`segment_kinds` text DEFAULT '' NOT NULL,
	`segment_details` text DEFAULT '' NOT NULL,
	`treatments` text DEFAULT '' NOT NULL,
	`parent_media_id` text DEFAULT '' NOT NULL,
	`added_at` text NOT NULL,
	`updated_at` text NOT NULL,
	PRIMARY KEY(`owner_user_id`, `project_id`, `media_id`)
);
--> statement-breakpoint
CREATE INDEX IF NOT EXISTS `idx_content_media_projection_owner_summary` ON `content_media_projection` (`owner_user_id`,`origin_summary`,`classification`);
--> statement-breakpoint
CREATE INDEX IF NOT EXISTS `idx_content_media_projection_owner_project` ON `content_media_projection` (`owner_user_id`,`project_id`);
--> statement-breakpoint
ALTER TABLE `research_queries` ADD `platform` text DEFAULT 'youtube' NOT NULL;
