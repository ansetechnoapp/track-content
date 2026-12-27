<script lang="ts">
  import { studio } from '../../lib/studio.svelte';
  import { studioX7 } from '../../lib/studio/studioX7.svelte';

  $effect(() => {
    const _cid = studio.activeComp?.composition_id;
    studioX7.retentionReport = null;
  });
</script>

<section class="ret-card">
  <div class="ret-head">
    <h4 class="ret-title">Rétention & Monétisation</h4>
    <button
      type="button"
      class="ret-btn"
      disabled={studioX7.busy}
      onclick={() => void studioX7.auditRetention()}
    >
      {studioX7.busy ? 'Audit…' : 'Auditer la rétention'}
    </button>
  </div>

  {#if studioX7.lastError}
    <div class="ret-error">{studioX7.lastError}</div>
  {/if}
  {#if studioX7.retentionReport}
    <div class="ret-score-row">
      <span class="ret-score">{studioX7.retentionReport.retentionScore}/100</span>
      <span class="ret-verdict">{studioX7.retentionReport.verdict}</span>
    </div>
    <div class="ret-bars">
      <div class="ret-bar"><span>Hook</span><span>{studioX7.retentionReport.hookScore}%</span></div>
      <div class="ret-bar"><span>Rythme</span><span>{studioX7.retentionReport.pacingScore}%</span></div>
      <div class="ret-bar"><span>Audio</span><span>{studioX7.retentionReport.audioScore}%</span></div>
      <div class="ret-bar"><span>Légendes</span><span>{studioX7.retentionReport.captionsScore}%</span></div>
      <div class="ret-bar"><span>Droits</span><span>{studioX7.retentionReport.monetizationScore}/100</span></div>
    </div>
    {#if studioX7.retentionReport.hotspots.length > 0}
      <ul class="ret-hotspots">
        {#each studioX7.retentionReport.hotspots as h}
          <li>
            <button type="button" class="ret-hotspot-btn" onclick={() => studio.seek(h.startUs)}>
              [{h.severity}] {h.message}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  .ret-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12px;
  }
  .ret-error {
    color: var(--error);
    font-size: 11px;
  }
  .ret-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .ret-title {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
  }
  .ret-btn {
    padding: 4px 8px;
    border-radius: 6px;
    border: 1px solid var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .ret-score-row {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .ret-score {
    font-size: 18px;
    font-weight: 700;
    color: var(--accent);
  }
  .ret-verdict {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .ret-bars {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 4px;
    font-size: 10px;
    color: var(--text-secondary);
  }
  .ret-bar {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 4px;
    border-radius: 4px;
    background: var(--bg-elevated);
  }
  .ret-hotspots {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .ret-hotspot-btn {
    width: 100%;
    text-align: left;
    padding: 4px 6px;
    border-radius: 4px;
    border: none;
    background: var(--bg-elevated);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }
</style>
