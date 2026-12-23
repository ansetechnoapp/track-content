<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';

  let {
    clipId,
    clipStartUs,
    clipDurationUs,
    playheadUs,
    compWidth,
    compHeight,
    stageScale,
    trackLocked = false,
    onCloseLive,
  }: {
    clipId: string;
    clipStartUs: number;
    clipDurationUs: number;
    playheadUs: number;
    compWidth: number;
    compHeight: number;
    stageScale: number;
    trackLocked?: boolean;
    onCloseLive?: () => void;
  } = $props();

  type JsonObj = Record<string, unknown>;

  let iframeEl = $state<HTMLIFrameElement | null>(null);
  let loadedClipId = $state<string | null>(null);
  let liveHtml = $state<string | null>(null);
  let componentId = $state<string>('');
  let durationSec = $state<number>(3.0);
  let sceneWidth = $state<number>(1920);
  let sceneHeight = $state<number>(1080);
  let liveParams = $state<JsonObj>({});
  let selectedBoxId = $state<string | null>(null);
  let mp4Dirty = $state<boolean>(false);
  let saving = $state<boolean>(false);
  let baking = $state<boolean>(false);
  let unpacking = $state<boolean>(false);
  let loadFailed = $state<boolean>(false);
  let iframeReady = $state<boolean>(false);

  const localTimeSec = $derived(
    Math.max(0, Math.min(clipDurationUs / 1_000_000, (playheadUs - clipStartUs) / 1_000_000)),
  );
  const iframeScale = $derived(
    sceneWidth > 0 && compWidth > 0 ? (compWidth * stageScale) / sceneWidth : stageScale,
  );
  const hasBoxOffsets = $derived.by(() => {
    const offs = liveParams.boxOffsets as JsonObj | undefined;
    return Boolean(offs && typeof offs === 'object' && Object.keys(offs).length > 0);
  });

  function setNestedPath(root: JsonObj, dottedPath: string, value: unknown): JsonObj {
    const cloned = JSON.parse(JSON.stringify(root)) as JsonObj;
    const parts = dottedPath.split('.').filter(Boolean);
    if (parts.length === 0) return cloned;
    let cursor: unknown = cloned;
    for (let i = 0; i < parts.length - 1; i += 1) {
      const part = parts[i];
      const nextPart = parts[i + 1];
      const nextIsIdx = /^\d+$/.test(nextPart);
      if (Array.isArray(cursor)) {
        const idx = Number(part);
        if (!cursor[idx] || typeof cursor[idx] !== 'object') {
          cursor[idx] = nextIsIdx ? [] : {};
        }
        cursor = cursor[idx];
      } else if (cursor && typeof cursor === 'object') {
        const obj = cursor as JsonObj;
        if (!obj[part] || typeof obj[part] !== 'object') {
          obj[part] = nextIsIdx ? [] : {};
        }
        cursor = obj[part];
      }
    }
    const last = parts[parts.length - 1];
    if (Array.isArray(cursor)) {
      cursor[Number(last)] = value;
    } else if (cursor && typeof cursor === 'object') {
      (cursor as JsonObj)[last] = value;
    }
    return cloned;
  }

  async function fetchLiveScene(targetClipId: string): Promise<void> {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId;
    if (!pid || !targetClipId) return;
    loadFailed = false;
    iframeReady = false;
    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.preview_html', {
        projectId: pid,
        compositionId: cid || undefined,
        clipId: targetClipId,
        initialTimeSec: localTimeSec,
        mediaUrlTemplate: bridge.mediaUrlTemplate(),
      });
      if (clipId !== targetClipId) return;
      if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
        loadedClipId = targetClipId;
        componentId = String(res.component ?? '');
        durationSec = Number(res.durationSec ?? clipDurationUs / 1_000_000);
        sceneWidth = Number(res.width ?? compWidth ?? 1920);
        sceneHeight = Number(res.height ?? compHeight ?? 1080);
        liveParams =
          res.params && typeof res.params === 'object'
            ? (JSON.parse(JSON.stringify(res.params)) as JsonObj)
            : {};
        liveHtml = res.html;
        selectedBoxId = null;
        mp4Dirty = false;
      } else {
        liveHtml = null;
        loadedClipId = null;
        loadFailed = true;
      }
    } catch {
      liveHtml = null;
      loadedClipId = null;
      loadFailed = true;
    }
  }

  $effect(() => {
    const id = clipId;
    if (id && id !== loadedClipId) {
      void fetchLiveScene(id);
    }
  });

  $effect(() => {
    const t = localTimeSec;
    if (!iframeEl || !iframeReady) return;
    try {
      iframeEl.contentWindow?.postMessage({ type: 'mc-seek', timeSec: t }, '*');
    } catch {
      // ignore
    }
  });

  async function persistLiveRecipe(nextParams: JsonObj): Promise<void> {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId;
    if (!pid || !clipId || trackLocked) return;
    saving = true;
    try {
      workspaceLeases.touchHumanActivity(pid, 'timeline_all', cid || '*');
      await bridge.call('studio.motion.craft.save_recipe', {
        projectId: pid,
        compositionId: cid || undefined,
        clipId,
        component: componentId || undefined,
        durationSec,
        params: nextParams,
      });
      mp4Dirty = true;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Sauvegarde recette impossible.');
    } finally {
      saving = false;
    }
  }

  function handleWindowMessage(evt: MessageEvent): void {
    const data = evt.data as Record<string, unknown> | null;
    if (!data || data.source !== 'tc-motion-craft-live') return;
    if (!iframeEl || evt.source !== iframeEl.contentWindow) return;

    if (data.type === 'mc-select') {
      selectedBoxId = typeof data.boxId === 'string' ? data.boxId : null;
      return;
    }
    if (data.type === 'mc-patch' && !trackLocked) {
      const kind = String(data.kind ?? '');
      let next = JSON.parse(JSON.stringify(liveParams)) as JsonObj;
      if (kind === 'boxOffset' && typeof data.boxId === 'string') {
        const offsets = { ...((next.boxOffsets as JsonObj | undefined) ?? {}) };
        offsets[data.boxId] = {
          dx: Number(data.dx ?? 0),
          dy: Number(data.dy ?? 0),
          scale: Number(data.scale ?? 1),
        };
        next.boxOffsets = offsets;
      } else if (kind === 'slideTargetRect' && typeof data.slideIndex === 'number') {
        const slides = Array.isArray(next.slides) ? [...(next.slides as JsonObj[])] : [];
        const idx = data.slideIndex;
        if (slides[idx] && typeof slides[idx] === 'object') {
          slides[idx] = { ...slides[idx], targetRectPx: data.targetRectPx };
          next.slides = slides;
        }
      } else if (kind === 'text' && typeof data.path === 'string') {
        next = setNestedPath(next, data.path, String(data.value ?? ''));
      } else {
        return;
      }
      liveParams = next;
      void persistLiveRecipe(next);
    }
  }

  $effect(() => {
    window.addEventListener('message', handleWindowMessage);
    return () => window.removeEventListener('message', handleWindowMessage);
  });

  function resetBoxOffsets(e: MouseEvent): void {
    e.stopPropagation();
    if (trackLocked) return;
    const next = JSON.parse(JSON.stringify(liveParams)) as JsonObj;
    delete next.boxOffsets;
    liveParams = next;
    try {
      iframeEl?.contentWindow?.postMessage({ type: 'mc-reset-offsets' }, '*');
    } catch {
      // ignore
    }
    void persistLiveRecipe(next);
  }

  async function bakeMp4(e: MouseEvent): Promise<void> {
    e.stopPropagation();
    if (baking || trackLocked || !clipId) return;
    baking = true;
    try {
      const res = await studio.mutate('studio.motion.craft.update_clip', {
        clipId,
        component: componentId || undefined,
        durationSec,
        params: liveParams,
        syncSfx: true,
      });
      if (res?.ok) {
        mp4Dirty = false;
        app.notify('success', 'MP4 synchronisé avec tes modifications directes.');
      }
    } finally {
      baking = false;
    }
  }

  async function unpackToNativeLayers(e: MouseEvent): Promise<void> {
    e.stopPropagation();
    if (unpacking || trackLocked || !clipId) return;
    unpacking = true;
    try {
      const res = (await studio.mutate('studio.motion.craft.unpack_layers', {
        clipId,
        keepSourceClip: false,
        groupLayers: false,
      })) as Record<string, unknown> | null;
      if (res?.ok) {
        const created = Array.isArray(res.createdClipIds) ? (res.createdClipIds as string[]) : [];
        if (created.length > 0) {
          studio.selectClip(created[0]);
        } else {
          studio.selectClip(null);
        }
        app.notify(
          'success',
          `Scène éclatée en ${created.length} calques natifs manipulables à 60 fps.`,
        );
      }
    } finally {
      unpacking = false;
    }
  }
</script>

{#if liveHtml && !loadFailed}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="mc-live-overlay"
    onpointerdown={(e) => e.stopPropagation()}
    onclick={(e) => e.stopPropagation()}
    ondblclick={(e) => e.stopPropagation()}
  >
    <iframe
      bind:this={iframeEl}
      class="mc-live-iframe"
      title="Édition directe Motion Craft"
      sandbox="allow-scripts"
      srcdoc={liveHtml}
      style="width:{sceneWidth}px; height:{sceneHeight}px; transform: scale({iframeScale});"
      onload={() => {
        iframeReady = true;
        try {
          iframeEl?.contentWindow?.postMessage({ type: 'mc-seek', timeSec: localTimeSec }, '*');
        } catch {
          // ignore
        }
      }}
    ></iframe>

    <div class="mc-live-bar">
      <span class="mc-live-badge">
        {selectedBoxId ? `Élément : ${selectedBoxId}` : 'Édition directe · Glisser ou double-cliquer un texte'}
      </span>
      <div class="mc-live-actions">
        {#if hasBoxOffsets}
          <button type="button" class="btn xs" disabled={trackLocked || saving} onclick={resetBoxOffsets}>
            Réinit. positions
          </button>
        {/if}
        <button
          type="button"
          class="btn xs"
          class:primary={mp4Dirty}
          disabled={trackLocked || baking}
          onclick={(e) => void bakeMp4(e)}
          title="Recalculer le fichier MP4 pour l'export final"
        >
          {baking ? 'Calcul…' : mp4Dirty ? 'Synchroniser MP4' : 'MP4 à jour'}
        </button>
        <button
          type="button"
          class="btn xs"
          disabled={trackLocked || unpacking}
          onclick={(e) => void unpackToNativeLayers(e)}
          title="Convertir ce clip en vrais calques indépendants (Image, Texte, Graphique) sur la timeline"
        >
          {unpacking ? 'Éclatement…' : 'Éclater en calques'}
        </button>
        {#if onCloseLive}
          <button
            type="button"
            class="btn xs"
            onclick={(e) => {
              e.stopPropagation();
              onCloseLive();
            }}
            title="Revenir au mode bloc vidéo global (8 poignées)"
          >
            Bloc MP4
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .mc-live-overlay {
    position: absolute;
    inset: 0;
    z-index: 42;
    overflow: hidden;
    background: var(--bg-canvas);
  }
  .mc-live-iframe {
    position: absolute;
    top: 0;
    left: 0;
    border: none;
    transform-origin: top left;
    display: block;
  }
  .mc-live-bar {
    position: absolute;
    top: 8px;
    left: 8px;
    right: 8px;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    pointer-events: none;
  }
  .mc-live-badge {
    pointer-events: auto;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--bg-surface);
    border: 1px solid var(--accent);
    color: var(--text-primary);
    font-size: 10.5px;
    font-weight: 600;
    max-width: 50%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mc-live-actions {
    pointer-events: auto;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
</style>
