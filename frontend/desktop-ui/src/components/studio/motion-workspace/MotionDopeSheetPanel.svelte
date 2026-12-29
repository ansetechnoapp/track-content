<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import {
    normalizeAnimationProperty,
    normalizeKeyframeInterpolation,
  } from '../../../lib/studio/studioHelpers';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { isEditableKeyboardTarget, isImeComposing } from '../../../lib/keyboardTarget';
  import {
    MOTION_ANIM_PROPERTIES,
    computeShiftedFrames,
    computeStretchedFrames,
    keyframeSelectionKey,
  } from './motionKeyframeHelpers';

  const comp = $derived(studio.activeComp);
  const groups = $derived(comp?.transform_groups ?? []);
  const targetId = $derived(motionWorkspace.selectedGroupId ?? studio.selectedClipId);
  const activeGroup = $derived(
    motionWorkspace.selectedGroupId
      ? groups.find((g) => g.group_id === motionWorkspace.selectedGroupId) ?? null
      : null,
  );

  const targetLabel = $derived(
    activeGroup
      ? `Parent 2D · ${activeGroup.name}`
      : (studio.selectedClip?.label ?? 'Aucun clip'),
  );

  const clipKeyframes = $derived(
    comp && targetId ? (comp.keyframes ?? []).filter((k) => k.clip_id === targetId) : [],
  );

  const clipTiming = $derived.by(() => {
    if (!comp || !targetId) return { startUs: 0, durationUs: 4_000_000 };
    if (activeGroup) {
      let minStart = Infinity;
      let maxEnd = 0;
      for (const mid of activeGroup.member_clip_ids) {
        const found =
          comp.video_clips.find((c) => c.clip_id === mid) ??
          comp.image_clips.find((c) => c.clip_id === mid) ??
          comp.text_clips.find((c) => c.clip_id === mid) ??
          comp.graphic_clips.find((c) => c.clip_id === mid) ??
          comp.quiz_clips.find((c) => c.clip_id === mid);
        if (found) {
          minStart = Math.min(minStart, found.start_us);
          maxEnd = Math.max(maxEnd, found.start_us + found.duration_us);
        }
      }
      if (minStart < Infinity) {
        return { startUs: minStart, durationUs: Math.max(200_000, maxEnd - minStart) };
      }
    }
    const found =
      comp.video_clips.find((c) => c.clip_id === targetId) ??
      comp.image_clips.find((c) => c.clip_id === targetId) ??
      comp.text_clips.find((c) => c.clip_id === targetId) ??
      comp.graphic_clips.find((c) => c.clip_id === targetId) ??
      comp.quiz_clips.find((c) => c.clip_id === targetId);
    return {
      startUs: found?.start_us ?? 0,
      durationUs: Math.max(200_000, found?.duration_us ?? 4_000_000),
    };
  });

  const fps = $derived(comp ? comp.fps_num / Math.max(1, comp.fps_den) : 30);
  const totalFrames = $derived(Math.max(1, Math.round((clipTiming.durationUs / 1_000_000) * fps)));
  const currentFrame = $derived(
    Math.max(0, Math.round((Math.max(0, studio.playheadUs - clipTiming.startUs) / 1_000_000) * fps)),
  );

  const visibleProps = $derived(
    motionWorkspace.filterAnimatedOnly
      ? MOTION_ANIM_PROPERTIES.filter((p) =>
          clipKeyframes.some(
            (k) => normalizeAnimationProperty(k.property) === normalizeAnimationProperty(p.id),
          ),
        )
      : MOTION_ANIM_PROPERTIES,
  );

  let rowsEl = $state<HTMLElement | null>(null);
  let dragPreview = $state<{
    map: Map<string, number>;
    label: string;
  } | null>(null);
  let lassoRect = $state<{ left: number; top: number; width: number; height: number } | null>(null);

  function startKeyDrag(
    e: PointerEvent,
    propId: string,
    frame: number,
    laneEl: HTMLElement | null,
  ): void {
    if (!targetId || !laneEl || e.button !== 0) return;
    e.stopPropagation();
    const kfKey = keyframeSelectionKey(targetId, propId, frame);
    if (e.ctrlKey || e.metaKey || e.shiftKey) {
      motionWorkspace.selectKeyframe(kfKey, true);
    } else if (!motionWorkspace.selectedKeyframeKeys.includes(kfKey)) {
      motionWorkspace.selectKeyframe(kfKey, false);
    }

    const activeKeys = motionWorkspace.selectedKeyframeKeys.includes(kfKey)
      ? motionWorkspace.selectedKeyframeKeys
      : [kfKey];

    const entries = clipKeyframes
      .filter((k) => activeKeys.includes(keyframeSelectionKey(targetId, k.property, k.frame)))
      .map((k) => ({
        key: keyframeSelectionKey(targetId, k.property, k.frame),
        property: k.property,
        frame: k.frame,
        value: k.value,
        interpolation: normalizeKeyframeInterpolation(k.interpolation),
      }));

    const startX = e.clientX;
    const laneWidth = Math.max(40, laneEl.getBoundingClientRect().width);
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      const dx = ev.clientX - startX;
      if (Math.abs(dx) > 3) moved = true;
      if (!moved) return;
      const deltaFrames = Math.round((dx / laneWidth) * totalFrames);
      const isStretch = ev.altKey && entries.length >= 2;
      const nextMap = isStretch
        ? computeStretchedFrames(entries, kfKey, frame + deltaFrames, totalFrames)
        : computeShiftedFrames(entries, deltaFrames, totalFrames);
      dragPreview = {
        map: nextMap,
        label: isStretch ? 'Étirement' : `Δ ${deltaFrames >= 0 ? '+' : ''}${deltaFrames} img`,
      };
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      const preview = dragPreview;
      dragPreview = null;
      if (!moved || !preview) {
        motionWorkspace.selectedAnimProp = propId;
        void studio.seek(clipTiming.startUs + Math.round((frame / fps) * 1_000_000));
        return;
      }

      const remove: Array<{ property: string; frame: number }> = [];
      const upsert: Array<{
        property: string;
        frame: number;
        value: number;
        interpolation: 'Hold' | 'Linear' | 'CubicBezier';
        x1?: number;
        y1?: number;
        x2?: number;
        y2?: number;
      }> = [];
      const nextSelected: string[] = [];

      for (const ent of entries) {
        const nextFrame = preview.map.get(ent.key) ?? ent.frame;
        if (nextFrame !== ent.frame) {
          remove.push({ property: ent.property, frame: ent.frame });
        }
        upsert.push({
          property: ent.property,
          frame: nextFrame,
          value: ent.value,
          interpolation: ent.interpolation.kind,
          x1: ent.interpolation.x1,
          y1: ent.interpolation.y1,
          x2: ent.interpolation.x2,
          y2: ent.interpolation.y2,
        });
        nextSelected.push(keyframeSelectionKey(targetId, ent.property, nextFrame));
      }

      if (remove.length > 0) {
        void motionWorkspace.batchUpdateKeyframes(targetId, remove, upsert);
        motionWorkspace.setSelectedKeyframes(nextSelected);
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function startLasso(e: PointerEvent): void {
    if (!rowsEl || e.button !== 0) return;
    const targetEl = e.target as HTMLElement | null;
    if (targetEl?.closest('.motion-ds-key') || targetEl?.closest('button')) return;
    const rect = rowsEl.getBoundingClientRect();
    const startX = e.clientX;
    const startY = e.clientY;
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      const dx = ev.clientX - startX;
      const dy = ev.clientY - startY;
      if (Math.abs(dx) > 4 || Math.abs(dy) > 4) moved = true;
      if (!moved || !rowsEl) return;
      const left = Math.min(startX, ev.clientX) - rect.left;
      const top = Math.min(startY, ev.clientY) - rect.top + rowsEl.scrollTop;
      const width = Math.abs(dx);
      const height = Math.abs(dy);
      lassoRect = { left, top, width, height };

      const selBox = {
        left: Math.min(startX, ev.clientX),
        right: Math.max(startX, ev.clientX),
        top: Math.min(startY, ev.clientY),
        bottom: Math.max(startY, ev.clientY),
      };
      const hitKeys: string[] = [];
      for (const el of rowsEl.querySelectorAll<HTMLElement>('.motion-ds-key[data-kf-key]')) {
        const kr = el.getBoundingClientRect();
        if (
          kr.right >= selBox.left &&
          kr.left <= selBox.right &&
          kr.bottom >= selBox.top &&
          kr.top <= selBox.bottom
        ) {
          const k = el.dataset.kfKey;
          if (k) hitKeys.push(k);
        }
      }
      motionWorkspace.setSelectedKeyframes(hitKeys);
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      lassoRect = null;
      if (!moved) {
        motionWorkspace.clearKeyframeSelection();
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  async function toggleKeyframeAtPlayhead(propId: string): Promise<void> {
    if (!targetId) return;
    const norm = normalizeAnimationProperty(propId);
    const existing = clipKeyframes.find(
      (k) => normalizeAnimationProperty(k.property) === norm && k.frame === currentFrame,
    );
    if (existing) {
      await studio.updateClipExtended(targetId, {
        removeKeyframe: { frame: currentFrame, property: propId },
      });
    } else {
      const localUs = Math.max(0, studio.playheadUs - clipTiming.startUs);
      const val = studio.evaluateProperty(targetId, propId, localUs);
      await studio.updateClipExtended(targetId, {
        setKeyframe: {
          property: propId,
          frame: currentFrame,
          value: val,
          interpolation: 'Linear',
        },
      });
    }
  }

  function handleKeyDown(e: KeyboardEvent): void {
    if (isEditableKeyboardTarget(e.target) || isImeComposing(e)) return;
    if ((e.key === 'Delete' || e.key === 'Backspace') && targetId && motionWorkspace.selectedKeyframeKeys.length > 0) {
      e.preventDefault();
      void motionWorkspace.deleteSelectedKeyframes(targetId);
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

<div class="motion-dopesheet">
  <div class="motion-ds-toolbar">
    <div class="motion-ds-actions">
      <span class="motion-ds-title">Dope Sheet · {targetLabel}</span>
      {#if activeGroup}
        <span class="motion-null-badge">PARENT 2D</span>
      {/if}
      {#if groups.length > 0}
        <select
          class="motion-curve-prop-select"
          value={motionWorkspace.selectedGroupId ?? ''}
          onchange={(e) => {
            const val = (e.currentTarget as HTMLSelectElement).value;
            motionWorkspace.selectedGroupId = val || null;
          }}
        >
          <option value="">Clip sélectionné</option>
          {#each groups as grp (grp.group_id)}
            <option value={grp.group_id}>Parent 2D · {grp.name}</option>
          {/each}
        </select>
      {/if}
      {#if dragPreview}
        <span class="motion-ds-drag-badge">{dragPreview.label}</span>
      {/if}
    </div>
    <div class="motion-ds-actions">
      <button
        type="button"
        class="motion-mini-btn"
        class:active={motionWorkspace.filterAnimatedOnly}
        onclick={() => (motionWorkspace.filterAnimatedOnly = !motionWorkspace.filterAnimatedOnly)}
      >
        Animées (U)
      </button>
      <button
        type="button"
        class="motion-mini-btn"
        disabled={!targetId}
        onclick={() => targetId && motionWorkspace.applyEasyEaseToSelection(targetId)}
      >
        Easy Ease (F9)
      </button>
      <button
        type="button"
        class="motion-mini-btn"
        disabled={!targetId || motionWorkspace.selectedKeyframeKeys.length === 0}
        onclick={() => targetId && motionWorkspace.copySelectedKeyframes(targetId)}
      >
        Copier
      </button>
      <button
        type="button"
        class="motion-mini-btn"
        disabled={!targetId || motionWorkspace.copiedKeyframes.length === 0}
        onclick={() => targetId && motionWorkspace.pasteKeyframesAtFrame(targetId, currentFrame)}
      >
        Coller
      </button>
      <button
        type="button"
        class="motion-mini-btn"
        disabled={!targetId || motionWorkspace.selectedKeyframeKeys.length === 0}
        onclick={() => targetId && motionWorkspace.deleteSelectedKeyframes(targetId)}
      >
        Suppr.
      </button>
    </div>
  </div>

  {#if !targetId}
    <div class="motion-empty-hint">Sélectionnez un calque ou un Objet nul (Parent 2D) pour éditer ses clés.</div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="motion-ds-rows" bind:this={rowsEl} onpointerdown={startLasso}>
      {#if lassoRect}
        <div
          class="motion-ds-lasso"
          style="left:{lassoRect.left}px; top:{lassoRect.top}px; width:{lassoRect.width}px; height:{lassoRect.height}px;"
        ></div>
      {/if}
      {#each visibleProps as prop (prop.id)}
        {@const norm = normalizeAnimationProperty(prop.id)}
        {@const kfs = clipKeyframes.filter((k) => normalizeAnimationProperty(k.property) === norm)}
        {@const hasHere = kfs.some((k) => k.frame === currentFrame)}
        <div
          class="motion-ds-row"
          class:selected={motionWorkspace.selectedAnimProp === prop.id}
        >
          <button
            type="button"
            class="motion-ds-prop"
            onclick={() => (motionWorkspace.selectedAnimProp = prop.id)}
          >
            {prop.label}
          </button>
          <button
            type="button"
            class="motion-ds-diamond-btn"
            class:active={hasHere}
            onclick={() => toggleKeyframeAtPlayhead(prop.id)}
          >
            {hasHere ? '◆' : '◇'}
          </button>
          <div class="motion-ds-lane">
            <div
              class="motion-ds-playhead"
              style="left: {Math.min(100, (currentFrame / totalFrames) * 100)}%"
            ></div>
            {#each kfs as kf (kf.frame)}
              {@const kfKey = keyframeSelectionKey(targetId, prop.id, kf.frame)}
              {@const previewFrame = dragPreview?.map.get(kfKey) ?? kf.frame}
              {@const isSelected = motionWorkspace.selectedKeyframeKeys.includes(kfKey)}
              <button
                type="button"
                class="motion-ds-key"
                class:selected={isSelected}
                data-kf-key={kfKey}
                style="left: {Math.min(100, (previewFrame / totalFrames) * 100)}%"
                title="Frame {previewFrame} · {kf.value.toFixed(2)}"
                onpointerdown={(e) =>
                  startKeyDrag(e, prop.id, kf.frame, (e.currentTarget as HTMLElement).parentElement)}
              >
                ◆
              </button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
