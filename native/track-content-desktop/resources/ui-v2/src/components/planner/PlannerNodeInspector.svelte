<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../Icon.svelte';
  import { activePlanner, NICHE_CORE_ID } from '../../lib/activePlanner.svelte';
  import { skillsHub } from '../../lib/skillsHub.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { app } from '../../lib/state.svelte';

  let { onclose }: { onclose: () => void } = $props();

  let reopenOpen = $state(false);
  let reopenReason = $state('Amélioration demandée depuis la Toile');

  const selectedStep = $derived(activePlanner.selectedStep);
  const isCore = $derived(activePlanner.selectedNodeId === NICHE_CORE_ID || !selectedStep);
  const style = $derived(activePlanner.forgeStyle);
  const effective = $derived(activePlanner.selectedEffectiveSkill);
  const decision = $derived(selectedStep ? activePlanner.decisionForStep(selectedStep) : null);
  const locked = $derived(workspaceHub.locked);

  $effect(() => {
    const stepKey = selectedStep?.stepKey ?? '';
    const projectId = activePlanner.plan?.projectId ?? '';
    reopenOpen = false;
    if (stepKey && projectId) {
      untrack(() => void activePlanner.loadEffectiveSkill(projectId, stepKey));
    }
  });
  const stepReceipts = $derived(
    selectedStep
      ? activePlanner.receipts.filter((receipt) => receipt.stepId === selectedStep.stepId)
      : [],
  );
  const appliedSkill = $derived(
    selectedStep?.skillSlug
      ? (activePlanner.forgeSkills.find((skill) => skill.slug === selectedStep?.skillSlug) ?? null)
      : null,
  );
  interface MergedCheck {
    state: 'ok' | 'ko' | 'pending';
    label: string;
    kind: string;
    measured: unknown;
    message: string;
  }

  const checks = $derived.by<MergedCheck[]>(() => {
    const step = selectedStep;
    if (!step) return [];
    const used = new Set<number>();
    const rows: MergedCheck[] = step.autoChecks.map((spec) => {
      const exact = step.lastCheckResults.findIndex(
        (result, index) =>
          !used.has(index) && result.kind === spec.kind && result.label === spec.label,
      );
      const fallback = step.lastCheckResults.findIndex(
        (result, index) => !used.has(index) && result.kind === spec.kind,
      );
      const index = exact >= 0 ? exact : fallback;
      if (index >= 0) {
        used.add(index);
        const result = step.lastCheckResults[index];
        return {
          state: result.passed ? 'ok' : 'ko',
          label: result.label || spec.label,
          kind: spec.kind,
          measured: result.measured,
          message: result.message,
        };
      }
      return {
        state: 'pending',
        label: spec.label || spec.kind,
        kind: spec.kind,
        measured: spec.value,
        message: 'Contrôle attendu à la clôture (' + spec.operator + ')',
      };
    });
    step.lastCheckResults.forEach((result, index) => {
      if (used.has(index)) return;
      rows.push({
        state: result.passed ? 'ok' : 'ko',
        label: result.label || result.kind,
        kind: result.kind,
        measured: result.measured,
        message: result.message,
      });
    });
    return rows;
  });

  function formatMeasured(value: unknown): string {
    if (value === null || value === undefined) return '—';
    if (typeof value === 'string') return value;
    if (typeof value === 'number' || typeof value === 'boolean') return String(value);
    try {
      return JSON.stringify(value);
    } catch {
      return '—';
    }
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
    }
  }

  async function resolveQuick(): Promise<void> {
    if (!decision) return;
    await activePlanner
      .resolveStepDecision(decision.decisionId, { responseText: 'Validé depuis l’inspecteur' })
      .catch(() => undefined);
  }
</script>

<svelte:window onkeydown={onKeydown} />

<aside class="pc-inspector" aria-label="Inspecteur de nœud">
  <header class="pc-inspector-head">
    <span class="pc-inspector-eyebrow">
      {isCore ? 'Noyau Style & Skills' : 'Étape du plan'}
    </span>
    <button type="button" class="pc-inspector-close" title="Fermer" onclick={onclose}>
      <Icon name="close" size={13} />
    </button>
  </header>

  <div class="pc-inspector-body">
    {#if isCore}
      <h2 class="pc-inspector-title">{style?.title || 'Style de niche à forger'}</h2>
      <p class="pc-inspector-note">
        {style?.editorialIdentity || workspaceHub.activeChannel?.description || 'Aucun style personnalisé pour cette niche.'}
      </p>
      <div class="pc-inspector-meta">
        <span class="pc-chip">{activePlanner.creators.length} créateur(s) source</span>
        <span class="pc-chip">{activePlanner.forgeSkills.length} skill(s)</span>
        {#if activePlanner.forgeSummary?.styleStatus}
          <span class="pc-chip">style {activePlanner.forgeSummary.styleStatus}</span>
        {/if}
      </div>

      <div class="pc-markers">
        <div class="pc-marker"><span>Hook</span><b>{style ? `${style.hookFormula.targetDurationSec} s` : '—'}</b></div>
        <div class="pc-marker"><span>Pacing / max statique</span><b>{style ? `${style.pacingRules.targetCutIntervalSec} / ${style.pacingRules.maxStaticSpanSec} s` : '—'}</b></div>
        <div class="pc-marker"><span>LUFS</span><b>{style ? `${style.audioSignature.targetLufs}` : '—'}</b></div>
        <div class="pc-marker"><span>World</span><b>{style?.visualGrammar.defaultWorldId ?? '—'}</b></div>
        <div class="pc-marker"><span>Arc</span><b>{style ? `${style.narrativeArc.actStructure.length} acte(s)` : '—'}</b></div>
        <div class="pc-marker"><span>Miniature</span><b>{style ? `${style.thumbnailFormula.maxWords} mots` : '—'}</b></div>
      </div>

      <div class="pc-inspector-section">Skills Niveau Chaîne</div>
      {#if activePlanner.forgeSkills.length === 0}
        <p class="pc-inspector-note">Aucun Niche Skill compilé pour cette niche.</p>
      {:else}
        <ul class="pc-skill-list">
          {#each activePlanner.forgeSkills as skill (skill.skillId)}
            <li class="pc-skill-row">
              <div class="pc-skill-head">
                <span class="pc-skill-name">{skill.title}</span>
                <span class="pc-chip">{skill.rules.length} règle(s) · {skill.autoChecks.length} check(s)</span>
              </div>
              {#if skill.extendsGlobalSkills && skill.extendsGlobalSkills.length > 0}
                <div class="pc-prov-row">
                  {#each skill.extendsGlobalSkills as gSlug (gSlug)}
                    <button
                      type="button"
                      class="pc-prov-badge g pc-prov-link"
                      title="Ouvrir dans le Hub Skills"
                      onclick={() => void skillsHub.openGlobalSkill(gSlug)}
                    >
                      G · {gSlug}
                    </button>
                  {/each}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      <div class="pc-inspector-section">Skills Niveau Projet ({activePlanner.projectSkills.length})</div>
      {#if activePlanner.projectSkills.length === 0}
        <p class="pc-inspector-note">Aucun Skill Projet actif sur ce projet.</p>
      {:else}
        <ul class="pc-skill-list">
          {#each activePlanner.projectSkills as pSkill (pSkill.projectSkillId)}
            {@const originLabel = pSkill.origin === 'human_decision' ? '◆ Humain' : pSkill.origin === 'topic_seed' ? 'Brief sujet' : 'Agent'}
            {@const scopeLabel = pSkill.scopeKind === 'project' ? 'projet' : `${pSkill.scopeKind}:${pSkill.scopeValue}`}
            <li class="pc-skill-row">
              <div class="pc-skill-head">
                <span class="pc-skill-name">{pSkill.title}</span>
                <span class="pc-chip">{scopeLabel}</span>
                <span class="pc-chip">{originLabel}</span>
              </div>
              {#if pSkill.rulesAdd.length > 0 || pSkill.rulesReplace.length > 0}
                <p class="pc-inspector-note">{[...pSkill.rulesAdd, ...pSkill.rulesReplace].slice(0, 2).join(' · ')}</p>
              {/if}
              {#if pSkill.promotedToNicheSkillId}
                <span class="pc-chip ok">Promu ✓</span>
              {:else}
                <button
                  type="button"
                  class="pc-btn"
                  disabled={locked || activePlanner.promotingSkillId === pSkill.projectSkillId}
                  onclick={() => void activePlanner.promoteProjectSkillToNiche(
                    pSkill.projectSkillId,
                    pSkill.scopeKind === 'project' ? (activePlanner.activeStep?.phase || 'assembly') : undefined,
                  )}
                >
                  Promouvoir vers la Chaîne
                </button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {:else if selectedStep}
      <h2 class="pc-inspector-title">{selectedStep.title}</h2>
      <div class="pc-inspector-meta">
        <span class="pc-chip">{selectedStep.phase}</span>
        <span class="pc-chip">{selectedStep.status}</span>
        <span class="pc-chip">{selectedStep.attemptCount}/{selectedStep.maxAttempts} essai(s)</span>
      </div>
      <p class="pc-inspector-note">{selectedStep.objective || 'Aucun objectif détaillé.'}</p>

      <button
        type="button"
        class="pc-btn primary block"
        onclick={() => activePlanner.openStepInStudio(selectedStep)}
      >
        <Icon name="play" size={12} /> Ouvrir dans le Studio
      </button>

      {#if effective}
        <div class="pc-inspector-section">Skill Effectif (Global → Chaîne → Projet)</div>
        {#if effective.globalHints.length > 0}
          <div class="pc-prov-row">
            {#each effective.globalHints as hint (hint.id)}
              <button
                type="button"
                class="pc-prov-badge g pc-prov-link"
                title={[hint.summary, hint.useWhen, hint.entryCommand ? `CLI : ${hint.entryCommand}` : '', hint.notWhen ? `Éviter si : ${hint.notWhen}` : ''].filter(Boolean).join(' — ')}
                onclick={() => void skillsHub.openGlobalSkill(hint.id)}
              >
                G · {hint.title}
              </button>
            {/each}
          </div>
        {/if}
        <ul class="pc-rule-list">
          {#each effective.rules as rule, index (`${rule.source}:${rule.sourceId}:${index}`)}
            {@const tag = rule.source === 'human_decision' ? '◆' : rule.source === 'niche' ? 'C' : 'P'}
            {@const cls = rule.source === 'human_decision' ? 'h' : rule.source === 'niche' ? 'c' : 'p'}
            <li class="pc-eff-rule">
              <span class="pc-prov-badge {cls}">{tag}</span>
              <span>{rule.text}</span>
            </li>
          {/each}
        </ul>
        {#if effective.allowedCommands.length > 0}
          <div class="pc-command">{effective.allowedCommands.join(' · ')}</div>
        {/if}
      {:else if appliedSkill}
        <div class="pc-inspector-section">Skill appliqué · {appliedSkill.title}</div>
        <ul class="pc-rule-list">
          {#each appliedSkill.rules as rule (rule)}
            <li>{rule}</li>
          {/each}
        </ul>
        {#if appliedSkill.allowedCommands.length > 0}
          <div class="pc-command">{appliedSkill.allowedCommands.join(' · ')}</div>
        {/if}
      {/if}

      <div class="pc-inspector-section">Actions Plan Vivant</div>
      <div class="pc-living-actions">
        {#if selectedStep.status === 'done' || selectedStep.status === 'skipped' || selectedStep.status === 'blocked'}
          {#if !reopenOpen}
            <button
              type="button"
              class="pc-btn block"
              disabled={locked}
              onclick={() => (reopenOpen = true)}
            >
              ↺ Rouvrir pour améliorer
            </button>
          {:else}
            <div class="pc-reopen-box">
              <input
                type="text"
                class="pc-reopen-input"
                bind:value={reopenReason}
                placeholder="Motif de reprise..."
              />
              <div class="pc-reopen-btns">
                <button
                  type="button"
                  class="pc-btn primary"
                  disabled={locked || activePlanner.reopeningStepId === selectedStep.stepKey}
                  onclick={async () => {
                    const ok = await activePlanner.reopenStep(selectedStep.stepKey, reopenReason);
                    if (ok) reopenOpen = false;
                  }}
                >
                  Confirmer la reprise
                </button>
                <button type="button" class="pc-btn" onclick={() => (reopenOpen = false)}>
                  Annuler
                </button>
              </div>
            </div>
          {/if}
        {/if}
        <button
          type="button"
          class="pc-btn block"
          disabled={locked || activePlanner.promotingStepId === selectedStep.stepKey}
          onclick={() => void activePlanner.promoteStepToTemplate(selectedStep.stepKey)}
        >
          Promouvoir dans le Gabarit Chaîne
        </button>
      </div>

      <div class="pc-inspector-section">Vérifications Rust</div>
      {#if checks.length === 0}
        <p class="pc-inspector-note">Aucune vérification mesurée pour l’instant.</p>
      {:else}
        <ul class="pc-check-list">
          {#each checks as check (check.kind + check.label + check.state)}
            <li
              class="pc-check-row"
              class:ok={check.state === 'ok'}
              class:ko={check.state === 'ko'}
              class:pending={check.state === 'pending'}
            >
              <span class="pc-check-icon">
                {check.state === 'ok' ? '✓' : check.state === 'ko' ? '✕' : '○'}
              </span>
              <span class="pc-check-label">{check.label || check.kind}</span>
              <span class="pc-check-value">{formatMeasured(check.measured)}</span>
              {#if check.message}
                <span class="pc-check-message">{check.message}</span>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      {#if selectedStep.artifactPaths.length > 0}
        <div class="pc-inspector-section">Artefacts</div>
        <ul class="pc-artifact-list">
          {#each selectedStep.artifactPaths as path (path)}
            <li>
              <button
                type="button"
                class="pc-artifact-btn"
                title="Copier le chemin"
                onclick={() => app.copyText(path, 'Chemin copié.')}
              >
                <Icon name="copy" size={11} />
                <span>{path}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}

      {#if stepReceipts.length > 0}
        <div class="pc-inspector-section">Journal des révisions &amp; reçus</div>
        <ul class="pc-receipt-list">
          {#each stepReceipts.slice(0, 6) as receipt (receipt.receiptId)}
            {@const tone = receipt.outcome === 'passed' ? 'ok' : receipt.outcome === 'failed' || receipt.outcome === 'escalated' ? 'ko' : 'warn'}
            {@const label = receipt.outcome === 'refined' ? 'Affiné' : receipt.outcome === 'reopened' ? '↺ Rouvert' : receipt.outcome}
            <li>
              <span class="pc-chip {tone}">{label}</span>
              <span class="pc-receipt-text">{receipt.summary || 'Sans résumé'}</span>
            </li>
          {/each}
        </ul>
      {/if}

      {#if selectedStep.status === 'waiting_human'}
        <div class="pc-inspector-section">Ton avis est attendu</div>
        {#if decision}
          <p class="pc-inspector-note">{decision.prompt}</p>
          <button
            type="button"
            class="pc-btn primary block"
            disabled={activePlanner.busy}
            onclick={() => void resolveQuick()}
          >
            Valider depuis l’inspecteur
          </button>
        {:else}
          <button
            type="button"
            class="pc-btn block"
            onclick={() => app.openWorkPanelTab('home')}
          >
            Ouvrir le Copilote
          </button>
        {/if}
      {/if}
    {/if}
  </div>
</aside>

<style>
/* ---------- Inspecteur ---------- */
.pc-inspector {
  position: absolute; right: 12px; top: 68px; bottom: 12px; z-index: 14; width: 336px;
  max-width: calc(100% - 24px); display: flex; flex-direction: column; overflow: hidden;
  border-radius: var(--radius-panel); border: 1px solid var(--border-strong);
  background: color-mix(in srgb, var(--bg-elevated) 90%, transparent);
  box-shadow: var(--shadow-floating); backdrop-filter: blur(18px);
}
.pc-inspector-head { display: flex; align-items: center; justify-content: space-between; padding: 9px 11px; border-bottom: 1px solid var(--border-subtle); }
.pc-inspector-eyebrow { font-size: 9.5px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: var(--text-muted); }
.pc-inspector-close {
  width: 22px; height: 22px; border: 1px solid var(--border-subtle); border-radius: var(--radius-sm);
  background: transparent; color: var(--text-muted); display: inline-flex; align-items: center;
  justify-content: center; cursor: pointer;
}
.pc-inspector-close:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
.pc-inspector-body { flex: 1; min-height: 0; overflow: auto; padding: 11px; display: flex; flex-direction: column; gap: 7px; }
.pc-inspector-title { margin: 0; font-size: 14px; font-weight: 650; color: var(--text-primary); }
.pc-inspector-note { margin: 0; font-size: 11px; line-height: 1.5; color: var(--text-secondary); }
.pc-inspector-meta { display: flex; flex-wrap: wrap; gap: 4px; }
.pc-inspector-section { margin-top: 6px; font-size: 9.5px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.07em; color: var(--text-muted); }
.pc-markers { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
.pc-marker {
  display: flex; flex-direction: column; gap: 1px; padding: 5px 7px; font-size: 9.5px;
  border-radius: var(--radius-sm); border: 1px solid var(--border-subtle); background: var(--bg-subtle);
  color: var(--text-muted);
}
.pc-marker b { font-size: 11px; color: var(--text-primary); font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pc-skill-list, .pc-rule-list, .pc-check-list, .pc-artifact-list, .pc-receipt-list {
  list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px;
}
.pc-skill-row {
  display: flex; flex-direction: column; align-items: stretch; gap: 4px; padding: 5px 7px;
  border-radius: var(--radius-sm); border: 1px solid var(--border-subtle); background: var(--bg-surface);
}
.pc-skill-name { font-size: 10.5px; color: var(--text-primary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pc-rule-list li:not(.pc-eff-rule) { font-size: 10.5px; color: var(--text-secondary); padding-left: 10px; position: relative; line-height: 1.4; }
.pc-rule-list li:not(.pc-eff-rule)::before { content: '•'; position: absolute; left: 2px; color: var(--accent); }
.pc-rule-list li.pc-eff-rule { padding-left: 0; font-size: 10.5px; color: var(--text-secondary); line-height: 1.4; }
.pc-check-row {
  display: grid; grid-template-columns: 14px 1fr auto; gap: 3px 6px; align-items: center;
  padding: 4px 6px; border-radius: var(--radius-sm); border: 1px solid var(--border-subtle);
  background: var(--bg-subtle); font-size: 10px;
}
.pc-check-row.ok .pc-check-icon { color: var(--success); }
.pc-check-row.ko .pc-check-icon { color: var(--error); }
.pc-check-row.pending { border-style: dashed; opacity: 0.72; }
.pc-check-row.pending .pc-check-icon { color: var(--text-muted); }
.pc-check-label { color: var(--text-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pc-check-value {
  font-family: var(--font-mono); font-size: 9px; color: var(--text-muted); max-width: 110px;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.pc-check-message { grid-column: 2 / -1; font-size: 9px; color: var(--text-muted); }
.pc-artifact-btn {
  display: flex; align-items: center; gap: 5px; width: 100%; padding: 4px 6px; text-align: left;
  border-radius: var(--radius-sm); border: 1px solid var(--border-subtle); background: var(--bg-code);
  color: var(--text-secondary); font-family: var(--font-mono); font-size: 9.5px; cursor: pointer;
}
.pc-artifact-btn span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pc-artifact-btn:hover { border-color: var(--accent-stroke); color: var(--text-primary); }
.pc-receipt-list li { display: flex; align-items: center; gap: 6px; font-size: 10px; color: var(--text-secondary); }
.pc-receipt-text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .pc-prov-link {
    cursor: pointer;
    font: inherit;
  }
  .pc-prov-link:hover {
    border-color: var(--accent-stroke);
  }
</style>
