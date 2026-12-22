import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';

export interface StudioAgentActivity {
  projectId: string;
  compositionId: string;
  revision: number;
  agentLabel: string;
  summary: string;
  focusTimecodeUs: number | null;
  atMs: number;
}

const RESYNC_THROTTLE_MS = 2000;

class StudioLiveSyncStore {
  followAgent = $state(true);
  pausedByUser = $state(false);
  lastActivity = $state<StudioAgentActivity | null>(null);

  #hideTimer: ReturnType<typeof setTimeout> | null = null;
  #seekTimer: ReturnType<typeof setTimeout> | null = null;
  #initialized = false;
  #lastResyncMs = 0;

  constructor() {
    this.#init();
  }

  get isActivelyFollowing(): boolean {
    return this.followAgent && !this.pausedByUser;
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
      if (event !== 'studio.composition.updated') return;
      const data = payload as Record<string, unknown> | null | undefined;
      if (!data || data.source !== 'cli') return;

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

      this.lastActivity = {
        projectId,
        compositionId: compositionId || activeCompId,
        revision,
        agentLabel,
        summary,
        focusTimecodeUs,
        atMs: Date.now(),
      };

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
