<script lang="ts">
  import Icon from '../../Icon.svelte';
  import ZoneLockShield from '../ZoneLockShield.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { visuals } from '../../../lib/visualsStore.svelte';
  import { isAudioOnlyTrack } from './visualsTimelineHelpers';
  import type { VisualsVoiceInfo } from './visualsTimelineAdapter';

  let {
    comp,
    passagesCount,
    placementsCount,
    voiceInfo,
  }: {
    comp: ExtendedComposition | null;
    passagesCount: number;
    placementsCount: number;
    voiceInfo: VisualsVoiceInfo;
  } = $props();

  const tracks = $derived(comp?.tracks ?? []);
  function isTransferable(t: (typeof tracks)[number]): boolean {
    return !t.locked && !isAudioOnlyTrack(comp, t);
  }
</script>

<div class="tl-headers vt-headers">
  {#if visuals.preparationExpanded}
    <div class="vt-prep-group" style="position:relative;">
      <ZoneLockShield projectId={app.activeProject.projectId} scope="visuals" resourceId={app.activeProject.projectId || '*'} zoneLabel="Préparation Visuels" />
      <div class="vt-head" style="height:38px;">
        <span class="vt-name">Script / Passages</span>
        <span class="vt-count">{passagesCount}</span>
        <div class="tl-track-actions">
          <button type="button" class="icon-btn" class:active={visuals.scriptTrackLocked} onclick={() => (visuals.scriptTrackLocked = !visuals.scriptTrackLocked)}><Icon name={visuals.scriptTrackLocked ? 'lock' : 'unlock'} size={11} /></button>
          <button type="button" class="icon-btn" class:active={!visuals.scriptTrackVisible} onclick={() => (visuals.scriptTrackVisible = !visuals.scriptTrackVisible)}><Icon name={visuals.scriptTrackVisible ? 'eye' : 'eyeOff'} size={11} /></button>
        </div>
      </div>
      <div class="vt-head" style="height:38px;">
        <span class="vt-name">Voix · Waveform</span>
        {#if voiceInfo.track}
          <div class="tl-track-actions">
            <button type="button" class="icon-btn" class:active={voiceInfo.track.locked} onclick={() => void studio.toggleTrackField(voiceInfo.track!.track_id, 'locked')}><Icon name={voiceInfo.track.locked ? 'lock' : 'unlock'} size={11} /></button>
            <button type="button" class="icon-btn" class:active={voiceInfo.track.muted} onclick={() => void studio.toggleTrackField(voiceInfo.track!.track_id, 'muted')}><Icon name={voiceInfo.track.muted ? 'volumeOff' : 'volume'} size={11} /></button>
          </div>
        {/if}
      </div>
      <div class="vt-head" style="height:42px;">
        <span class="vt-name">Visuels · Recherche</span>
        <span class="vt-count">{placementsCount}</span>
        <div class="tl-track-actions">
          <button type="button" class="icon-btn" class:active={visuals.researchTrackLocked} onclick={() => (visuals.researchTrackLocked = !visuals.researchTrackLocked)}><Icon name={visuals.researchTrackLocked ? 'lock' : 'unlock'} size={11} /></button>
          <button type="button" class="icon-btn" class:active={!visuals.researchTrackVisible} onclick={() => (visuals.researchTrackVisible = !visuals.researchTrackVisible)}><Icon name={visuals.researchTrackVisible ? 'eye' : 'eyeOff'} size={11} /></button>
        </div>
      </div>
    </div>
  {/if}
  {#each tracks as track (track.track_id)}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="vt-head" class:is-target={track.track_id === visuals.targetTrackId} style="height:36px;" onclick={() => (isTransferable(track) ? (visuals.targetTrackId = track.track_id) : app.notify('info', 'Sélectionne une piste vidéo ou image déverrouillée.'))}>
      <span class="vt-name">{track.name}</span>
      {#if track.track_id === visuals.targetTrackId}<span class="vt-target-tag">CIBLE</span>{/if}
      <div class="tl-track-actions">
        <button type="button" class="icon-btn" class:active={track.locked} onclick={(e) => { e.stopPropagation(); void studio.toggleTrackField(track.track_id, 'locked'); }}><Icon name={track.locked ? 'lock' : 'unlock'} size={11} /></button>
        <button type="button" class="icon-btn" class:active={!track.visible} onclick={(e) => { e.stopPropagation(); void studio.toggleTrackField(track.track_id, 'visible'); }}><Icon name={track.visible ? 'eye' : 'eyeOff'} size={11} /></button>
        <button type="button" class="icon-btn" class:active={track.muted} onclick={(e) => { e.stopPropagation(); void studio.toggleTrackField(track.track_id, 'muted'); }}><Icon name={track.muted ? 'volumeOff' : 'volume'} size={11} /></button>
      </div>
    </div>
  {/each}
</div>
