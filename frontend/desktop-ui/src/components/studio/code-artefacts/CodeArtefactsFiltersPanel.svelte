<script lang="ts">
  import { ARTIFACT_CATEGORIES, ARTIFACT_KINDS, ARTIFACT_ROLES, type ArtifactCategory, type ArtifactKindFilter } from '../../../lib/codeArtefactsTypes';
  import { codeArtefacts, artifactKindOf } from '../../../lib/codeArtefactsStore.svelte';
  const s = codeArtefacts;
  let kindCounts = $derived.by(() => {
    const counts: Record<ArtifactKindFilter, number> = { all: s.snapshot?.artifacts.length ?? 0, directories: 0, code: 0, audio: 0, visuals: 0, other: 0 };
    for (const a of s.snapshot?.artifacts ?? []) counts[artifactKindOf(a)]++;
    return counts;
  });
</script>

<div class="ca-panel ca-filters">
  <div class="ca-eyebrow">CYCLE DE VIE</div>
  <nav class="ca-filter-list" aria-label="Filtres de cycle de vie">
    {#each ARTIFACT_CATEGORIES as item (item.id)}
      <button class:active={s.category === item.id} onclick={() => (s.category = item.id as ArtifactCategory)}>
        <span>{item.label}</span><b>{s.countsByCategory[item.id]}</b>
      </button>
    {/each}
  </nav>
  <div class="ca-eyebrow ca-kind-title">TYPE D’ÉLÉMENT</div>
  <nav class="ca-filter-list" aria-label="Type d’élément">
    {#each ARTIFACT_KINDS as item (item.id)}
      {#if item.id === 'all' || kindCounts[item.id] > 0 || s.kindFilter === item.id}
        <button class:active={s.kindFilter === item.id} onclick={() => (s.kindFilter = item.id)}>
          <span>{item.label}</span><b>{kindCounts[item.id]}</b>
        </button>
      {/if}
    {/each}
  </nav>
  <label class="ca-check"><input type="checkbox" bind:checked={s.hideProtected} /> Masquer les protégés <b>{s.snapshot?.artifacts.filter((a) => !a.purgeable).length ?? 0}</b></label>
  <label class="ca-eyebrow ca-role-label" for="ca-role">RÔLE CRÉATIF</label>
  <select id="ca-role" class="ca-select" bind:value={s.roleFilter}>
    <option value="all">Tous les rôles</option>
    {#each ARTIFACT_ROLES as role}<option value={role.id}>{role.label}</option>{/each}
  </select>
  <div class="ca-filter-note">Sources : Médias · Runners : Scripts agents. Cliquez sur une zone à droite pour filtrer.</div>
</div>
