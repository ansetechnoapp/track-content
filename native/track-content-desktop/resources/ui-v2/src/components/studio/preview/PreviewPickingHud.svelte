<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
  import { revealClipInTimeline, studioSelectionSync } from '../../../lib/studio/studioSelectionSync.svelte';
  import { buildPickStack, type LiveScenePickContext, type PickTarget } from './previewLayerPicking';
  import type { ClipCanvasBox } from './previewTransformHelpers';

  let {
    comp,
    boxes,
    live,
    stageFrameEl,
    keepSelectionOnBackground = false,
  }: {
    comp: ExtendedComposition;
    boxes: ClipCanvasBox[];
    live: LiveScenePickContext | null;
    stageFrameEl: HTMLElement | null;
    /** Dans l'atelier de scène, un clic dans le vide ne quitte pas la scène ouverte. */
    keepSelectionOnBackground?: boolean;
  } = $props();

  const MENU_W = 264;
  const BADGE_MS = 1400;

  let badge = $state<string | null>(null);
  let menu = $state<{ x: number; y: number; targets: PickTarget[] } | null>(null);
  let badgeTimer: number | null = null;

  onDestroy(() => {
    if (badgeTimer !== null) window.clearTimeout(badgeTimer);
  });

  const offPlayheadClip = $derived.by(() => {
    const clip = studio.selectedClip;
    if (!clip || studio.playing) return null;
    const inside = studio.playheadUs >= clip.startUs && studio.playheadUs < clip.startUs + clip.durationUs;
    return inside ? null : clip;
  });

  function formatStart(us: number): string {
    const cs = Math.round(Math.max(0, us) / 10_000);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${pad(Math.floor(cs / 6000))}:${pad(Math.floor((cs % 6000) / 100))}.${pad(cs % 100)}`;
  }

  function trackName(clipId: string): string {
    const trackId = studio.allClips.find((c) => c.clipId === clipId)?.trackId;
    return comp.tracks.find((t) => t.track_id === trackId)?.name ?? '';
  }

  function stackAt(xRatio: number, yRatio: number): PickTarget[] {
    return buildPickStack({
      boxes,
      live,
      xComp: xRatio * comp.width,
      yComp: yRatio * comp.height,
      compWidth: comp.width,
      compHeight: comp.height,
      labelFor: (id) => studio.allClips.find((c) => c.clipId === id)?.label || 'Calque',
    });
  }

  function ratioFromClient(clientX: number, clientY: number): { x: number; y: number } | null {
    const r = stageFrameEl?.getBoundingClientRect();
    if (!r || r.width <= 0 || r.height <= 0) return null;
    return { x: (clientX - r.left) / r.width, y: (clientY - r.top) / r.height };
  }

  function choose(target: PickTarget): void {
    if (studio.selectedClipId !== target.clipId) studio.selectClip(target.clipId);
    motionCraftLive.selectElement(target.subElementId);
    studioSelectionSync.selectFromPreview(target.clipId, target.subElementId);
    revealClipInTimeline(target.clipId);
  }

  /** Alt+clic : descend d'un calque à chaque clic, puis repart du premier plan. */
  export function cyclePickAtRatio(xRatio: number, yRatio: number): void {
    const stack = stackAt(xRatio, yRatio);
    if (stack.length === 0) return;
    const currentKey =
      live && studio.selectedClipId === live.clipId && motionCraftLive.selectedElementId
        ? `${live.clipId}#${motionCraftLive.selectedElementId}`
        : studio.selectedClipId;
    const next = (stack.findIndex((t) => t.key === currentKey) + 1) % stack.length;
    choose(stack[next]);
    badge = `Calque ${next + 1}/${stack.length} : ${stack[next].label}`;
    if (badgeTimer !== null) window.clearTimeout(badgeTimer);
    badgeTimer = window.setTimeout(() => (badge = null), BADGE_MS);
  }

  export function cyclePickAtClientPoint(clientX: number, clientY: number): void {
    const p = ratioFromClient(clientX, clientY);
    if (p) cyclePickAtRatio(p.x, p.y);
  }

  export function openMenuAtRatio(xRatio: number, yRatio: number): void {
    const r = stageFrameEl?.getBoundingClientRect();
    if (r) openMenuAtClientPoint(r.left + xRatio * r.width, r.top + yRatio * r.height);
  }

  export function openMenuAtClientPoint(clientX: number, clientY: number): void {
    const p = ratioFromClient(clientX, clientY);
    if (!p) return;
    const targets = stackAt(p.x, p.y);
    if (targets.length === 0) return;
    const estimatedH = 40 + targets.length * 32;
    menu = {
      x: Math.max(8, Math.min(clientX, window.innerWidth - MENU_W - 8)),
      y: Math.max(8, Math.min(clientY, window.innerHeight - estimatedH - 8)),
      targets,
    };
  }

  /** Clic dans une zone vide de la scène : le calque placé dessous, sinon plus rien. */
  export function pickBelowScene(xRatio: number, yRatio: number): void {
    const below = stackAt(xRatio, yRatio).find((t) => {
      const box = boxes.find((b) => b.clipId === t.clipId);
      return t.clipId !== live?.clipId && box !== undefined && box.zIndex <= (live?.zIndex ?? 0);
    });
    if (below) choose(below);
    else if (!keepSelectionOnBackground) studio.selectClip(null);
  }

  function iconFor(kind: PickTarget['kind']): string {
    if (kind === 'video') return 'film';
    if (kind === 'image') return 'media';
    if (kind === 'text') return 'text';
    if (kind === 'live_scene' || kind === 'scene_element') return 'sparkles';
    return 'layers';
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && menu) menu = null; }} onblur={() => (menu = null)} />

{#if badge}
  <div class="pick-badge" role="status">{badge}</div>
{/if}

{#if offPlayheadClip && !badge}
  {@const clip = offPlayheadClip}
  <div class="off-playhead-pill">
    <span>Clip sélectionné hors curseur ({formatStart(clip.startUs)}) ·</span>
    <button
      type="button"
      onpointerdown={(e) => e.stopPropagation()}
      onclick={(e) => { e.stopPropagation(); studio.seek(clip.startUs); }}
    >Aller au clip (F)</button>
  </div>
{/if}

{#if menu}
  <button
    type="button"
    class="pick-scrim"
    aria-label="Fermer la liste des calques"
    onpointerdown={(e) => e.stopPropagation()}
    onclick={(e) => { e.stopPropagation(); menu = null; }}
    oncontextmenu={(e) => { e.preventDefault(); e.stopPropagation(); menu = null; }}
  ></button>
  <div class="pick-menu" role="menu" style="left:{menu.x}px; top:{menu.y}px; width:{MENU_W}px;">
    <div class="pick-menu-title">Calques sous le curseur ({menu.targets.length})</div>
    {#each menu.targets as target (target.key)}
      <button
        type="button"
        role="menuitem"
        class="pick-menu-item"
        onpointerdown={(e) => e.stopPropagation()}
        onclick={(e) => { e.stopPropagation(); menu = null; choose(target); }}
      >
        <Icon name={iconFor(target.kind)} size={13} />
        <span class="pick-menu-label">{target.label}</span>
        <span class="pick-menu-track">{trackName(target.clipId)}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .pick-badge,
  .off-playhead-pill {
    position: absolute;
    left: 50%;
    bottom: 12px;
    z-index: 95;
    transform: translateX(-50%);
    max-width: calc(100% - 24px);
    padding: 4px 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-pill);
    background: var(--bg-panel);
    color: var(--text-secondary);
    box-shadow: var(--shadow-popup);
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    pointer-events: none;
  }
  .pick-badge { color: var(--text-primary); font-weight: 600; }
  .off-playhead-pill button {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    pointer-events: auto;
  }
  .off-playhead-pill button:hover { color: var(--accent-hover); }
  .pick-scrim {
    position: fixed;
    inset: 0;
    z-index: 200;
    border: none;
    background: transparent;
    cursor: default;
  }
  .pick-menu {
    position: fixed;
    z-index: 201;
    max-height: min(360px, 60vh);
    padding: 4px;
    overflow-y: auto;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    box-shadow: var(--shadow-popup);
  }
  .pick-menu-title { padding: 6px 8px; color: var(--text-muted); font-size: 11px; font-weight: 600; }
  .pick-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 30px;
    padding: 4px 8px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-primary);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }
  .pick-menu-item:hover { background: var(--bg-hover); }
  .pick-menu-label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pick-menu-track { flex: 0 1 auto; max-width: 92px; overflow: hidden; color: var(--text-muted); font-size: 11px; text-overflow: ellipsis; white-space: nowrap; }
</style>
