export type ArtifactCreativeRole = 'a_roll' | 'b_roll' | 'typography' | 'audio_narration' | 'tooling_utility' | 'template_reusable' | 'discarded_draft';
export type ArtifactStorageZone = 'temporary_purgeable' | 'production_and_renders' | 'work_and_cache' | 'media_generations' | 'media_sources';
export type ArtifactKindFilter = 'all' | 'directories' | 'code' | 'audio' | 'visuals' | 'other';
export type ArtifactSortOrder = 'size_desc' | 'actionable_first' | 'path_asc';
export type ArtifactLifecycleStatus =
  | { status: 'active_in_timeline' }
  | { status: 'source_recipe'; engine: string }
  | { status: 'superseded_draft'; superseded_by: string | null }
  | { status: 'intermediate_staging' }
  | { status: 'orphan_unreferenced' }
  | { status: 'active_job_running'; lock_file: string | null }
  | { status: 'protected_project_file'; reason: string }
  | { status: 'execution_state_unknown'; reason: string };
export interface TimelineArtifactUsage { composition_id: string; chronology_name: string; clip_id: string; track_id: string; track_name: string; time_us: number; duration_us: number }
export interface ScannedProjectArtifact {
  id: string; absolute_path: string; relative_project_path: string; file_name: string; extension: string;
  size_bytes: number; modified_ms: number; sha256: string | null; is_code: boolean; is_directory: boolean;
  creative_role: ArtifactCreativeRole; status: ArtifactLifecycleStatus; timeline_usages: TimelineArtifactUsage[];
  generated_outputs: string[]; produced_by_code: string | null; purgeable: boolean; purge_block_reason: string | null;
}
export interface ProjectStorageMetrics { total_project_bytes: number; code_files_count: number; code_total_bytes: number; active_timeline_bytes: number; purgeable_temp_bytes: number; purgeable_orphan_bytes: number; total_purgeable_bytes: number }
export interface ProjectCodeArtifactsSnapshot {
  project_id: string; scanned_at_ms: number; timeline_verified: boolean; render_state_verified: boolean;
  render_lock_files: string[]; metrics: ProjectStorageMetrics; artifacts: ScannedProjectArtifact[]; warnings: string[];
}
export interface ArtifactPurgeOutcome { relative_path: string; bytes_freed: number; sha256: string | null; dry_run: boolean }

export const ARTIFACT_ROLES: { id: ArtifactCreativeRole; label: string }[] = [
  { id: 'a_roll', label: 'A-roll' }, { id: 'b_roll', label: 'B-roll' }, { id: 'typography', label: 'Typographie' },
  { id: 'audio_narration', label: 'Narration audio' }, { id: 'tooling_utility', label: 'Utilitaire' },
  { id: 'template_reusable', label: 'Modèle réutilisable' }, { id: 'discarded_draft', label: 'Brouillon abandonné' },
];
export const ARTIFACT_ZONES: { id: ArtifactStorageZone; label: string; short: string; color: string }[] = [
  { id: 'temporary_purgeable', label: 'Temporaires libérables', short: 'Temporaires', color: 'var(--accent)' },
  { id: 'production_and_renders', label: 'Production & rendus', short: 'Production', color: '#b28cff' },
  { id: 'work_and_cache', label: 'Travail & caches', short: 'Travail', color: '#e2ad58' },
  { id: 'media_generations', label: 'Générations', short: 'Générations', color: '#57b9d8' },
  { id: 'media_sources', label: 'Sources brutes', short: 'Sources', color: '#78859b' },
];
export const ARTIFACT_KINDS: { id: ArtifactKindFilter; label: string }[] = [
  { id: 'all', label: 'Tous les types' }, { id: 'directories', label: 'Dossiers' }, { id: 'code', label: 'Code' },
  { id: 'audio', label: 'Audio' }, { id: 'visuals', label: 'Visuels' }, { id: 'other', label: 'Autres' },
];
export const ARTIFACT_SORTS: { id: ArtifactSortOrder; label: string }[] = [
  { id: 'size_desc', label: 'Taille ↓' }, { id: 'actionable_first', label: 'Actionnables' }, { id: 'path_asc', label: 'Chemin A–Z' },
];
export const ARTIFACT_CATEGORIES = [
  { id: 'all', label: 'Tous les éléments' }, { id: 'code', label: 'Actifs & code' }, { id: 'active_timeline', label: 'Sur timeline' },
  { id: 'unused', label: 'Hors timeline' }, { id: 'build_code', label: 'Code de fabrication' },
  { id: 'purgeable_temp', label: 'Temporaires' }, { id: 'orphans', label: 'Orphelins' },
] as const;
export type ArtifactCategory = typeof ARTIFACT_CATEGORIES[number]['id'];
