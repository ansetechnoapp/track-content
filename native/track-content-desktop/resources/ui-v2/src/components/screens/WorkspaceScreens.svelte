<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import HomeScreen from './home/HomeScreen.svelte';
  import AgentScriptsScreen from './scripts/AgentScriptsScreen.svelte';
  import SettingsScreen from './settings/SettingsScreen.svelte';
  import ProjectsScreen from './ProjectsScreen.svelte';
  import ImportScreen from './ImportScreen.svelte';
  import { STUDIO_VIEWS } from '../../lib/catalog';

  const activeStudioMeta = $derived(
    STUDIO_VIEWS.find((v) => v.id === app.studioView) ?? STUDIO_VIEWS[0],
  );
</script>

<div class="page-scroll">
  {#if app.screen === 'editing_studio'}
    <!-- Vues Studio 2..10 en attente de leur lot dédié (Lot 1B à Lot 10) -->
    <div class="page-header">
      <div>
        <div class="panel-eyebrow">Studio de montage · Vue {activeStudioMeta.label}</div>
        <h1 class="page-title">{activeStudioMeta.label}</h1>
        <p class="page-sub">{activeStudioMeta.detail}</p>
      </div>
      <button class="btn primary" onclick={() => app.openStudioView('montage_video')}>
        Revenir à Montage vidéo
      </button>
    </div>
    <div class="panel-card" style="margin-top:14px;">
      <div class="panel-eyebrow">Migration parité 1:1</div>
      <h2 class="panel-h2">Vue planifiée selon la feuille de route UI v2</h2>
      <p class="sec" style="margin:0;">
        La vue <strong>{activeStudioMeta.label}</strong> conserve son emplacement exact dans la navigation Studio
        et sera portée vue par vue après validation de la Vue 1 (<code>Montage vidéo</code>).
        Le mode <code>egui</code> par défaut reste disponible à tout moment sans perte de données.
      </p>
    </div>

  {:else if app.screen === 'home'}
    <HomeScreen />

  {:else if app.screen === 'settings'}
    <SettingsScreen />

  {:else if app.screen === 'agent_scripts'}
    <AgentScriptsScreen />

  {:else if app.screen === 'projects'}
    <ProjectsScreen />

  {:else if app.screen === 'import'}
    <ImportScreen />

  {:else}
    <div class="page-header">
      <div>
        <div class="panel-eyebrow">Écran canonique</div>
        <h1 class="page-title">{app.currentScreenMeta.label}</h1>
        <p class="page-sub">Écran routé en parité 1:1 avec le châssis Desktop (`{app.screen}`).</p>
      </div>
      <button class="btn primary" onclick={() => app.openStudioView('montage_video')}>
        Ouvrir le Studio de montage
      </button>
    </div>
  {/if}
</div>
