<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { hyperframes } from '../../lib/hyperframes.svelte';
  import { voiceStudio } from '../../lib/voiceStudio.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';
  import { creatorsRadar } from '../../lib/creatorsRadar.svelte';
  import { codeArtefacts } from '../../lib/codeArtefactsStore.svelte';
  import type { HyperframesViewportRect } from '../../lib/types';

  let { useSharedErrorFeedback = false }: { useSharedErrorFeedback?: boolean } = $props();
  let viewportSlot = $state<HTMLDivElement>();
  let observer: ResizeObserver | null = null;

  const badge = $derived.by(() => {
    switch (hyperframes.snapshot?.statusBadge) {
      case 'starting': return { label: 'DÉMARRAGE…', color: 'var(--accent)' };
      case 'checking': return { label: 'VÉRIFICATION…', color: 'var(--accent)' };
      case 'connected': return { label: 'CONNECTÉ', color: 'var(--success)' };
      case 'retry': return { label: 'À RÉESSAYER', color: 'var(--warning)' };
      case 'offline': return { label: 'HORS LIGNE', color: 'var(--warning)' };
      default: return { label: 'EN ATTENTE', color: 'var(--text-muted)' };
    }
  });

  function rectFromSlot(): HyperframesViewportRect | null {
    if (!viewportSlot) return null;
    const rect = viewportSlot.getBoundingClientRect();
    if (rect.width <= 1 || rect.height <= 1) return null;
    return { x: rect.left, y: rect.top, width: rect.width, height: rect.height };
  }

  function syncViewport(): void {
    const overlayOccluding =
      app.popover !== null ||
      workspaceLeases.jobsTrayOpen ||
      app.createModalOpen ||
      app.commandPaletteOpen ||
      workspaceHub.modalOpen ||
      voiceStudio.labOpen ||
      workspaceHub.locked ||
      creatorsRadar.activePlayerVideo !== null ||
      codeArtefacts.pendingDeletePaths.length > 0 ||
      app.sidebarHoverOpen;
    const rect = rectFromSlot();
    const visible =
      app.screen === 'hyperframes_studio' &&
      !app.workPanelExpanded &&
      rect !== null;
    hyperframes.syncViewport(visible, rect, overlayOccluding, useSharedErrorFeedback);
  }

  onMount(() => {
    hyperframes.init();
    observer = new ResizeObserver(syncViewport);
    if (viewportSlot) observer.observe(viewportSlot);
    window.addEventListener('resize', syncViewport);
    const timer = window.setInterval(() => void hyperframes.refresh(), 500);
    syncViewport();
    return () => {
      observer?.disconnect();
      window.removeEventListener('resize', syncViewport);
      window.clearInterval(timer);
      hyperframes.syncViewport(false, null, false, useSharedErrorFeedback);
    };
  });

  $effect(() => {
    app.screen;
    app.sidebarOpen;
    app.popover;
    app.createModalOpen;
    app.commandPaletteOpen;
    workspaceHub.modalOpen;
    workspaceHub.locked;
    creatorsRadar.activePlayerVideo;
    app.sidebarHoverOpen;
    app.workPanelVisible;
    app.workPanelExpanded;
    app.workPanelWidth;
    app.workPanelDock;
    hyperframes.snapshot?.connected;
    hyperframes.snapshot?.error;
    workspaceLeases.jobsTrayOpen;
    voiceStudio.labOpen;
    codeArtefacts.pendingDeletePaths.length;
    requestAnimationFrame(syncViewport);
  });

  const hfState = $derived(hyperframes.snapshot);
  const busy = $derived(hfState?.starting || hfState?.checking || false);
  const startEnabled = $derived(
    !busy &&
      !!app.activeProject.projectId &&
      !(hfState?.connected && !hfState.error),
  );
  const startHint = $derived(
    !app.activeProject.projectId
      ? 'Sélectionne un projet actif avant de démarrer.'
      : hfState?.connected && !hfState.error
        ? 'HyperFrames Studio répond déjà.'
        : 'Créer l’espace HyperFrames manquant et lancer le service local.',
  );
</script>

<section class="hyperframes-workspace">
  <header class="hf-header">
    <div class="hf-title-row">
      <h1>HyperFrames Studio</h1>
      <span class="hf-badge" style={`--badge:${badge.color}`}>{badge.label}</span>
      <code>{hfState?.currentUrl || ''}</code>
    </div>
    <div class="hf-actions">
      <button
        class="hf-btn hf-start"
        disabled={!startEnabled}
        title={startHint}
        onclick={() => hyperframes.startOrRetry(app.activeProject.projectId)}
      >
        {hfState?.starting ? 'Démarrage…' : 'Réessayer'}
      </button>
      <button class="hf-icon" disabled={busy} title="Rafraîchir la page" onclick={() => hyperframes.reload()}>↻</button>
      <span class="hf-separator"></span>
      <button class="hf-icon" disabled={!hfState?.canGoForward || busy} title="Suivant" onclick={() => hyperframes.forward()}>-&gt;</button>
      <button class="hf-icon" disabled={!hfState?.canGoBack || busy} title="Précédent" onclick={() => hyperframes.back()}>&lt;-</button>
    </div>
  </header>

  {#if hfState?.notice && (!useSharedErrorFeedback || !hfState.noticeIsError)}
    <div class="hf-notice">{hfState.notice}</div>
  {/if}

  {#if hfState?.windowsSupported === false}
    <div class="hf-fallback">HyperFrames Studio intégré est disponible dans la version Windows du logiciel.</div>
  {:else}
    <div bind:this={viewportSlot} class="hf-viewport-slot">
      {#if !hfState?.connected || hfState.error}
        <div class="hf-card">
          {#if hfState?.checking}
            <div class="hf-symbol blue">…</div>
            <h2>Connexion à HyperFrames Studio</h2>
            <code>{hfState.currentUrl}</code>
          {:else}
            <div class="hf-symbol orange">×</div>
            <h2>
              {hfState?.starting
                ? 'Préparation de l’espace HyperFrames Studio'
                : hfState?.connected
                  ? 'La vue CEF n’a pas pu s’ouvrir'
                  : hfState?.attempted
                    ? 'HyperFrames Studio est hors ligne'
                    : 'HyperFrames Studio va s’ouvrir ici'}
            </h2>
            <code>{hfState?.currentUrl || ''}</code>
            <p>
              {hfState?.starting
                ? 'Préparation de l’espace et lancement du service…'
                : !app.activeProject.projectId
                  ? 'Sélectionne un projet actif pour démarrer.'
                  : 'La préparation automatique a échoué; consulte le diagnostic.'}
            </p>
            {#if !useSharedErrorFeedback && hfState?.error}
              <div class="hf-error">{hfState.error}</div>
            {/if}
            {#if !hfState?.checking && !hfState?.starting}
              <div class="hf-card-actions">
                {#if !app.activeProject.projectId}
                  <button type="button" class="btn sm primary" onclick={() => app.openProjectsSidebar()}>
                    Choisir un projet…
                  </button>
                {:else}
                  <button type="button" class="btn sm primary" onclick={() => hyperframes.startOrRetry(app.activeProject.projectId)}>
                    Relancer HyperFrames
                  </button>
                  <button type="button" class="btn sm" onclick={() => app.openWorkPanelTab('ports')}>
                    Ouvrir Ports &amp; Diagnostics
                  </button>
                {/if}
              </div>
            {/if}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .hyperframes-workspace { height:100%; display:flex; flex-direction:column; min-width:0; }
  .hf-header { flex:0 0 auto; min-height:48px; box-sizing:border-box; border-bottom:1px solid var(--separator); display:flex; align-items:center; justify-content:space-between; gap:12px; padding:8px 12px; }
  .hf-title-row { display:flex; align-items:center; gap:10px; min-width:0; }
  .hf-title-row h1 { font-size:16px; margin:0; white-space:nowrap; }
  .hf-title-row code { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--text-secondary); font-size:11px; }
  .hf-badge { border-radius:12px; padding:5px 10px; background:color-mix(in srgb, var(--badge) 12%, transparent); color:var(--badge); font-size:11px; font-weight:800; white-space:nowrap; }
  .hf-actions { display:flex; align-items:center; gap:4px; direction:rtl; }
  .hf-actions button { direction:ltr; }
  .hf-btn { min-width:120px; height:30px; border:1px solid var(--separator); border-radius:6px; background:var(--bg-panel); color:var(--text-primary); }
  .hf-icon { width:38px; height:30px; border:1px solid var(--separator); border-radius:6px; background:var(--bg-panel); color:var(--text-primary); }
  .hf-icon:first-of-type { width:34px; }
  button:disabled { opacity:.45; cursor:not-allowed; }
  .hf-separator { width:1px; height:24px; background:var(--separator); margin:0 5px; }
  .hf-notice { flex:0 0 auto; min-height:24px; padding:4px 12px; font-size:12px; color:var(--text-secondary); border-bottom:1px solid var(--separator); }
  .hf-viewport-slot { flex:1; min-height:220px; display:grid; place-items:center; background:transparent; }
  .hf-card { width:min(440px, calc(100% - 32px)); min-height:220px; border:1px solid var(--separator); border-radius:12px; background:var(--bg-panel); display:flex; flex-direction:column; align-items:center; justify-content:flex-start; padding:24px 16px; box-sizing:border-box; text-align:center; }
  .hf-symbol { width:56px; height:56px; border-radius:50%; display:grid; place-items:center; font-size:26px; line-height:1; }
  .hf-symbol.blue { background:var(--accent-soft); color:var(--accent); }
  .hf-symbol.orange { background:var(--warning-soft); color:var(--warning); }
  .hf-card h2 { font-size:18px; margin:20px 12px 10px; }
  .hf-card code { font-size:13px; color:var(--text-secondary); }
  .hf-card p { font-size:13px; color:var(--text-secondary); }
  .hf-error { color:var(--error); font-size:11px; margin-top:8px; }
  .hf-card-actions { display:flex; flex-wrap:wrap; align-items:center; justify-content:center; gap:8px; margin-top:14px; }
  .hf-fallback { flex:1; display:grid; place-items:center; text-align:center; }
</style>
