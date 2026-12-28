<script lang="ts">
  import Icon from '../../Icon.svelte';
  import TabSkills from '../TabSkills.svelte';
  import AudioSourcesTab from './AudioSourcesTab.svelte';
  import AudioAudacityTab from './AudioAudacityTab.svelte';
  import AudioCuesTab from './AudioCuesTab.svelte';
  import AudioVoiceGeneratorTab from './AudioVoiceGeneratorTab.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { audio } from '../../../lib/audio.svelte';
  import { app } from '../../../lib/state.svelte';
  import type { AudioLeftTab } from '../../../lib/audioTypes';

  interface TabSpec {
    id: AudioLeftTab;
    label: string;
    tooltip: string;
  }

  const TABS: TabSpec[] = [
    { id: 'sources', label: 'Sources', tooltip: 'Sources audio du montage et rendus de production' },
    { id: 'audacity', label: 'Audacity', tooltip: 'Liaison du projet .aup3 et écriture des prises' },
    { id: 'cues', label: 'Repères', tooltip: 'Passages du script et ancrage temporel des SFX' },
    { id: 'skills', label: 'Skills', tooltip: 'Catalogue des skills audio & voix' },
    { id: 'voice', label: 'Voix', tooltip: 'Générateur vocal Edge TTS et Gemini TTS' },
  ];

  const projectAvailable = $derived((studio.data?.projectId ?? '').trim() !== '');
</script>

<div class="studio-tabbar aa-tabbar">
  {#each TABS as tab (tab.id)}
    <button
      class="studio-tab"
      class:active={audio.leftTab === tab.id}
      title={tab.tooltip}
      onclick={() => audio.setLeftTab(tab.id)}
    >
      {tab.label}
    </button>
  {/each}
  <button
    type="button"
    class="studio-tab aa-lib-btn"
    class:active={studio.libraryDrawerOpen}
    title="Ouvrir la bibliothèque du projet"
    aria-label="Ouvrir la bibliothèque du projet"
    onclick={() => (studio.libraryDrawerOpen = !studio.libraryDrawerOpen)}
  >
    <Icon name="folder" size={13} />
  </button>
</div>

<div class="studio-island-body aa-panel-body">
  {#if audio.leftTab === 'sources'}
    <AudioSourcesTab />
  {:else if audio.leftTab === 'audacity'}
    <AudioAudacityTab />
  {:else if audio.leftTab === 'cues'}
    <AudioCuesTab />
  {:else if audio.leftTab === 'skills'}
    <TabSkills section="audio" />
  {:else if audio.leftTab === 'voice'}
    <AudioVoiceGeneratorTab
      projectId={studio.data?.projectId || app.activeProject.projectId || ''}
      compositionId={studio.activeCompId || ''}
    />
  {/if}
</div>

{#if !projectAvailable}
  <div class="aa-library-hint muted">
    Active un projet pour charger ses sources audio et ses rendus.
  </div>
{/if}

<style>
  .aa-tabbar {
    flex: 0 0 auto;
    align-items: center;
    flex-wrap: nowrap;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .aa-tabbar::-webkit-scrollbar {
    display: none;
  }
  .aa-lib-btn {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 4px 7px;
    flex-shrink: 0;
  }
  .aa-panel-body {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
  }
  .aa-library-hint {
    padding: 6px 10px;
    font-size: 11px;
    border-top: 1px solid var(--border-subtle);
  }
</style>
