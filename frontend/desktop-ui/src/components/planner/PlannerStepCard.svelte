<script lang="ts">
  import Icon from '../Icon.svelte';
  import { bridge } from '../../lib/ipc';
  import { activePlanner, type ActivePlanStepRecord } from '../../lib/activePlanner.svelte';
  import { app } from '../../lib/state.svelte';

  let {
    step,
    selected = false,
    onselect,
  }: {
    step: ActivePlanStepRecord;
    selected?: boolean;
    onselect?: (stepId: string) => void;
  } = $props();

  const decision = $derived(activePlanner.decisionForStep(step));
  const stepProjectSkills = $derived(activePlanner.projectSkillsForStep(step));
  const hasHumanOverlay = $derived(stepProjectSkills.some((s) => s.origin === 'human_decision'));
  const hasRevisions = $derived(activePlanner.hasRevisionsForStep(step.stepId));
  const passedChecks = $derived(step.lastCheckResults.filter((result) => result.passed).length);
  const totalChecks = $derived(
    Math.max(step.autoChecks.length, step.lastCheckResults.length, 0),
  );
  const checksPct = $derived(
    totalChecks > 0 ? Math.round((passedChecks / totalChecks) * 100) : 0,
  );
  const thumbnail = $derived(
    typeof step.previewMeta?.thumbnailPath === 'string'
      ? (step.previewMeta.thumbnailPath as string)
      : '',
  );
  const lastCommand = $derived(step.allowedCommands[0] ?? '');
  const statusBadge = $derived(
    step.status === 'done'
      ? '✓ TERMINÉ'
      : step.status === 'skipped'
        ? '✓ SAUTÉ'
        : step.status === 'waiting_human'
          ? '◆ TON AVIS'
          : step.status === 'blocked'
            ? '✕ BLOQUÉ'
            : step.status === 'active'
              ? '◉ EN COURS'
              : '○ À VENIR',
  );

  function activate(): void {
    onselect?.(step.stepId);
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      activate();
    }
  }

  async function pickAsset(): Promise<void> {
    const card = decision;
    if (!card) return;
    try {
      const picked = await bridge.call<{ cancelled?: boolean; path?: string }>(
        'work_panel.pick_media_file',
      );
      if (!picked || picked.cancelled || !picked.path) return;
      await activePlanner.resolveStepDecision(card.decisionId, { providedPath: picked.path });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  async function validateReview(): Promise<void> {
    const card = decision;
    if (!card) return;
    try {
      await activePlanner.resolveStepDecision(card.decisionId, {
        responseText: 'Validé depuis la Toile',
      });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  async function resolveChoice(optionId: string): Promise<void> {
    const card = decision;
    if (!card) return;
    try {
      await activePlanner.resolveStepDecision(card.decisionId, { selectedOptionId: optionId });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  async function approveGate(): Promise<void> {
    const card = decision;
    if (!card) return;
    try {
      await activePlanner.resolveStepDecision(card.decisionId, {
        responseText: 'Approuvé depuis la Toile',
      });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="pc-card"
  class:is-done={step.status === 'done' || step.status === 'skipped'}
  class:is-active={step.status === 'active'}
  class:is-waiting={step.status === 'waiting_human'}
  class:is-blocked={step.status === 'blocked'}
  class:is-pending={step.status === 'pending'}
  class:is-selected={selected}
  role="button"
  tabindex="0"
  aria-label="Étape {step.orderIndex}. {step.title}"
  aria-pressed={selected}
  onclick={activate}
  onkeydown={onKeydown}
>
  <div class="pc-card-head">
    <span class="pc-num">{String(step.orderIndex).padStart(2, '0')}</span>
    <span class="pc-badge">{statusBadge}</span>
    {#if stepProjectSkills.length > 0}
      <span
        class="pc-mini-tag"
        class:human={hasHumanOverlay}
        title="{stepProjectSkills.length} skill(s) projet actif(s)"
      >
        {hasHumanOverlay ? '◆P' : '+P'}{stepProjectSkills.length}
      </span>
    {/if}
    {#if hasRevisions}
      <span class="pc-mini-tag rev" title="Étape affinée ou rouverte">↺</span>
    {/if}
    {#if step.attemptCount > 0}
      <span class="pc-attempts">{step.attemptCount}/{step.maxAttempts}</span>
    {/if}
  </div>

  <div class="pc-card-title">{step.title}</div>

  {#if step.skillSlug && step.status !== 'done' && step.status !== 'skipped'}
    <span class="pc-skill"><Icon name="sparkles" size={10} /> {step.skillSlug}</span>
  {/if}

  {#if step.status === 'done' || step.status === 'skipped'}
    <div class="pc-artifact">{step.artifactSummary || step.objective}</div>
    <div class="pc-checkline">
      <span class="pc-chip">checks {passedChecks}/{totalChecks}</span>
      {#if thumbnail}
        <img class="pc-thumb" src={thumbnail} alt="Aperçu de l'étape {step.title}" loading="lazy" />
      {/if}
    </div>
  {:else if step.status === 'active'}
    <div class="pc-progress" aria-hidden="true">
      <div class="pc-progress-fill" style="width:{checksPct}%"></div>
    </div>
    <div class="pc-checkline">
      <span class="pc-chip">checks {passedChecks}/{totalChecks}</span>
    </div>
    {#if lastCommand}
      <div class="pc-command">{lastCommand}</div>
    {/if}
  {:else if step.status === 'waiting_human'}
    <div class="pc-objective">{step.objective}</div>
    <div class="pc-actions">
      {#if decision?.kind === 'choice'}
        {#each decision.options as option (option.id)}
          <button
            type="button"
            class="pc-btn primary"
            disabled={activePlanner.busy}
            onclick={(event) => {
              event.stopPropagation();
              void resolveChoice(option.id);
            }}>{option.label}</button
          >
        {/each}
      {:else if decision?.kind === 'review_segment'}
        <button
          type="button"
          class="pc-btn"
          onclick={(event) => {
            event.stopPropagation();
            activePlanner.openStepInStudio(step);
          }}>Ouvrir dans Studio</button
        >
        <button
          type="button"
          class="pc-btn primary"
          disabled={activePlanner.busy}
          onclick={(event) => {
            event.stopPropagation();
            void validateReview();
          }}>Valider</button
        >
      {:else if decision?.kind === 'unlock_gate'}
        <button
          type="button"
          class="pc-btn primary"
          disabled={activePlanner.busy}
          onclick={(event) => {
            event.stopPropagation();
            void approveGate();
          }}>Approuver / Débloquer</button
        >
      {:else if decision?.kind === 'provide_asset'}
        <button
          type="button"
          class="pc-btn primary"
          disabled={activePlanner.busy}
          onclick={(event) => {
            event.stopPropagation();
            void pickAsset();
          }}>Choisir un fichier…</button
        >
      {:else}
        <button
          type="button"
          class="pc-btn"
          onclick={(event) => {
            event.stopPropagation();
            app.openWorkPanelTab('home');
          }}>Ouvrir le Copilote</button
        >
      {/if}
    </div>
  {:else if step.status === 'blocked'}
    <div class="pc-error">{step.lastError || 'Étape bloquée en attente de l’agent.'}</div>
  {:else}
    <div class="pc-objective">{step.objective}</div>
    {#if step.skillSlug}
      <div class="pc-command">skill {step.skillSlug}</div>
    {/if}
  {/if}
</div>

<style>
/* ---------- Cartes d'étapes ---------- */
.pc-card {
  width: 100%; height: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 4px;
  padding: 9px 10px; border-radius: var(--radius-card); border: 1.5px solid var(--border);
  background: var(--bg-elevated); color: var(--text-secondary); box-shadow: var(--shadow-capsule);
  cursor: pointer; overflow: hidden;
  transition: box-shadow 160ms var(--ease-smooth), border-color 160ms var(--ease-smooth);
}
.pc-card:hover { border-color: var(--border-strong); }
.pc-card.is-selected { outline: 2px solid var(--accent-stroke); outline-offset: 1px; }
.pc-card.is-pending { opacity: 0.9; }
.pc-card.is-active {
  border-color: var(--accent-stroke);
  box-shadow: 0 0 0 1px var(--accent-stroke), 0 0 18px color-mix(in srgb, var(--accent) 26%, transparent);
  animation: pc-halo 2.6s ease-in-out infinite;
}
.pc-card.is-waiting { border-color: color-mix(in srgb, var(--warning) 62%, transparent); animation: pc-pulse 2.2s ease-in-out infinite; }
.pc-card.is-blocked { border-color: color-mix(in srgb, var(--error) 62%, transparent); }
@keyframes pc-halo {
  50% { box-shadow: 0 0 0 1px var(--accent-stroke), 0 0 26px color-mix(in srgb, var(--accent) 40%, transparent); }
}
@keyframes pc-pulse { 50% { border-color: var(--warning); } }
.pc-card-head { display: flex; align-items: center; gap: 5px; font-size: 9px; }
.pc-num { font-family: var(--font-mono); color: var(--text-secondary); }
.pc-badge {
  padding: 0 5px; border-radius: var(--radius-pill); border: 1px solid var(--border);
  background: var(--bg-subtle); color: var(--text-secondary); font-size: 8.5px; font-weight: 700;
  letter-spacing: 0.04em; line-height: 14px;
}
.is-done .pc-badge { color: var(--success); background: var(--success-soft); border-color: color-mix(in srgb, var(--success) 34%, transparent); }
.is-active .pc-badge { color: var(--accent); background: var(--accent-soft); border-color: var(--accent-stroke); }
.is-waiting .pc-badge { color: var(--warning); background: var(--warning-soft); border-color: color-mix(in srgb, var(--warning) 34%, transparent); }
.is-blocked .pc-badge { color: var(--error); background: var(--error-soft); border-color: color-mix(in srgb, var(--error) 34%, transparent); }
.pc-attempts { margin-left: auto; font-family: var(--font-mono); font-size: 8.5px; color: var(--text-secondary); }
.pc-card-title {
  font-size: 11.5px; font-weight: 600; color: var(--text-primary);
  display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
}
.pc-skill {
  display: inline-flex; align-items: center; gap: 4px; align-self: flex-start; max-width: 100%;
  padding: 1px 6px; border-radius: var(--radius-pill); border: 1px solid var(--accent-stroke);
  background: var(--accent-soft); color: var(--accent); font-size: 9px;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.pc-artifact, .pc-objective {
  font-size: 10px; line-height: 1.35; color: var(--text-secondary);
  display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
}
.pc-checkline { display: flex; align-items: center; gap: 6px; margin-top: auto; }
.pc-thumb { margin-left: auto; width: 42px; height: 24px; border-radius: var(--radius-sm); object-fit: cover; border: 1px solid var(--border-subtle); }
.pc-progress { height: 4px; border-radius: var(--radius-pill); background: var(--bg-subtle); overflow: hidden; }
.pc-progress-fill { height: 100%; background: var(--accent); transition: width 300ms var(--ease-smooth); }
.pc-card .pc-command { font-size: 8.5px; padding: 2px 5px; }
.pc-actions { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 2px; }
.pc-actions .pc-btn { font-size: 9.5px; padding: 3px 8px; }
.pc-error {
  font-size: 10px; color: var(--error);
  display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
}

</style>
