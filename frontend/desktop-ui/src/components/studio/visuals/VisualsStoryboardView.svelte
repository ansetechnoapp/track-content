<script lang="ts">
  import { untrack } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { storyboard } from '../../../lib/storyboardStore.svelte';
  import VisualsStoryboardPlanDetail from './VisualsStoryboardPlanDetail.svelte';
  import VisualsStoryboardAnimatic from './VisualsStoryboardAnimatic.svelte';
  import '../../../styles/studio-storyboard.css';

  let { showPolicySwitch = true }: { showPolicySwitch?: boolean } = $props();

  let commentInputEl = $state<HTMLInputElement | null>(null);
  let failedPreviews = $state<Record<string, boolean>>({});

  function markPreviewFailed(key: string): void {
    failedPreviews = { ...failedPreviews, [key]: true };
  }

  $effect(() => {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId;
    if (pid) {
      untrack(() => void storyboard.ensureLoaded(pid, cid));
    }
  });

  const boardState = $derived(storyboard.state);
  const plans = $derived(boardState?.plans ?? []);
  const acts = $derived(boardState?.acts ?? []);
  const scopeInfo = $derived(storyboard.inferredScope);
  const currentAct = $derived(acts.find((a) => a.actId === storyboard.activeActId) ?? null);

  const filteredPlans = $derived.by(() => {
    return plans.filter((p) => {
      if (storyboard.distance === 'act' && storyboard.activeActId && storyboard.activeActId !== 'all') {
        if (p.actId !== storyboard.activeActId) return false;
      }
      if (storyboard.filterMode === 'attention') {
        return p.approvalStatus === 'hesitant' || p.openCommentCount > 0 || p.warningCodes.length > 0;
      }
      if (storyboard.filterMode === 'unapproved') return !p.humanApproved;
      if (storyboard.filterMode === 'video') {
        return p.targetMedium === 'video_clip' || p.targetMedium === 'ai_video_clip' || Boolean(p.videoOverlay);
      }
      if (storyboard.filterMode === 'motion') {
        return p.targetMedium === 'motion_graphic' || p.targetMedium === 'text_graphic';
      }
      return true;
    });
  });

  function formatDuration(us: number): string {
    const total = Math.max(0, Math.floor(us / 1_000_000));
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${min}:${String(sec).padStart(2, '0')}`;
  }

  function statusLabel(status: string): string {
    switch (status) {
      case 'human_approved':
        return '✓ Validé';
      case 'hesitant':
        return '? Hésite';
      case 'needs_revision':
        return '✎ À revoir';
      case 'agent_audited':
        return '◎ Audité agent';
      default:
        return '○ Non relu';
    }
  }

  function mediumClass(medium: string): string {
    if (medium === 'video_clip' || medium === 'ai_video_clip') return 'm-video';
    if (medium === 'motion_graphic' || medium === 'text_graphic') return 'm-motion';
    return 'm-image';
  }

  function onKeydown(event: KeyboardEvent): void {
    const t = event.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT')) return;
    if (event.key === 'Escape') {
      if (storyboard.diffMode) storyboard.diffMode = false;
      else if (storyboard.driftOpen) storyboard.driftOpen = false;
      else if (storyboard.distance === 'plan' && storyboard.activeActId) storyboard.openAct(storyboard.activeActId);
      else if (storyboard.distance === 'act') storyboard.openFilm();
    } else if (event.key === 'Enter') {
      if (storyboard.distance === 'film' && acts.length > 0) {
        event.preventDefault();
        storyboard.openAct(acts[0].actId);
      } else if (storyboard.distance === 'act' && filteredPlans.length > 0) {
        event.preventDefault();
        const firstSelected = filteredPlans.find((p) => storyboard.selectedPlanIds.includes(p.planId));
        storyboard.openPlan((firstSelected ?? filteredPlans[0]).planId);
      }
    } else if (event.key === 'ArrowRight' && storyboard.distance === 'plan') {
      storyboard.stepPlan(1);
    } else if (event.key === 'ArrowLeft' && storyboard.distance === 'plan') {
      storyboard.stepPlan(-1);
    } else if (event.key.toLowerCase() === 'v' && storyboard.activePlan) {
      void storyboard.approvePlan(storyboard.activePlan.planId);
    } else if (event.key.toLowerCase() === 'c') {
      event.preventDefault();
      commentInputEl?.focus();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="sb-root" tabindex="-1" onkeydown={onKeydown}>
  <header class="sb-toolbar">
    <div class="sb-breadcrumb">
      <button type="button" class="sb-crumb" class:active={storyboard.distance === 'film'} onclick={() => storyboard.openFilm()}>
        Film ({plans.length} plans · {formatDuration(boardState?.totalDurationUs ?? 0)})
      </button>
      {#if storyboard.activeActId && storyboard.distance !== 'film'}
        {@const act = acts.find((a) => a.actId === storyboard.activeActId)}
        <span>›</span>
        <button type="button" class="sb-crumb" class:active={storyboard.distance === 'act'} onclick={() => storyboard.openAct(storyboard.activeActId!)}>
          {act?.actLabel ?? storyboard.activeActId}
        </button>
      {/if}
      {#if storyboard.activePlan && storyboard.distance === 'plan'}
        <span>›</span>
        <span class="sb-crumb active">Plan {storyboard.activePlan.sequence}</span>
      {/if}
    </div>

    {#if showPolicySwitch}
      <div class="sb-policy-switch" role="group" aria-label="Comportement de l’agent après le storyboard">
        <button
          type="button"
          class="sb-seg-btn"
          class:active={storyboard.pauseMode === 'off'}
          disabled={storyboard.busy}
          title="Par défaut : l’agent continue jusqu’au rendu final après son Triple Auto-Audit"
          onclick={() => void storyboard.setStoryboardPauseMode('off')}
        >
          ⚡ Auto
        </button>
        <button
          type="button"
          class="sb-seg-btn"
          class:active={storyboard.pauseMode === 'hook_only'}
          disabled={storyboard.busy}
          title="L’agent s’arrête uniquement pour ta validation du Hook 0–30 s"
          onclick={() => void storyboard.setStoryboardPauseMode('hook_only')}
        >
          ◎ Hook 30s
        </button>
        <button
          type="button"
          class="sb-seg-btn"
          class:active={storyboard.pauseMode === 'full_board'}
          disabled={storyboard.busy}
          title="L’agent s’arrête une fois tout le storyboard illustré prêt pour ta vérification"
          onclick={() => void storyboard.setStoryboardPauseMode('full_board')}
        >
          ✋ Pause
        </button>
      </div>
    {/if}

    <div class="sb-actions">
      <button type="button" class="btn xs" disabled={storyboard.busy || plans.length === 0} onclick={() => void storyboard.openAnimatic(storyboard.activePlan?.startUs ?? currentAct?.startUs ?? 0)}>
        ▶ Animatique
      </button>
      <button type="button" class="btn xs" disabled={storyboard.busy || plans.length === 0} onclick={() => void storyboard.exportContactSheets()}>
        Planches PNG
      </button>
      <button
        type="button"
        class="btn xs"
        disabled={storyboard.busy || storyboard.exportingZip || plans.length === 0}
        title={storyboard.distance === 'act' && currentAct
          ? `Exporter les images de « ${currentAct.actLabel} » dans une archive ZIP partageable`
          : 'Exporter toutes les images du storyboard dans une archive ZIP partageable'}
        onclick={() => void storyboard.exportImagesZip()}
      >
        {#if storyboard.exportingZip}
          Export ZIP{storyboard.exportZipTotal > 0 ? ` (${storyboard.exportZipDone}/${storyboard.exportZipTotal})` : '…'}
        {:else}
          Exporter ZIP
        {/if}
      </button>
      {#if storyboard.exportingZip}
        <button
          type="button"
          class="btn xs"
          title="Annuler l’export ZIP en cours"
          onclick={() => void storyboard.cancelExportImagesZip()}
        >
          Annuler ZIP
        </button>
      {/if}
      {#if (boardState?.diffSinceVisitCount ?? 0) > 0}
        <button type="button" class="btn xs primary" onclick={() => void storyboard.openDiffSinceVisit()}>
          Modifiés ({boardState?.diffSinceVisitCount})
        </button>
      {/if}
      {#if (boardState?.driftCount ?? 0) > 0}
        <button type="button" class="btn xs" onclick={() => void storyboard.loadDrift()}>
          Écarts montage ({boardState?.driftCount})
        </button>
      {/if}
      <button
        type="button"
        class="btn xs primary"
        disabled={storyboard.busy || plans.length === 0}
        onclick={() => void storyboard.approveAll()}
      >
        ✓ Tout valider
      </button>
    </div>
  </header>

  {#if storyboard.error}
    <div class="sb-alert" role="alert">
      <span>{storyboard.error}</span>
      <button type="button" class="btn xs" onclick={() => (storyboard.error = null)}>Fermer</button>
    </div>
  {/if}

  {#if boardState && boardState.attentionPlanIds.length > 0 && storyboard.distance === 'film'}
    <div class="sb-attention-bar">
      <strong>À regarder d’abord :</strong>
      <span>{boardState.check.hesitantCount} « j’hésite » · {boardState.check.missingLicenseCount} sans licence · {boardState.check.workingCardCount} carte(s) de travail</span>
      <button
        type="button"
        class="btn xs"
        onclick={() => (storyboard.filterMode = storyboard.filterMode === 'attention' ? 'all' : 'attention')}
      >
        {storyboard.filterMode === 'attention' ? 'Tout afficher' : 'Filtrer ces plans'}
      </button>
    </div>
  {/if}

  {#if plans.length > 0 && storyboard.distance !== 'plan'}
    <div class="sb-rhythm-ribbon" aria-label="Ruban de rythme du film">
      {#each plans as p (p.planId)}
        <button
          type="button"
          class={`sb-ribbon-seg ${mediumClass(p.targetMedium)}`}
          class:has-issue={p.warningCodes.length > 0 || p.openCommentCount > 0}
          class:is-approved={p.humanApproved}
          style={`flex:${Math.max(1, Math.round(p.durationUs / 500_000))};`}
          title={`Plan ${p.sequence} · ${p.title} (${statusLabel(p.approvalStatus)})`}
          onclick={() => storyboard.openPlan(p.planId)}
        ></button>
      {/each}
    </div>
  {/if}

  <div class="sb-main">
    {#if storyboard.loading && !boardState}
      <div class="sb-empty">Chargement du storyboard…</div>
    {:else if storyboard.diffMode}
      <section class="sb-diff-panel">
        <div class="sb-section-head">
          <strong>Depuis votre dernière visite : {storyboard.diffItems.length} plan(s) modifié(s)</strong>
          <div class="sb-detail-nav">
            <button type="button" class="btn xs primary" disabled={storyboard.busy} onclick={() => void storyboard.markVisited()}>Marquer comme vu</button>
            <button type="button" class="btn xs" onclick={() => (storyboard.diffMode = false)}>Retour au storyboard</button>
          </div>
        </div>
        {#each storyboard.diffItems as item (item.planId)}
          <article class="sb-diff-card">
            <div class="sb-diff-head">
              <strong>Plan {item.sequence} · {item.title}</strong>
              <button type="button" class="btn xs primary" onclick={() => { storyboard.diffMode = false; storyboard.openPlan(item.planId); }}>
                Inspecter
              </button>
            </div>
            {#if item.relatedCommentBody}<p class="sb-muted">Ta remarque : « {item.relatedCommentBody} »</p>{/if}
            {#if item.agentExplanation}<p>Correction agent : {item.agentExplanation}</p>{/if}
            <div class="sb-diff-cols">
              <div>
                <span class="sb-eyebrow">Avant</span>
                {#if item.beforePreviewPath}
                  <img class="sb-diff-thumb" src={bridge.mediaUrl(item.beforePreviewPath)} alt={`Avant plan ${item.sequence}`} />
                {/if}
                <p>{item.beforeSummary}</p>
              </div>
              <div>
                <span class="sb-eyebrow">Après</span>
                {#if item.afterPreviewPath}
                  <img class="sb-diff-thumb" src={bridge.mediaUrl(item.afterPreviewPath)} alt={`Après plan ${item.sequence}`} />
                {/if}
                <p>{item.afterSummary}</p>
              </div>
            </div>
          </article>
        {:else}
          <div class="sb-empty">Aucun plan modifié depuis ta dernière visite.</div>
        {/each}
      </section>
    {:else if storyboard.driftOpen}
      <section class="sb-diff-panel">
        <div class="sb-section-head">
          <strong>Écarts informatifs Montage ↔ Storyboard (tes retouches restent intactes)</strong>
          <button type="button" class="btn xs" onclick={() => (storyboard.driftOpen = false)}>Fermer</button>
        </div>
        {#each storyboard.driftItems as d (`${d.planId}-${d.kind}`)}
          <div class="sb-drift-row">
            <strong>Plan {d.sequence}</strong>
            <span>{d.message}</span>
          </div>
        {:else}
          <div class="sb-empty">Aucun écart détecté.</div>
        {/each}
      </section>
    {:else if storyboard.distance === 'plan' && storyboard.activePlan}
      <VisualsStoryboardPlanDetail plan={storyboard.activePlan} />
    {:else if storyboard.distance === 'act'}
      <section class="sb-act-view">
        {#if currentAct}
          <div class="sb-section-head">
            <div>
              <strong>{currentAct.actLabel} · {currentAct.planCount} plans</strong>
              <span class="sb-muted">Maj+clic pour sélectionner plusieurs plans à commenter ensemble</span>
            </div>
            <button
              type="button"
              class="btn sm primary"
              disabled={storyboard.busy}
              onclick={() => void storyboard.approveAct(currentAct.actId, currentAct.actLabel)}
            >
              Valider {currentAct.actLabel} ({currentAct.planCount} plans{currentAct.unopenedCount > 0 ? `, dont ${currentAct.unopenedCount} jamais ouverts` : ''})
            </button>
          </div>
        {/if}
        <div class="sb-cards-grid" data-ratio={boardState?.aspectRatio ?? '16:9'}>
          {#each filteredPlans as plan (plan.planId)}
            <button
              type="button"
              class="sb-plan-card"
              class:selected={storyboard.selectedPlanIds.includes(plan.planId)}
              onclick={(e) => {
                if (e.shiftKey) storyboard.toggleSelectPlan(plan.planId, true);
                else storyboard.openPlan(plan.planId);
              }}
            >
              <div class="sb-card-media">
                {#if plan.previewImagePath && !failedPreviews[`${plan.planId}:${plan.previewImagePath}`]}
                  <img
                    src={bridge.mediaUrl(plan.previewImagePath)}
                    alt={plan.title}
                    loading="lazy"
                    onerror={() => markPreviewFailed(`${plan.planId}:${plan.previewImagePath}`)}
                  />
                {:else}
                  <div class="sb-card-intention">
                    <span class="sb-chip">{plan.formatId || plan.targetMedium}</span>
                    <strong>{plan.intent || plan.title}</strong>
                  </div>
                {/if}
                {#if plan.keyframes.length > 1}
                  <span class="sb-kf-count mono">{plan.keyframes.length} img</span>
                {/if}
                {#if plan.videoOverlay}
                  <span class="sb-role-badge">{plan.videoOverlay.sourceRole === 'a_roll' ? 'A-ROLL' : 'B-ROLL'}</span>
                {/if}
              </div>
              <div class="sb-card-body">
                <div class="sb-card-top mono">
                  <span>#{plan.sequence} · {formatDuration(plan.startUs)}</span>
                  <span class="sb-status-tag" data-status={plan.approvalStatus}>{statusLabel(plan.approvalStatus)}</span>
                </div>
                <p class="sb-card-excerpt">{plan.narrationExcerpt}</p>
              </div>
            </button>
          {/each}
        </div>
      </section>
    {:else}
      <!-- Distance 1 : Vue Film par actes -->
      <div class="sb-film-view">
        {#each acts as act (act.actId)}
          {@const actPlans = filteredPlans.filter((p) => act.actId === 'all' || p.actId === act.actId)}
          <section class="sb-act-band">
            <div class="sb-act-band-head">
              <button type="button" class="sb-act-title-btn" onclick={() => storyboard.openAct(act.actId)}>
                <strong>{act.actLabel}</strong>
                <span class="sb-muted mono">{act.planCount} plans · {act.approvedCount}/{act.planCount} validés</span>
              </button>
              <button
                type="button"
                class="btn xs"
                disabled={storyboard.busy}
                onclick={() => void storyboard.approveAct(act.actId, act.actLabel)}
              >
                Valider l’acte ({act.planCount}{act.unopenedCount > 0 ? `, ${act.unopenedCount} non ouverts` : ''})
              </button>
            </div>
            <div class="sb-wall-grid" data-ratio={boardState?.aspectRatio ?? '16:9'}>
              {#each actPlans as plan (plan.planId)}
                <button
                  type="button"
                  class="sb-wall-tile"
                  class:is-approved={plan.humanApproved}
                  class:is-issue={plan.warningCodes.length > 0 || plan.openCommentCount > 0}
                  onclick={(e) => {
                    if (e.shiftKey) storyboard.toggleSelectPlan(plan.planId, true);
                    else storyboard.openPlan(plan.planId);
                  }}
                >
                  {#if plan.previewImagePath && !failedPreviews[`${plan.planId}:${plan.previewImagePath}`]}
                    <img
                      src={bridge.mediaUrl(plan.previewImagePath)}
                      alt={plan.title}
                      loading="lazy"
                      onerror={() => markPreviewFailed(`${plan.planId}:${plan.previewImagePath}`)}
                    />
                  {:else}
                    <div class="sb-wall-txt">{plan.title}</div>
                  {/if}
                  <span class="sb-wall-meta mono">#{plan.sequence} · {statusLabel(plan.approvalStatus)}</span>
                </button>
              {/each}
            </div>
          </section>
        {:else}
          <div class="sb-empty">
            Aucun plan dans le storyboard pour l’instant. Synchronise le script depuis l’atelier Texte/Visuels ou laisse l’agent générer le découpage.
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <!-- Barre unifiée de remarque contextuelle (la portée suit toujours ce que tu regardes) -->
  <footer class="sb-comment-bar">
    <span class="sb-scope-pill" title="La portée s’adapte automatiquement à ta vue ou ta sélection">
      Porte sur : <strong>{scopeInfo.label}</strong>
    </span>
    <select class="sb-kind-select" bind:value={storyboard.commentKind} aria-label="Type de remarque">
      <option value="correct">Corriger</option>
      <option value="redo">Refaire</option>
      <option value="note">Remarque</option>
    </select>
    <input
      bind:this={commentInputEl}
      class="text-input sb-comment-input"
      bind:value={storyboard.commentBody}
      placeholder="Écrire une remarque (raccourci C)…"
      onkeydown={(e) => e.key === 'Enter' && void storyboard.sendComment()}
    />
    {#if storyboard.distance === 'plan'}
      <button
        type="button"
        class="btn xs"
        class:primary={storyboard.commentAnchor.type === 'region'}
        onclick={() =>
          (storyboard.commentAnchor =
            storyboard.commentAnchor.type === 'region'
              ? { type: 'general' }
              : { type: 'region', x: 0.2, y: 0.2, width: 0.4, height: 0.4 })}
      >
        Zone image
      </button>
    {/if}
    <button
      type="button"
      class="btn sm primary"
      disabled={storyboard.busy || !storyboard.commentBody.trim()}
      onclick={() => void storyboard.sendComment()}
    >
      Envoyer
    </button>
  </footer>
</div>

{#if storyboard.animaticOpen}
  <VisualsStoryboardAnimatic initialUs={storyboard.animaticInitialUs} />
{/if}
