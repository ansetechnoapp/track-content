<script lang="ts">
  import { onMount } from 'svelte';
  import '../../styles/assisted-queue.css';
  import { browser } from '../../lib/browser.svelte';
  import { navigatorActions } from '../../lib/navigatorActions.svelte';
  import { assistedGeneration } from '../../lib/assistedGeneration.svelte';

  let {
    variant = 'titlebar',
  }: {
    variant?: 'titlebar' | 'dock';
  } = $props();

  onMount(() => {
    if (!assistedGeneration.jobs.length) void assistedGeneration.refresh();
  });

  const captureTooltip = $derived(
    navigatorActions.controlled
      ? 'Activer le mode sélection pour capturer des médias vers le projet'
      : 'Activer la capture média (la première activation rouvre rapidement les onglets en mode capture)',
  );
  const armedJob = $derived(assistedGeneration.activeArmedJob);
</script>

<div class="nav-actions-group" class:in-titlebar={variant === 'titlebar'} class:in-dock={variant === 'dock'}>
  {#if variant === 'dock'}
    <div class="nav-actions-dock-left">
      <button
        type="button"
        class="media-pill-btn"
        title={navigatorActions.activeProjectId
          ? 'Ouvrir les médias du projet dans Visuels'
          : 'Choisir un projet actif'}
        onclick={() => navigatorActions.openMediaOrProject()}
      >
        <span>{navigatorActions.activeProjectId ? 'Médias' : 'Choisir un projet'}</span>
        {#if navigatorActions.projectMediaCount !== null}
          <span class="media-pill-count mono">{navigatorActions.projectMediaCount}</span>
        {/if}
      </button>
      <button
        type="button"
        class="toolbar-btn"
        title="Afficher les sessions et onglets ouverts"
        onclick={() => browser.call('browser.dock_overlay.set', { open: !browser.dockOverlayOpen })}
      >
        Sessions et onglets
      </button>
    </div>
  {:else}
    <button
      type="button"
      class="media-pill-btn"
      title={navigatorActions.activeProjectId
        ? 'Ouvrir les médias du projet dans Visuels'
        : 'Choisir un projet actif'}
      onclick={() => navigatorActions.openMediaOrProject()}
    >
      <span>{navigatorActions.activeProjectId ? 'Médias' : 'Projet'}</span>
      {#if navigatorActions.projectMediaCount !== null}
        <span class="media-pill-count mono">{navigatorActions.projectMediaCount}</span>
      {/if}
    </button>
  {/if}

  {#if armedJob}
    <button
      type="button"
      class="asq-nav-armed-pill"
      title="Téléchargement armé vers « {armedJob.projectTitle} » ({armedJob.providerLabel}) — cliquer pour recopier le prompt"
      onclick={() => void assistedGeneration.copyPrompt(armedJob)}
    >
      <span>⚡ Armé · {armedJob.projectTitle}</span>
    </button>
  {/if}

  <div class="nav-actions-capture">
    {#if navigatorActions.captureArming}
      <span class="capture-status-pill" role="status">
        <i></i>
        <span class="capture-status-full">Activation de la capture…</span>
      </span>
      <button
        type="button"
        class="toolbar-btn"
        title="Annuler la capture; les onglets restent ouverts"
        onclick={() => navigatorActions.toggleCapturePicker()}
      >
        Annuler
      </button>
    {:else if navigatorActions.captureModeActive}
      <span
        class="capture-status-pill mono"
        role="status"
        title={`Mode capture actif · ${navigatorActions.selectedCount} média(s) sélectionné(s)`}
      >
        <i></i>
        <span class="capture-status-full">
          Capture · {navigatorActions.selectedCount}
          {navigatorActions.selectedCount <= 1 ? 'sélectionné' : 'sélectionnés'}
        </span>
        <span class="capture-status-compact">{navigatorActions.selectedCount}</span>
      </span>
      {#if navigatorActions.selectedCount > 0 || navigatorActions.pendingImport}
        <button
          type="button"
          class="toolbar-btn primary"
          title={navigatorActions.pendingImport
            ? 'Vérifier les fichiers déjà reçus de l’import interrompu'
            : 'Importer la sélection dans le projet actif'}
          onclick={() => navigatorActions.importSelectedMedia()}
        >
          {navigatorActions.pendingImport
            ? 'Reprendre l’import'
            : `Importer (${navigatorActions.selectedCount})`}
        </button>
      {/if}
      {#if navigatorActions.picking}
        <button
          type="button"
          class="toolbar-btn icon-only"
          title={navigatorActions.selectedCount > 0
            ? 'Mettre la sélection en pause'
            : 'Quitter le mode capture'}
          aria-label={navigatorActions.selectedCount > 0
            ? 'Mettre la sélection en pause'
            : 'Quitter le mode capture'}
          onclick={() => navigatorActions.toggleCapturePicker()}
        >
          ×
        </button>
      {:else if !navigatorActions.pendingImport}
        <button
          type="button"
          class="toolbar-btn"
          title="Reprendre la sélection sur la page; la recharger vide la sélection"
          onclick={() => navigatorActions.toggleCapturePicker()}
        >
          Continuer
        </button>
      {/if}
    {:else}
      {#if navigatorActions.activePage?.detached}
        <button
          type="button"
          class="toolbar-btn primary"
          title="Ré-ancrer la fenêtre détachée dans le navigateur intégré"
          onclick={() => navigatorActions.detachOrReattachActivePage()}
        >
          Ré-ancrer
        </button>
      {:else if navigatorActions.activePage && navigatorActions.isAuthPage}
        <button
          type="button"
          class="toolbar-btn"
          disabled={navigatorActions.tabsLocked}
          title="Ouvrir dans une fenêtre autonome pour connexion Google 2FA / Passkeys"
          onclick={() => navigatorActions.detachOrReattachActivePage()}
        >
          Détacher (2FA)
        </button>
      {/if}
      <button
        type="button"
        class="toolbar-btn primary"
        title={captureTooltip}
        onclick={() => navigatorActions.toggleCapturePicker()}
      >
        Capturer des médias
      </button>
    {/if}
  </div>
</div>
