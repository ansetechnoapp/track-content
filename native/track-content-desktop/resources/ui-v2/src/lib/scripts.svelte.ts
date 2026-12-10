import { rpc } from './ipc';
import { app } from './state.svelte';
import type {
  AgentScriptDefinition,
  AgentScriptPlan,
  AgentScriptRun,
  AgentScriptsOrigin,
  AgentScriptsScope,
  AgentScriptsTab,
  RuntimeDiagnostics,
  SchedulerStatus,
} from './types';

export const DEFAULT_FAVORITES: string[] = [
  'video.preflight',
  'project.full-preflight',
  'video.tools-check',
  'scripts.resource-status',
  'project.registry-audit',
];

export const ACTIVE_RUN_STATUSES = new Set(['queued', 'running']);

class AgentScriptsStore {
  scope = $state<AgentScriptsScope>('all_projects');
  tab = $state<AgentScriptsTab>('inspector');
  origin = $state<AgentScriptsOrigin>('general');

  catalog = $state<AgentScriptDefinition[]>([]);
  history = $state<AgentScriptRun[]>([]);
  scheduler = $state<SchedulerStatus | null>(null);
  diagnostics = $state<RuntimeDiagnostics | null>(null);

  selectedScriptId = $state<string>('');
  selectedRunId = $state<string>('');
  run = $state<AgentScriptRun | null>(null);

  inputs = $state<Record<string, string>>({});
  inputsByScript = $state<Record<string, Record<string, string>>>({});

  // Filtres catalogue
  search = $state<string>('');
  typeFilter = $state<string>('all');
  riskFilter = $state<string>('all');
  familyFilter = $state<string>('all');

  // Filtres historique
  historySearch = $state<string>('');
  historyStatusFilter = $state<string>('all');

  // Filtres console
  logSearch = $state<string>('');
  logStreamFilter = $state<string>('all');
  autoScroll = $state<boolean>(true);

  favorites = $state<string[]>([...DEFAULT_FAVORITES]);

  // Précontrôle & approbation
  plan = $state<AgentScriptPlan | null>(null);
  planProjectId = $state<string>('');
  planGeneration = $state<number>(0);
  writeConfirmed = $state<boolean>(false);

  // États de chargement
  catalogLoading = $state<boolean>(false);
  historyLoading = $state<boolean>(false);
  schedulerLoading = $state<boolean>(false);
  diagnosticsLoading = $state<boolean>(false);
  planPending = $state<boolean>(false);
  runPending = $state<boolean>(false);
  cancelPending = $state<boolean>(false);

  requestError = $state<string | null>(null);
  notice = $state<string | null>(null);
  artifactOpenStatus = $state<string | null>(null);

  #initialized = false;
  #loadInFlight: Promise<void> | null = null;
  #schedulerTimer: ReturnType<typeof setTimeout> | null = null;
  #runsTimer: ReturnType<typeof setTimeout> | null = null;
  #schedulerError = false;
  #lastObservedProjectId = '';

  get activeProjectId(): string {
    return app.activeProject?.projectId?.trim() || 'desktop-global';
  }

  get activeDraftId(): string {
    return app.activeProject?.draftId?.trim() || '';
  }

  get activeRuns(): AgentScriptRun[] {
    return this.history.filter((r) => ACTIVE_RUN_STATUSES.has(r.status));
  }

  get selectedScript(): AgentScriptDefinition | null {
    return this.catalog.find((s) => s.id === this.selectedScriptId) ?? null;
  }

  get families(): string[] {
    const set = new Set<string>();
    for (const item of this.catalog) {
      if (item.family) set.add(item.family);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }

  get filteredCatalog(): AgentScriptDefinition[] {
    const q = this.search.trim().toLowerCase();
    const favSet = new Set(this.favorites);
    const list = this.catalog.filter((item) => {
      if (this.typeFilter !== 'all' && item.type !== this.typeFilter) return false;
      if (this.riskFilter === 'favorites') {
        if (!favSet.has(item.id)) return false;
      } else if (this.riskFilter !== 'all' && item.risk !== this.riskFilter) {
        return false;
      }
      if (this.familyFilter !== 'all' && item.family !== this.familyFilter) return false;
      if (q) {
        const hay = `${item.name ?? ''} ${item.id} ${item.description ?? ''} ${item.family ?? ''}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    return list.sort((a, b) => {
      const aFav = favSet.has(a.id) ? 0 : 1;
      const bFav = favSet.has(b.id) ? 0 : 1;
      if (aFav !== bFav) return aFav - bFav;
      const aName = (a.name || a.id).toLowerCase();
      const bName = (b.name || b.id).toLowerCase();
      return aName.localeCompare(bName);
    });
  }

  isFavorite(id: string): boolean {
    return this.favorites.includes(id);
  }

  toggleFavorite(id: string): void {
    if (this.favorites.includes(id)) {
      this.favorites = this.favorites.filter((f) => f !== id);
    } else {
      this.favorites = [...this.favorites, id];
    }
  }

  clearPlan(): void {
    this.plan = null;
    this.planProjectId = '';
    this.writeConfirmed = false;
    this.planGeneration += 1;
  }

  onProjectChanged(nextProjectId: string): void {
    const normalized = nextProjectId.trim() || 'desktop-global';
    if (!this.#lastObservedProjectId) {
      this.#lastObservedProjectId = normalized;
      return;
    }
    if (this.#lastObservedProjectId === normalized) return;
    this.#lastObservedProjectId = normalized;

    if (this.plan || this.planPending || this.runPending) {
      this.clearPlan();
      this.notice =
        'Le projet actif a changé; le précontrôle et toute approbation précédente ont été invalidés.';
    }
    if (this.scope === 'active_project') {
      void this.refreshRuns();
    }
  }

  async ensureLoaded(): Promise<void> {
    this.#lastObservedProjectId = this.activeProjectId;
    if (this.#initialized && this.catalog.length > 0) {
      return;
    }
    if (this.#loadInFlight) {
      return await this.#loadInFlight;
    }
    const run = (async () => {
      await this.refreshAll();
      if (this.catalog.length === 0 && this.requestError) {
        // Cold start of the local Node script-bridge can briefly timeout on first visit;
        // perform one quiet retry before surfacing a persistent error banner.
        await new Promise((resolve) => setTimeout(resolve, 1_200));
        await this.refreshAll();
      }
      if (this.catalog.length > 0) {
        this.#initialized = true;
      }
    })();
    this.#loadInFlight = run;
    try {
      await run;
    } finally {
      if (this.#loadInFlight === run) {
        this.#loadInFlight = null;
      }
    }
  }

  async refreshAll(): Promise<void> {
    this.requestError = null;
    await Promise.all([this.refreshCatalog(), this.refreshRuns(), this.refreshScheduler()]);
  }

  async refreshCatalog(): Promise<void> {
    this.catalogLoading = true;
    try {
      const res = await rpc<{ scripts?: AgentScriptDefinition[] }>('scripts.catalog', {});
      const list = Array.isArray(res?.scripts) ? res.scripts : Array.isArray(res) ? (res as AgentScriptDefinition[]) : [];
      this.catalog = list;
      if (list.length > 0) {
        this.#initialized = true;
        this.requestError = null;
      }
      if (!this.selectedScriptId && list.length > 0) {
        this.selectScript(list[0].id, false);
      }
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    } finally {
      this.catalogLoading = false;
    }
  }

  async refreshRuns(): Promise<void> {
    this.historyLoading = true;
    try {
      const res = await rpc<{ runs?: AgentScriptRun[] }>('scripts.runs', {
        scope: this.scope,
        limit: 500,
      });
      const list = Array.isArray(res?.runs) ? res.runs : Array.isArray(res) ? (res as AgentScriptRun[]) : [];
      this.history = list;
      if (this.catalog.length > 0) {
        this.requestError = null;
      }
      if (this.run) {
        const updated = list.find((r: AgentScriptRun) => r.runId === this.run?.runId);
        if (updated) {
          this.run = { ...this.run, ...updated };
        }
      }
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    } finally {
      this.historyLoading = false;
    }
  }

  async refreshScheduler(): Promise<void> {
    this.schedulerLoading = true;
    try {
      const res = await rpc<SchedulerStatus>('scripts.scheduler', {});
      this.scheduler = res;
      this.#schedulerError = false;
    } catch {
      this.#schedulerError = true;
    } finally {
      this.schedulerLoading = false;
    }
  }

  async runDiagnostics(): Promise<void> {
    this.diagnosticsLoading = true;
    this.requestError = null;
    try {
      const res = await rpc<RuntimeDiagnostics>('scripts.diagnostics', {});
      this.diagnostics = res;
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    } finally {
      this.diagnosticsLoading = false;
    }
  }

  setScope(nextScope: AgentScriptsScope): void {
    if (this.scope === nextScope) return;
    this.scope = nextScope;
    void this.refreshRuns();
  }

  selectScript(id: string, switchTab = true): void {
    if (this.selectedScriptId) {
      this.inputsByScript = {
        ...this.inputsByScript,
        [this.selectedScriptId]: { ...this.inputs },
      };
    }
    this.selectedScriptId = id;
    const saved = this.inputsByScript[id] ? { ...this.inputsByScript[id] } : {};
    const def = this.catalog.find((s) => s.id === id);
    if (def?.inputs) {
      for (const inp of def.inputs) {
        if (saved[inp.id] === undefined && inp.defaultValue !== undefined && inp.defaultValue !== null) {
          saved[inp.id] = String(inp.defaultValue);
        }
      }
    }
    this.inputs = saved;
    this.clearPlan();
    this.run = null;
    this.notice = null;
    this.requestError = null;
    if (switchTab) {
      this.tab = 'inspector';
    }
  }

  setInput(id: string, value: string): void {
    this.inputs = { ...this.inputs, [id]: value };
    this.clearPlan();
    if (this.origin !== 'general' && id !== 'projectId') {
      this.origin = 'general';
    }
  }

  async pickPath(inputId: string, directory: boolean): Promise<void> {
    try {
      const res = await rpc<{ cancelled: boolean; path: string | null }>('scripts.pick_path', {
        directory,
      });
      if (!res.cancelled && res.path) {
        this.setInput(inputId, res.path);
        this.notice = `Chemin sélectionné pour ${inputId}.`;
      }
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    }
  }

  buildEffectiveInputs(def: AgentScriptDefinition | null): Record<string, unknown> {
    const out: Record<string, unknown> = {};
    if (!def) return out;
    for (const inp of def.inputs ?? []) {
      if (inp.id === 'projectId') {
        out.projectId = this.activeProjectId;
        continue;
      }
      if (def.id.startsWith('capcut.caption-conversion-') && inp.id === 'draftId' && this.activeDraftId) {
        out.draftId = this.activeDraftId;
        continue;
      }
      const raw = this.inputs[inp.id];
      if (raw !== undefined && raw !== '') {
        if (inp.type === 'number') {
          const num = Number(raw);
          out[inp.id] = Number.isFinite(num) ? num : raw;
        } else {
          out[inp.id] = raw;
        }
      }
    }
    return out;
  }

  async runPreflight(): Promise<void> {
    const def = this.selectedScript;
    if (!def) return;
    const gen = ++this.planGeneration;
    const pid = this.activeProjectId;
    const effectiveInputs = this.buildEffectiveInputs(def);

    this.planPending = true;
    this.requestError = null;
    this.notice = null;

    try {
      const res = await rpc<AgentScriptPlan>('scripts.plan', {
        script_id: def.id,
        inputs: effectiveInputs,
      });
      if (gen !== this.planGeneration || this.selectedScriptId !== def.id || this.activeProjectId !== pid) {
        return;
      }
      this.plan = res;
      this.planProjectId = pid;
      this.writeConfirmed = false;
    } catch (err) {
      if (gen === this.planGeneration) {
        this.requestError = err instanceof Error ? err.message : String(err);
      }
    } finally {
      if (gen === this.planGeneration) {
        this.planPending = false;
      }
    }
  }

  planMatchesSelection(): boolean {
    if (!this.plan || !this.selectedScript) return false;
    if (this.plan.script?.id !== this.selectedScript.id) return false;
    if (this.planProjectId !== this.activeProjectId) return false;
    return true;
  }

  async executePlan(dryRun: boolean): Promise<void> {
    const def = this.selectedScript;
    if (!def || !this.planMatchesSelection()) return;

    const requiresApproval = Boolean(this.plan?.requires_human_approval ?? def.requires_human_approval);
    if (!dryRun && requiresApproval && !this.writeConfirmed) {
      this.requestError =
        'Cochez la confirmation d’écriture ou de rendu avant de lancer cette action.';
      return;
    }

    this.runPending = true;
    this.requestError = null;
    this.notice = null;

    try {
      const effectiveInputs = this.buildEffectiveInputs(def);
      const res = await rpc<AgentScriptRun>('scripts.approve_and_run', {
        script_id: def.id,
        inputs: effectiveInputs,
        dry_run: dryRun,
        requires_human_approval: requiresApproval,
        write_confirmed: this.writeConfirmed,
      });
      this.run = res;
      this.selectedRunId = res.runId;
      this.tab = 'console';
      this.upsertRunInHistory(res);
      this.scheduleRunsPoll();
      void this.refreshScheduler();
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    } finally {
      this.runPending = false;
    }
  }

  upsertRunInHistory(run: AgentScriptRun): void {
    const idx = this.history.findIndex((r) => r.runId === run.runId);
    if (idx >= 0) {
      const next = [...this.history];
      next[idx] = run;
      this.history = next;
    } else {
      this.history = [run, ...this.history];
    }
  }

  async selectRun(run: AgentScriptRun): Promise<void> {
    this.run = run;
    this.selectedRunId = run.runId;
    this.tab = 'console';
    this.artifactOpenStatus = null;
    await this.refreshSelectedRun();
  }

  async refreshSelectedRun(): Promise<void> {
    if (!this.run) return;
    try {
      const res = await rpc<AgentScriptRun>('scripts.status', {
        run_id: this.run.runId,
        project_id: this.run.projectId || this.activeProjectId,
      });
      this.run = res;
      this.upsertRunInHistory(res);
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    }
  }

  relaunchSelectedRun(): void {
    if (!this.run) return;
    const scriptId = this.run.scriptId;
    const nextInputs: Record<string, string> = {};
    if (this.run.inputs) {
      for (const [k, v] of Object.entries(this.run.inputs)) {
        if (v !== undefined && v !== null) {
          nextInputs[k] = String(v);
        }
      }
    }
    this.selectedScriptId = scriptId;
    this.inputs = nextInputs;
    this.inputsByScript = {
      ...this.inputsByScript,
      [scriptId]: { ...nextInputs },
    };
    this.clearPlan();
    this.run = null;
    this.tab = 'inspector';
    this.notice =
      'Paramètres rechargés depuis l’exécution précédente. Lancez le précontrôle avant d’exécuter.';
  }

  async cancelSelectedRun(): Promise<void> {
    if (!this.run || !ACTIVE_RUN_STATUSES.has(this.run.status)) return;
    this.cancelPending = true;
    try {
      const res = await rpc<AgentScriptRun>('scripts.cancel', {
        run_id: this.run.runId,
        project_id: this.run.projectId || this.activeProjectId,
      });
      this.run = res;
      this.upsertRunInHistory(res);
      void this.refreshScheduler();
    } catch (err) {
      this.requestError = err instanceof Error ? err.message : String(err);
    } finally {
      this.cancelPending = false;
    }
  }

  async openArtifact(path: string, reveal: boolean): Promise<void> {
    this.artifactOpenStatus = null;
    try {
      await rpc('scripts.artifact_action', { path, reveal });
      this.artifactOpenStatus = reveal
        ? `Dossier ouvert pour ${path}`
        : `Artefact ouvert : ${path}`;
    } catch (err) {
      this.artifactOpenStatus = err instanceof Error ? err.message : String(err);
    }
  }

  openForAction(
    scriptId: string,
    presetInputs: Record<string, unknown> = {},
    origin: AgentScriptsOrigin = 'general',
  ): void {
    this.origin = origin;
    this.selectScript(scriptId, true);
    const merged: Record<string, string> = { ...this.inputs };
    for (const [k, v] of Object.entries(presetInputs)) {
      if (v !== undefined && v !== null) {
        merged[k] = String(v);
      }
    }
    this.inputs = merged;
    app.openScreen('agent_scripts');
  }

  openForRun(run: AgentScriptRun): void {
    this.run = run;
    this.selectedRunId = run.runId;
    this.tab = 'console';
    app.openScreen('agent_scripts');
    void this.refreshSelectedRun();
  }

  openForActiveProject(scriptId?: string): void {
    this.scope = 'active_project';
    if (scriptId && this.catalog.some((s) => s.id === scriptId)) {
      this.selectScript(scriptId, true);
    }
    app.openScreen('agent_scripts');
    void this.ensureLoaded().then(() => {
      if (scriptId && this.catalog.some((s) => s.id === scriptId)) {
        this.selectScript(scriptId, true);
      }
      void this.refreshRuns();
    });
  }

  startTimers(): void {
    this.stopTimers();
    this.scheduleSchedulerPoll();
    this.scheduleRunsPoll();
  }

  stopTimers(): void {
    if (this.#schedulerTimer) {
      clearTimeout(this.#schedulerTimer);
      this.#schedulerTimer = null;
    }
    if (this.#runsTimer) {
      clearTimeout(this.#runsTimer);
      this.#runsTimer = null;
    }
  }

  scheduleSchedulerPoll(): void {
    if (this.#schedulerTimer) clearTimeout(this.#schedulerTimer);
    const delay = this.#schedulerError ? 5000 : 3000;
    this.#schedulerTimer = setTimeout(async () => {
      await this.refreshScheduler();
      if (this.#schedulerTimer !== null) {
        this.scheduleSchedulerPoll();
      }
    }, delay);
  }

  scheduleRunsPoll(): void {
    if (this.#runsTimer) clearTimeout(this.#runsTimer);
    if (this.activeRuns.length === 0) return;
    this.#runsTimer = setTimeout(async () => {
      const active = this.activeRuns;
      let anyFinished = false;
      for (const r of active) {
        try {
          const updated = await rpc<AgentScriptRun>('scripts.status', {
            run_id: r.runId,
            project_id: r.projectId || this.activeProjectId,
          });
          this.upsertRunInHistory(updated);
          if (this.run?.runId === updated.runId) {
            this.run = updated;
          }
          if (!ACTIVE_RUN_STATUSES.has(updated.status)) {
            anyFinished = true;
          }
        } catch {
          // Ignorer une erreur transitoire de polling
        }
      }
      if (anyFinished) {
        void this.refreshScheduler();
        void this.refreshRuns();
      }
      if (this.activeRuns.length > 0 && this.#runsTimer !== null) {
        this.scheduleRunsPoll();
      }
    }, 800);
  }
}

export const scriptsStore = new AgentScriptsStore();
