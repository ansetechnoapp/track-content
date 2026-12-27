import { rpc } from '../ipc';
import { studio } from '../studio.svelte';

export interface TimelineDiffClipEntry {
  clipId: string;
  kind: string;
  trackId: string;
  startUs: number;
  durationUs: number;
  label: string;
  changeKind: string;
  detail: string;
}

export interface AgentCheckpointDiffReport {
  ok: boolean;
  hasActiveCheckpoint: boolean;
  checkpointId: string | null;
  ownerLabel: string | null;
  diff: {
    addedClips: number;
    removedClips: number;
    modifiedClips: number;
    totalChanges: number;
    summaryText: string;
    entries: TimelineDiffClipEntry[];
  };
}

export interface IntelliSearchHit {
  id: string;
  sourceKind: string;
  title: string;
  snippet: string;
  score: number;
  projectId: string | null;
  compositionId: string | null;
  timeUs: number | null;
  screen: string;
  studioView: string | null;
}

export interface RetentionHotspot {
  code: string;
  severity: string;
  startUs: number;
  durationUs: number;
  message: string;
  suggestedCommand: string;
}

export interface RetentionDashboardReport {
  ok: boolean;
  retentionScore: number;
  verdict: string;
  hookScore: number;
  pacingScore: number;
  audioScore: number;
  captionsScore: number;
  monetizationScore: number;
  avgCutIntervalSec: number;
  totalDurationSec: number;
  hotspots: RetentionHotspot[];
}

class StudioX7Store {
  busy = $state(false);
  lastError = $state<string | null>(null);
  diffReport = $state<AgentCheckpointDiffReport | null>(null);
  retentionReport = $state<RetentionDashboardReport | null>(null);

  async inspectDiff(checkpointId?: string): Promise<AgentCheckpointDiffReport | null> {
    try {
      const res = (await rpc('studio.timeline_diff.inspect', {
        checkpointId: checkpointId ?? undefined,
      })) as AgentCheckpointDiffReport;
      this.diffReport = res;
      return res;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return null;
    }
  }

  async resolveDiff(action: 'keep' | 'revert', clipId?: string): Promise<boolean> {
    const cpId = this.diffReport?.checkpointId;
    if (!cpId) return false;
    this.busy = true;
    this.lastError = null;
    try {
      await studio.mutate('studio.timeline_diff.resolve', {
        checkpointId: cpId,
        action,
        clipId: clipId ?? undefined,
      });
      await this.inspectDiff();
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async intelliSearch(query: string, limit = 8): Promise<IntelliSearchHit[]> {
    if (query.trim().length < 2) return [];
    const res = (await rpc('studio.intellisearch.query', { query, limit })) as {
      hits?: IntelliSearchHit[];
    };
    return res?.hits ?? [];
  }

  async auditRetention(): Promise<RetentionDashboardReport | null> {
    this.busy = true;
    this.lastError = null;
    try {
      const res = (await rpc('studio.retention.audit', {})) as RetentionDashboardReport;
      this.retentionReport = res;
      return res;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return null;
    } finally {
      this.busy = false;
    }
  }
}

export const studioX7 = new StudioX7Store();
