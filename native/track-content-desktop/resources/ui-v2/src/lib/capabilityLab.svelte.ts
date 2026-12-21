import { bridge } from './ipc';
import { workspaceHub } from './workspaceHub.svelte';

export type CapabilityVerdict = 'pending' | 'mastered' | 'fragile' | 'missing_gap';
export type GapStatus = 'all' | 'open' | 'planned' | 'resolved';
export type TechWatchStatus = 'new' | 'promoted' | 'archived' | 'ignored';
export type TechWatchFilterStatus = TechWatchStatus | 'all';

export interface TechWatchItem {
  watchId: string;
  sourceRepo: string;
  releaseTag: string;
  title: string;
  publishedAt: string;
  releaseUrl: string;
  summary: string;
  highlights: string[];
  status: TechWatchStatus;
  promotedGapId: string | null;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface TechWatchCheckReport {
  checkedRepos: string[];
  newCount: number;
  skippedExistingCount: number;
  errors: string[];
  items: TechWatchItem[];
}

export interface CapabilityLabSummary {
  accountId: string;
  channelId: string;
  channelName: string;
  nicheTopic: string;
  blueprintCount: number;
  benchmarkCount: number;
  masteredCount: number;
  fragileCount: number;
  missingGapCount: number;
  openGapCount: number;
  criticalGapCount: number;
  newTechWatchCount?: number;
  recentBenchmarks: CapabilityBenchmark[];
}

export interface CapabilityBlueprint {
  blueprintId: string;
  videoId: string;
  referenceTitle: string;
  creatorTitle: string;
  hookAnalysis: string;
  requiredCapabilities: string[];
  upgradeOpportunities: string[];
}

export interface CapabilityBenchmark {
  benchmarkId: string;
  channelId: string;
  videoId: string | null;
  blueprintId: string | null;
  patternId: string | null;
  projectId: string | null;
  title: string;
  segmentStartSec: number;
  segmentEndSec: number;
  targetCapability: string;
  status: string;
  verdict: CapabilityVerdict;
  scoreVisual: number | null;
  scorePacing: number | null;
  scoreAudio: number | null;
  scoreOverall: number | null;
  findings: string;
  reusableAssetRef: string;
  updatedAtMs: number;
}

export interface SoftwareGap {
  gapId: string;
  benchmarkId: string | null;
  videoId: string | null;
  patternId: string | null;
  title: string;
  layer: string;
  severity: 'critical' | 'high' | 'medium' | 'low';
  status: 'open' | 'planned' | 'resolved' | 'wont_fix';
  referenceTimecode: string;
  evidencePath: string;
  symptom: string;
  proposedSolution: string;
  targetLot: string;
}

export interface BenchmarkPayload {
  video_id?: string;
  blueprint_id?: string;
  pattern_id?: string;
  project_id?: string;
  title?: string;
  segment_start_sec?: number;
  segment_end_sec?: number;
  target_capability?: string;
  verdict?: Exclude<CapabilityVerdict, 'pending'>;
  score_visual?: number;
  score_pacing?: number;
  score_audio?: number;
  score_overall?: number;
  findings?: string;
  reusable_asset_ref?: string;
  gap?: Record<string, unknown>;
}

class CapabilityLabStore {
  summary = $state<CapabilityLabSummary | null>(null);
  blueprints = $state<CapabilityBlueprint[]>([]);
  benchmarks = $state<CapabilityBenchmark[]>([]);
  gaps = $state<SoftwareGap[]>([]);
  techWatchItems = $state<TechWatchItem[]>([]);
  filterTechWatchStatus = $state<TechWatchFilterStatus>('new');
  checkingTechWatch = $state(false);
  filterGapStatus = $state<GapStatus>('all');
  filterGapLayer = $state('');
  loading = $state(false);
  busy = $state(false);
  error = $state('');
  notice = $state('');
  drawerOpen = $state(false);

  private loadSequence = 0;
  private activeChannelId = '';

  private get channelParams(): Record<string, string> {
    const channelId = workspaceHub.activeChannel?.channelId ?? this.summary?.channelId;
    return channelId ? { channelId } : {};
  }

  private switchChannel(channelId: string): void {
    if (!channelId || channelId === this.activeChannelId) return;
    this.activeChannelId = channelId;
    this.loadSequence += 1;
    this.summary = null;
    this.blueprints = [];
    this.benchmarks = [];
    this.gaps = [];
    this.error = '';
    this.notice = '';
  }

  async loadAll(options?: { quiet?: boolean }): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? this.summary?.channelId ?? '';
    this.switchChannel(channelId);
    const sequence = ++this.loadSequence;
    const params = channelId ? { channelId } : {};
    const quiet = options?.quiet === true;
    if (!quiet) {
      this.loading = true;
      this.error = '';
    }
    try {
      const [summary, blueprints, benchmarks, gaps] = await Promise.all([
        bridge.call<CapabilityLabSummary>('capability_lab.summary', params),
        bridge.call<{ blueprints: CapabilityBlueprint[] }>('capability_lab.blueprint.list', params),
        bridge.call<{ benchmarks: CapabilityBenchmark[] }>('capability_lab.benchmark.list', {
          ...params,
          limit: 100,
        }),
        bridge.call<{ gaps: SoftwareGap[] }>('capability_lab.gaps.list', {
          ...params,
          status: 'all',
        }),
      ]);
      if (
        sequence !== this.loadSequence ||
        (channelId && channelId !== workspaceHub.activeChannel?.channelId)
      ) return;
      this.summary = summary;
      this.blueprints = blueprints.blueprints ?? [];
      this.benchmarks = benchmarks.benchmarks ?? [];
      this.gaps = gaps.gaps ?? [];
    } catch (error) {
      if (sequence === this.loadSequence) {
        this.error = error instanceof Error ? error.message : String(error);
      }
      throw error;
    } finally {
      if (sequence === this.loadSequence && !quiet) this.loading = false;
    }
  }

  async createBenchmark(payload: BenchmarkPayload): Promise<CapabilityBenchmark> {
    return this.mutate('capability_lab.benchmark.create', { request: payload });
  }

  async upsertBlueprint(payload: Record<string, unknown>): Promise<CapabilityBlueprint> {
    return this.mutate('capability_lab.blueprint.upsert', { request: payload });
  }

  async evaluateBenchmark(
    benchmarkId: string,
    payload: BenchmarkPayload & { gap?: Record<string, unknown> },
  ): Promise<CapabilityBenchmark> {
    return this.mutate('capability_lab.benchmark.evaluate', {
      benchmarkId,
      request: payload,
    });
  }

  async createGap(payload: Record<string, unknown>): Promise<SoftwareGap> {
    return this.mutate('capability_lab.gaps.create', { request: payload });
  }

  async updateGap(gapId: string, payload: Record<string, unknown>): Promise<SoftwareGap> {
    return this.mutate('capability_lab.gaps.update', { gapId, request: payload });
  }

  private async mutate<T>(method: string, params: Record<string, unknown>): Promise<T> {
    this.busy = true;
    this.error = '';
    this.notice = '';
    try {
      const result = await bridge.call<T>(method, { ...this.channelParams, ...params });
      await this.loadAll({ quiet: true });
      return result;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.busy = false;
    }
  }

  async exportBacklog(): Promise<string> {
    const result = await bridge.call<{ markdown: string }>('capability_lab.gaps.export', {
      ...this.channelParams,
      status: this.filterGapStatus,
      layer: this.filterGapLayer || undefined,
    });
    return result.markdown;
  }

  async loadTechWatch(status?: TechWatchFilterStatus): Promise<void> {
    const target = status ?? this.filterTechWatchStatus;
    const result = await bridge.call<{ items: TechWatchItem[] }>('capability_lab.tech_watch.list', {
      status: target,
    });
    this.techWatchItems = result.items ?? [];
  }

  async checkTechWatch(repo?: string): Promise<TechWatchCheckReport> {
    this.checkingTechWatch = true;
    this.error = '';
    try {
      const report = await bridge.call<TechWatchCheckReport>(
        'capability_lab.tech_watch.check',
        repo ? { repo } : {},
      );
      await Promise.all([this.loadTechWatch(), this.loadAll({ quiet: true })]);
      return report;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.checkingTechWatch = false;
    }
  }

  async updateTechWatchStatus(watchId: string, status: TechWatchStatus): Promise<TechWatchItem> {
    const item = await bridge.call<TechWatchItem>('capability_lab.tech_watch.update_status', {
      watchId,
      status,
    });
    await Promise.all([this.loadTechWatch(), this.loadAll({ quiet: true })]);
    return item;
  }

  async promoteTechWatch(watchId: string): Promise<{ item: TechWatchItem; gap: SoftwareGap; integrationPrompt: string }> {
    const result = await bridge.call<{ item: TechWatchItem; gap: SoftwareGap }>(
      'capability_lab.tech_watch.promote',
      { ...this.channelParams, watchId },
    );
    const highlights = result.item.highlights.length > 0
      ? `\nPoints clés :\n${result.item.highlights.map((h) => `- ${h}`).join('\n')}`
      : '';
    const integrationPrompt = `Intègre sélectivement la release ${result.item.sourceRepo} ${result.item.releaseTag} (${result.item.title}) dans Track Content.\nGap ID : ${result.gap.gapId}${highlights}\nSource : ${result.item.releaseUrl}`;
    await Promise.all([this.loadTechWatch(), this.loadAll({ quiet: true })]);
    return { ...result, integrationPrompt };
  }

  applyPush(payload: unknown): void {
    if (!payload || typeof payload !== 'object') return;
    const summary = payload as CapabilityLabSummary;
    const activeId = workspaceHub.activeChannel?.channelId;
    if (!summary.channelId || (activeId && summary.channelId !== activeId)) return;
    this.summary = summary;
    if (!this.loading && !this.busy) {
      void this.loadAll({ quiet: true }).catch((error: unknown) => {
        this.error = error instanceof Error ? error.message : String(error);
      });
    }
  }

  get filteredGaps(): SoftwareGap[] {
    const snapshot = $state.snapshot(this.gaps);
    return snapshot.filter(
      (gap) =>
        (this.filterGapStatus === 'all' || gap.status === this.filterGapStatus) &&
        (!this.filterGapLayer || gap.layer === this.filterGapLayer),
    );
  }
}

export const capabilityLab = new CapabilityLabStore();
