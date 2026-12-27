<script lang="ts">
  import { production } from '../../lib/production.svelte';

  const recipe = $derived(production.selectedRecipe);
  const blockers = $derived(production.blockers);
  const ready = $derived(production.readyToBuild);
</script>

{#if recipe}
  <div class="prod-step">
    <div class="panel-card">
      <div class="panel-eyebrow">PROFIL SÉLECTIONNÉ · {recipe.title} v{recipe.version}</div>
      <h2 class="panel-h2">Brief de production</h2>
      <p class="prod-help">{recipe.summary}</p>

      <label class="prod-field-label" for="prod-brief-input">
        RÉSULTAT ATTENDU · OBLIGATOIRE
      </label>
      <textarea
        id="prod-brief-input"
        class="prod-textarea"
        rows={7}
        placeholder="Décris ce que le public doit apprendre, comprendre ou voir."
        value={production.brief}
        oninput={(e) => (production.brief = (e.currentTarget as HTMLTextAreaElement).value)}
      ></textarea>
      <div class="prod-field-note">
        Ce brief est enregistré dans le RunPlan et strictement lié au projectId actif.
      </div>
    </div>

    <div class="panel-card">
      <div class="panel-eyebrow">SOURCES NÉCESSAIRES</div>
      {#if recipe.inputs.length === 0}
        <p class="prod-help">Aucune source requise</p>
      {:else}
        <div class="prod-inputs-list">
          {#each recipe.inputs as inp (inp.key)}
            <div class="prod-input-item">
              <div class="prod-input-head">
                <span class="prod-input-label">{inp.label}</span>
                {#if inp.required}
                  <span class="prod-tag required">Obligatoire</span>
                {:else if inp.agent_can_create}
                  <span class="prod-tag optional">Facultative · l’agent peut la créer</span>
                {:else}
                  <span class="prod-tag optional">Facultative</span>
                {/if}
              </div>

              {#if inp.kind === 'text'}
                <textarea
                  class="prod-textarea"
                  rows={3}
                  value={production.inputValues[inp.key] ?? ''}
                  oninput={(e) =>
                    production.setInputValue(inp.key, (e.currentTarget as HTMLTextAreaElement).value)}
                ></textarea>
              {:else}
                <input
                  type="text"
                  class="prod-input"
                  placeholder={inp.kind === 'directory'
                    ? 'Chemin vers un dossier local…'
                    : 'Chemin vers un fichier ou dossier local…'}
                  value={production.inputValues[inp.key] ?? ''}
                  oninput={(e) =>
                    production.setInputValue(inp.key, (e.currentTarget as HTMLInputElement).value)}
                />
                <div class="prod-field-note">
                  L’existence du chemin sur disque sera vérifiée au moment de construire le plan.
                </div>
              {/if}

              {#if inp.description}
                <div class="prod-input-desc">{inp.description}</div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}

      <div class="prod-readiness">
        <div class="panel-eyebrow">CONTRÔLE DES SOURCES</div>
        {#if ready}
          <div class="prod-status ok">
            Projet exact, brief et champs de sources renseignés.
          </div>
        {:else}
          <ul class="prod-blockers">
            {#each blockers as blocker}
              <li class="prod-status warn">À compléter · {blocker}</li>
            {/each}
          </ul>
        {/if}
      </div>
    </div>

    <div class="panel-card prod-build-card">
      <div>
        <div class="panel-eyebrow">{ready ? 'PRÊT À CONSTRUIRE' : 'PLAN BLOQUÉ'}</div>
        <div class="prod-muted">
          {ready
            ? 'Toutes les conditions sont réunies pour générer et persister le RunPlan.'
            : 'Complète les éléments manquants ci-dessus avant de construire le plan.'}
        </div>
      </div>
      <button
        class="btn primary"
        disabled={!ready || production.busy}
        onclick={() => void production.createPlan()}
      >
        {production.busy ? 'Construction…' : 'Construire et enregistrer le plan'}
      </button>
    </div>
  </div>
{/if}

<style>
  .prod-step {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .prod-help {
    margin: 4px 0 12px;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .prod-field-label {
    display: block;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    margin-bottom: 6px;
  }
  .prod-textarea,
  .prod-input {
    width: 100%;
    box-sizing: border-box;
    background: var(--bg-elevated);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 10px;
    font: inherit;
    font-size: 13px;
  }
  .prod-field-note {
    margin-top: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .prod-inputs-list {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 10px;
  }
  .prod-input-item {
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }
  .prod-input-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .prod-input-label {
    font-weight: 600;
    font-size: 13px;
  }
  .prod-tag {
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--border);
  }
  .prod-tag.required {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .prod-tag.optional {
    color: var(--text-muted);
  }
  .prod-input-desc {
    margin-top: 6px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .prod-readiness {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
  .prod-blockers {
    margin: 6px 0 0;
    padding-left: 16px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .prod-status {
    margin-top: 6px;
    font-size: 12.5px;
  }
  .prod-status.ok {
    color: #3fb950;
  }
  .prod-status.warn {
    color: #d29922;
  }
  .prod-build-card {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .prod-muted {
    font-size: 12.5px;
    color: var(--text-muted);
    margin-top: 4px;
  }
</style>
