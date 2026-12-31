import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import type {
  StoryboardAnchor,
  StoryboardAnimaticPlan,
  StoryboardBoardState,
  StoryboardCommentKind,
  StoryboardDiffItem,
  StoryboardDistance,
  StoryboardDriftItem,
  StoryboardPauseMode,
  StoryboardPlanView,
  StoryboardScopeKind,
  StoryboardWordRange,
  StoryboardZipFinishedPayload,
  StoryboardZipPickOutputResult,
  StoryboardZipProgressPayload,
  StoryboardZipStartResult,
  StoryboardZipStatusSnapshot,
} from './storyboardTypes';

export class StoryboardStore {
  state = $state<StoryboardBoardState | null>(null);
  loading = $state(false);
  busy = $state(false);
  exportingZip = $state(false);
  exportZipDone = $state(0);
  exportZipTotal = $state(0);
  exportZipMessage = $state('');
  error = $state<string | null>(null);

  // Navigation 3 distances (Film -> Acte -> Plan) sur une seule page
  distance = $state<StoryboardDistance>('film');
  activeActId = $state<string | null>(null);
  activePlanId = $state<string | null>(null);
  selectedPlanIds = $state<string[]>([]);
  filterMode = $state<'all' | 'attention' | 'unapproved' | 'video' | 'motion'>('all');

  // Brouillon de remarque contextuelle (conservé tant que non envoyé)
  commentKind = $state<StoryboardCommentKind>('correct');
  commentBody = $state('');
  commentAnchor = $state<StoryboardAnchor>({ type: 'general' });
  commentWordRange = $state<StoryboardWordRange | null>(null);

  // Lot 4 / SB4 : Avant/Après, Animatique (avec timecode d'entrée) et Écarts montage
  diffMode = $state(false);
  diffItems = $state<StoryboardDiffItem[]>([]);
  driftOpen = $state(false);
  driftItems = $state<StoryboardDriftItem[]>([]);
  animaticOpen = $state(false);
  animaticInitialUs = $state(0);
  animaticPlan = $state<StoryboardAnimaticPlan | null>(null);

  private activeKey = '';
  private eventSubscribed = false;

  get pauseMode(): StoryboardPauseMode {
    if (this.state?.storyboardPauseMode) return this.state.storyboardPauseMode;
    return this.state?.pauseAfterStoryboard ? 'full_board' : 'off';
  }

  get activePlan(): StoryboardPlanView | null {
    if (!this.state || !this.activePlanId) return null;
    return this.state.plans.find((p) => p.planId === this.activePlanId) ?? null;
  }

  get inferredScope(): { kind: StoryboardScopeKind; label: string; targetIds: string[] } {
    if (this.distance === 'plan' && this.activePlan) {
      if (this.commentWordRange && this.commentWordRange.text.trim()) {
        return {
          kind: 'words',
          label: `Ces mots (« ${this.commentWordRange.text.slice(0, 24)} »)`,
          targetIds: [this.activePlan.planId],
        };
      }
      if (this.commentAnchor.type !== 'general') {
        return {
          kind: 'region',
          label: this.commentAnchor.type === 'point' ? 'Ce repère sur l’image' : 'Cette zone sur l’image',
          targetIds: [this.activePlan.planId],
        };
      }
      return {
        kind: 'plan',
        label: `Plan ${this.activePlan.sequence}`,
        targetIds: [this.activePlan.planId],
      };
    }
    if (this.selectedPlanIds.length > 1) {
      return {
        kind: 'selection',
        label: `${this.selectedPlanIds.length} plans sélectionnés`,
        targetIds: [...this.selectedPlanIds],
      };
    }
    if (this.distance === 'act' && this.activeActId) {
      const act = this.state?.acts.find((a) => a.actId === this.activeActId);
      const ids = (this.state?.plans ?? [])
        .filter((p) => this.activeActId === 'all' || p.actId === this.activeActId)
        .map((p) => p.planId);
      return {
        kind: 'act',
        label: act ? act.actLabel : 'Cet acte',
        targetIds: ids,
      };
    }
    return {
      kind: 'film',
      label: 'Toute la vidéo',
      targetIds: (this.state?.plans ?? []).map((p) => p.planId),
    };
  }

  private initRealtimeSync(): void {
    if (this.eventSubscribed) return;
    this.eventSubscribed = true;
    bridge.onEvent((event, payload) => {
      if (event === 'studio.storyboard.export_zip_progress') {
        const msg = payload as StoryboardZipProgressPayload;
        if (!msg.projectId || msg.projectId === app.activeProject.projectId) {
          this.exportingZip = true;
          this.exportZipDone = msg.donePlans ?? 0;
          this.exportZipTotal = msg.totalPlans ?? 0;
          this.exportZipMessage = msg.message || '';
        }
        return;
      }
      if (event === 'studio.storyboard.export_zip_finished') {
        const msg = payload as StoryboardZipFinishedPayload;
        if (!msg.projectId || msg.projectId === app.activeProject.projectId) {
          this.exportingZip = false;
          this.exportZipDone = 0;
          this.exportZipTotal = 0;
          this.exportZipMessage = '';
          if (msg.ok && msg.outputPath) {
            const fileName = msg.outputPath.split(/[\\/]/).pop() || 'storyboard.zip';
            app.notify(
              'success',
              `${msg.imageCount ?? 0} image(s) du storyboard exportée(s) dans ${fileName}.`,
            );
          } else if (msg.cancelled) {
            app.notify('info', 'Export ZIP du storyboard annulé.');
          } else {
            const err = msg.error || 'L’export ZIP du storyboard a échoué.';
            this.error = err;
            app.notify('error', err);
          }
        }
        return;
      }
      if (
        event !== 'studio.storyboard.updated' &&
        event !== 'studio.composition.updated' &&
        event !== 'active_planner.updated'
      ) {
        return;
      }
      const msg = (payload && typeof payload === 'object' ? payload : {}) as { projectId?: string };
      if (!msg.projectId || msg.projectId === app.activeProject.projectId) {
        if (app.isStudio && app.studioView === 'script_visuals') {
          void this.refresh();
        } else {
          // Invalide le cache hors-vue pour garantir des données fraîches au retour dans Storyboard.
          this.activeKey = '';
        }
      }
    });
  }

  /** Aligne la sélection sur le plan couvrant la tête de lecture courante (SSOT temporel). */
  syncSelectionToPlayhead(playheadUs = studio.playheadUs): void {
    const plans = this.state?.plans ?? [];
    if (plans.length === 0 || this.selectedPlanIds.length > 0) return;
    const match = plans.find((p) => playheadUs >= p.startUs && playheadUs < p.endUs);
    if (match) {
      this.selectedPlanIds = [match.planId];
    }
  }

  async ensureLoaded(
    projectId = app.activeProject.projectId,
    compositionId = studio.activeCompId,
    force = false,
  ): Promise<void> {
    this.initRealtimeSync();
    const pid = projectId.trim();
    if (!pid) {
      this.state = null;
      this.activeKey = '';
      return;
    }
    const key = `${pid}::${compositionId || ''}`;
    if (!force && this.state && this.activeKey === key) return;
    this.activeKey = key;
    this.loading = true;
    this.error = null;
    try {
      const result = await bridge.call<StoryboardBoardState>('studio.storyboard.state', {
        projectId: pid,
        compositionId: compositionId || undefined,
      });
      if (this.activeKey === key) {
        this.state = result;
        this.syncSelectionToPlayhead(studio.playheadUs);
        void this.syncExportZipStatus(pid);
      }
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.loading = false;
    }
  }

  async refresh(): Promise<void> {
    await this.ensureLoaded(app.activeProject.projectId, studio.activeCompId, true);
  }

  openFilm(): void {
    this.distance = 'film';
    this.activeActId = null;
    this.activePlanId = null;
    this.commentAnchor = { type: 'general' };
    this.commentWordRange = null;
  }

  openAct(actId: string): void {
    this.distance = 'act';
    this.activeActId = actId;
    this.activePlanId = null;
    this.commentAnchor = { type: 'general' };
    this.commentWordRange = null;
  }

  openPlan(planId: string): void {
    const plan = this.state?.plans.find((p) => p.planId === planId);
    if (!plan) return;
    this.distance = 'plan';
    this.activeActId = plan.actId;
    this.activePlanId = plan.planId;
    this.commentAnchor = { type: 'general' };
    this.commentWordRange = null;
    if (!plan.humanOpened && this.state) {
      plan.humanOpened = true;
      void bridge
        .call('studio.storyboard.mark_opened', {
          projectId: this.state.projectId,
          compositionId: this.state.compositionId,
          planId: plan.planId,
        })
        .catch(() => {});
    }
  }

  stepPlan(delta: -1 | 1): void {
    const plans = this.state?.plans ?? [];
    if (plans.length === 0) return;
    const idx = plans.findIndex((p) => p.planId === this.activePlanId);
    const next = idx < 0 ? 0 : Math.max(0, Math.min(plans.length - 1, idx + delta));
    this.openPlan(plans[next].planId);
  }

  toggleSelectPlan(planId: string, multi: boolean): void {
    if (!multi) {
      this.selectedPlanIds = [planId];
      return;
    }
    if (this.selectedPlanIds.includes(planId)) {
      this.selectedPlanIds = this.selectedPlanIds.filter((id) => id !== planId);
    } else {
      this.selectedPlanIds = [...this.selectedPlanIds, planId];
    }
  }

  async setStoryboardPauseMode(mode: StoryboardPauseMode): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call('studio.storyboard.set_pause_policy', {
        projectId,
        storyboardPauseMode: mode,
        pauseAfterStoryboard: mode !== 'off',
      });
      if (this.state) {
        this.state.storyboardPauseMode = mode;
        this.state.pauseAfterStoryboard = mode !== 'off';
      }
      const notice =
        mode === 'hook_only'
          ? 'Pause Hook 0–30 s activée : l’agent s’arrêtera pour ta relecture du Hook.'
          : mode === 'full_board'
            ? 'Pause après storyboard complet activée : l’agent attendra ta validation avant le montage.'
            : 'Mode Auto continu actif : l’agent poursuit après son Triple Auto-Audit sans pause.';
      app.notify('info', notice);
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async setPauseAfterStoryboard(enabled: boolean): Promise<void> {
    await this.setStoryboardPauseMode(enabled ? 'full_board' : 'off');
  }

  async sendComment(): Promise<void> {
    if (!this.state || !this.commentBody.trim()) return;
    const scope = this.inferredScope;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call('studio.storyboard.add_comment', {
        projectId: this.state.projectId,
        compositionId: this.state.compositionId,
        scopeKind: scope.kind,
        targetIds: scope.targetIds,
        actId: this.activeActId || undefined,
        planId: this.activePlanId || undefined,
        kind: this.commentKind,
        body: this.commentBody.trim(),
        anchor: this.commentAnchor.type !== 'general' ? this.commentAnchor : undefined,
        wordRange: this.commentWordRange ?? undefined,
      });
      this.commentBody = '';
      this.commentAnchor = { type: 'general' };
      this.commentWordRange = null;
      app.notify('success', `Remarque envoyée (${scope.label}).`);
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async approvePlan(planId: string): Promise<void> {
    if (!this.state) return;
    await this.recordHumanVerdict({ planIds: [planId], verdict: 'approved' }, 'Plan validé.');
  }

  async approveAct(actId: string, label: string): Promise<void> {
    if (!this.state) return;
    await this.recordHumanVerdict({ actId, verdict: 'approved' }, `${label} validé.`);
  }

  async approveAll(): Promise<void> {
    if (!this.state) return;
    await this.recordHumanVerdict({ actId: 'all', verdict: 'approved' }, 'Tout le storyboard est validé.');
  }

  private async recordHumanVerdict(
    payload: { planIds?: string[]; actId?: string; verdict: string },
    successMessage: string,
  ): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call('studio.storyboard.set_verdict', {
        projectId: this.state.projectId,
        compositionId: this.state.compositionId,
        ...payload,
      });
      app.notify('success', successMessage);
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async acceptCorrection(commentId: string): Promise<void> {
    if (!this.state) return;
    await this.callCommentAction('studio.storyboard.accept_correction', { commentId }, 'Correction acceptée.');
  }

  async requestRework(commentId: string, body: string): Promise<void> {
    if (!this.state || !body.trim()) return;
    await this.callCommentAction(
      'studio.storyboard.request_rework',
      { commentId, body: body.trim() },
      'Reprise demandée à l’agent.',
    );
  }

  async reopenComment(commentId: string): Promise<void> {
    if (!this.state) return;
    await this.callCommentAction('studio.storyboard.reopen_comment', { commentId }, 'Remarque rouverte.');
  }

  async dismissComment(commentId: string): Promise<void> {
    if (!this.state) return;
    await this.callCommentAction('studio.storyboard.dismiss_comment', { commentId }, 'Remarque retirée.');
  }

  private async callCommentAction(
    method: string,
    extra: Record<string, unknown>,
    successMsg: string,
  ): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call(method, { projectId: this.state.projectId, ...extra });
      app.notify('success', successMsg);
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async exportContactSheets(): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    this.error = null;
    try {
      const report = await bridge.call<{ pages: Array<{ outputPath: string }> }>(
        'studio.storyboard.render_sheet',
        {
          projectId: this.state.projectId,
          compositionId: this.state.compositionId,
          actId: this.activeActId || undefined,
          perPage: 12,
          width: 1920,
        },
      );
      app.notify('success', `${report.pages.length} planche(s) PNG générée(s) pour audit visuel.`);
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async syncExportZipStatus(projectId = app.activeProject.projectId): Promise<void> {
    if (!projectId) return;
    try {
      const snap = await bridge.call<StoryboardZipStatusSnapshot>(
        'studio.storyboard.export_zip.status',
        { projectId },
      );
      this.exportingZip = Boolean(snap.running);
      this.exportZipDone = snap.running ? (snap.donePlans ?? 0) : 0;
      this.exportZipTotal = snap.running ? (snap.totalPlans ?? 0) : 0;
      this.exportZipMessage = snap.running ? (snap.message ?? '') : '';
    } catch {
      // Statut facultatif au chargement de la vue.
    }
  }

  async exportImagesZip(): Promise<void> {
    if (!this.state || this.exportingZip) return;
    const actId = this.distance === 'act' ? (this.activeActId || undefined) : undefined;
    this.error = null;
    try {
      const picked = await bridge.call<StoryboardZipPickOutputResult>(
        'studio.storyboard.export_zip.pick_output',
        {
          projectId: this.state.projectId,
          compositionId: this.state.compositionId,
          actId,
        },
      );
      if (picked.cancelled || !picked.outputPath) return;

      const started = await bridge.call<StoryboardZipStartResult>(
        'studio.storyboard.export_zip.start',
        {
          projectId: this.state.projectId,
          compositionId: this.state.compositionId,
          actId,
          outputPath: picked.outputPath,
          width: 960,
        },
      );
      if (started.cancelled) return;
      this.exportingZip = true;
      this.exportZipDone = 0;
      this.exportZipTotal = started.totalPlans ?? this.state.plans.length;
      this.exportZipMessage = `Export ZIP (0/${this.exportZipTotal})…`;
      app.notify('info', `Export ZIP de ${this.exportZipTotal} plan(s) démarré…`);
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.exportingZip = false;
      this.error = msg;
      app.notify('error', msg);
    }
  }

  async cancelExportImagesZip(): Promise<void> {
    if (!this.state || !this.exportingZip) return;
    try {
      const res = await bridge.call<{ cancelled?: boolean; message?: string }>(
        'studio.storyboard.export_zip.cancel',
        { projectId: this.state.projectId },
      );
      if (res.message) this.exportZipMessage = res.message;
      if (!res.cancelled) this.exportingZip = false;
    } catch (error) {
      this.exportingZip = false;
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
    }
  }

  async openDiffSinceVisit(): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    try {
      const res = await bridge.call<{ items: StoryboardDiffItem[] }>('studio.storyboard.diff_since_visit', {
        projectId: this.state.projectId,
        compositionId: this.state.compositionId,
      });
      this.diffItems = res.items;
      this.diffMode = true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async markVisited(): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call('studio.storyboard.mark_visit', {
        projectId: this.state.projectId,
        compositionId: this.state.compositionId,
      });
      this.diffItems = [];
      this.diffMode = false;
      app.notify('success', 'État courant marqué comme vu.');
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async openAnimatic(initialUs = 0): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    try {
      this.animaticPlan = await bridge.call<StoryboardAnimaticPlan>('studio.storyboard.animatic_plan', {
        projectId: this.state.projectId,
        compositionId: this.state.compositionId,
      });
      this.animaticInitialUs = Math.max(0, Math.round(initialUs));
      this.animaticOpen = true;
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.busy = false;
    }
  }

  async loadDrift(): Promise<void> {
    if (!this.state) return;
    this.busy = true;
    try {
      const res = await bridge.call<{ items: StoryboardDriftItem[] }>('studio.storyboard.drift', {
        projectId: this.state.projectId,
        compositionId: this.state.compositionId,
      });
      this.driftItems = res.items;
      this.driftOpen = true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }
}

export const storyboard = new StoryboardStore();
