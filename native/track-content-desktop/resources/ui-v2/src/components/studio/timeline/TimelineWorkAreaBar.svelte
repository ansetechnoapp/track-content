<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import { formatHudTs } from './timelineHelpers';
  import { app } from '../../../lib/state.svelte';
  import { bridge } from '../../../lib/ipc';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';

  let {
    comp,
    workScopeOpen = $bindable(),
    quickActionsOpen = $bindable(),
    markerModalOpen = $bindable(),
    displayedWorkArea,
    workAreaDurationUs,
    workAreaFrameCount,
    workAreaScopeLabel,
    hiddenTrackIds,
    canAnimateStill,
    canFindBroll,
    canCutAudio,
    canSubrender,
    workAreaIncludesTrack,
    clearWorkArea,
  }: {
    comp: ExtendedComposition | null;
    workScopeOpen: boolean;
    quickActionsOpen: boolean;
    markerModalOpen: boolean;
    displayedWorkArea: { inUs: number | null; outUs: number | null };
    workAreaDurationUs: number | null;
    workAreaFrameCount: number | null;
    workAreaScopeLabel: string;
    hiddenTrackIds: Set<string>;
    canAnimateStill: boolean;
    canFindBroll: boolean;
    canCutAudio: boolean;
    canSubrender: boolean;
    workAreaIncludesTrack: (trackId: string) => boolean;
    clearWorkArea: () => void;
  } = $props();
</script>

{#if studio.workArea.inUs !== null || studio.workArea.outUs !== null}
  <div class="tl-work-bar">
    <div class="tl-work-hud">
      <span class="tl-work-tag">ZONE</span>
      <span class="mono">IN {formatHudTs(displayedWorkArea.inUs)}</span>
      <span class="mono">OUT {formatHudTs(displayedWorkArea.outUs)}</span>
      {#if workAreaDurationUs !== null && workAreaFrameCount !== null}
        <span class="mono">
          {formatHudTs(workAreaDurationUs)} · {workAreaFrameCount} frames
        </span>
      {:else}
        <span class="muted">Complète In et Out</span>
      {/if}

      <div style="position:relative;">
        <button
          class="tl-work-scope"
          title="Portée de la zone : toutes les pistes ou une piste ciblée"
          onclick={(e) => {
            e.stopPropagation();
            workScopeOpen = !workScopeOpen;
          }}
        >
          {workAreaScopeLabel} ▾
        </button>
        {#if workScopeOpen}
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
          <div class="tl-ctx-menu" style="left:0; top:22px; min-width:170px;" onclick={(e) => e.stopPropagation()}>
            <button
              class="tl-ctx-item"
              onclick={() => {
                studio.workArea = { ...studio.workArea, trackIds: null };
                workScopeOpen = false;
              }}
            >
              <span>{studio.workArea.trackIds ? '○' : '●'} Toutes les pistes</span>
            </button>
            <div class="tl-ctx-sep"></div>
            {#each comp?.tracks ?? [] as tr (tr.track_id)}
              {#if !hiddenTrackIds.has(tr.track_id)}
                {@const checked = workAreaIncludesTrack(tr.track_id)}
                <button
                  class="tl-ctx-item"
                  onclick={() => studio.toggleWorkAreaTrack(tr.track_id)}
                >
                  <span>{checked ? '☑' : '☐'} {tr.name}</span>
                </button>
              {/if}
            {/each}
          </div>
        {/if}
      </div>

      <div style="position:relative;">
        <button
          class="tl-tool-btn"
          style="height:19px; padding:0 6px; color:inherit;"
          onclick={(e) => {
            e.stopPropagation();
            quickActionsOpen = !quickActionsOpen;
          }}
        >
          <span style="display: inline-flex; align-items: center; gap: 6px;">
            <Icon name="sparkles" size={12} />
            <span>Actions rapides ▾</span>
          </span>
        </button>
        {#if quickActionsOpen}
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
          <div class="tl-ctx-menu" style="left:0; top:24px;" onclick={(e) => e.stopPropagation()}>
            <button
              class="tl-ctx-item"
              disabled={!canAnimateStill}
              title={canAnimateStill ? undefined : 'Aucun plan statique dans la zone et la portée choisies'}
              onclick={() => {
                quickActionsOpen = false;
                void studio.copyWorkAreaPrompt('animate_still');
              }}
            >
              <span style="display: inline-flex; align-items: center; gap: 6px;"><Icon name="sparkles" size={12} /><span>Animer plan statique</span></span>
            </button>
            <button
              class="tl-ctx-item"
              disabled={!canFindBroll}
              title={canFindBroll ? undefined : 'Aucune vidéo dans la zone et la portée choisies'}
              onclick={() => {
                quickActionsOpen = false;
                void studio.copyWorkAreaPrompt('find_broll');
              }}
            >
              <span style="display: inline-flex; align-items: center; gap: 6px;"><Icon name="film" size={12} /><span>Trouver B-Roll</span></span>
            </button>
            <button
              class="tl-ctx-item"
              disabled={!canCutAudio}
              title={canCutAudio ? undefined : 'Aucune voix off dans la zone et la portée choisies'}
              onclick={() => {
                quickActionsOpen = false;
                void studio.copyWorkAreaPrompt('audio_cuts');
              }}
            >
              <span style="display: inline-flex; align-items: center; gap: 6px;"><Icon name="scissors" size={12} /><span>Coupe audio / Hésitations</span></span>
            </button>
            <button
              class="tl-ctx-item"
              disabled={!canSubrender}
              title="Rendu test isolé · MP4 en boucle sur la zone In/Out"
              onclick={() => {
                quickActionsOpen = false;
                void bridge
                  .call('studio.work_area.subrender', {
                    inUs: studio.workArea.inUs,
                    outUs: studio.workArea.outUs,
                    trackIds: studio.workArea.trackIds,
                  })
                  .then(() => app.notify('info', 'Rendu test isolé lancé.'))
                  .catch((err) => app.notify('error', String(err)));
              }}
            >
              <span style="display: inline-flex; align-items: center; gap: 6px;"><Icon name="flask" size={12} /><span>Rendu test isolé · MP4 en boucle</span></span>
            </button>
            <button
              class="tl-ctx-item"
              disabled={workAreaDurationUs === null}
              onclick={() => {
                quickActionsOpen = false;
                markerModalOpen = true;
              }}
            >
              <span style="display: inline-flex; align-items: center; gap: 6px;"><Icon name="flag" size={12} /><span>Poser un marqueur et une note</span></span>
            </button>
            <div class="tl-ctx-sep"></div>
            <button
              class="tl-ctx-item"
              disabled={workAreaDurationUs === null}
              onclick={() => {
                quickActionsOpen = false;
                void studio.copyWorkAreaPrompt('full_context');
              }}
            >
              <span style="display: inline-flex; align-items: center; gap: 6px;"><Icon name="copy" size={12} /><span>Copier le contexte complet en JSON</span></span>
            </button>
          </div>
        {/if}
      </div>

      <button
        class="tl-tool-btn"
        style="height:16px; min-width:16px; padding:0 3px; color:inherit; display: inline-flex; align-items: center; justify-content: center;"
        use:tooltip={{ label: 'Effacer la zone de travail', shortcut: 'D' }}
        onclick={clearWorkArea}
      >
        <Icon name="close" size={11} />
      </button>
    </div>
  </div>
{/if}
