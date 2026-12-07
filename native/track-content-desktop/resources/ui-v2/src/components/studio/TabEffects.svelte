<script lang="ts">
  import { studio } from '../../lib/studio.svelte';

  const effects = $derived(studio.data?.effects ?? []);

  const selectedVisualClip = $derived.by(() => {
    const clipId = studio.selectedClipId;
    if (!clipId) return null;
    const clip = studio.allClips.find((c) => c.clipId === clipId);
    if (!clip) return null;
    if (clip.kind === 'video' || clip.kind === 'image' || clip.kind === 'text' || clip.kind === 'graphic') {
      return clip;
    }
    return null;
  });

  const selectedTrackLocked = $derived.by(() => {
    const clip = selectedVisualClip;
    if (!clip || !studio.activeComp) return false;
    return studio.activeComp.tracks.find((t) => t.track_id === clip.trackId)?.locked ?? false;
  });

  const targetKindLabel = $derived.by(() => {
    switch (selectedVisualClip?.kind) {
      case 'video': return 'CLIP VIDÉO · CIBLE ACTIVE';
      case 'image': return 'CLIP IMAGE · CIBLE ACTIVE';
      case 'text': return 'CALQUE TEXTE · CIBLE ACTIVE';
      case 'graphic': return 'ÉLÉMENT GRAPHIQUE · CIBLE ACTIVE';
      default: return '';
    }
  });

  const selectedClipEffects = $derived.by(() => {
    const clipId = selectedVisualClip?.clipId;
    if (!clipId || !studio.activeComp?.clip_effects) return new Set<string>();
    const list = studio.activeComp.clip_effects[clipId] ?? [];
    return new Set(list.filter((e) => e.enabled).map((e) => e.kind));
  });

  const filtered = $derived.by(() => {
    const q = studio.effectSearch.trim().toLowerCase();
    return effects.filter((ef) => {
      if (studio.effectCategory !== 'all' && !ef.category.toLowerCase().includes(studio.effectCategory)) {
        return false;
      }
      if (q && !ef.label.toLowerCase().includes(q) && !ef.description.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  });

  function startDragEffect(event: DragEvent, kind: string): void {
    if (!studio.activeComp || !event.dataTransfer) return;
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData('application/x-tc-effect', kind);
  }
</script>

<div class="effects-wrap">
  <div class="eff-header">
    <div class="eff-eyebrow">EFFETS VIDÉO · {effects.length}</div>
    <div class="eff-subtitle">Glisse ou clique un effet pour tout clip visuel.</div>
  </div>

  {#if selectedVisualClip}
    <div class="eff-target-banner" class:locked={selectedTrackLocked}>
      <div class="eff-target-head">
        <span class="eff-dot" class:locked={selectedTrackLocked}></span>
        <span class="eff-target-kind">{targetKindLabel}</span>
      </div>
      <div class="eff-target-detail">
        {(selectedVisualClip.startUs / 1_000_000).toFixed(1)}s → {((selectedVisualClip.startUs + selectedVisualClip.durationUs) / 1_000_000).toFixed(1)}s · {selectedVisualClip.label}
      </div>
      {#if selectedTrackLocked}
        <div class="eff-target-warn">Piste verrouillée : déverrouille-la avant d'ajouter un effet.</div>
      {/if}
    </div>
  {:else if studio.selectedClipId}
    <div class="eff-hint">Sélectionne un clip vidéo, image, texte ou graphique dans la timeline.</div>
  {:else}
    <div class="eff-hint">Sélectionne un clip ou glisse un effet directement sur la timeline / le lecteur.</div>
  {/if}

  <input
    class="text-input"
    style="height:26px;"
    placeholder="Rechercher un effet"
    bind:value={studio.effectSearch}
  />

  <div class="eff-cats">
    {#each [
      ['all', 'Tous'],
      ['couleur', 'Couleur'],
      ['flou', 'Flou'],
      ['ombre', 'Ombre & lueur'],
    ] as [key, label]}
      <button
        class="eff-pill"
        class:active={studio.effectCategory === key}
        onclick={() => (studio.effectCategory = key)}
      >
        {label}
      </button>
    {/each}
  </div>

  {#if filtered.length === 0}
    <div class="empty-box">Aucun effet ne correspond à ce filtre.</div>
  {:else}
    <div class="eff-grid">
      {#each filtered as ef (ef.kind)}
        {@const active = selectedClipEffects.has(ef.kind)}
        <button
          type="button"
          class="eff-tile"
          class:active
          draggable={Boolean(studio.activeComp)}
          ondragstart={(e) => startDragEffect(e, ef.kind)}
          onclick={() => void studio.toggleEffectOnClip(ef.kind)}
          title={`${ef.label} (${ef.category} · intensité réglable) — ${ef.description}`}
        >
          <div class="eff-thumb">
            <svg viewBox="0 0 64 64" class="eff-thumb-svg" aria-hidden="true">
              <rect x="0" y="0" width="64" height="64" rx="6" fill="#13161d" />
              {#if ef.kind === 'grayscale'}
                <rect x="9" y="9" width="46" height="46" rx="4" fill="#323232" />
                <rect x="9" y="9" width="23" height="46" rx="4" fill="#aaaaaa" />
                <circle cx="32" cy="32" r="10" fill="#6e6e6e" stroke="#dcdcdc" stroke-width="1.2" />
              {:else if ef.kind === 'sepia'}
                <rect x="9" y="9" width="46" height="46" rx="4" fill="#3c2a1c" />
                <circle cx="42" cy="21" r="7" fill="#e6b464" />
                <rect x="9" y="34" width="46" height="21" rx="3" fill="#c19c67" />
              {:else if ef.kind === 'gaussian_blur'}
                <rect x="9" y="9" width="46" height="46" rx="4" fill="#1e2a2e" />
                <circle cx="32" cy="32" r="15" fill="rgba(109, 155, 161, 0.25)" />
                <circle cx="32" cy="32" r="10" fill="rgba(109, 155, 161, 0.55)" />
                <circle cx="32" cy="32" r="5" fill="#dcf0f5" />
              {:else if ef.kind === 'drop_shadow'}
                <rect x="16" y="17" width="38" height="38" rx="4" fill="rgba(35, 42, 54, 0.9)" />
                <rect x="12" y="12" width="38" height="38" rx="4" fill="#cbd5e1" />
              {:else if ef.kind === 'glow'}
                <rect x="9" y="9" width="46" height="46" rx="4" fill="#0f172a" />
                <circle cx="32" cy="32" r="14" fill="rgba(120, 210, 255, 0.32)" />
                <circle cx="32" cy="32" r="8" fill="#78d2ff" />
              {:else if ef.kind === 'color_adjust'}
                <rect x="9" y="9" width="46" height="46" rx="4" fill="#1e2230" />
                <circle cx="27" cy="32" r="8.5" fill="#38bdf8" />
                <circle cx="37" cy="32" r="8.5" fill="#f59e0b" fill-opacity="0.9" />
              {:else}
                <rect x="9" y="9" width="46" height="46" rx="4" fill="#181820" />
                <circle cx="32" cy="32" r="11" fill="#94a3b8" />
              {/if}
            </svg>
            {#if active}<span class="eff-badge-active">Actif</span>{/if}
            <span class="eff-plus-badge" aria-hidden="true">{active ? '✓' : '+'}</span>
          </div>
          <span class="eff-tile-label">{ef.label}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .effects-wrap { display: flex; flex-direction: column; gap: 8px; }
  .eff-header { display: flex; flex-direction: column; gap: 2px; }
  .eff-eyebrow {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .eff-subtitle, .eff-hint { font-size: 11px; color: var(--text-muted); line-height: 1.35; }
  .eff-target-banner {
    background: var(--bg-surface);
    border-radius: 7px;
    padding: 7px 9px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    box-shadow: inset 0 0 0 1px var(--accent-soft);
  }
  .eff-target-banner.locked { box-shadow: inset 0 0 0 1px rgba(245, 158, 11, 0.45); }
  .eff-target-head { display: flex; align-items: center; gap: 6px; }
  .eff-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--accent); flex-shrink: 0; }
  .eff-dot.locked { background: #f59e0b; }
  .eff-target-kind { font-size: 9.5px; font-weight: 700; letter-spacing: 0.05em; color: var(--accent); }
  .eff-target-detail { font-size: 11px; color: var(--text-secondary); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .eff-target-warn { font-size: 10.5px; color: #f59e0b; }
  .eff-cats { display: flex; gap: 4px; flex-wrap: wrap; }
  .eff-pill {
    border: none;
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 500;
    padding: 3px 9px;
    border-radius: 5px;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .eff-pill:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
  .eff-pill.active { background: var(--accent-soft); color: var(--accent); font-weight: 700; }
  .eff-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(76px, 1fr)); gap: 8px; }
  .eff-tile {
    border: none;
    background: var(--bg-surface);
    border-radius: 8px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    cursor: grab;
    color: var(--text-primary);
    transition: background 120ms ease, box-shadow 120ms ease, transform 120ms var(--ease-smooth);
  }
  .eff-tile:hover { background: var(--bg-surface-hover); box-shadow: inset 0 0 0 1.5px var(--accent); transform: translateY(-1px); }
  .eff-tile.active { box-shadow: inset 0 0 0 1.5px var(--accent); background: var(--bg-surface-hover); }
  .eff-thumb { position: relative; width: 100%; aspect-ratio: 1 / 1; border-radius: 6px; overflow: hidden; }
  .eff-thumb-svg { display: block; width: 100%; height: 100%; }
  .eff-badge-active {
    position: absolute;
    top: 4px;
    left: 4px;
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 9px;
    font-weight: 700;
    background: rgba(12, 16, 22, 0.85);
    color: var(--accent);
  }
  .eff-plus-badge {
    position: absolute;
    right: 4px;
    bottom: 4px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: rgba(10, 12, 18, 0.78);
    border: 1px solid rgba(255, 255, 255, 0.22);
    color: #f1f5f9;
    font-size: 12px;
    font-weight: 700;
    line-height: 16px;
    text-align: center;
    transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
  }
  .eff-tile:hover .eff-plus-badge, .eff-tile.active .eff-plus-badge {
    background: var(--accent);
    color: var(--accent-fg);
    border-color: transparent;
  }
  .eff-tile-label {
    width: 100%;
    font-size: 11px;
    font-weight: 600;
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .eff-tile:hover .eff-tile-label, .eff-tile.active .eff-tile-label { color: var(--accent); }
</style>
