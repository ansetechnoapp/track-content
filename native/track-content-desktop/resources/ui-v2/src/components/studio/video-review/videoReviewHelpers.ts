import type {
  CommentStatus,
  RenderVersion,
  ReviewFrameAnnotation,
} from '../../../lib/videoReviewTypes';

export const REVIEW_SPEED_PRESETS = [0.25, 0.5, 1, 1.5, 2] as const;
export const REVIEW_ANNOTATION_COLORS = ['#22b8cf', '#f0ca5c', '#ff6b6b', '#66d98a'] as const;

const ANNOTATIONS_STORAGE_KEY = 'tc_ui_v2_vr_annotations_v1';

function gcd(a: number, b: number): number {
  let x = Math.abs(Math.round(a));
  let y = Math.abs(Math.round(b));
  while (y !== 0) {
    const t = y;
    y = x % y;
    x = t;
  }
  return x || 1;
}

export function formatAspectRatioLabel(width: number, height: number): string {
  if (width <= 0 || height <= 0) return '—';
  const ratio = width / height;
  if (Math.abs(ratio - 16 / 9) < 0.02) return '16:9';
  if (Math.abs(ratio - 9 / 16) < 0.02) return '9:16';
  if (Math.abs(ratio - 1) < 0.02) return '1:1';
  if (Math.abs(ratio - 4 / 5) < 0.02) return '4:5';
  if (Math.abs(ratio - 4 / 3) < 0.02) return '4:3';
  const g = gcd(width, height);
  const rw = Math.round(width / g);
  const rh = Math.round(height / g);
  return rw <= 32 && rh <= 32 ? `${rw}:${rh}` : `${width}×${height}`;
}

export function formatVersionMetaSummary(version: RenderVersion | null): string {
  if (!version) return 'Aperçu du rendu sélectionné';
  const ratio = formatAspectRatioLabel(version.width, version.height);
  const fps = version.fps_den > 0 ? Math.round((version.fps_num / version.fps_den) * 100) / 100 : 30;
  return `${ratio} · ${version.width}×${version.height} · ${fps} i/s`;
}

export function commentMarkerColor(status: CommentStatus): string {
  switch (status) {
    case 'needs_correction':
      return 'var(--warning)';
    case 'sent':
    case 'in_progress':
      return '#60a5fa';
    case 'to_verify':
      return 'var(--accent)';
    case 'resolved':
      return 'var(--success)';
    case 'blocked':
      return 'var(--error)';
    case 'withdrawn':
    default:
      return 'var(--text-muted)';
  }
}

export function computeCommentLoopWindow(
  anchorSeconds: number,
  durationSeconds: number,
  halfSpanSeconds = 1.5,
): { startSec: number; endSec: number } {
  const safeDur = Math.max(0.2, durationSeconds);
  const center = Math.max(0, Math.min(safeDur, anchorSeconds));
  const startSec = Math.max(0, center - halfSpanSeconds);
  const endSec = Math.min(safeDur, Math.max(startSec + 0.4, center + halfSpanSeconds));
  return { startSec, endSec };
}

export function readStoredAnnotations(): Record<string, ReviewFrameAnnotation> {
  try {
    const raw = window.localStorage.getItem(ANNOTATIONS_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === 'object' ? (parsed as Record<string, ReviewFrameAnnotation>) : {};
  } catch {
    return {};
  }
}

export function writeStoredAnnotations(map: Record<string, ReviewFrameAnnotation>): void {
  try {
    window.localStorage.setItem(ANNOTATIONS_STORAGE_KEY, JSON.stringify(map));
  } catch {
    // ignore storage errors
  }
}

export function pickDefaultCompareVersionId(
  versions: RenderVersion[],
  activeVersion: RenderVersion | null,
): string {
  if (!activeVersion || versions.length < 2) return '';
  if (
    activeVersion.previous_version_id &&
    activeVersion.previous_version_id !== activeVersion.version_id &&
    versions.some((v) => v.version_id === activeVersion.previous_version_id)
  ) {
    return activeVersion.previous_version_id;
  }
  return versions.find((v) => v.version_id !== activeVersion.version_id)?.version_id ?? '';
}
