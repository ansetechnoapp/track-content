import { bridge } from './ipc';

export type SupervisorMode = 'active' | 'drain' | 'paused';

export type QueueLane =
  | 'interactive'
  | 'llm_agent'
  | 'api_light'
  | 'cef_bound'
  | 'media_heavy'
  | 'background_index';

export type DispatchJobStatus =
  | 'queued'
  | 'waiting_resources'
  | 'waiting_zone_lease'
  | 'waiting_human'
  | 'waiting_quota'
  | 'waiting_account_unlock'
  | 'running'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'effect_indeterminate';

export interface LaneSummary {
  lane: QueueLane;
  labelFr: string;
  running: number;
  queued: number;
  waiting: number;
  capacity: number;
}

export interface DiskGuardStatus {
  path: string;
  freeBytes: number;
  freeGib: number;
  minRequiredGib: number;
  blocked: boolean;
  messageFr: string | null;
}

export interface BootRecoveryReport {
  checkedAtMs: number;
  requeuedIdempotent: number;
  markedIndeterminate: number;
  recoveredJobIds: string[];
}

export interface DispatchSummary {
  mode: SupervisorMode;
  graceActive: boolean;
  graceRemainingMs: number;
  runningCount: number;
  queuedCount: number;
  waitingCount: number;
  waitingHumanCount: number;
  waitingQuotaCount: number;
  indeterminateCount: number;
  completedTodayCount: number;
  activeWipProjects: number;
  maxWipProjects: number;
  hasActiveCefJobs: boolean;
  hasActiveUiJobs: boolean;
  lanes: LaneSummary[];
  diskGuard: DiskGuardStatus;
  lastBootRecovery: BootRecoveryReport | null;
  updatedAtMs: number;
}

export interface DispatchJobRecord {
  jobId: string;
  idempotencyKey: string;
  kind: string;
  queueLane: QueueLane;
  accountId: string;
  channelId: string;
  projectId: string;
  stepKey: string | null;
  priority: number;
  status: DispatchJobStatus;
  idempotentRetry: boolean;
  requiresCef: boolean;
  requiresUiWebview: boolean;
  waitReasonFr: string;
  errorCode: string | null;
  errorMessage: string | null;
  attempt: number;
  maxAttempts: number;
  notBeforeMs: number;
  createdAtMs: number;
  startedAtMs: number | null;
  completedAtMs: number | null;
  updatedAtMs: number;
}

const COALESCE_MS = 500;

class FactorySupervisorStore {
  summary = $state<DispatchSummary | null>(null);
  jobs = $state<DispatchJobRecord[]>([]);
  busy = $state(false);
  lastError = $state<string | null>(null);

  mode = $derived<SupervisorMode>(this.summary?.mode ?? 'paused');
  graceActive = $derived(Boolean(this.summary?.graceActive));
  graceRemainingSec = $derived(
    this.summary?.graceRemainingMs ? Math.ceil(this.summary.graceRemainingMs / 1000) : 0,
  );
  runningCount = $derived(this.summary?.runningCount ?? 0);
  queuedCount = $derived(this.summary?.queuedCount ?? 0);
  waitingCount = $derived(this.summary?.waitingCount ?? 0);
  indeterminateCount = $derived(this.summary?.indeterminateCount ?? 0);
  diskBlocked = $derived(Boolean(this.summary?.diskGuard?.blocked));

  private initialized = false;
  private coalesceTimer: number | null = null;
  private graceTimer: number | null = null;

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    bridge.onEvent((event, payload) => {
      if (event === 'dispatch.summary.changed') {
        const next = (payload as { summary?: DispatchSummary } | null)?.summary;
        if (next) {
          this.applySummary(next);
          return;
        }
        this.scheduleCoalescedRefresh();
      }
    });
    void this.refresh();
  }

  private applySummary(next: DispatchSummary): void {
    this.summary = next;
    this.syncGraceTicker();
  }

  private syncGraceTicker(): void {
    if (!this.summary?.graceActive || this.summary.graceRemainingMs <= 0) {
      if (this.graceTimer !== null) {
        window.clearInterval(this.graceTimer);
        this.graceTimer = null;
      }
      return;
    }
    if (this.graceTimer !== null) return;
    this.graceTimer = window.setInterval(() => {
      if (!this.summary || !this.summary.graceActive) {
        this.syncGraceTicker();
        return;
      }
      const nextMs = Math.max(0, this.summary.graceRemainingMs - 1000);
      this.summary = {
        ...this.summary,
        graceRemainingMs: nextMs,
        graceActive: nextMs > 0,
      };
      if (nextMs === 0) {
        this.syncGraceTicker();
        void this.refresh();
      }
    }, 1000);
  }

  private scheduleCoalescedRefresh(): void {
    if (this.coalesceTimer !== null) return;
    this.coalesceTimer = window.setTimeout(() => {
      this.coalesceTimer = null;
      void this.refresh();
    }, COALESCE_MS);
  }

  async refresh(): Promise<void> {
    try {
      const res = await bridge.call<{ summary?: DispatchSummary }>('dispatch.status', {});
      if (res?.summary) {
        this.applySummary(res.summary);
      }
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async loadJobs(projectId?: string, status?: string, limit = 60): Promise<void> {
    try {
      const res = await bridge.call<{ jobs?: DispatchJobRecord[] }>('dispatch.jobs.list', {
        projectId: projectId || undefined,
        status: status || undefined,
        limit,
      });
      this.jobs = res?.jobs ?? [];
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async setMode(mode: SupervisorMode): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const res = await bridge.call<{ summary?: DispatchSummary }>('dispatch.mode.set', { mode });
      if (res?.summary) {
        this.applySummary(res.summary);
      }
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async cancelStartupGrace(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const res = await bridge.call<{ summary?: DispatchSummary }>('dispatch.grace.cancel', {});
      if (res?.summary) {
        this.applySummary(res.summary);
      }
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async cancelJob(jobId: string, reason = 'Annulé depuis Mission Control'): Promise<void> {
    try {
      const res = await bridge.call<{ summary?: DispatchSummary }>('dispatch.jobs.cancel', {
        jobId,
        reason,
      });
      if (res?.summary) this.applySummary(res.summary);
      await this.loadJobs();
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async retryJob(jobId: string): Promise<void> {
    try {
      const res = await bridge.call<{ summary?: DispatchSummary }>('dispatch.jobs.retry', {
        jobId,
      });
      if (res?.summary) this.applySummary(res.summary);
      await this.loadJobs();
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  activeJobForProject(projectId: string): DispatchJobRecord | null {
    if (!projectId) return null;
    return (
      this.jobs.find((job) => job.projectId === projectId && job.status === 'running') ?? null
    );
  }
}

export const factorySupervisor = new FactorySupervisorStore();
