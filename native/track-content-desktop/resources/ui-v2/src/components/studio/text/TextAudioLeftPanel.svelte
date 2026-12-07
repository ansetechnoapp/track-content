<script lang="ts">
  import TabSkills from '../TabSkills.svelte';
  import TabText from '../TabText.svelte';
  import CapcutCaptionsTab from './CapcutCaptionsTab.svelte';
  import TextScriptTab from './TextScriptTab.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { textAudio } from '../../../lib/textAudio.svelte';
  import type { TextAudioLeftTab } from '../../../lib/textAudioTypes';

  interface TabSpec {
    id: TextAudioLeftTab;
    label: string;
    tooltip: string;
  }

  const TABS: TabSpec[] = [
    { id: 'script', label: 'Script', tooltip: 'Script synchronisé, passages et revue' },
    { id: 'text', label: 'Texte', tooltip: 'Ajouter un texte libre ou stylé sur la timeline' },
    {
      id: 'captions',
      label: 'Sous-titres',
      tooltip: 'Précontrôle, conversion et import CapCut',
    },
    { id: 'skills', label: 'Skills', tooltip: 'Catalogue des skills texte & motion design' },
  ];

  const projectAvailable = $derived((studio.data?.projectId ?? '').trim() !== '');
</script>

<div class="studio-tabbar ta-tabbar">
  {#each TABS as tab (tab.id)}
    <button
      class="studio-tab"
      class:active={!studio.libraryDrawerOpen && textAudio.leftTab === tab.id}
      title={tab.tooltip}
      onclick={() => textAudio.setLeftTab(tab.id)}
    >
      {tab.label}
    </button>
  {/each}
  {#if projectAvailable}
    <button
      class="studio-tab"
      class:active={studio.libraryDrawerOpen}
      title={studio.libraryDrawerOpen
        ? 'Fermer la bibliothèque du projet'
        : 'Ouvrir la bibliothèque du projet'}
      onclick={() => (studio.libraryDrawerOpen = !studio.libraryDrawerOpen)}
    >
      Bibliothèque
    </button>
  {/if}
</div>

<div class="studio-island-body ta-panel-body">
  {#if textAudio.leftTab === 'script'}
    <TextScriptTab />
  {:else if textAudio.leftTab === 'text'}
    <TabText />
  {:else if textAudio.leftTab === 'captions'}
    <CapcutCaptionsTab />
  {:else if textAudio.leftTab === 'skills'}
    <TabSkills section="text_motion" />
  {/if}
</div>

{#if studio.libraryDrawerOpen}
  <div class="ta-library-hint muted">
    La bibliothèque du projet est ouverte dans le tiroir latéral.
  </div>
{/if}

<style>
  .ta-tabbar {
    flex-wrap: wrap;
    row-gap: 4px;
  }
  .ta-panel-body {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
  }
  .ta-library-hint {
    padding: 6px 10px;
    font-size: 11px;
    border-top: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
  }
</style>
