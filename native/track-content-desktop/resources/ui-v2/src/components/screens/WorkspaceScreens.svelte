<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import AsyncView from '../AsyncView.svelte';

  const loadHomeScreen = () => import('./home/HomeScreen.svelte');
  const loadSettingsScreen = () => import('./settings/SettingsScreen.svelte');
  const loadAgentScriptsScreen = () => import('./scripts/AgentScriptsScreen.svelte');
  const loadProjectsScreen = () => import('./ProjectsScreen.svelte');
</script>

<div class="page-scroll">
  {#if app.screen === 'home'}
    <AsyncView loader={loadHomeScreen} />

  {:else if app.screen === 'settings'}
    <AsyncView loader={loadSettingsScreen} />

  {:else if app.screen === 'agent_scripts'}
    <AsyncView loader={loadAgentScriptsScreen} />

  {:else if app.screen === 'projects' || app.screen === 'import'}
    <AsyncView loader={loadProjectsScreen} />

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
