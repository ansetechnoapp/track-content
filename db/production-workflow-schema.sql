-- Additive schema, also installed by the local repositories. No deletion of existing data.
CREATE TABLE IF NOT EXISTS production_document_history (
 owner_user_id TEXT NOT NULL, kind TEXT NOT NULL, document_id TEXT NOT NULL,
 revision INTEGER NOT NULL, document_json TEXT NOT NULL, created_at TEXT NOT NULL,
 PRIMARY KEY(owner_user_id,kind,document_id,revision)
);
CREATE TABLE IF NOT EXISTS production_write_receipts (
 owner_user_id TEXT NOT NULL, kind TEXT NOT NULL, document_id TEXT NOT NULL,
 request_id TEXT NOT NULL, payload_hash TEXT NOT NULL, created_at TEXT NOT NULL,
 PRIMARY KEY(owner_user_id,kind,document_id,request_id)
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_production_origin
 ON content_production_projects(owner_user_id,json_extract(project_json,'$.origin.ideaId'),json_extract(project_json,'$.origin.variantId'))
 WHERE json_extract(project_json,'$.origin.ideaId') IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS idx_content_ideas_owner_tree
 ON content_ideas(owner_user_id,json_extract(idea_json,'$.tree.ideaId'))
 WHERE json_extract(idea_json,'$.tree.ideaId') IS NOT NULL;
