<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { StageActionClip, StageActionKind, StageUnifiedEasing } from '../../../lib/types';
  import {
    STAGE_ACTION_CATALOG,
    STAGE_EASING_OPTIONS,
    resolveStageClipLabel,
  } from './motionStageHelpers';

  const comp = $derived(studio.activeComp);
  const durationUs = $derived(Math.max(1_000_000, studio.durationUs || 5_000_000));
  const actions = $derived(comp?.stage_actions ?? []);
  const cameraKeys = $derived(comp?.stage_camera?.keyframes ?? []);
  const fps = $derived((comp?.fps_num || 30) / Math.max(1, comp?.fps_den || 1));

  const selectedAction = $derived(
    actions.find((a) => a.action_id === motionWorkspace.selectedStageActionId) ?? null,
  );

  const clipIdsWithActions = $derived.by(() => {
    const ids = new Set<string>();
    if (studio.selectedClipId) ids.add(studio.selectedClipId);
    for (const a of actions) ids.add(a.target_clip_id);
    return Array.from(ids);
  });

  const quickPickClips = $derived.by(() => {
    if (!comp) return [];
    const all = [
      ...comp.video_clips.map((c) => c.clip_id),
      ...comp.image_clips.map((c) => c.clip_id),
      ...comp.graphic_clips.map((c) => c.clip_id),
      ...comp.text_clips.map((c) => c.clip_id),
    ];
    return all.slice(0, 5);
  });

  const QUICK_ACTION_KINDS: StageActionKind[] = ['rise_in', 'slide_left', 'zoom_push', 'float_idle'];

  function addQuickAction(targetClipId: string, kind: StageActionKind): void {
    const meta = STAGE_ACTION_CATALOG.find((c) => c.kind === kind);
    void motionWorkspace.upsertStageAction({
      targetClipId,
      kind,
      startUs: Math.max(0, Math.round(studio.playheadUs)),
      durationUs: meta?.defaultDurationUs ?? 800_000,
      easing: comp?.stage_camera?.unified_easing ?? 'smooth',
      intensity: 1,
    });
  }

  function pct(us: number): number {
    return Math.max(0, Math.min(100, (us / durationUs) * 100));
  }

  function actionColor(kind: string): string {
    return STAGE_ACTION_CATALOG.find((c) => c.kind === kind)?.color ?? 'var(--accent)';
  }

  function actionLabel(kind: string): string {
    return STAGE_ACTION_CATALOG.find((c) => c.kind === kind)?.shortLabel ?? kind;
  }

  let dragPreview = $state<{ actionId: string; startUs: number; durationUs: number } | null>(null);

  function computeDragRange(
    active: { action: StageActionClip; mode: 'move' | 'left' | 'right'; startX: number; trackWidth: number },
    clientX: number,
  ): { startUs: number; durationUs: number; deltaUs: number } {
    const dx = clientX - active.startX;
    const deltaUs = Math.round((dx / Math.max(100, active.trackWidth)) * durationUs);
    if (active.mode === 'move') {
      return {
        startUs: Math.max(0, active.action.start_us + deltaUs),
        durationUs: active.action.duration_us,
        deltaUs,
      };
    }
    if (active.mode === 'left') {
      const endUs = active.action.start_us + active.action.duration_us;
      const startUs = Math.max(0, Math.min(endUs - 50_000, active.action.start_us + deltaUs));
      return { startUs, durationUs: endUs - startUs, deltaUs };
    }
    return {
      startUs: active.action.start_us,
      durationUs: Math.max(50_000, active.action.duration_us + deltaUs),
      deltaUs,
    };
  }

  function beginDrag(
    ev: PointerEvent,
    action: StageActionClip,
    mode: 'move' | 'left' | 'right',
  ) {
    ev.stopPropagation();
    motionWorkspace.selectedStageActionId = action.action_id;
    const trackEl = (ev.currentTarget as HTMLElement).closest('.stage-action-lane-track');
    const trackWidth = trackEl ? trackEl.getBoundingClientRect().width : 600;
    const active = { action: { ...action }, mode, startX: ev.clientX, trackWidth };
    dragPreview = { actionId: action.action_id, startUs: action.start_us, durationUs: action.duration_us };

    const cleanup = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      dragPreview = null;
    };

    const onMove = (moveEv: PointerEvent) => {
      const next = computeDragRange(active, moveEv.clientX);
      dragPreview = { actionId: active.action.action_id, startUs: next.startUs, durationUs: next.durationUs };
    };

    const onCancel = () => {
      cleanup();
    };

    const onUp = (upEv: PointerEvent) => {
      const next = computeDragRange(active, upEv.clientX);
      cleanup();
      if (Math.abs(next.deltaUs) < 10_000) return;
      void motionWorkspace.upsertStageAction({
        actionId: active.action.action_id,
        targetClipId: active.action.target_clip_id,
        kind: active.action.kind,
        startUs: next.startUs,
        durationUs: next.durationUs,
        easing: active.action.easing,
        intensity: active.action.intensity,
      });
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp, { once: true });
    window.addEventListener('pointercancel', onCancel, { once: true });
    window.addEventListener('blur', onCancel, { once: true });
  }

  function seekFromTrackClick(ev: MouseEvent) {
    if (dragPreview) return;
    const target = ev.target as HTMLElement | null;
    if (target?.closest('.stage-action-bar')) return;
    const el = ev.currentTarget as HTMLElement;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
    studio.seek(Math.round(ratio * durationUs));
  }
</script>

<div class="stage-actions-timeline">
  <div class="stage-actions-toolbar">
    <div class="stage-mode-segmented" role="tablist" aria-label="Vue timeline">
      <button
        type="button"
        class="stage-mode-tab"
        class:is-active={motionWorkspace.timelineMode === 'actions'}
        onclick={() => (motionWorkspace.timelineMode = 'actions')}
      >
        Actions
      </button>
      <button
        type="button"
        class="stage-mode-tab"
        class:is-active={motionWorkspace.timelineMode === 'tracks'}
        onclick={() => (motionWorkspace.timelineMode = 'tracks')}
      >
        Pistes
      </button>
      <button
        type="button"
        class="stage-mode-tab"
        class:is-active={motionWorkspace.timelineMode === 'dopesheet'}
        onclick={() => (motionWorkspace.timelineMode = 'dopesheet')}
      >
        Dope Sheet
      </button>
      <button
        type="button"
        class="stage-mode-tab"
        class:is-active={motionWorkspace.timelineMode === 'graph'}
        onclick={() => (motionWorkspace.timelineMode = 'graph')}
      >
        Courbes
      </button>
    </div>

    {#if studio.selectedClipId && actions.length > 0}
      <div class="stage-actions-quick-inline" aria-label="Ajouter une action au curseur">
        {#each QUICK_ACTION_KINDS as kind (kind)}
          <button
            type="button"
            class="stage-btn sm"
            title={`Ajouter ${actionLabel(kind)} au curseur`}
            onclick={() => addQuickAction(studio.selectedClipId!, kind)}
          >
            + {actionLabel(kind)}
          </button>
        {/each}
      </div>
    {/if}

    {#if selectedAction}
      <div style="display:flex;align-items:center;gap:6px;">
        <select
          class="stage-focus-select"
          value={selectedAction.easing}
          onchange={(e) =>
            void motionWorkspace.upsertStageAction({
              actionId: selectedAction.action_id,
              targetClipId: selectedAction.target_clip_id,
              kind: selectedAction.kind,
              startUs: selectedAction.start_us,
              durationUs: selectedAction.duration_us,
              easing: (e.currentTarget as HTMLSelectElement).value as StageUnifiedEasing,
              intensity: selectedAction.intensity,
            })}
        >
          {#each STAGE_EASING_OPTIONS as opt (opt.id)}
            <option value={opt.id}>{opt.label}</option>
          {/each}
        </select>
        <button
          type="button"
          class="stage-btn"
          onclick={() => void motionWorkspace.deleteStageAction(selectedAction.action_id)}
        >
          Suppr
        </button>
      </div>
    {/if}
  </div>

  <div class="stage-actions-rows" style="position:relative;">
    <div
      class="stage-actions-playhead"
      style={`position:absolute;top:0;bottom:0;width:2px;background:var(--accent);pointer-events:none;z-index:5;left: calc(150px + (100% - 150px) * ${(pct(studio.playheadUs) / 100).toFixed(4)});`}
    ></div>
    <div class="stage-action-lane">
      <div class="stage-action-lane-label">Caméra ({comp?.stage_camera?.unified_easing ?? 'smooth'})</div>
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="stage-action-lane-track" onclick={seekFromTrackClick}>
        {#each cameraKeys as key (key.frame)}
          {@const keyUs = (key.frame / fps) * 1_000_000}
          <div
            class="stage-camera-diamond"
            style={`left: ${pct(keyUs)}%;`}
            title={`Frame ${key.frame} (Zoom ${key.zoom.toFixed(2)}x)`}
          ></div>
        {/each}
      </div>
    </div>

    {#each comp?.stage_lights ?? [] as light (light.light_id)}
      {@const sortedKeys = [...(light.keyframes ?? [])].sort((a, b) => a.frame - b.frame)}
      {@const firstKeyUs = sortedKeys.length > 0 ? (sortedKeys[0].frame / fps) * 1_000_000 : 0}
      {@const lastKeyUs = sortedKeys.length > 1 ? (sortedKeys[sortedKeys.length - 1].frame / fps) * 1_000_000 : firstKeyUs}
      <div class="stage-action-lane">
        <div class="stage-action-lane-label" title={light.name}>Lumière · {light.name}</div>
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="stage-action-lane-track" onclick={seekFromTrackClick}>
          {#if sortedKeys.length > 1}
            <div
              class="stage-light-span"
              style={`left:${pct(firstKeyUs)}%;width:${Math.max(0.5, pct(lastKeyUs) - pct(firstKeyUs))}%;background:${light.color_hex};`}
            ></div>
          {/if}
          {#each sortedKeys as key (key.frame)}
            {@const keyUs = (key.frame / fps) * 1_000_000}
            <button
              type="button"
              class="stage-camera-diamond"
              style={`left:${pct(keyUs)}%;border-color:${light.color_hex};`}
              title={`Lumière ${light.name} · frame ${key.frame}`}
              onclick={(ev) => {
                ev.stopPropagation();
                studio.seek(keyUs);
                studio.selectClip(null);
                motionWorkspace.selectedStageLightId = light.light_id;
              }}
            ></button>
          {/each}
        </div>
      </div>
    {/each}

    {#each clipIdsWithActions as clipId (clipId)}
      <div class="stage-action-lane">
        <div class="stage-action-lane-label" title={resolveStageClipLabel(comp, clipId)}>{resolveStageClipLabel(comp, clipId)}</div>
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="stage-action-lane-track" onclick={seekFromTrackClick}>
          {#each actions.filter((a) => a.target_clip_id === clipId) as act (act.action_id)}
            {@const dispStart = dragPreview?.actionId === act.action_id ? dragPreview.startUs : act.start_us}
            {@const dispDur = dragPreview?.actionId === act.action_id ? dragPreview.durationUs : act.duration_us}
            <div
              class="stage-action-bar"
              class:is-selected={motionWorkspace.selectedStageActionId === act.action_id}
              style={`left:${pct(dispStart)}%;width:${Math.max(3, pct(dispDur))}%;background:${actionColor(act.kind)};`}
              role="button"
              tabindex="0"
              onpointerdown={(ev) => beginDrag(ev, act, 'move')}
              onkeydown={(ev) => {
                if (ev.key === 'Delete' || ev.key === 'Backspace') {
                  ev.preventDefault();
                  void motionWorkspace.deleteStageAction(act.action_id);
                }
              }}
            >
              <span class="stage-action-handle left" onpointerdown={(ev) => beginDrag(ev, act, 'left')}></span>
              <span>{actionLabel(act.kind)}</span>
              <span class="stage-action-handle right" onpointerdown={(ev) => beginDrag(ev, act, 'right')}></span>
            </div>
          {/each}
        </div>
      </div>
    {/each}

    {#if actions.length === 0}
      <div class="stage-actions-empty">
        {#if studio.selectedClipId}
          <span class="stage-actions-empty-text">
            Aucune action sur <strong>{resolveStageClipLabel(comp, studio.selectedClipId)}</strong> — ajouter au curseur :
          </span>
          <div class="stage-actions-quick-row">
            {#each QUICK_ACTION_KINDS as kind (kind)}
              <button
                type="button"
                class="stage-btn sm"
                onclick={() => addQuickAction(studio.selectedClipId!, kind)}
              >
                + {actionLabel(kind)}
              </button>
            {/each}
          </div>
        {:else}
          <span class="stage-actions-empty-text">
            Aucune barre d’action posée. Sélectionne un élément dans <strong>Distribution</strong> ou choisis un calque :
          </span>
          <div class="stage-actions-quick-row">
            {#each quickPickClips as cid (cid)}
              <button
                type="button"
                class="stage-btn sm"
                onclick={() => studio.selectClip(cid)}
              >
                {resolveStageClipLabel(comp, cid)}
              </button>
            {/each}
            <button
              type="button"
              class="stage-btn sm is-primary"
              onclick={() => (motionWorkspace.timelineMode = 'tracks')}
            >
              Voir toutes les pistes
            </button>
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>
