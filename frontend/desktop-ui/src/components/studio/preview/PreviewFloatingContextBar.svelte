<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { motionCraftLive, type LiveElementOverride } from '../../../lib/studio/motionCraftLive.svelte';
  import { createDragEntity, sendEntityToChat } from '../../../lib/dragEntity';
  import { formatTimecodeShort } from '../../../lib/localChat.svelte';
  import { placeContextBar, sceneSwatches } from './previewContextBarLayout';
  import { framingModeForClip } from './previewHelpers';
  import type { LiveScenePickContext } from './previewLayerPicking';
  import type { ClipCanvasBox } from './previewTransformHelpers';

  let {
    comp,
    stageFrameEl,
    stageScale,
    selectedBox,
    live,
    suppressed,
    onEditText,
  }: {
    comp: ExtendedComposition;
    stageFrameEl: HTMLElement | null;
    stageScale: number;
    selectedBox: ClipCanvasBox | null;
    live: LiveScenePickContext | null;
    suppressed: boolean;
    onEditText: (clipId: string) => void;
  } = $props();

  const BAR_H = 34;
  const MAX_SWATCHES = 4;

  let barW = $state(320);
  let sendingToChat = $state(false);

  const inSceneWorkspace = $derived(motionWorkspace.workspaceMode === 'live_scene' && app.studioView === 'timeline');
  const inPlaceFocused = $derived(Boolean(live && motionCraftLive.focusedLiveSceneClipId === live.clipId && app.studioView === 'montage_video'));
  const liveOwned = $derived(
    Boolean(live) &&
      (studio.selectedClipId === live?.clipId || ((inSceneWorkspace || inPlaceFocused) && motionCraftLive.selectedElementId !== null)),
  );
  const layer = $derived(liveOwned ? motionCraftLive.selectedLayer : null);
  const nativeBox = $derived(!liveOwned && selectedBox && selectedBox.clipId !== live?.clipId ? selectedBox : null);
  const mode = $derived<'element' | 'scene' | 'native' | null>(
    layer ? 'element' : liveOwned ? 'scene' : nativeBox ? 'native' : null,
  );

  const rect = $derived.by(() => {
    if (layer && live) {
      const s = (comp.width * stageScale) / Math.max(1, live.sceneWidth);
      return { x: layer.rect.x * s, y: layer.rect.y * s, w: layer.rect.w * s, h: layer.rect.h * s };
    }
    if (nativeBox) {
      const w = nativeBox.width * stageScale;
      const h = nativeBox.height * stageScale;
      return { x: nativeBox.centerX * stageScale - w / 2, y: nativeBox.centerY * stageScale - h / 2, w, h };
    }
    return { x: 0, y: 0, w: comp.width * stageScale, h: comp.height * stageScale };
  });
  const position = $derived(
    placeContextBar({
      target: rect,
      stageW: stageFrameEl?.clientWidth ?? comp.width * stageScale,
      stageH: stageFrameEl?.clientHeight ?? comp.height * stageScale,
      barW,
      barH: BAR_H,
      gapAbove: mode === 'native' ? 34 : 10,
    }),
  );

  const nativeText = $derived(
    nativeBox?.kind === 'text' ? (comp.text_clips.find((t) => t.clip_id === nativeBox.clipId) ?? null) : null,
  );
  const nativeAssetId = $derived(
    nativeBox ? (studio.allClips.find((c) => c.clipId === nativeBox.clipId)?.assetId ?? null) : null,
  );
  const nativeLocked = $derived(Boolean(nativeBox?.locked));
  const layerFontPx = $derived(layer ? Number(layer.override.fontSizePx ?? layer.computedStyle?.fontSizePx ?? 0) : 0);

  // Couleurs déjà présentes : on reste dans la palette de la chaîne.
  const swatches = $derived(
    mode === 'element'
      ? sceneSwatches([motionCraftLive.params, motionCraftLive.layers.map((l) => l.computedStyle)], MAX_SWATCHES)
      : [],
  );

  function patchLayer(p: Partial<LiveElementOverride>): void {
    if (layer && !layer.locked) motionCraftLive.patchElementOverride(layer.id, p);
  }

  function updateNativeText(patch: Record<string, unknown>): void {
    if (nativeText) void studio.mutate('studio.composition.update_clip', { clipId: nativeText.clip_id, ...patch });
  }

  function openSceneSubtimeline(clipId: string): void {
    if (app.studioView === 'montage_video') {
      motionCraftLive.openInPlaceLiveScene(clipId);
    } else {
      motionWorkspace.openLiveScene(clipId);
    }
  }

  async function replaceMedia(): Promise<void> {
    if (!nativeAssetId) return;
    try {
      const picked = await bridge.call<{ cancelled?: boolean; path?: string }>('work_panel.pick_media_file');
      if (!picked?.path || picked.cancelled) return;
      await studio.mutate('studio.composition.replace_asset', { assetId: nativeAssetId, sourcePath: picked.path });
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Remplacement du média impossible.');
    }
  }

  function compactTokenPart(raw: string, maxLen: number): string {
    const clean = raw.replace(/[^a-zA-Z0-9_-]/g, '');
    if (clean.length <= maxLen) return clean || 'clip';
    const head = Math.max(4, maxLen - 5);
    return `${clean.slice(0, head)}_${clean.slice(-4)}`;
  }

  async function sendInstantToChat(): Promise<void> {
    if (sendingToChat) return;

    const playheadUs = Math.max(0, Math.round(studio.playheadUs));
    let clipId: string | null = null;
    let clipKind = 'clip';
    let component: string | undefined;
    let localTimeSec: number | undefined;
    let subElementId: string | null = null;
    let subElementRect: { x: number; y: number; w: number; h: number } | undefined;
    let activeHumanOverrides: Record<string, unknown> | undefined;

    if (live && liveOwned) {
      const overrides = motionCraftLive.sceneOverrides;
      clipId = live.clipId;
      clipKind = 'live_scene';
      component = motionCraftLive.component;
      localTimeSec = Number(live.localTimeSec.toFixed(3));
      if (layer) {
        subElementId = layer.id.trim() || null;
        subElementRect = { ...layer.rect };
        const snap = $state.snapshot(
          overrides.elements[layer.id] ?? overrides.added.find((a) => a.id === layer.id) ?? {},
        ) as Record<string, unknown>;
        if (Object.keys(snap).length > 0) activeHumanOverrides = snap;
      } else {
        const modifiedElementIds = Object.keys(overrides.elements);
        if (modifiedElementIds.length > 0) activeHumanOverrides = { modifiedElementIds };
      }
    } else if (nativeBox) {
      clipId = nativeBox.clipId;
      clipKind = nativeBox.kind;
    }

    if (!clipId) return;

    const projectId = app.activeProject.projectId;
    const compositionId = studio.activeCompId;
    const clipLabelRaw = studio.allClips.find((c) => c.clipId === clipId)?.label?.trim() || clipId;
    const tc = formatTimecodeShort(playheadUs);
    const ms = Math.round(playheadUs / 1000);
    const clipPart = compactTokenPart(clipId, 11);
    const subPart = subElementId ? compactTokenPart(subElementId, 8) : '';
    const entityId = subPart ? `${clipPart}_${subPart}_${ms}` : `${clipPart}_${ms}`;
    const shortClip = clipLabelRaw.length > 22 ? `${clipLabelRaw.slice(0, 21)}…` : clipLabelRaw;
    const label = subElementId ? `${tc} · #${subElementId}` : `${tc} · ${shortClip}`;

    sendingToChat = true;
    let snapshotPath: string | undefined;
    try {
      const shot = await bridge
        .call<{ path?: string; zoneFallback?: boolean }>('desktop.screenshot', { zone: 'preview' })
        .catch(() => null);
      if (shot?.path && !shot.zoneFallback) {
        snapshotPath = shot.path;
      }
    } finally {
      sendingToChat = false;
    }

    const timeHint = localTimeSec !== undefined ? ` @ ${localTimeSec.toFixed(2)}s` : '';
    const detailParts = [
      `Instant ${tc}`,
      clipKind,
      clipLabelRaw !== clipId ? `${clipLabelRaw} (${clipId})` : clipId,
      ...(subElementId ? [`#${subElementId}${timeHint}`] : timeHint ? [timeHint.trim()] : []),
      ...(snapshotPath ? ['capture aperçu jointe'] : []),
    ];

    const meta: Record<string, unknown> = {
      clipId,
      clipKind,
      playheadUs,
      timecode: tc,
      ...(subElementId ? { subElementId } : {}),
      ...(component ? { component } : {}),
      ...(localTimeSec !== undefined ? { localTimeSec } : {}),
      ...(subElementRect ? { subElementRect } : {}),
      ...(activeHumanOverrides ? { activeHumanOverrides } : {}),
      ...(snapshotPath ? { snapshotPath } : {}),
    };

    const entity = createDragEntity({
      kind: 'frame_capture',
      id: entityId,
      label,
      detail: detailParts.join(' · '),
      ...(snapshotPath ? { path: snapshotPath } : {}),
      startUs: playheadUs,
      endUs: playheadUs,
      projectId,
      compositionId,
      meta,
    });

    sendEntityToChat(entity, {
      openPanel: true,
      mode: 'studio',
    });
  }

  const stop = (e: Event): void => e.stopPropagation();
</script>

{#if mode && !suppressed}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="ctx-bar"
    data-ctx-mode={mode}
    bind:clientWidth={barW}
    style="top:{position.top}px; left:{position.left}px;"
    onpointerdown={stop}
    onclick={stop}
    ondblclick={stop}
    oncontextmenu={stop}
  >
    {#if mode === 'element' && layer}
      {#if layerFontPx > 0}
        <button type="button" class="ctx-btn" title="Réduire le texte" disabled={layer.locked} onclick={() => patchLayer({ fontSizePx: Math.max(8, Math.round(layerFontPx * 0.9)) })}>A−</button>
        <button type="button" class="ctx-btn" title="Agrandir le texte" disabled={layer.locked} onclick={() => patchLayer({ fontSizePx: Math.min(400, Math.round(layerFontPx * 1.1) + 1) })}>A+</button>
      {/if}
      {#each swatches as color (color)}
        <button type="button" class="ctx-swatch" style:background={color} title={`Couleur ${color}`} disabled={layer.locked} onclick={() => patchLayer({ color })}></button>
      {/each}
      <label class="ctx-num">Début<input type="number" min="0" step="0.05" value={Number(layer.startSec.toFixed(2))} disabled={layer.locked} onchange={(e) => patchLayer({ startSec: Math.max(0, Number(e.currentTarget.value) || 0) })} /></label>
      <label class="ctx-num">Durée<input type="number" min="0.15" step="0.05" value={Number(layer.durationSec.toFixed(2))} disabled={layer.locked} onchange={(e) => patchLayer({ durationSec: Math.max(0.15, Number(e.currentTarget.value) || 0.15) })} /></label>
      <button type="button" class="ctx-btn icon" title="Réinitialiser cet élément" aria-label="Réinitialiser cet élément" disabled={layer.isAdded} onclick={() => motionCraftLive.resetElementOverride(layer.id)}><Icon name="restore" size={13} /></button>
      <button type="button" class="ctx-btn icon" title={layer.isAdded ? 'Supprimer' : 'Masquer'} aria-label={layer.isAdded ? 'Supprimer' : 'Masquer'} onclick={() => motionCraftLive.removeOrHideElement(layer.id)}><Icon name={layer.isAdded ? 'trash' : 'eyeOff'} size={13} /></button>
    {:else if mode === 'scene' && live}
      {#if inPlaceFocused}
        <button type="button" class="ctx-btn" title="Revenir au montage principal (Échap)" onclick={() => motionCraftLive.closeInPlaceLiveScene()}>← Montage principal</button>
      {:else if !inSceneWorkspace}
        <button type="button" class="ctx-btn" title="Ouvrir la sous-timeline sur place dans Montage vidéo" onclick={() => openSceneSubtimeline(live.clipId)}>◈ Sous-timeline</button>
        <button type="button" class="ctx-btn" title="Manipuler le cadre global du clip (position, échelle, cadrage)" onclick={() => motionCraftLive.dismissLiveClip(live.clipId)}>Cadre global</button>
      {/if}
    {:else if nativeBox}
      {#if nativeText}
        <button type="button" class="ctx-btn" disabled={nativeLocked} onclick={() => onEditText(nativeText.clip_id)}>Éditer</button>
        <button type="button" class="ctx-btn" title="Réduire le texte" disabled={nativeLocked} onclick={() => updateNativeText({ fontSizePx: Math.max(8, Math.round(nativeText.font_size_px * 0.9)) })}>A−</button>
        <button type="button" class="ctx-btn" title="Agrandir le texte" disabled={nativeLocked} onclick={() => updateNativeText({ fontSizePx: Math.min(512, Math.round(nativeText.font_size_px * 1.1) + 1) })}>A+</button>
        <button type="button" class="ctx-btn" class:active={nativeText.bold} title="Gras" disabled={nativeLocked} onclick={() => updateNativeText({ bold: !nativeText.bold })}><b>B</b></button>
      {:else if nativeAssetId && (nativeBox.kind === 'video' || nativeBox.kind === 'image')}
        <button type="button" class="ctx-btn" disabled={nativeLocked} onclick={() => void replaceMedia()}>Remplacer</button>
        <select class="ctx-select" aria-label="Cadrage" disabled={nativeLocked} value={framingModeForClip(comp, nativeBox.clipId)} onchange={(e) => void studio.setFraming(e.currentTarget.value as 'fit' | 'fill' | 'blur')}>
          <option value="fit">Entier</option>
          <option value="fill">Remplir</option>
          <option value="blur">Flou</option>
          <option value="solid_color" hidden>Fond uni</option>
        </select>
      {/if}
      <button type="button" class="ctx-btn icon" aria-label="Réinitialiser la transformation" disabled={nativeLocked} onclick={() => void studio.updateClipExtended(nativeBox.clipId, { resetTransformations: true })}><Icon name="restore" size={13} /></button>
      <button type="button" class="ctx-btn icon" aria-label="Couper au curseur" disabled={nativeLocked} onclick={() => void studio.splitAtPlayhead()}><Icon name="scissors" size={13} /></button>
    {/if}
    <button
      type="button"
      class="ctx-btn accent"
      title="Envoyer cet instant et sa capture dans le Chat Copilote"
      disabled={sendingToChat}
      onclick={() => void sendInstantToChat()}
    >{sendingToChat ? '✦ Envoi…' : '✦ Retoucher'}</button>
  </div>
{/if}

<style>
  .ctx-bar {
    position: absolute;
    z-index: 92;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 34px;
    max-width: calc(100% - 12px);
    padding: 0 5px;
    overflow-x: auto;
    scrollbar-width: none;
    transform: translateX(-50%);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-capsule);
    background: var(--bg-panel);
    color: var(--text-primary);
    box-shadow: var(--shadow-popup);
    font-size: 11px;
    white-space: nowrap;
    cursor: default;
  }
  .ctx-btn,
  .ctx-select {
    flex: 0 0 auto;
    height: 24px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-primary);
    font: inherit;
    cursor: pointer;
  }
  .ctx-btn.icon { display: inline-flex; align-items: center; justify-content: center; width: 24px; padding: 0; }
  .ctx-btn:hover:not(:disabled),
  .ctx-select:hover:not(:disabled) { background: var(--bg-hover); }
  .ctx-btn.active,
  .ctx-btn.accent { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
  .ctx-btn:disabled,
  .ctx-select:disabled { opacity: 0.45; cursor: not-allowed; }
  .ctx-swatch { flex: 0 0 auto; width: 16px; height: 16px; padding: 0; border: 1px solid var(--border-strong); border-radius: var(--radius-pill); cursor: pointer; }
  .ctx-num { display: inline-flex; flex: 0 0 auto; align-items: center; gap: 4px; color: var(--text-muted); }
  .ctx-num input { width: 50px; }
  .ctx-num input {
    height: 22px;
    padding: 0 6px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
  }
</style>
