<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import HomeScreen from './home/HomeScreen.svelte';
  import AgentScriptsScreen from './scripts/AgentScriptsScreen.svelte';
  import SettingsScreen from './settings/SettingsScreen.svelte';
  import ProjectsScreen from './ProjectsScreen.svelte';
</script>

<div class="page-scroll">
  {#if app.screen === 'home'}
    <HomeScreen />

  {:else if app.screen === 'settings'}
    <SettingsScreen />

  {:else if app.screen === 'agent_scripts'}
    <AgentScriptsScreen />

  {:else if app.screen === 'projects' || app.screen === 'import'}
    <ProjectsScreen />

  {:else}
    <div class="page-header">
      <div>
        <div class="panel-eyebrow">Écran canonique</div>
        <h1 class="page-title">{app.currentScreenMeta.label}</h1>
        <p class="page-sub">Écran routé avec le châssis Desktop (`{app.screen}`).</p>
      </div>
      <button class="btn primary" onclick={() => app.openStudioView('montage_video')}>
        Ouvrir le Studio de montage
      </button>
    </div>
  {/if}
</div>
