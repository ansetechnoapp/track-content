<script lang="ts">
  import { untrack } from 'svelte';
  import { bridge } from '../lib/ipc';
  import { app } from '../lib/state.svelte';
  import { autopilot, type DecisionResolvePayload, type HumanDecisionCard } from '../lib/autopilot.svelte';
  import { activePlanner } from '../lib/activePlanner.svelte';
  import { workspaceHub } from '../lib/workspaceHub.svelte';

  function openProjectPlan(): void {
    activePlanner.setWorkspaceMode('plan');
    app.openScreen('planner_canvas');
  }

  const stages = [
    { id: 'ideation', label: 'Idéation' },
    { id: 'script', label: 'Script' },
    { id: 'audio', label: 'Audio' },
    { id: 'visuals', label: 'Visuels' },
    { id: 'assembly', label: 'Montage' },
    { id: 'benchmark_audit', label: 'Audit' },
    { id: 'delivery', label: 'Livraison' },
  ] as const;
  const kindLabels = {
    choice: 'Choix',
    review_segment: 'Revue',
    provide_asset: 'Apport',
    unlock_gate: 'Déblocage',
  } as const;
  const stageLabels = Object.fromEntries(stages.map((stage) => [stage.id, stage.label]));

  type Draft = {
    selectedOptionId: string;
    responseText: string;
    providedPath: string;
    rememberDirective: boolean;
    saveAsProjectSkill: boolean;
  };
  let drafts = $state<Record<string, Draft>>({});

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const channelId = workspaceHub.activeChannel?.channelId;
    if (channelId) {
      untrack(() => void autopilot.loadForProject(projectId || undefined).catch(() => undefined));
    }
  });

  function draftFor(card: HumanDecisionCard): Draft {
    return drafts[card.decisionId] ?? {
      selectedOptionId: '',
      responseText: '',
      providedPath: '',
      rememberDirective: false,
      saveAsProjectSkill: false,
    };
  }

  function updateDraft(card: HumanDecisionCard, patch: Partial<Draft>): void {
    drafts = {
      ...drafts,
      [card.decisionId]: { ...draftFor(card), ...patch },
    };
  }

  function timecode(seconds: number | null): string {
    if (seconds === null || !Number.isFinite(seconds)) return '';
    const total = Math.max(0, Math.floor(seconds));
    return `${String(Math.floor(total / 60)).padStart(2, '0')}:${String(total % 60).padStart(2, '0')}`;
  }

  function resolvePayload(card: HumanDecisionCard, responseText?: string): DecisionResolvePayload {
    const draft = draftFor(card);
    return {
      ...(draft.selectedOptionId ? { selectedOptionId: draft.selectedOptionId } : {}),
      ...(responseText ?? draft.responseText ? { responseText: responseText ?? draft.responseText } : {}),
      ...(draft.providedPath ? { providedPath: draft.providedPath } : {}),
      ...(draft.rememberDirective ? { rememberDirective: true } : {}),
      ...(draft.saveAsProjectSkill ? { saveAsProjectSkill: true, projectSkillScope: 'phase' as const } : {}),
    };
  }

  async function resolve(card: HumanDecisionCard, responseText?: string): Promise<void> {
    try {
      await autopilot.resolveDecision(card.decisionId, resolvePayload(card, responseText));
      delete drafts[card.decisionId];
    } catch {
      // The store exposes the RPC error beside the queue.
    }
  }

  async function dismiss(card: HumanDecisionCard): Promise<void> {
    try {
      await autopilot.dismissDecision(card.decisionId);
    } catch {
      // The store exposes the RPC error beside the queue.
    }
  }

  async function chooseAsset(card: HumanDecisionCard): Promise<void> {
    try {
      const result = await bridge.call<{ cancelled?: boolean; path?: string }>('work_panel.pick_media_file');
      if (!result?.cancelled && result?.path) updateDraft(card, { providedPath: result.path });
    } catch (error) {
      autopilot.error = error instanceof Error ? error.message : String(error);
    }
  }

  async function toggleRun(): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId || workspaceHub.locked || autopilot.busy) return;
    try {
      if (autopilot.activeRun?.status === 'running' || autopilot.activeRun?.status === 'waiting_human') {
        await autopilot.setRunStatus(projectId, 'paused');
      } else if (autopilot.activeRun?.status === 'paused') {
        await autopilot.setRunStatus(projectId, 'running');
      } else {
        await autopilot.startRun(projectId);
      }
    } catch {
      // The store exposes the RPC error beside the queue.
    }
  }

  function statusLabel(): string {
    switch (autopilot.activeRun?.status) {
      case 'waiting_human': return 'En attente de votre avis';
      case 'paused': return 'En pause';
      case 'completed': return 'Terminé';
      case 'failed': return 'Échec';
      case 'running': return 'Autopilote actif';
      default: return 'Autopilote prêt';
    }
  }

  const effectiveStageId = $derived.by(() => {
    const projectId = app.activeProject.projectId;
    if (projectId && activePlanner.plan?.projectId === projectId) {
      if (activePlanner.activeStep?.phase) return activePlanner.activeStep.phase;
      if (activePlanner.plan.status === 'completed') return 'delivery';
    }
    const pending =
      autopilot.pendingDecisions.find((card) => card.blocking) ??
      autopilot.pendingDecisions[0];
    if (pending?.stage) return pending.stage;
    return autopilot.activeRun?.currentStage ?? '';
  });

  function stageIndex(): number {
    return stages.findIndex((stage) => stage.id === effectiveStageId);
  }
</script>

<section class="autopilot-queue" aria-label="Autopilote et décisions humaines">
  <header class="queue-heading">
    <div>
      <div class="eyebrow">GOUVERNANCE · DÉCISIONS ◆</div>
      <h3>Boîte de décisions humaines</h3>
    </div>
    <div class="queue-actions">
      <button class="secondary-action" type="button" onclick={openProjectPlan}>Plan Projet</button>
      <button
        class="run-action"
        type="button"
        disabled={!app.activeProject.projectId || workspaceHub.locked || autopilot.busy || autopilot.activeRun?.status === 'completed'}
        onclick={() => void toggleRun()}
      >
        {#if autopilot.busy}Patientez…{:else if autopilot.activeRun?.status === 'running' || autopilot.activeRun?.status === 'waiting_human'}Pause{:else if autopilot.activeRun?.status === 'paused'}Reprendre{:else}Lancer l’autopilote{/if}
      </button>
    </div>
  </header>

  <div class="run-status" class:waiting={autopilot.activeRun?.status === 'waiting_human'}>
    <span class="status-dot"></span>
    <strong>{statusLabel()}</strong>
    {#if effectiveStageId}
      <span class="current-stage">{stageLabels[effectiveStageId as keyof typeof stageLabels] ?? effectiveStageId}</span>
    {/if}
  </div>
  <ol class="stage-list">
    {#each stages as stage, index (stage.id)}
      <li class:current={index === stageIndex()} class:complete={stageIndex() >= 0 && index < stageIndex()}>
        <span class="stage-marker">{#if stageIndex() >= 0 && index < stageIndex()}✓{:else}{index + 1}{/if}</span>
        <span>{stage.label}</span>
      </li>
    {/each}
  </ol>

  {#if autopilot.error}<p class="feedback error" role="alert">{autopilot.error}</p>{/if}
  {#if autopilot.notice}<p class="feedback success" role="status">{autopilot.notice}</p>{/if}

  <div class="decisions-heading">
    <h3>Décisions humaines</h3>
    <span class="count">{autopilot.pendingCount}</span>
  </div>
  {#if autopilot.loading && !autopilot.summary}
    <p class="empty-state">Chargement des décisions…</p>
  {:else if autopilot.pendingDecisions.length === 0}
    <p class="empty-state">Aucune décision en attente — l’agent peut travailler en autonomie.</p>
  {:else}
    <div class="decision-list">
      {#each autopilot.pendingDecisions as card (card.decisionId)}
        <article class="decision-card">
          <div class="card-badges">
            <span class="kind-badge">{kindLabels[card.kind]}</span>
            {#if card.blocking}<span class="blocking-badge">Bloquant</span>{/if}
            <span class="stage-badge">{stageLabels[card.stage] ?? card.stage}</span>
          </div>
          <h4>{card.title}</h4>
          <p class="prompt">{card.prompt}</p>
          <div class="requester">Demandé par {card.requestedByAgent || 'Agent'}</div>

          {#if card.kind === 'choice'}
            <fieldset class="options">
              <legend>Votre choix</legend>
              {#each card.options as option (option.id)}
                <label class="option" class:selected={draftFor(card).selectedOptionId === option.id}>
                  <input
                    type="radio"
                    name={`decision-${card.decisionId}`}
                    value={option.id}
                    checked={draftFor(card).selectedOptionId === option.id}
                    onchange={() => updateDraft(card, { selectedOptionId: option.id })}
                  />
                  <span><strong>{option.label}</strong>{#if option.summary}<small>{option.summary}</small>{/if}</span>
                </label>
              {/each}
            </fieldset>
            <label class="field-label">Note facultative
              <textarea rows="2" value={draftFor(card).responseText} oninput={(event) => updateDraft(card, { responseText: event.currentTarget.value })}></textarea>
            </label>
            <label class="remember">
              <input type="checkbox" checked={draftFor(card).rememberDirective} onchange={(event) => updateDraft(card, { rememberDirective: event.currentTarget.checked })} />
              Mémoriser comme directive pour mes agents
            </label>
            <label class="remember">
              <input type="checkbox" checked={draftFor(card).saveAsProjectSkill} onchange={(event) => updateDraft(card, { saveAsProjectSkill: event.currentTarget.checked })} />
              Appliquer comme Skill Projet sur cette phase
            </label>
            <button
              class="submit-action"
              type="button"
              disabled={autopilot.busy || (!draftFor(card).selectedOptionId && !draftFor(card).responseText.trim())}
              onclick={() => void resolve(card)}
            >Valider mon choix</button>
          {:else if card.kind === 'review_segment'}
            <button class="context-action" type="button" onclick={() => autopilot.openDecisionContext(card)}>
              {#if card.targetTimecodeSec !== null}Aller à {timecode(card.targetTimecodeSec)}{:else}Ouvrir la vue{/if}
            </button>
            <label class="field-label">Votre retour
              <textarea rows="2" value={draftFor(card).responseText} oninput={(event) => updateDraft(card, { responseText: event.currentTarget.value })}></textarea>
            </label>
            <label class="remember">
              <input type="checkbox" checked={draftFor(card).rememberDirective} onchange={(event) => updateDraft(card, { rememberDirective: event.currentTarget.checked })} />
              Mémoriser comme directive pour mes agents
            </label>
            <label class="remember">
              <input type="checkbox" checked={draftFor(card).saveAsProjectSkill} onchange={(event) => updateDraft(card, { saveAsProjectSkill: event.currentTarget.checked })} />
              Appliquer comme Skill Projet sur cette phase
            </label>
            <div class="action-row">
              <button class="submit-action" type="button" disabled={autopilot.busy} onclick={() => void resolve(card)}>Valider</button>
              <button class="secondary-action" type="button" disabled={autopilot.busy} onclick={() => void resolve(card, `Demander retouche : ${draftFor(card).responseText}`)}>Demander retouche</button>
            </div>
          {:else if card.kind === 'provide_asset'}
            <button class="context-action" type="button" disabled={autopilot.busy} onclick={() => void chooseAsset(card)}>Choisir un fichier…</button>
            <label class="field-label">Chemin du fichier ou note
              <input value={draftFor(card).providedPath} oninput={(event) => updateDraft(card, { providedPath: event.currentTarget.value })} />
            </label>
            <button class="submit-action" type="button" disabled={autopilot.busy || !draftFor(card).providedPath.trim()} onclick={() => void resolve(card)}>Transmettre à l’agent</button>
          {:else}
            {#if card.targetScreen === 'browser'}
              <button class="context-action" type="button" onclick={() => app.openScreen('browser')}>Ouvrir Navigateur</button>
            {/if}
            <button class="submit-action" type="button" disabled={autopilot.busy} onclick={() => void resolve(card, 'Débloqué / approuvé')}>Débloquer / Approuver</button>
          {/if}

          <button class="dismiss-action" type="button" disabled={autopilot.busy} onclick={() => void dismiss(card)}>Ignorer</button>
        </article>
      {/each}
    </div>
  {/if}

  <details class="history">
    <summary>Historique récent <span>{autopilot.resolvedDecisions.length}</span></summary>
    {#if autopilot.resolvedDecisions.length === 0}
      <p class="empty-state">Aucune décision résolue récemment.</p>
    {:else}
      <ul>
        {#each autopilot.resolvedDecisions.slice(0, 5) as card (card.decisionId)}
          <li><strong>{card.title}</strong><span>{card.selectedOptionId || card.responseText || 'Résolue'}</span></li>
        {/each}
      </ul>
    {/if}
  </details>
</section>

<style>
  .autopilot-queue { display:flex; flex-direction:column; gap:9px; padding:10px; border:1px solid var(--border-subtle); border-radius:var(--radius-panel); background:var(--bg-panel); color:var(--text-primary); }
  .queue-heading,.decisions-heading,.card-badges,.action-row,.queue-actions { display:flex; align-items:center; gap:7px; }
  .queue-heading,.decisions-heading { justify-content:space-between; }
  .eyebrow { color:var(--text-muted); font-size:9px; font-weight:700; letter-spacing:.08em; }
  h3,h4,p { margin:0; }
  h3 { font-size:12px; }
  h4 { font-size:12px; line-height:1.35; }
  .run-action,.submit-action,.secondary-action,.context-action { border:1px solid var(--accent-stroke); border-radius:var(--radius-capsule); padding:6px 9px; background:var(--accent-soft); color:var(--accent); font:inherit; font-size:10px; font-weight:700; cursor:pointer; }
  .run-action { white-space:nowrap; }
  .run-action:disabled,.submit-action:disabled,.secondary-action:disabled,.context-action:disabled,.dismiss-action:disabled { opacity:.5; cursor:not-allowed; }
  .run-status { display:flex; align-items:center; gap:6px; color:var(--success); font-size:10px; }
  .run-status.waiting { color:var(--warning); }
  .status-dot { width:7px; height:7px; flex:0 0 auto; border-radius:50%; background:currentColor; }
  .current-stage { margin-left:auto; color:var(--text-muted); }
  .stage-list { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:5px; margin:0; padding:0; list-style:none; }
  .stage-list li { display:flex; align-items:center; gap:4px; min-width:0; color:var(--text-muted); font-size:9px; }
  .stage-list li.current { color:var(--accent); font-weight:700; }
  .stage-list li.complete { color:var(--success); }
  .stage-marker { display:grid; width:17px; height:17px; flex:0 0 auto; place-items:center; border:1px solid var(--border); border-radius:var(--radius-pill); background:var(--bg-surface); font-size:9px; }
  .stage-list li.current .stage-marker { border-color:var(--accent-stroke); background:var(--accent-soft); }
  .stage-list li.complete .stage-marker { border-color:var(--success); }
  .count,.history summary span { min-width:18px; padding:2px 6px; border-radius:var(--radius-pill); background:var(--bg-subtle); color:var(--text-secondary); text-align:center; font-size:10px; font-weight:700; }
  .empty-state,.feedback { color:var(--text-muted); font-size:10px; line-height:1.45; }
  .feedback.error { color:var(--error); }
  .feedback.success { color:var(--success); }
  .decision-list { display:flex; flex-direction:column; gap:7px; }
  .decision-card { display:flex; flex-direction:column; gap:7px; min-width:0; padding:9px; border:1px solid var(--border-subtle); border-radius:var(--radius-card); background:var(--bg-surface); }
  .card-badges { flex-wrap:wrap; }
  .kind-badge,.blocking-badge,.stage-badge { padding:2px 6px; border-radius:var(--radius-pill); background:var(--bg-subtle); color:var(--text-secondary); font-size:9px; font-weight:700; }
  .blocking-badge { background:var(--warning-soft); color:var(--warning); }
  .stage-badge { margin-left:auto; color:var(--text-muted); }
  .prompt { color:var(--text-secondary); font-size:11px; line-height:1.45; white-space:pre-wrap; }
  .requester { color:var(--text-muted); font-size:9px; }
  .options { display:flex; flex-direction:column; gap:5px; margin:0; padding:0; border:0; }
  .options legend,.field-label { color:var(--text-secondary); font-size:10px; font-weight:600; }
  .option { display:flex; align-items:flex-start; gap:6px; padding:6px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); cursor:pointer; }
  .option.selected { border-color:var(--accent-stroke); background:var(--accent-soft); }
  .option input,.remember input { accent-color:var(--accent); }
  .option span { display:flex; flex-direction:column; gap:2px; font-size:10px; }
  .option small { color:var(--text-muted); font-size:9px; }
  .field-label { display:flex; flex-direction:column; gap:4px; }
  input:not([type=radio]):not([type=checkbox]),textarea { width:100%; min-width:0; box-sizing:border-box; border:1px solid var(--border); border-radius:var(--radius-sm); padding:6px 7px; background:var(--bg-app); color:var(--text-primary); font:inherit; font-size:10px; }
  textarea { resize:vertical; }
  .remember { display:flex; align-items:flex-start; gap:6px; color:var(--text-secondary); font-size:9px; }
  .secondary-action { border-color:var(--border); background:var(--bg-subtle); color:var(--text-secondary); }
  .dismiss-action { align-self:flex-start; border:0; padding:2px 0; background:transparent; color:var(--text-muted); font:inherit; font-size:9px; cursor:pointer; }
  .dismiss-action:hover { color:var(--error); }
  .history { border-top:1px solid var(--border-subtle); padding-top:7px; }
  .history summary { display:flex; align-items:center; justify-content:space-between; color:var(--text-secondary); font-size:10px; cursor:pointer; }
  .history ul { display:flex; flex-direction:column; gap:5px; margin:7px 0 0; padding:0; list-style:none; }
  .history li { display:flex; flex-direction:column; gap:2px; color:var(--text-secondary); font-size:9px; }
  .history li span { color:var(--text-muted); }
  button:focus-visible,input:focus-visible,textarea:focus-visible,summary:focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
</style>
