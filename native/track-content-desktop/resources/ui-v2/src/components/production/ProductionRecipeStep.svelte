<script lang="ts">
  import { production } from '../../lib/production.svelte';

  const selected = $derived(production.selectedRecipe);
</script>

<div class="prod-step">
  <div class="panel-card">
    <div class="panel-eyebrow">CHOISIR UN PROFIL NATIF</div>
    <p class="prod-help">
      Sélectionne la recette qui correspond à ton sujet. Le clic sur un profil réinitialise le plan courant.
    </p>

    <div class="prod-table-wrap">
      <table class="prod-table">
        <thead>
          <tr>
            <th class="col-idx"> </th>
            <th>PROFIL</th>
            <th>FAMILLE</th>
            <th>RÉSUMÉ</th>
          </tr>
        </thead>
        <tbody>
          {#each production.recipes as recipe, idx (recipe.id)}
            <tr
              class:selected={idx === production.selectedRecipeIndex}
              onclick={() => production.selectRecipe(idx)}
            >
              <td class="col-idx mono">{String(idx + 1).padStart(2, '0')}</td>
              <td class="col-title">{recipe.title}</td>
              <td class="col-family">{recipe.approach || recipe.mediaModeLabel}</td>
              <td class="col-summary">{recipe.summary}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>

  {#if selected}
    <div class="panel-card">
      <div class="prod-card-head">
        <div>
          <div class="panel-eyebrow">PROFIL SÉLECTIONNÉ</div>
          <h2 class="panel-h2">{selected.title}</h2>
        </div>
        <span class="prod-badge mono">Version {selected.version}</span>
      </div>
      <p class="prod-summary">{selected.summary}</p>

      <div class="prod-meta-grid">
        <div class="prod-meta-box">
          <div class="panel-eyebrow">APPROCHE</div>
          <div class="prod-meta-val">{selected.approach}</div>
        </div>
        <div class="prod-meta-box">
          <div class="panel-eyebrow">RÈGLE DES SOURCES</div>
          <div class="prod-meta-val">{selected.mediaModeLabel}</div>
        </div>
        <div class="prod-meta-box">
          <div class="panel-eyebrow">PRÉPARATION</div>
          <div class="prod-meta-val">
            {selected.tasksCount} étape(s) · {selected.requiredCount} source(s) requise(s)
          </div>
        </div>
      </div>

      <div class="prod-card-foot">
        <span class="prod-muted">Catalogue natif · {selected.id}</span>
        <button class="btn primary" onclick={() => production.setStage(1)}>
          Continuer vers le brief
        </button>
      </div>
    </div>
  {/if}
</div>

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
  .prod-table-wrap {
    overflow-x: auto;
  }
  .prod-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  .prod-table th {
    text-align: left;
    font-size: 10.5px;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
  }
  .prod-table td {
    padding: 9px 10px;
    border-bottom: 1px solid var(--border-subtle, var(--border));
    vertical-align: top;
  }
  .prod-table tbody tr {
    cursor: pointer;
    transition: background 120ms ease;
  }
  .prod-table tbody tr:hover {
    background: var(--bg-hover);
  }
  .prod-table tbody tr.selected {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .col-idx {
    width: 36px;
    color: var(--text-muted);
  }
  .col-title {
    font-weight: 600;
    white-space: nowrap;
  }
  .col-family {
    color: var(--text-secondary);
  }
  .prod-card-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }
  .prod-badge {
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }
  .prod-summary {
    margin: 8px 0 14px;
    font-size: 13px;
    line-height: 1.45;
  }
  .prod-meta-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin-bottom: 14px;
  }
  .prod-meta-box {
    padding: 10px;
    border-radius: 8px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }
  .prod-meta-val {
    margin-top: 4px;
    font-size: 12.5px;
    font-weight: 500;
  }
  .prod-card-foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  .prod-muted {
    font-size: 12px;
    color: var(--text-muted);
  }
  @media (max-width: 780px) {
    .prod-meta-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
