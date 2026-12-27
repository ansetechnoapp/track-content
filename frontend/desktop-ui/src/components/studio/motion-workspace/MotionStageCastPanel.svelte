<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { StageSemanticRole } from '../../../lib/types';
  import {
    STAGE_ROLE_LABELS,
    detectFloatingGroundWarning,
    resolveStageClipLabel,
  } from './motionStageHelpers';

  interface CastEntry {
    clipId: string;
    label: string;
    role: StageSemanticRole;
    positionY: number;
    isText: boolean;
  }

  const ROLE_CYCLE: StageSemanticRole[] = ['character', 'prop', 'background'];

  function evalPositionYPct(clipId: string, startUs: number, compHeight: number): number {
    const localUs = Math.max(0, studio.playheadUs - startUs);
    const val = studio.evaluateProperty(clipId, 'PositionY', localUs);
    return (val / Math.max(1, compHeight)) * 100;
  }

  const castEntries = $derived.by((): CastEntry[] => {
    const comp = studio.activeComp;
    if (!comp) return [];
    const h = comp.height || 1080;
    const items: CastEntry[] = [];
    for (const c of comp.video_clips) {
      const meta = comp.clip_stage_meta?.[c.clip_id];
      items.push({
        clipId: c.clip_id,
        label: resolveStageClipLabel(comp, c.clip_id),
        role: meta?.role ?? 'prop',
        positionY: evalPositionYPct(c.clip_id, c.start_us, h),
        isText: false,
      });
    }
    for (const c of comp.image_clips) {
      const meta = comp.clip_stage_meta?.[c.clip_id];
      items.push({
        clipId: c.clip_id,
        label: resolveStageClipLabel(comp, c.clip_id),
        role: meta?.role ?? 'prop',
        positionY: evalPositionYPct(c.clip_id, c.start_us, h),
        isText: false,
      });
    }
    for (const c of comp.graphic_clips) {
      const meta = comp.clip_stage_meta?.[c.clip_id];
      items.push({
        clipId: c.clip_id,
        label: resolveStageClipLabel(comp, c.clip_id),
        role: meta?.role ?? 'prop',
        positionY: evalPositionYPct(c.clip_id, c.start_us, h),
        isText: false,
      });
    }
    for (const c of comp.text_clips) {
      const meta = comp.clip_stage_meta?.[c.clip_id];
      items.push({
        clipId: c.clip_id,
        label: resolveStageClipLabel(comp, c.clip_id),
        role: meta?.role ?? 'title',
        positionY: evalPositionYPct(c.clip_id, c.start_us, h),
        isText: true,
      });
    }
    return items;
  });

  const groups = $derived([
    { title: 'Personnages', items: castEntries.filter((e) => e.role === 'character') },
    { title: 'Objets', items: castEntries.filter((e) => e.role === 'prop') },
    { title: 'Décors', items: castEntries.filter((e) => e.role === 'background') },
    { title: 'Textes', items: castEntries.filter((e) => e.role === 'title') },
  ]);

  function cycleRole(entry: CastEntry, e: MouseEvent) {
    e.stopPropagation();
    if (entry.isText) return;
    const idx = ROLE_CYCLE.indexOf(entry.role);
    const next = ROLE_CYCLE[(idx + 1) % ROLE_CYCLE.length];
    void motionWorkspace.setClipStageMeta({ clipId: entry.clipId, role: next });
  }

  function groundClip(clipId: string, e: MouseEvent) {
    e.stopPropagation();
    studio.selectClip(clipId);
    void motionWorkspace.setClipStageMeta({ clipId, groundOffsetY: 0 });
    void motionWorkspace.alignSelectedClips('bottom');
  }

  $effect(() => {
    void motionWorkspace.loadStageWorldCatalog();
  });

  async function addQuickLight() {
    const id = await motionWorkspace.upsertStageLight({
      name: `Lumière ${(studio.activeComp?.stage_lights?.length ?? 0) + 1}`,
      preset: 'warm_key',
      colorHex: '#ffcf87',
      intensity: 0.58,
      radiusPercent: 46,
      upsertKey: { frame: 0, x_percent: 70, y_percent: 28 },
    });
    if (id) {
      motionWorkspace.selectedStageLightId = id;
      studio.selectClip(null);
    }
  }

  async function openWorldsCatalog() {
    await bridge.call('motion.set_mode', { mode: 'worlds' });
    app.openScreen('motion');
  }
</script>

<aside class="stage-cast-panel" aria-label="Distribution Plateau">
  <div class="stage-panel-header">Distribution Plateau</div>
  <div class="stage-world-selector">
    <span
      class="stage-world-dot"
      style={`background:${studio.activeComp?.stage_world?.background_hex ?? 'transparent'};`}
    ></span>
    <select
      aria-label="Ambiance (World)"
      value={studio.activeComp?.stage_world?.world_id ?? ''}
      onchange={(e) => {
        const val = (e.currentTarget as HTMLSelectElement).value;
        void motionWorkspace.applyStageWorld({
          worldId: val || null,
          includeDefaultLights: Boolean(val),
          clearLights: !val,
        });
      }}
    >
      <option value="">Ambiance : Aucune</option>
      {#each motionWorkspace.worldCatalog as w (w.world_id)}
        <option value={w.world_id}>{w.title}</option>
      {/each}
    </select>
    <button type="button" class="stage-btn sm" onclick={() => void openWorldsCatalog()}>
      Catalogue
    </button>
  </div>
  <div class="stage-cast-scroll">
    {#each groups as grp (grp.title)}
      {#if grp.items.length > 0}
        <div>
          <div class="stage-cast-group-title">{grp.title} ({grp.items.length})</div>
          {#each grp.items as item (item.clipId)}
            {@const meta = studio.activeComp?.clip_stage_meta?.[item.clipId]}
            {@const floating = detectFloatingGroundWarning(meta, item.positionY)}
            <div
              class="stage-cast-row"
              class:is-selected={studio.selectedClipId === item.clipId}
              role="button"
              tabindex="0"
              onclick={() => {
                motionWorkspace.selectedStageLightId = null;
                studio.selectClip(item.clipId);
              }}
              onkeydown={(ev) => {
                if (ev.key === 'Enter') {
                  motionWorkspace.selectedStageLightId = null;
                  studio.selectClip(item.clipId);
                }
              }}
            >
              <span class="stage-cast-name">{item.label}</span>
              {#if floating}
                <button
                  type="button"
                  class="stage-warn-pill"
                  title="Flotte au-dessus du sol — Poser"
                  onclick={(ev) => groundClip(item.clipId, ev)}
                >
                  ⚠ Poser
                </button>
              {/if}
              <button
                type="button"
                class="stage-role-pill"
                onclick={(ev) => cycleRole(item, ev)}
              >
                {STAGE_ROLE_LABELS[item.role]}
              </button>
            </div>
          {/each}
        </div>
      {/if}
    {/each}

    <div>
      <div class="stage-cast-group-title">
        Lumières ({studio.activeComp?.stage_lights?.length ?? 0})
      </div>
      {#each studio.activeComp?.stage_lights ?? [] as light (light.light_id)}
        <div
          class="stage-cast-row"
          class:is-selected={motionWorkspace.selectedStageLightId === light.light_id}
          role="button"
          tabindex="0"
          onclick={() => {
            motionWorkspace.selectedStageLightId = light.light_id;
            studio.selectClip(null);
          }}
          onkeydown={(ev) => {
            if (ev.key === 'Enter') {
              motionWorkspace.selectedStageLightId = light.light_id;
              studio.selectClip(null);
            }
          }}
        >
          <span class="stage-world-dot" style={`background:${light.color_hex};`}></span>
          <span class="stage-cast-name">{light.name}</span>
          <button
            type="button"
            class="stage-role-pill"
            title={light.enabled ? 'Masquer la lumière' : 'Afficher la lumière'}
            onclick={(ev) => {
              ev.stopPropagation();
              void motionWorkspace.upsertStageLight({
                lightId: light.light_id,
                enabled: !light.enabled,
              });
            }}
          >
            <Icon name={light.enabled ? 'eye' : 'eyeOff'} size={12} />
          </button>
        </div>
      {/each}
    </div>
  </div>
  <div class="stage-cast-footer">
    <button
      type="button"
      class="stage-btn"
      class:is-primary={motionWorkspace.leftDrawerTab === 'Texte'}
      onclick={() => motionWorkspace.toggleLeftDrawer('Texte')}
    >
      + Texte
    </button>
    <button
      type="button"
      class="stage-btn"
      class:is-primary={motionWorkspace.leftDrawerTab === 'Médias'}
      onclick={() => motionWorkspace.toggleLeftDrawer('Médias')}
    >
      + Média
    </button>
    <button type="button" class="stage-btn" onclick={() => void addQuickLight()}>
      + Lumière
    </button>
  </div>
</aside>
