import { bridge } from './ipc';

export type LeaseScopeKind =
  | 'timeline_all'
  | 'timeline_track'
  | 'script'
  | 'audio_voice_queue'
  | 'visuals'
  | 'render'
  | 'cleanup';

export type LeaseOwnerKind = 'agent' | 'background_job' | 'human_ui';

export interface ResourceLease {
  leaseId: string;
  accountId: string;
  projectId: string;
  scopeKind: LeaseScopeKind;
  resourceId: string;
  ownerKind: LeaseOwnerKind;
  ownerId: string;
  ownerLabel: string;
  ownerPid: number | null;
  mode: 'exclusive' | 'shared_read';
  taskSummary: string;
  progressCurrent: number | null;
  progressTotal: number | null;
  cancelRequested: boolean;
  cancelRequestedAtMs: number | null;
  acquiredAtMs: number;
  heartbeatAtMs: number;
  expiresAtMs: number;
}

export interface LeaseRollbackCheckpointSummary {
  checkpointId: string;
  leaseId: string;
  projectId: string;
  compositionId: string;
  ownerId: string;
  ownerLabel: string;
  taskSummary: string;
  beforeRevision: number;
  afterRevision: number;
  rolledBack: boolean;
  createdAtMs: number;
}

const ACTIVE_POLL_MS = 2_000;
const OFFLINE_FALLBACK_POLL_MS = 10_000;
const HUMAN_TOUCH_THROTTLE_MS = 2_000;
const HUMAN_UI_TTL_MS = 5_000;

function compositionOf(resourceId: string): string {
  return resourceId.split(':')[0] ?? resourceId;
}

function sameOrWildcard(left: string, right: string): boolean {
  return left === right || left === '*' || right === '*';
}

/** Même règle de recouvrement que la matrice Rust `scopes_overlap`. */
function scopeOverlaps(
  leaseScope: LeaseScopeKind,
  leaseResource: string,
  scope: LeaseScopeKind,
  resourceId: string,
): boolean {
  const leaseResourceId = leaseResource || '*';
  const requested = resourceId || '*';
  if (leaseScope === scope) {
    if (leaseScope === 'timeline_track') {
      return (
        leaseResourceId === requested || leaseResourceId === '*' || requested === '*'
      );
    }
    return sameOrWildcard(leaseResourceId, requested);
  }
  if (
    (leaseScope === 'timeline_all' && scope === 'timeline_track') ||
    (leaseScope === 'timeline_track' && scope === 'timeline_all')
  ) {
    return sameOrWildcard(compositionOf(leaseResourceId), compositionOf(requested));
  }
  if (
    (leaseScope === 'render' && (scope === 'timeline_all' || scope === 'timeline_track')) ||
    ((leaseScope === 'timeline_all' || leaseScope === 'timeline_track') && scope === 'render')
  ) {
    return sameOrWildcard(compositionOf(leaseResourceId), compositionOf(requested));
  }
  if (
    (leaseScope === 'cleanup' && (scope === 'cleanup' || scope === 'render')) ||
    (leaseScope === 'render' && scope === 'cleanup')
  ) {
    return true;
  }
  return false;
}

class WorkspaceLeasesStore {
  leases = $state<ResourceLease[]>([]);
  loading = $state(false);
  lastError = $state<string | null>(null);
  jobsTrayOpen = $state(false);
  checkpoints = $state<LeaseRollbackCheckpointSummary[]>([]);
  hasActiveAgentLeases = $derived(this.leases.some((lease) => lease.ownerKind !== 'human_ui'));
  totalActiveAgentLeases = $derived(
    this.leases.filter((lease) => lease.ownerKind !== 'human_ui').length,
  );

  private initialized = false;
  private activeTimer: number | null = null;
  private offlineFallbackTimer: number | null = null;
  private lastHumanTouch = new Map<string, number>();

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    bridge.onEvent((event) => {
      if (event === 'workspace.leases.changed') void this.refresh();
    });
    void this.refresh();
    // Zéro polling au repos quand le WebSocket est connecté : seul le rafraîchissement
    // des baux actifs (progress bar) ou un repli hors-WS tourne.
    this.activeTimer = window.setInterval(() => {
      if (this.leases.length > 0) void this.refresh();
    }, ACTIVE_POLL_MS);
    this.offlineFallbackTimer = window.setInterval(() => {
      if (bridge.connection !== 'online') void this.refresh();
    }, OFFLINE_FALLBACK_POLL_MS);
  }

  async refresh(): Promise<void> {
    this.loading = true;
    try {
      const response = await bridge.call<{ leases: ResourceLease[] }>('workspace.lease.list', {});
      this.leases = response?.leases ?? [];
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.loading = false;
    }
  }

  agentLeasesForProject(projectId: string): ResourceLease[] {
    if (!projectId) return [];
    return this.leases.filter(
      (lease) => lease.projectId === projectId && lease.ownerKind !== 'human_ui',
    );
  }

  blockingLeaseForZone(
    projectId: string,
    scope: LeaseScopeKind,
    resourceId = '*',
  ): ResourceLease | null {
    if (!projectId) return null;
    for (const lease of this.leases) {
      if (lease.projectId !== projectId) continue;
      if (lease.ownerKind === 'human_ui') continue;
      if (scopeOverlaps(lease.scopeKind, lease.resourceId, scope, resourceId)) return lease;
    }
    return null;
  }

  async requestCancel(leaseId: string): Promise<void> {
    try {
      await bridge.call('workspace.lease.request_cancel', { leaseId });
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
    await this.refresh();
  }

  async forceUnlock(leaseId: string): Promise<void> {
    try {
      await bridge.call('workspace.lease.force_unlock', { leaseId, confirm: true });
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
    await this.refresh();
  }

  /** Micro-bail humain throttlé : ne bloque jamais une action de l'utilisateur. */
  touchHumanActivity(projectId: string, scope: LeaseScopeKind, resourceId = '*'): void {
    if (!projectId) return;
    const key = `${projectId}:${scope}:${resourceId}`;
    const now = Date.now();
    if (now - (this.lastHumanTouch.get(key) ?? 0) < HUMAN_TOUCH_THROTTLE_MS) return;
    this.lastHumanTouch.set(key, now);
    void bridge
      .call('workspace.lease.acquire', {
        request: {
          projectId,
          scopeKind: scope,
          resourceId,
          ownerKind: 'human_ui',
          ownerId: 'human_ui',
          ownerLabel: 'Utilisateur',
          mode: 'exclusive',
          ttlMs: HUMAN_UI_TTL_MS,
          taskSummary: 'Édition en cours',
        },
      })
      .catch(() => undefined);
  }

  toggleJobsTray(): void {
    this.jobsTrayOpen = !this.jobsTrayOpen;
  }

  closeJobsTray(): void {
    this.jobsTrayOpen = false;
  }

  /** Lots agent annulables du projet : rechargés à l'ouverture du centre de tâches. */
  async loadCheckpoints(projectId?: string): Promise<void> {
    try {
      const response = await bridge.call<{ checkpoints: LeaseRollbackCheckpointSummary[] }>(
        'workspace.lease.checkpoints',
        { projectId, limit: 15 },
      );
      this.checkpoints = response?.checkpoints ?? [];
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  /** Annule tout un lot agent : restaure son checkpoint avant mutation. */
  async rollbackCheckpoint(checkpointId: string, projectId?: string): Promise<unknown> {
    const result = await bridge.call('workspace.lease.rollback', {
      checkpointId,
      confirm: true,
    });
    await Promise.all([this.loadCheckpoints(projectId), this.refresh()]);
    return result;
  }

  /** Coupe le polling (démontage de la fenêtre). */
  stop(): void {
    if (this.activeTimer !== null) window.clearInterval(this.activeTimer);
    if (this.offlineFallbackTimer !== null) window.clearInterval(this.offlineFallbackTimer);
    this.activeTimer = null;
    this.offlineFallbackTimer = null;
  }
}

export const workspaceLeases = new WorkspaceLeasesStore();
