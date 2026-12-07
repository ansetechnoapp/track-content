<script lang="ts">
  import { scriptsStore } from '../../../lib/scripts.svelte';
  import type { AgentScriptInputDef } from '../../../lib/types';

  interface Props {
    compact: boolean;
  }

  let { compact }: Props = $props();

  const def = $derived(scriptsStore.selectedScript);

  function isLockedInput(inp: AgentScriptInputDef): boolean {
    if (!def) return false;
    if (inp.id === 'projectId') return true;
    if (def.id.startsWith('capcut.caption-conversion-') && inp.id === 'draftId') return true;
    if (
      def.id.startsWith('video.motion-template-') &&
      inp.id === 'requestPath' &&
      Boolean(scriptsStore.inputs.requestPath)
    ) {
      return true;
    }
    return false;
  }

  function lockedValue(inp: AgentScriptInputDef): string {
    if (inp.id === 'projectId') return scriptsStore.activeProjectId;
    if (inp.id === 'draftId') return scriptsStore.activeDraftId || scriptsStore.inputs.draftId || '';
    return scriptsStore.inputs[inp.id] ?? '';
  }

  function isPathInput(inp: AgentScriptInputDef): { isPath: boolean; directory: boolean } {
    const t = (inp.type || '').toLowerCase();
    const id = inp.id.toLowerCase();
    if (t === 'directory' || t === 'folder' || id.endsWith('dir') || id.endsWith('folder') || id.endsWith('directory')) {
      return { isPath: true, directory: true };
    }
    if (t === 'file' || t === 'path' || id.endsWith('path') || id.endsWith('file')) {
      return { isPath: true, directory: false };
    }
    return { isPath: false, directory: false };
  }

  function numberError(inp: AgentScriptInputDef, raw: string): string | null {
    if (inp.type !== 'number' || !raw.trim()) return null;
    const n = Number(raw);
    if (!Number.isFinite(n)) return 'Nombre invalide';
    if (inp.integer && !Number.isInteger(n)) return 'Entier requis';
    if (inp.minimum !== undefined && n < inp.minimum) return `Min ${inp.minimum}`;
    if (inp.maximum !== undefined && n > inp.maximum) return `Max ${inp.maximum}`;
    return null;
  }

  const missingRequired = $derived.by(() => {
    if (!def?.inputs) return [] as string[];
    const missing: string[] = [];
    for (const inp of def.inputs) {
      if (!inp.required || inp.hidden || isLockedInput(inp)) continue;
      if (!(scriptsStore.inputs[inp.id] ?? '').trim()) {
        missing.push(inp.label || inp.id);
      }
    }
    return missing;
  });

  const invalidNumbers = $derived.by(() => {
    if (!def?.inputs) return [] as string[];
    const bad: string[] = [];
    for (const inp of def.inputs) {
      const err = numberError(inp, scriptsStore.inputs[inp.id] ?? '');
      if (err) bad.push(`${inp.label || inp.id} (${err})`);
    }
    return bad;
  });

  const planOk = $derived(scriptsStore.planMatchesSelection());
  const requiresApproval = $derived(
    Boolean(scriptsStore.plan?.requires_human_approval ?? def?.requires_human_approval),
  );
  const isTemplate = $derived(def?.type === 'template');
</script>

<div class="as-inspector">
  {#if !def}
    <div class="empty-box">Sélectionnez une action dans le catalogue pour la configurer.</div>
  {:else}
    <div class="panel-card as-ins-head">
      <div class="as-ins-meta sec">
        <span class="mono">{(def.type || 'task').toUpperCase()} · {def.family || 'général'} · {def.id}</span>
        <span>Projet · <strong class="mono">{scriptsStore.activeProjectId}</strong></span>
        <span class="badge" class:err={def.risk === 'render'} class:warn={def.risk === 'write'}>
          {def.risk || 'read'}
        </span>
      </div>
      <h2 class="as-ins-title">{def.name || def.id}</h2>
      {#if def.description}
        <p class="sec">{def.description}</p>
      {/if}
      <div class="as-ins-specs sec">
        {#if def.agentRole}<span>Rôle · {def.agentRole}</span>{/if}
        {#if def.estimatedDurationSeconds}<span>Durée · {def.estimatedDurationSeconds} s</span>{/if}
        {#if def.resources}
          <span>
            Ressources · {def.resources.memoryMb ?? 0} Mio · {def.resources.threads ?? 1} thread(s)
          </span>
        {/if}
        {#if def.resources?.locks?.length}
          <span>Verrous · {def.resources.locks.join(', ')}</span>
        {/if}
      </div>

      {#if def.executionDisabledReason}
        <div class="as-banner warn">{def.executionDisabledReason}</div>
      {/if}
    </div>

    <div class="panel-card as-ins-form">
      <h3>Paramètres</h3>
      {#if !def.inputs || def.inputs.length === 0}
        <div class="sec">Aucun paramètre requis pour cette action.</div>
      {:else}
        <div class="as-fields">
          {#each def.inputs as inp (inp.id)}
            {#if inp.hidden}
              <div class="as-hidden-field sec">
                {inp.label || inp.id} · lié par Desktop
              </div>
            {:else if isLockedInput(inp)}
              <div class="as-field">
                <span class="as-field-label">{inp.label || inp.id} <em class="sec">(verrouillé Desktop)</em></span>
                <input class="as-input mono" type="text" readonly value={lockedValue(inp)} />
              </div>
            {:else}
              {@const val = scriptsStore.inputs[inp.id] ?? ''}
              {@const pathInfo = isPathInput(inp)}
              {@const numErr = numberError(inp, val)}
              <div class="as-field">
                <span class="as-field-label">
                  {inp.label || inp.id}
                  {#if inp.required}<span class="req">*</span>{/if}
                </span>

                {#if inp.choices && inp.choices.length > 0}
                  <select
                    class="as-input"
                    value={val}
                    onchange={(e) => scriptsStore.setInput(inp.id, (e.currentTarget as HTMLSelectElement).value)}
                  >
                    <option value="">-- Choisir --</option>
                    {#each inp.choices as ch (ch)}
                      <option value={ch}>{ch}</option>
                    {/each}
                  </select>
                {:else if inp.type === 'number'}
                  <input
                    class="as-input"
                    type="number"
                    step={inp.step ?? (inp.integer ? 1 : 'any')}
                    min={inp.minimum}
                    max={inp.maximum}
                    placeholder={inp.placeholder || ''}
                    value={val}
                    oninput={(e) => scriptsStore.setInput(inp.id, (e.currentTarget as HTMLInputElement).value)}
                  />
                  {#if numErr}<span class="as-field-err">{numErr}</span>{/if}
                {:else if inp.type === 'textarea' || inp.type === 'multiline'}
                  <textarea
                    class="as-input"
                    rows="3"
                    placeholder={inp.placeholder || ''}
                    value={val}
                    oninput={(e) => scriptsStore.setInput(inp.id, (e.currentTarget as HTMLTextAreaElement).value)}
                  ></textarea>
                {:else}
                  <div class="as-input-row">
                    <input
                      class="as-input"
                      type="text"
                      placeholder={inp.placeholder || ''}
                      value={val}
                      oninput={(e) => scriptsStore.setInput(inp.id, (e.currentTarget as HTMLInputElement).value)}
                    />
                    {#if pathInfo.isPath}
                      <button
                        class="btn"
                        type="button"
                        onclick={() => void scriptsStore.pickPath(inp.id, pathInfo.directory)}
                      >
                        Parcourir…
                      </button>
                    {/if}
                  </div>
                {/if}
              </div>
            {/if}
          {/each}
        </div>
      {/if}

      {#if def.outputs && def.outputs.length > 0}
        {#if compact}
          <details class="as-outputs-details">
            <summary class="sec">Sorties déclarées ({def.outputs.length})</summary>
            <ul class="sec">
              {#each def.outputs as out (out)}
                <li class="mono">{out}</li>
              {/each}
            </ul>
          </details>
        {:else}
          <div class="as-outputs">
            <div class="sec">Sorties déclarées :</div>
            <div class="as-outputs-list">
              {#each def.outputs as out (out)}
                <span class="badge mono">{out}</span>
              {/each}
            </div>
          </div>
        {/if}
      {/if}

      {#if missingRequired.length > 0}
        <div class="as-banner warn">À renseigner : {missingRequired.join(', ')}</div>
      {/if}
      {#if invalidNumbers.length > 0}
        <div class="as-banner err">Valeurs numériques invalides : {invalidNumbers.join(', ')}</div>
      {/if}

      <div class="as-preflight-bar">
        <button
          class="btn primary"
          disabled={scriptsStore.planPending ||
            Boolean(def.executionDisabledReason) ||
            missingRequired.length > 0 ||
            invalidNumbers.length > 0}
          onclick={() => void scriptsStore.runPreflight()}
        >
          {#if scriptsStore.planPending}
            Précontrôle en cours…
          {:else if planOk}
            Refaire le précontrôle
          {:else}
            Précontrôler le plan
          {/if}
        </button>
      </div>
    </div>

    {#if scriptsStore.plan}
      <div class="panel-card as-plan-box">
        <div class="as-plan-head">
          <h3>Plan résolu</h3>
          <span class="badge" class:success={planOk} class:warn={!planOk}>
            {planOk ? 'Paramètres et projet concordent' : 'Plan à refaire'}
          </span>
          <span class="badge" class:warn={requiresApproval}>
            {requiresApproval ? 'Approbation humaine requise' : 'Lecture ou simulation directe'}
          </span>
        </div>

        {#if scriptsStore.plan.resolved_commands}
          <details open={!compact}>
            <summary class="sec">Commande exacte ({scriptsStore.plan.resolved_commands.length})</summary>
            <pre class="as-pre">{JSON.stringify(scriptsStore.plan.resolved_commands, null, 2)}</pre>
          </details>
        {/if}

        {#if scriptsStore.plan.resolved_inputs}
          <details>
            <summary class="sec">Paramètres exacts transmis au précontrôle</summary>
            <pre class="as-pre">{JSON.stringify(scriptsStore.plan.resolved_inputs, null, 2)}</pre>
          </details>
        {/if}

        {#if scriptsStore.plan.checks}
          <details>
            <summary class="sec">Contrôles · {scriptsStore.plan.checks.length}</summary>
            <pre class="as-pre">{JSON.stringify(scriptsStore.plan.checks, null, 2)}</pre>
          </details>
        {/if}

        {#if scriptsStore.plan.actions}
          <details>
            <summary class="sec">Actions prévues</summary>
            <pre class="as-pre">{JSON.stringify(scriptsStore.plan.actions, null, 2)}</pre>
          </details>
        {/if}

        {#if planOk && !def.executionDisabledReason}
          <div class="as-run-actions">
            {#if isTemplate}
              <div class="sec">Modèle consultatif : exécution réelle désactivée, simulation uniquement.</div>
              <button
                class="btn primary"
                disabled={scriptsStore.runPending}
                onclick={() => void scriptsStore.executePlan(true)}
              >
                Simuler le plan (Dry-run)
              </button>
            {:else if requiresApproval}
              <label class="as-confirm-check">
                <input
                  type="checkbox"
                  checked={scriptsStore.writeConfirmed}
                  onchange={(e) =>
                    (scriptsStore.writeConfirmed = (e.currentTarget as HTMLInputElement).checked)}
                />
                <span>J’autorise cette écriture ou ce rendu sur le projet actif.</span>
              </label>
              <div class="as-btn-row">
                <button
                  class="btn primary"
                  disabled={!scriptsStore.writeConfirmed || scriptsStore.runPending}
                  onclick={() => void scriptsStore.executePlan(false)}
                >
                  {scriptsStore.runPending ? 'Lancement…' : 'Confirmer et exécuter'}
                </button>
                <button
                  class="btn"
                  disabled={scriptsStore.runPending}
                  onclick={() => void scriptsStore.executePlan(true)}
                >
                  Simuler (Dry-run)
                </button>
              </div>
            {:else}
              <div class="as-btn-row">
                <button
                  class="btn primary"
                  disabled={scriptsStore.runPending}
                  onclick={() => void scriptsStore.executePlan(false)}
                >
                  {scriptsStore.runPending ? 'Lancement…' : 'Exécuter cette action'}
                </button>
                <button
                  class="btn"
                  disabled={scriptsStore.runPending}
                  onclick={() => void scriptsStore.executePlan(true)}
                >
                  Simuler (Dry-run)
                </button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .as-inspector {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .as-ins-head,
  .as-ins-form,
  .as-plan-box {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .as-ins-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
    font-size: 11px;
  }
  .as-ins-title {
    margin: 0;
    font-size: 16px;
  }
  .as-ins-specs {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    font-size: 12px;
  }
  .as-fields {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .as-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .as-field-label {
    font-size: 12px;
    font-weight: 500;
  }
  .req {
    color: #ff7b72;
  }
  .as-input-row {
    display: flex;
    gap: 6px;
  }
  .as-input {
    width: 100%;
    background: var(--surface-2, #1b1f27);
    color: var(--text, #e6edf3);
    border: 1px solid var(--border, #2b3240);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 12px;
  }
  .as-field-err {
    color: #ff7b72;
    font-size: 11px;
  }
  .as-outputs-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 4px;
  }
  .as-plan-head {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-pre {
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--border, #2b3240);
    border-radius: 6px;
    padding: 8px;
    font-size: 11px;
    overflow-x: auto;
    max-height: 220px;
  }
  .as-confirm-check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    cursor: pointer;
  }
  .as-btn-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-banner {
    padding: 7px 10px;
    border-radius: 6px;
    font-size: 12px;
  }
  .as-banner.warn {
    background: rgba(210, 153, 34, 0.14);
    border: 1px solid rgba(210, 153, 34, 0.4);
    color: #e3b341;
  }
  .as-banner.err {
    background: rgba(248, 81, 73, 0.14);
    border: 1px solid rgba(248, 81, 73, 0.4);
    color: #ff7b72;
  }
</style>
