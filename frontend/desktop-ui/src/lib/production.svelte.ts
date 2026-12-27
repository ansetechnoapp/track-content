import { bridge } from './ipc';
import { app } from './state.svelte';
import type {
  ProductionBootstrapPayload,
  ProductionRecipe,
  RunPlanDto,
  RunSummaryDto,
} from './types';

export type ProductionStage = 0 | 1 | 2 | 3;

export class ProductionStore {
  recipes = $state<ProductionRecipe[]>([]);
  selectedRecipeIndex = $state(0);
  stage = $state<ProductionStage>(0);
  brief = $state('');
  inputValues = $state<Record<string, string>>({});
  reviewNotes = $state<Record<string, string>>({});
  currentPlan = $state<RunPlanDto | null>(null);
  recentRuns = $state<RunSummaryDto[]>([]);
  projectCheckError = $state<string | null>(null);
  workerActive = $state(false);
  loading = $state(false);
  busy = $state(false);
  notice = $state<string | null>(null);
  error = $state<string | null>(null);

  private initialized = false;

  init(): void {
    if (this.initialized) return;
    this.initialized = true;

    app.onProjectChanged(() => {
      void this.bootstrap();
    });

    bridge.onEvent((event, payload) => {
      if (event === 'production.checks.updated' && payload && typeof payload === 'object') {
        const p = payload as {
          projectId?: string;
          runId?: string;
          plan?: RunPlanDto | null;
          error?: string | null;
        };
        this.workerActive = false;
        if (p.plan && (!this.currentPlan || this.currentPlan.run_id === p.plan.run_id)) {
          this.currentPlan = p.plan;
        }
        if (p.error) {
          this.error = p.error;
        } else {
          this.notice = 'Contrôles locaux terminés.';
        }
      } else if (event === 'production.plan.updated' && payload && typeof payload === 'object') {
        const p = payload as { plan?: RunPlanDto | null };
        if (p.plan && (!this.currentPlan || this.currentPlan.run_id === p.plan.run_id)) {
          this.currentPlan = p.plan;
        }
      }
    });

    void this.bootstrap();
  }

  get selectedRecipe(): ProductionRecipe | null {
    return this.recipes[this.selectedRecipeIndex] ?? this.recipes[0] ?? null;
  }

  get planMatchesActive(): boolean {
    if (!this.currentPlan) return false;
    const pid = app.activeProject.projectId;
    return Boolean(pid && this.currentPlan.project_id === pid);
  }

  get blockers(): string[] {
    const out: string[] = [];
    const pid = app.activeProject.projectId;
    if (!pid) {
      out.push('Aucun projet actif sélectionné.');
    } else if (this.projectCheckError) {
      out.push(this.projectCheckError);
    }
    if (!this.brief.trim()) {
      out.push('Le brief de production est obligatoire.');
    }
    const recipe = this.selectedRecipe;
    if (recipe) {
      for (const input of recipe.inputs) {
        if (input.required) {
          const val = (this.inputValues[input.key] ?? '').trim();
          if (!val) {
            out.push(`Source obligatoire manquante : ${input.label}`);
          }
        }
      }
    }
    return out;
  }

  get readyToBuild(): boolean {
    return this.blockers.length === 0;
  }

  async bootstrap(): Promise<void> {
    this.loading = true;
    try {
      const res = await bridge.call<ProductionBootstrapPayload>('production.bootstrap', {
        projectId: app.activeProject.projectId,
      });
      this.recipes = res.recipes ?? [];
      this.projectCheckError = res.projectCheckError ?? null;
      this.recentRuns = res.recentRuns ?? [];
      this.workerActive = Boolean(res.workerActive);
      if (res.latestPlan && !this.currentPlan) {
        this.currentPlan = res.latestPlan;
      }
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de charger Nouvelle production.';
    } finally {
      this.loading = false;
    }
  }

  selectRecipe(index: number): void {
    if (index < 0 || index >= this.recipes.length) return;
    this.selectedRecipeIndex = index;
    this.currentPlan = null;
    this.error = null;
    this.notice = null;
    this.inputValues = {};
  }

  setStage(next: ProductionStage): void {
    if ((next === 2 || next === 3) && !this.currentPlan) return;
    this.stage = next;
    this.error = null;
  }

  setInputValue(key: string, value: string): void {
    this.inputValues = { ...this.inputValues, [key]: value };
  }

  setReviewNote(taskId: string, value: string): void {
    this.reviewNotes = { ...this.reviewNotes, [taskId]: value };
  }

  async createPlan(): Promise<void> {
    const recipe = this.selectedRecipe;
    if (!recipe || !this.readyToBuild || this.busy) return;
    this.busy = true;
    this.error = null;
    this.notice = null;
    try {
      const res = await bridge.call<{ plan: RunPlanDto }>('production.create_plan', {
        projectId: app.activeProject.projectId,
        recipeId: recipe.id,
        brief: this.brief,
        inputValues: this.inputValues,
      });
      this.currentPlan = res.plan;
      this.stage = 2;
      this.notice = 'Plan construit et enregistré dans SQLite.';
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de construire le plan.';
    } finally {
      this.busy = false;
    }
  }

  async reloadRun(): Promise<void> {
    if (!this.currentPlan || this.busy) return;
    this.busy = true;
    this.error = null;
    try {
      const res = await bridge.call<{ plan: RunPlanDto }>('production.reload_run', {
        projectId: app.activeProject.projectId,
        runId: this.currentPlan.run_id,
      });
      this.currentPlan = res.plan;
      this.notice = 'Plan rechargé depuis SQLite.';
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de recharger le plan.';
    } finally {
      this.busy = false;
    }
  }

  async openRun(runId: string): Promise<void> {
    this.busy = true;
    this.error = null;
    this.notice = null;
    try {
      const res = await bridge.call<{ plan: RunPlanDto; readOnly: boolean }>('production.open_run', {
        runId,
      });
      this.currentPlan = res.plan;
      const idx = this.recipes.findIndex((r) => r.id === res.plan.recipe_id);
      if (idx >= 0) this.selectedRecipeIndex = idx;
      this.brief = res.plan.brief ?? '';
      this.stage = 2;
      app.openScreen('production');
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible d’ouvrir ce plan.';
    } finally {
      this.busy = false;
    }
  }

  async startChecks(): Promise<void> {
    if (!this.currentPlan || !this.planMatchesActive || this.workerActive) return;
    this.error = null;
    this.notice = null;
    try {
      await bridge.call('production.start_checks', {
        projectId: app.activeProject.projectId,
        runId: this.currentPlan.run_id,
      });
      this.workerActive = true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de lancer les contrôles locaux.';
    }
  }

  async decideReview(taskId: string, approved: boolean): Promise<void> {
    if (!this.currentPlan || !this.planMatchesActive || this.busy) return;
    const note = (this.reviewNotes[taskId] ?? '').trim();
    if (!approved && !note) {
      this.error = 'Une note explicative est obligatoire pour refuser cette version.';
      return;
    }
    this.busy = true;
    this.error = null;
    this.notice = null;
    try {
      const res = await bridge.call<{ plan: RunPlanDto }>('production.decide_review', {
        projectId: app.activeProject.projectId,
        runId: this.currentPlan.run_id,
        taskId,
        approved,
        note,
      });
      this.currentPlan = res.plan;
      this.notice = approved ? 'Plan approuvé.' : 'Version refusée.';
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible d’enregistrer la décision.';
    } finally {
      this.busy = false;
    }
  }
}

export const production = new ProductionStore();
