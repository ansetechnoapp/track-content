<script lang="ts">
  import Icon from '../Icon.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { skillsHub } from '../../lib/skillsHub.svelte';
  import { app } from '../../lib/state.svelte';

  const MISSION_BUDGET_BYTES = 6000;

  let steps = $derived(activePlanner.detail?.steps ?? []);
  let planId = $derived(activePlanner.detail?.plan.planId ?? '');
  let selectedStepKey = $derived(
    skillsHub.cascadeStepKey ||
      activePlanner.activeStep?.stepKey ||
      steps[0]?.stepKey ||
      '',
  );

  $effect(() => {
    void planId;
    if (selectedStepKey && !steps.some((s) => s.stepKey === selectedStepKey)) {
      const fallback = activePlanner.activeStep?.stepKey || steps[0]?.stepKey || '';
      skillsHub.cascadeStepKey = fallback;
      if (fallback) void skillsHub.loadCascadeForStep(fallback);
      return;
    }
    if (selectedStepKey && selectedStepKey !== skillsHub.cascadeStepKey) {
      void skillsHub.loadCascadeForStep(selectedStepKey);
    }
  });

  let effective = $derived(skillsHub.cascadeEffective);
  let effectiveBytes = $derived(
    effective ? new TextEncoder().encode(JSON.stringify(effective)).length : 0,
  );
  let measuredBytes = $derived(skillsHub.measuredMissionBytes);
  let gaugeBytes = $derived(measuredBytes ?? effectiveBytes);
  let gaugePct = $derived(Math.min(100, Math.round((gaugeBytes / MISSION_BUDGET_BYTES) * 100)));
  let gaugeTone = $derived(
    gaugePct > 92 ? 'error' : gaugePct >= 75 ? 'warning' : 'success',
  );
</script>

<div class="sh-cascade">
  {#if steps.length === 0}
    <div class="sh-empty">
      <Icon name="layers" size={20} />
      <p>Aucun plan actif sur le projet courant.</p>
      <button type="button" class="btn sm primary" onclick={() => app.openScreen('planner_canvas')}>
        Ouvrir le Planificateur actif
      </button>
    </div>
  {:else}
    <div class="sh-cascade-toolbar">
      <label class="sh-step-picker">
        <span>Étape à simuler</span>
        <select
          class="text-input"
          value={selectedStepKey}
          onchange={(e) => void skillsHub.loadCascadeForStep((e.currentTarget as HTMLSelectElement).value)}
        >
          {#each steps as step}
            <option value={step.stepKey}>{step.orderIndex}. {step.title} ({step.phase})</option>
          {/each}
        </select>
      </label>

      <button
        type="button"
        class="btn sm"
        disabled={skillsHub.measuringMission}
        onclick={() => void skillsHub.measureRealMissionBudget()}
      >
        <Icon name="gauge" size={12} />
        <span>
          {skillsHub.measuringMission
            ? 'Mesure…'
            : 'Mesurer le Colis Mission réel (active-planner next)'}
        </span>
      </button>
    </div>

    <div class="sh-budget-card">
      <div class="sh-budget-head">
        <span>Budget contexte petit agent (plafond 6 000 o)</span>
        <strong class="sh-budget-value {gaugeTone}">
          {gaugeBytes} / {MISSION_BUDGET_BYTES} o ({gaugePct} %)
        </strong>
      </div>
      <div class="sh-budget-bar">
        <div class="sh-budget-fill {gaugeTone}" style="width: {gaugePct}%"></div>
      </div>
      <div class="sh-budget-meta">
        <span>Bloc EffectiveStepSkill : {effectiveBytes} o</span>
        {#if measuredBytes !== null}
          <span>Colis Mission réel mesuré : {measuredBytes} o</span>
        {/if}
      </div>
    </div>

    {#if skillsHub.cascadeLoading}
      <div class="sh-empty">Chargement de la cascade…</div>
    {:else if effective}
      <section class="sh-block">
        <div class="sh-block-head">
          <span>Niveau 0 hérité ({effective.globalHints.length})</span>
        </div>
        {#if effective.globalHints.length === 0}
          <div class="sh-muted">Aucun skill global référencé par cette étape.</div>
        {:else}
          <div class="sh-hint-grid">
            {#each effective.globalHints as hint}
              <button
                type="button"
                class="sh-hint-card"
                onclick={() => void skillsHub.openGlobalSkill(hint.id)}
              >
                <div class="sh-hint-top">
                  <strong>{hint.title}</strong>
                  <span class="sh-badge section">{hint.section}</span>
                </div>
                {#if hint.entryCommand}
                  <code class="sh-hint-cmd">{hint.entryCommand}</code>
                {/if}
                {#if hint.notWhen}
                  <div class="sh-hint-not">{hint.notWhen}</div>
                {/if}
              </button>
            {/each}
          </div>
        {/if}
      </section>

      <section class="sh-block">
        <div class="sh-block-head">
          <span>Règles fusionnées Niveau 1 + Niveau 2 ({effective.rules.length})</span>
        </div>
        {#if effective.rules.length === 0}
          <div class="sh-muted">Aucune règle active sur cette étape.</div>
        {:else}
          <ul class="sh-rules-list">
            {#each effective.rules as rule}
              <li class="sh-rule-row">
                <span class="sh-prov {rule.source === 'human_decision' ? 'h' : rule.source === 'project' ? 'p' : 'c'}">
                  {rule.source === 'human_decision' ? 'Humain' : rule.source === 'project' ? 'P Projet' : 'C Chaîne'}
                </span>
                <span class="sh-rule-text">{rule.text}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <div class="sh-cascade-bottom">
        <section class="sh-block">
          <div class="sh-block-head"><span>Paramètres effectifs</span></div>
          <pre class="sh-json-box">{JSON.stringify(effective.parameters ?? {}, null, 2)}</pre>
        </section>
        <section class="sh-block">
          <div class="sh-block-head"><span>Commandes autorisées ({effective.allowedCommands.length})</span></div>
          <div class="sh-cmd-chips">
            {#each effective.allowedCommands as cmd}
              <code class="sh-cmd-chip">{cmd}</code>
            {/each}
          </div>
        </section>
      </div>

      <section class="sh-block">
        <div class="sh-block-head"><span>Vérifications Rust actives ({effective.autoChecks.length})</span></div>
        {#if effective.autoChecks.length === 0}
          <div class="sh-muted">Aucun auto-check défini sur cette étape.</div>
        {:else}
          <ul class="sh-rules-list">
            {#each effective.autoChecks as chk}
              <li class="sh-rule-row">
                <span class="sh-prov">{chk.operator}</span>
                <span class="sh-rule-text"><strong>{chk.label || chk.kind}</strong> · <code>{JSON.stringify(chk.value)}</code></span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}
  {/if}
</div>
