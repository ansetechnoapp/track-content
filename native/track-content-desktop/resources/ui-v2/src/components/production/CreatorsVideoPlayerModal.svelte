<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { browser } from '../../lib/browser.svelte';
  import { creatorsRadar, type PatternPayload } from '../../lib/creatorsRadar.svelte';
  import { capabilityLab } from '../../lib/capabilityLab.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { channelPlan } from '../../lib/channelPlan.svelte';

  const video = $derived(creatorsRadar.activePlayerVideo);
  const isTikTok = $derived(video?.platform === 'tiktok');
  const embedUrl = $derived(
    !video
      ? ''
      : isTikTok
        ? `https://www.tiktok.com/player/v1/${encodeURIComponent(video.externalVideoId)}`
        : `https://www.youtube-nocookie.com/embed/${encodeURIComponent(video.youtubeVideoId)}?rel=0&modestbranding=1`,
  );
  const categories = [
    { id: 'hook', label: 'Accroche' },
    { id: 'pacing', label: 'Rythme' },
    { id: 'motion', label: 'Mouvement' },
    { id: 'transition', label: 'Transition' },
    { id: 'audio', label: 'Audio' },
    { id: 'packaging', label: 'Packaging' },
    { id: 'narrative', label: 'Narration' },
  ];

  let modalElement: HTMLElement | undefined = $state();
  let playerFrame: HTMLIFrameElement | undefined = $state();
  /** Refus annoncé par le lecteur TikTok ; sans ce texte, le cadre resterait noir. */
  let playerRefusal = $state('');
  let notes = $state('');
  let descriptionOpen = $state(false);
  let startSec = $state('');
  let endSec = $state('');
  let category = $state('hook');
  let patternTitle = $state('');
  let techniqueNotes = $state('');
  let targetCapability = $state('');
  let busy = $state(false);
  let error = $state('');
  let saved = $state(false);
  let showPatternForm = $state(false);
  let lastVideoId = '';

  $effect(() => {
    const active = video;
    if (!active || active.videoId === lastVideoId) return;
    lastVideoId = active.videoId;
    notes = active.userNotes;
    descriptionOpen = false;
    saved = false;
    error = '';
    playerRefusal = '';
  });

  function readPlayerMessage(event: MessageEvent): void {
    if (event.origin !== 'https://www.tiktok.com' || event.source !== playerFrame?.contentWindow) return;
    const message = event.data as { type?: string; value?: { errorCode?: number; errorType?: string } } | null;
    if (message?.type !== 'onPlayerError') return;
    const { errorCode, errorType } = message.value ?? {};
    // Sans lecture automatique, le bouton lecture reste disponible.
    if (errorType === 'AUTOPLAY_ERROR') return;
    playerRefusal =
      errorType === 'TOO_MANY_REQUESTS'
        ? 'TikTok limite son lecteur pour le moment. Réessaie plus tard, ou ouvre la vidéo dans le Navigateur intégré.'
        : errorType === 'INVALID_VIDEO'
          ? 'TikTok ne trouve pas cette vidéo. Vérifie le lien épinglé.'
          : `Le lecteur TikTok ne peut pas lire cette vidéo (code ${errorCode ?? 'inconnu'}). Ouvre-la dans le Navigateur intégré.`;
  }

  function retryPlayer(): void {
    modalElement?.focus();
    playerRefusal = '';
  }

  onMount(() => {
    const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const focusable = () =>
      Array.from(
        modalElement?.querySelectorAll<HTMLElement>(
          'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [href]',
        ) ?? [],
      ).filter((element) => element.tabIndex >= 0);

    window.requestAnimationFrame(() => focusable()[0]?.focus());
    const trapFocus = (event: KeyboardEvent) => {
      if (event.key !== 'Tab') return;
      const targets = focusable();
      if (!targets.length) return;
      const first = targets[0];
      const last = targets[targets.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener('keydown', trapFocus);
    return () => {
      window.removeEventListener('keydown', trapFocus);
      previousFocus?.focus();
    };
  });

  async function run(action: () => Promise<void>): Promise<void> {
    busy = true;
    error = '';
    saved = false;
    try {
      await action();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      busy = false;
    }
  }

  function close(): void {
    creatorsRadar.closePlayer();
  }

  function openInBrowser(): void {
    if (!video) return;
    // Même isolation que le rail : la session de la chaîne si elle existe encore.
    const session = browser.snapshot?.sessions.find(
      (candidate) => candidate.id === workspaceHub.activeChannel?.cefSessionId,
    );
    if (session) browser.call('browser.page.open_in_session', { url: video.videoUrl, sessionId: session.id });
    else browser.openUrl(video.videoUrl);
    app.openScreen('browser');
    close();
  }

  function saveNotes(): void {
    if (!video) return;
    void run(async () => {
      await creatorsRadar.updateVideo(video.videoId, { notes });
      saved = true;
    });
  }

  function markWatched(): void {
    if (!video) return;
    void run(() => creatorsRadar.updateVideo(video.videoId, { watched: true }));
  }

  function toggleStudy(): void {
    if (!video) return;
    const status = video.status === 'to_study' ? 'inbox' : 'to_study';
    void run(() => creatorsRadar.updateVideo(video.videoId, { status }));
  }

  function addPattern(event: SubmitEvent): void {
    event.preventDefault();
    if (!video) return;
    const payload: PatternPayload = {
      startSec: Number(startSec),
      endSec: Number(endSec),
      category,
      title: patternTitle.trim(),
      techniqueNotes: techniqueNotes.trim(),
      targetCapability: targetCapability.trim(),
    };
    if (
      !Number.isInteger(payload.startSec) ||
      !Number.isInteger(payload.endSec) ||
      payload.startSec < 0 ||
      payload.endSec < payload.startSec ||
      !payload.title
    ) {
      error = 'Indique un titre et une plage horaire valide (la fin doit être égale ou postérieure au début).';
      return;
    }
    void run(async () => {
      await creatorsRadar.addPattern(video.videoId, payload);
      startSec = '';
      endSec = '';
      patternTitle = '';
      techniqueNotes = '';
      targetCapability = '';
    });
  }

  function createPatternBenchmark(pattern: (typeof creatorsRadar.activePatterns)[number]): void {
    if (!video) return;
    void run(async () => {
      await capabilityLab.createBenchmark({
        video_id: video.videoId,
        pattern_id: pattern.patternId,
        project_id: app.activeProject.projectId || undefined,
        title: `${video.creatorTitle || 'Réf'} · ${pattern.title}`,
        segment_start_sec: pattern.startSec,
        segment_end_sec: pattern.endSec,
        target_capability: pattern.targetCapability,
      });
      app.notify('success', 'Benchmark créé dans le Capability Lab.');
    });
  }

  function createIntroBenchmark(): void {
    if (!video) return;
    void run(async () => {
      await capabilityLab.createBenchmark({
        video_id: video.videoId,
        project_id: app.activeProject.projectId || undefined,
        title: `${video.creatorTitle || 'Réf'} · Intro 15s`,
        segment_start_sec: 0,
        segment_end_sec: 15,
      });
      app.notify('success', 'Benchmark créé dans le Capability Lab.');
    });
  }
</script>

<svelte:window onmessage={readPlayerMessage} />

{#if video}
  <div class="player-backdrop" role="presentation" onclick={(event) => { if (event.target === event.currentTarget) close(); }}>
    <dialog
      open
      class="player-dialog"
      bind:this={modalElement}
      aria-modal="true"
      aria-labelledby="radar-player-title"
      tabindex="-1"
    >
      <header class="player-header">
        <div class="player-heading">
          <div class="eyebrow">VIDÉO DE RÉFÉRENCE · {video.creatorTitle || 'Créateur inconnu'}</div>
          <h2 id="radar-player-title">{video.title}</h2>
        </div>
        <button type="button" class="button close-button" onclick={close}>Fermer</button>
      </header>

      <div class="player-columns">
        <div class="watch-column">
          <div class="embed-frame" class:vertical={isTikTok}>
            {#if playerRefusal}
              <div class="embed-refusal" role="status">
                <p>{playerRefusal}</p>
                <button type="button" class="button" onclick={retryPlayer}>Réessayer</button>
              </div>
            {:else}
              <iframe
                bind:this={playerFrame}
                src={embedUrl}
                title={`Lecteur vidéo : ${video.title}`}
                allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
                referrerpolicy="strict-origin-when-cross-origin"
                allowfullscreen
              ></iframe>
            {/if}
          </div>
          <div class="embed-caption">
            {isTikTok
              ? 'tiktok.com · Lecteur officiel · Source : vidéo de référence'
              : 'youtube-nocookie.com · Sans suggestions · Source : vidéo de référence'}
          </div>
          <button type="button" class="button browser-fallback" onclick={openInBrowser}>
            Ouvrir dans le Navigateur intégré
          </button>
          <div class="video-description">
            <button type="button" class="description-toggle" aria-expanded={descriptionOpen} onclick={() => (descriptionOpen = !descriptionOpen)}>
              {descriptionOpen ? 'Masquer la description' : 'Afficher la description complète'}
            </button>
            {#if descriptionOpen}
              <p>{video.description || 'Aucune description disponible.'}</p>
            {/if}
          </div>
        </div>

        <aside class="notes-column">
          <section class="panel-block">
            <h3>Actions de référence</h3>
            <div class="action-row">
              <button type="button" class="button" disabled={busy || workspaceHub.locked || video.watched} onclick={markWatched}>
                {video.watched ? 'Vue ✓' : 'Marquer vue'}
              </button>
              <button type="button" class="button" class:triaged={video.status === 'to_study'} disabled={busy || workspaceHub.locked} onclick={toggleStudy}>
                {video.status === 'to_study' ? 'À creuser ✓' : 'À creuser'}
              </button>
              <button
                type="button"
                class="button benchmark-button"
                aria-label="Créer Benchmark 15s"
                disabled={busy || capabilityLab.busy || workspaceHub.locked}
                onclick={createIntroBenchmark}
              >
                Benchmark 15s
              </button>
              <button type="button" class="button primary" disabled={busy} onclick={() => window.dispatchEvent(new CustomEvent('creators-radar-produce'))}>
                Lancer une production
              </button>
              <button
                type="button"
                class="button"
                disabled={busy || workspaceHub.locked || channelPlan.busyItemId === video.videoId}
                onclick={async () => {
                  if (!video) return;
                  const created = await channelPlan.createItemFromVideo(video.videoId);
                  if (created) {
                    activePlanner.setWorkspaceMode('channel');
                    close();
                    app.openScreen('planner_canvas');
                  }
                }}
              >
                + Plan Chaîne
              </button>
            </div>
          </section>

          <section class="panel-block patterns-block">
            <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:6px;">
              <h3 style="margin:0;">Patterns Techniques</h3>
              <button type="button" class="button" onclick={() => (showPatternForm = !showPatternForm)}>
                {showPatternForm ? 'Masquer' : '+ Ajouter un pattern'}
              </button>
            </div>
            {#if creatorsRadar.activePatterns.length}
              <div class="pattern-list">
                {#each creatorsRadar.activePatterns as pattern (pattern.patternId)}
                  <article class="pattern-item">
                    <div class="pattern-summary">
                      <span class="timecode">{String(Math.floor(pattern.startSec / 60)).padStart(2, '0')}:{String(pattern.startSec % 60).padStart(2, '0')}–{String(Math.floor(pattern.endSec / 60)).padStart(2, '0')}:{String(pattern.endSec % 60).padStart(2, '0')}</span>
                      <span class="category">{pattern.category}</span>
                      <strong>{pattern.title}</strong>
                      <button
                        type="button"
                        class="button pattern-benchmark"
                        aria-label={`Tester (Benchmark) ${pattern.title}`}
                        disabled={busy || capabilityLab.busy || workspaceHub.locked}
                        onclick={() => createPatternBenchmark(pattern)}
                      >
                        Tester
                      </button>
                      <button type="button" class="icon-button" aria-label={`Supprimer le pattern ${pattern.title}`} disabled={busy || workspaceHub.locked} onclick={() => void run(() => creatorsRadar.deletePattern(pattern.patternId))}>×</button>
                    </div>
                    {#if pattern.techniqueNotes}<p>{pattern.techniqueNotes}</p>{/if}
                    {#if pattern.targetCapability}<div class="capability">Capacité cible · {pattern.targetCapability}</div>{/if}
                  </article>
                {/each}
              </div>
            {:else}
              <p class="empty-patterns">Aucun pattern enregistré pour cette vidéo.</p>
            {/if}
            {#if showPatternForm}
            <form class="pattern-form" onsubmit={addPattern}>
              <div class="form-pair">
                <label>Début s<input type="number" min="0" max="86400" step="1" bind:value={startSec} required /></label>
                <label>Fin s<input type="number" min="0" max="86400" step="1" bind:value={endSec} required /></label>
              </div>
              <div class="form-pair">
                <label>Catégorie
                  <select bind:value={category}>
                    {#each categories as item (item.id)}<option value={item.id}>{item.label}</option>{/each}
                  </select>
                </label>
                <label>Titre<input maxlength="120" bind:value={patternTitle} required /></label>
              </div>
              <label>Notes techniques<textarea rows="2" maxlength="2000" bind:value={techniqueNotes}></textarea></label>
              <label>Capacité cible<input maxlength="120" bind:value={targetCapability} /></label>
              <button type="submit" class="button add-pattern" disabled={busy || workspaceHub.locked}>Ajouter le pattern</button>
            </form>
            {/if}
          </section>

          <section class="panel-block personal-notes">
            <label for="radar-video-notes">NOTES PERSONNELLES</label>
            <textarea id="radar-video-notes" rows="3" maxlength="2000" bind:value={notes} placeholder="Tes observations sur cette référence…"></textarea>
            <div class="notes-actions">
              <button type="button" class="button" disabled={busy || workspaceHub.locked || notes === video.userNotes} onclick={saveNotes}>Enregistrer les notes</button>
              {#if saved}<span class="saved-state" role="status">Enregistrées avec la vidéo</span>{/if}
            </div>
          </section>

          {#if error || creatorsRadar.error}
            <div class="player-error" role="alert">{error || creatorsRadar.error}</div>
          {/if}
        </aside>
      </div>
    </dialog>
  </div>
{/if}

<style>
  .player-backdrop { position:fixed; z-index:10000; inset:0; display:grid; place-items:center; padding:24px; background:color-mix(in srgb,var(--bg-app) 72%,transparent); }
  .player-dialog { position:relative; display:flex; flex-direction:column; width:min(1160px,100%); max-height:min(760px,calc(100vh - 48px)); margin:0; overflow:hidden; border:1px solid var(--separator); border-radius:var(--radius-card); background:var(--bg-panel); color:var(--text-primary); box-shadow:var(--shadow-floating); }
  .player-header { display:flex; justify-content:space-between; align-items:flex-start; gap:16px; padding:16px 18px; border-bottom:1px solid var(--separator); }
  .player-heading { min-width:0; }
  .player-heading h2 { margin:3px 0 0; overflow:hidden; font-size:16px; text-overflow:ellipsis; white-space:nowrap; }
  .eyebrow { color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.09em; }
  .player-columns { display:grid; grid-template-columns:minmax(0,1.4fr) minmax(330px,.86fr); gap:16px; min-height:0; padding:16px 18px 18px; overflow:auto; }
  .watch-column,.notes-column { min-width:0; }
  .embed-frame { width:100%; aspect-ratio:16/9; overflow:hidden; border-radius:var(--radius-panel); background:var(--bg-code); }
  .embed-frame.vertical { width:auto; height:min(520px,60vh); margin:0 auto; aspect-ratio:9/16; }
  .embed-frame iframe { width:100%; height:100%; border:0; }
  .embed-refusal { display:flex; flex-direction:column; align-items:center; justify-content:center; gap:12px; height:100%; padding:18px; color:var(--text-secondary); font-size:12px; line-height:1.5; text-align:center; }
  .embed-refusal p { margin:0; }
  .embed-caption { margin:7px 0 8px; color:var(--text-muted); font-size:11px; }
  .button { border:1px solid var(--separator); border-radius:var(--radius-capsule); padding:7px 10px; background:var(--bg-surface); color:var(--text-primary); font:inherit; font-size:11px; font-weight:600; cursor:pointer; }
  .button:hover { background:var(--bg-surface-hover); }
  .button:disabled { opacity:.5; cursor:not-allowed; }
  .button.primary { border-color:var(--accent-stroke); background:var(--accent-soft); color:var(--accent); }
  .button.close-button { flex:0 0 auto; }
  .browser-fallback { margin-bottom:8px; }
  .video-description { margin-top:12px; }
  .description-toggle { padding:4px 0; border:0; background:transparent; color:var(--accent); font:inherit; font-size:12px; cursor:pointer; }
  .video-description p { max-height:160px; overflow:auto; margin:7px 0 0; color:var(--text-secondary); font-size:12px; white-space:pre-wrap; overflow-wrap:anywhere; }
  .notes-column { display:flex; flex-direction:column; gap:12px; }
  .panel-block { min-width:0; padding:11px; border:1px solid var(--separator); border-radius:var(--radius-panel); background:var(--bg-surface); }
  .panel-block h3 { margin:0 0 9px; font-size:13px; }
  .action-row { display:flex; gap:6px; flex-wrap:wrap; }
  .action-row .primary { margin-left:auto; }
  .triaged { border-color:var(--warning) !important; color:var(--warning) !important; }
  .patterns-block { min-height:0; }
  .pattern-list { display:flex; flex-direction:column; gap:6px; max-height:126px; overflow:auto; margin-bottom:9px; }
  .pattern-item { padding:7px 8px; border:1px solid var(--separator); border-radius:var(--radius-sm); background:var(--bg-panel); }
  .pattern-summary { display:flex; align-items:center; gap:6px; min-width:0; font-size:10px; }
  .pattern-summary strong { flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .timecode { color:var(--text-secondary); font-variant-numeric:tabular-nums; }
  .category { padding:2px 5px; border-radius:var(--radius-pill); background:var(--accent-soft); color:var(--accent); }
  .icon-button { border:0; background:transparent; color:var(--text-muted); font:inherit; cursor:pointer; }
  .pattern-item p { margin:5px 0 0; color:var(--text-secondary); font-size:10px; }
  .capability { margin-top:4px; color:var(--text-muted); font-size:10px; }
  .empty-patterns { margin:0 0 8px; color:var(--text-muted); font-size:11px; }
  .pattern-form,.personal-notes { display:flex; flex-direction:column; gap:7px; }
  .pattern-form label,.personal-notes label { display:flex; flex-direction:column; gap:4px; min-width:0; color:var(--text-secondary); font-size:10px; font-weight:650; }
  .form-pair { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:7px; }
  input,select,textarea { width:100%; min-width:0; border:1px solid var(--separator); border-radius:var(--radius-sm); padding:7px 8px; background:var(--bg-app); color:var(--text-primary); font:inherit; font-size:11px; }
  textarea { resize:vertical; }
  input:focus-visible,select:focus-visible,textarea:focus-visible,button:focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
  .add-pattern { width:100%; }
  .personal-notes > label { letter-spacing:.06em; }
  .personal-notes textarea { min-height:68px; }
  .notes-actions { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  .saved-state { color:var(--success); font-size:10px; }
  .player-error { padding:8px; border:1px solid color-mix(in srgb,var(--error) 45%,transparent); border-radius:var(--radius-sm); background:var(--error-soft); color:var(--error); font-size:11px; }
  @media (max-width:900px) { .player-backdrop { padding:12px; } .player-columns { grid-template-columns:1fr; } .player-dialog { max-height:calc(100vh - 24px); } }
</style>
