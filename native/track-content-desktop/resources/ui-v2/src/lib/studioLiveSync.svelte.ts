import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { revealClipInTimeline } from './studio/studioSelectionSync.svelte';

export interface StudioAgentActivity {
  id: string;
  projectId: string;
  compositionId: string;
  revision: number;
  agentLabel: string;
  summary: string;
  focusTimecodeUs: number | null;
  affectedClipIds: string[];
  atMs: number;
}

const RESYNC_THROTTLE_MS = 2000;
const ACTIVITY_HISTORY_MAX = 20;

class StudioLiveSyncStore {
  followAgent = $state(true);
  pausedByUser = $state(false);
  lastActivity = $state<StudioAgentActivity | null>(null);
  /** 20 dernières actions par projet, les plus récentes d'abord. */
  activityHistory = $state.raw<StudioAgentActivity[]>([]);

  #hideTimer: ReturnType<typeof setTimeout> | null = null;
  #seekTimer: ReturnType<typeof setTimeout> | null = null;
  #hubRefreshTimer: ReturnType<typeof setTimeout> | null = null;
  #initialized = false;
  #lastResyncMs = 0;
  #activitySeq = 0;

  constructor() {
    this.#init();
  }

  get isActivelyFollowing(): boolean {
    return this.followAgent && !this.pausedByUser;
  }

  get projectActivity(): StudioAgentActivity[] {
    const projectId = app.activeProject?.projectId ?? '';
    return this.activityHistory.filter((item) => item.projectId === projectId);
  }

  get recentActivityForActiveComp(): StudioAgentActivity | null {
    const act = this.lastActivity;
    if (!act) return null;
    if (studio.activeComp?.composition_id !== act.compositionId) return null;
    return act;
  }

  #init(): void {
    if (this.#initialized) return;
    this.#initialized = true;
    bridge.onReconnect(() => this.#resync());
    const onReturn = () => {
      if (document.visibilityState === 'visible') this.#resync();
    };
    window.addEventListener('focus', onReturn);
    document.addEventListener('visibilitychange', onReturn);
    bridge.onEvent((event, payload) => {
      if (event === 'studio.code_artefacts.purged') {
        this.#scheduleHubRefresh();
        return;
      }
      if (event !== 'studio.composition.updated') return;
      const data = payload as Record<string, unknown> | null | undefined;
      if (!data || data.source !== 'cli') return;
      this.#scheduleHubRefresh();

      const projectId = typeof data.projectId === 'string' ? data.projectId : '';
      const comp = data.composition as Record<string, unknown> | undefined;
      const compositionId =
        typeof comp?.composition_id === 'string'
          ? comp.composition_id
          : typeof data.compositionId === 'string'
            ? data.compositionId
            : '';
      const revision =
        typeof comp?.revision === 'number'
          ? comp.revision
          : typeof data.revision === 'number'
            ? data.revision
            : 0;

      const activeCompId = studio.activeComp?.composition_id ?? '';
      const activeProjectId = app.activeProject?.projectId ?? '';
      const matches =
        (compositionId && activeCompId === compositionId) ||
        (projectId && activeProjectId === projectId);
      if (!matches) return;
      // Première composition créée par la CLI : rien n'est encore chargé à remplacer.
      if (!studio.activeComp) void studio.bootstrap();

      const rawFocus = data.focusTimecodeUs;
      const focusTimecodeUs =
        typeof rawFocus === 'number' && Number.isFinite(rawFocus) && rawFocus >= 0
          ? Math.round(rawFocus)
          : null;
      const agentLabel =
        typeof data.agentLabel === 'string' && data.agentLabel.trim().length > 0
          ? data.agentLabel.trim()
          : 'Agent Studio';
      const summary =
        typeof data.summary === 'string' && data.summary.trim().length > 0
          ? data.summary.trim()
          : 'Timeline mise à jour';

      const affectedClipIds = Array.isArray(data.affectedClipIds)
        ? data.affectedClipIds.filter((id): id is string => typeof id === 'string')
        : [];
      const activity: StudioAgentActivity = {
        id: `${Date.now()}-${++this.#activitySeq}`,
        projectId: projectId || activeProjectId,
        compositionId: compositionId || activeCompId,
        revision,
        agentLabel,
        summary,
        focusTimecodeUs,
        affectedClipIds,
        atMs: Date.now(),
      };
      this.lastActivity = activity;
      this.#remember(activity);

      if (this.#hideTimer) clearTimeout(this.#hideTimer);
      this.#hideTimer = setTimeout(() => {
        this.lastActivity = null;
      }, 8000);

      if (
        this.followAgent &&
        !this.pausedByUser &&
        !studio.playing &&
        focusTimecodeUs !== null
      ) {
        if (this.#seekTimer) clearTimeout(this.#seekTimer);
        this.#seekTimer = setTimeout(() => {
          studio.seek(focusTimecodeUs);
        }, 80);
      }
    });
  }

  #scheduleHubRefresh(): void {
    if (this.#hubRefreshTimer) clearTimeout(this.#hubRefreshTimer);
    this.#hubRefreshTimer = setTimeout(() => {
      this.#hubRefreshTimer = null;
      void studio.refreshHubMedia();
    }, 300);
  }

  /** Relit l'état après une coupure ou un retour sur la fenêtre, sans écraser un geste en cours. */
  #resync(): void {
    const projectId = app.activeProject?.projectId ?? '';
    const now = Date.now();
    if (!projectId || now - this.#lastResyncMs < RESYNC_THROTTLE_MS) return;
    if (studio.loading || studio.saving || studio.dirty || studio.timelineDragActive) return;
    this.#lastResyncMs = now;
    void studio.bootstrap();
    void import('./activePlanner.svelte')
      .then(({ activePlanner }) => activePlanner.loadForContext(projectId, { quiet: true }))
      .catch((error: unknown) => console.error('Resynchronisation du planner impossible.', error));
  }

  toggleFollow(): void {
    if (this.followAgent && this.pausedByUser) {
      this.pausedByUser = false;
      return;
    }
    this.followAgent = !this.followAgent;
    if (this.followAgent) {
      this.pausedByUser = false;
    }
  }

  pauseByUser(): void {
    if (this.followAgent) {
      this.pausedByUser = true;
    }
  }

  resumeFollow(): void {
    this.followAgent = true;
    this.pausedByUser = false;
  }

  #remember(activity: StudioAgentActivity): void {
    let kept = 0;
    this.activityHistory = [activity, ...this.activityHistory].filter(
      (item) => item.projectId !== activity.projectId || ++kept <= ACTIVITY_HISTORY_MAX,
    );
  }

  /** Ouvre l'endroit exact d'une modification : chronologie, instant, clip. */
  async openActivity(item: StudioAgentActivity): Promise<void> {
    if (!app.isStudio) app.openScreen('editing_studio');
    if (item.compositionId && item.compositionId !== studio.activeComp?.composition_id) {
      if (!studio.compositions.some((c) => c.composition_id === item.compositionId)) {
        app.notify('error', 'Cette chronologie n’existe plus.');
        return;
      }
      await studio.selectComposition(item.compositionId);
    }
    this.pauseByUser();
    if (item.focusTimecodeUs !== null) studio.seek(item.focusTimecodeUs);
    const clipId = item.affectedClipIds.find((id) => studio.allClips.some((c) => c.clipId === id));
    if (clipId) {
      studio.selectClip(clipId);
      revealClipInTimeline(clipId);
    }
  }

  jumpToLastActivity(): void {
    const tc = this.lastActivity?.focusTimecodeUs;
    if (typeof tc === 'number' && Number.isFinite(tc) && tc >= 0) {
      studio.seek(Math.round(tc));
    }
  }

  dismissActivity(): void {
    if (this.#hideTimer) {
      clearTimeout(this.#hideTimer);
      this.#hideTimer = null;
    }
    this.lastActivity = null;
  }
}

export const studioLiveSync = new StudioLiveSyncStore();
