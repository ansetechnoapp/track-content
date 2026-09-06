CREATE TABLE IF NOT EXISTS `idea_drafts` (
	`owner_user_id` text NOT NULL,
	`draft_id` text NOT NULL,
	`title` text NOT NULL,
	`draft_json` text NOT NULL,
	`status` text DEFAULT 'brut' NOT NULL,
	`created_at` text NOT NULL,
	`updated_at` text NOT NULL,
	`archived_at` text,
	`deleted_at` text
);
--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS `idx_idea_drafts_owner_draft` ON `idea_drafts` (`owner_user_id`,`draft_id`);--> statement-breakpoint
CREATE INDEX IF NOT EXISTS `idx_idea_drafts_owner_updated` ON `idea_drafts` (`owner_user_id`,`updated_at`);--> statement-breakpoint
CREATE INDEX IF NOT EXISTS `idx_idea_drafts_owner_status` ON `idea_drafts` (`owner_user_id`,`status`,`updated_at`);--> statement-breakpoint
CREATE TABLE IF NOT EXISTS `production_document_history` (
	`owner_user_id` text NOT NULL,
	`kind` text NOT NULL,
	`document_id` text NOT NULL,
	`revision` integer NOT NULL,
	`document_json` text NOT NULL,
	`created_at` text NOT NULL
);
--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS `idx_production_history_identity` ON `production_document_history` (`owner_user_id`,`kind`,`document_id`,`revision`);--> statement-breakpoint
CREATE TABLE IF NOT EXISTS `production_write_receipts` (
	`owner_user_id` text NOT NULL,
	`kind` text NOT NULL,
	`document_id` text NOT NULL,
	`request_id` text NOT NULL,
	`payload_hash` text NOT NULL,
	`created_at` text NOT NULL
);
--> statement-breakpoint
CREATE UNIQUE INDEX IF NOT EXISTS `idx_production_receipt_identity` ON `production_write_receipts` (`owner_user_id`,`kind`,`document_id`,`request_id`);
