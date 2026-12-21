<script lang="ts">
  import TabSkills from '../TabSkills.svelte';
  import AudioSourcesTab from './AudioSourcesTab.svelte';
  import AudioAudacityTab from './AudioAudacityTab.svelte';
  import AudioCuesTab from './AudioCuesTab.svelte';
  import AudioVoiceGeneratorTab from './AudioVoiceGeneratorTab.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { audio } from '../../../lib/audio.svelte';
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
    { id: 'library', label: 'Bibliothèque', tooltip: 'Bibliothèque média du projet (audio)' },
    { id: 'voice', label: 'Voix', tooltip: 'Générateur vocal Edge TTS et Google Gemini' },
  ];

  const projectAvailable = $derived((studio.data?.projectId ?? '').trim() !== '');
</script>

<div class="studio-tabbar aa-tabbar">
  {#each TABS as tab (tab.id)}
    <button
      class="studio-tab"
      class:active={tab.id === 'library'
        ? studio.libraryDrawerOpen
        : !studio.libraryDrawerOpen && audio.leftTab === tab.id}
      title={tab.tooltip}
      onclick={() => {
        if (tab.id === 'library') {
          studio.libraryDrawerOpen = !studio.libraryDrawerOpen;
          return;
        }
        audio.setLeftTab(tab.id);
        if (studio.libraryDrawerOpen) studio.libraryDrawerOpen = false;
      }}
    >
      {tab.label}
    </button>
  {/each}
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
    <AudioVoiceGeneratorTab />
  {:else if audio.leftTab === 'library'}
    <div class="aa-library-hint muted">
      La bibliothèque média du projet est ouverte dans le tiroir latéral.
    </div>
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
    flex-wrap: wrap;
    row-gap: 4px;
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
