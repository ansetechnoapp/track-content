<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { formatSeconds, textAudio } from '../../../lib/textAudio.svelte';
  import { PASSAGE_REVIEW_LABELS } from '../../../lib/catalog';
  import { createDragEntity, sendEntityToChat } from '../../../lib/dragEntity';
  import type { ScriptPassage } from '../../../lib/textAudioTypes';

  const script = $derived(textAudio.scriptText);
  const passages = $derived(textAudio.passages);
  const diagnostics = $derived(textAudio.diagnostics);
  const sync = $derived(textAudio.textAudio?.script_timeline_sync ?? false);
  const selected = $derived(textAudio.selectedPassage);
  const hasClips = $derived((studio.activeComp?.text_clips.length ?? 0) > 0);
  let passagesListEl = $state<HTMLDivElement | null>(null);
  let lastScrolledPassageId = '';

  const activeLivePassage = $derived(
    passages.find((passage) => playheadInside(passage)) ?? null,
  );

  function plural(n: number, singular: string, pluralForm = `${singular}s`): string {
    return `${n} ${n <= 1 ? singular : pluralForm}`;
  }

  function formatClock(us: number): string {
    const total = Math.max(0, Math.floor(us / 1_000_000));
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`;
  }

  $effect(() => {
    const id = activeLivePassage?.passage_id ?? '';
    if (!id || id === lastScrolledPassageId || !passagesListEl) return;
    lastScrolledPassageId = id;
    const escaped = typeof CSS !== 'undefined' && typeof CSS.escape === 'function' ? CSS.escape(id) : id.replace(/"/g, '\\"');
    const card = passagesListEl.querySelector(`[data-passage-id="${escaped}"]`);
    if (card instanceof HTMLElement) {
      card.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
  });

  function passageDiagnostics(passage: ScriptPassage) {
    const ids = new Set(passage.linked_clip_ids);
    return diagnostics.filter((diagnostic) =>
      (diagnostic.clip_ids ?? []).some((clipId) => ids.has(clipId)),
    );
  }

  function playheadInside(passage: ScriptPassage): boolean {
    return studio.playheadUs >= passage.start_us && studio.playheadUs < passage.end_us;
  }

  function handleScriptInput(event: Event): void {
    textAudio.setScriptDraft((event.currentTarget as HTMLTextAreaElement).value);
  }

  function handleScriptClick(event: Event): void {
    const element = event.currentTarget as HTMLTextAreaElement;
    textAudio.focusScriptOffset(element.selectionStart);
  }

  function passageClipId(passage: ScriptPassage): string | null {
    return passage.linked_clip_ids[0] ?? null;
  }

  function illustrate(passage: ScriptPassage): void {
    const clipId = passageClipId(passage);
    if (clipId) studio.selectClip(clipId);
    app.openStudioView('script_visuals');
  }

  function anchorSound(passage: ScriptPassage): void {
    const clipId = passageClipId(passage);
    if (clipId) studio.selectClip(clipId);
    app.openStudioView('audio_workshop');
  }

  /**
   * Envoie le passage sélectionné dans le compositeur Chat (mode Studio) pour poser une coupe
   * ou une consigne de mise en scène pré-animation sans jamais altérer `narration_text`.
   */
  function sendPassageToChat(passage: ScriptPassage): void {
    const cleanText = passage.text.trim().replace(/\s+/g, ' ');
    const shortText = cleanText.length > 30 ? `${cleanText.slice(0, 29)}…` : cleanText;
    const clipId = passageClipId(passage);
    const meta: Record<string, unknown> = {
      reviewState: passage.review_state,
    };
    if (clipId) meta.clipId = clipId;
    const entity = createDragEntity({
      kind: 'script_passage',
      id: passage.passage_id,
      label: shortText ? `${formatClock(passage.start_us)} · ${shortText}` : `Passage ${formatClock(passage.start_us)}`,
      detail: cleanText.slice(0, 180),
      startUs: passage.start_us,
      endUs: passage.end_us,
      projectId: app.activeProject.projectId || undefined,
      compositionId: studio.activeComp?.composition_id || undefined,
      meta,
    });
    sendEntityToChat(entity, { openPanel: true, mode: 'studio' });
  }
</script>

<div class="script-wrap">
  {#if !textAudio.dataInitialized && textAudio.loading}
    <div class="script-skeleton" aria-busy="true" aria-label="Chargement du script">
      <div class="ts-skel-bar short"></div>
      <div class="ts-skel-editor"></div>
      <div class="ts-skel-card"></div>
      <div class="ts-skel-card"></div>
      <div class="ts-skel-card"></div>
    </div>
  {:else}
    <div class="script-content-fade">
      <div class="script-header">
        <span class="script-count">
          {plural(textAudio.wordsCount, 'mot')} · {plural(passages.length, 'élément')}
        </span>
        <div class="script-header-right">
          <span class="script-save-pill" class:pending={textAudio.scriptSyncPending}>
            {textAudio.scriptSyncPending ? 'Enregistrement…' : 'Synchronisé'}
          </span>
          <button
            type="button"
            class="script-sync"
            class:active={sync}
            title={sync
              ? 'Le script est la projection live des clips texte et narrations.'
              : 'Le script est indépendant de la timeline ; génère les clips manuellement.'}
            onclick={() => void textAudio.toggleScriptSync()}
          >
            {sync ? 'Synchro active' : 'Libre'}
          </button>
        </div>
      </div>

      {#if activeLivePassage}
        <button
          type="button"
          class="live-phrase-banner"
          onclick={() => textAudio.selectPassage(activeLivePassage.passage_id)}
        >
          <span class="live-dot"></span>
          <span class="mono">{formatClock(activeLivePassage.start_us)}</span>
          <span class="live-phrase-text">En lecture · « {activeLivePassage.text} »</span>
        </button>
      {/if}

      <textarea
        class="text-area script-editor"
        rows="8"
        spellcheck="false"
        placeholder="Écris le script de la vidéo…"
        value={script}
        oninput={handleScriptInput}
        onclick={handleScriptClick}
        onkeyup={handleScriptClick}
      ></textarea>

      {#if !sync && script.trim().length > 0}
        <div class="script-row">
          <button type="button" class="btn sm primary" onclick={() => void textAudio.generateClipsFromScript()}>
            Générer les clips depuis le script
          </button>
          {#if !hasClips}
            <span class="muted script-hint">Aucun clip texte sur la timeline pour l’instant.</span>
          {/if}
        </div>
      {/if}

      <div class="script-section">
        <div class="script-section-head">
          <strong>Passages &amp; repères</strong>
          <span class="muted">{plural(passages.length, 'repère')} · {plural(diagnostics.length, 'point')} à vérifier</span>
        </div>
      </div>

      <button type="button" class="script-collapse" onclick={() => (textAudio.shortcutsHelpExpanded = !textAudio.shortcutsHelpExpanded)}>
        {textAudio.shortcutsHelpExpanded ? '▾' : '▸'} Raccourcis timeline
      </button>
      {#if textAudio.shortcutsHelpExpanded}
        <ul class="script-shortcuts muted">
          <li><span class="mono">S</span> · scinder le passage sélectionné au curseur</li>
          <li><span class="mono">Suppr</span> · supprimer le passage (ou le clip) sélectionné</li>
          <li><span class="mono">Ctrl+Z</span> / <span class="mono">Ctrl+Y</span> · annuler / rétablir</li>
        </ul>
      {/if}

      <div class="script-passages" bind:this={passagesListEl}>
        {#each passages as passage (passage.passage_id)}
          <div
            class="passage-card"
            data-passage-id={passage.passage_id}
            class:selected={textAudio.selectedPassageId === passage.passage_id}
            class:live={playheadInside(passage)}
          >
            <div class="passage-head">
              <button
                type="button"
                class="passage-time mono"
                title="Sélectionner le passage et placer le curseur à son début"
                onclick={() => {
                  textAudio.selectPassage(passage.passage_id);
                  textAudio.seek(passage.start_us);
                }}
              >
                {formatSeconds(passage.start_us)}–{formatSeconds(passage.end_us)} s
              </button>
              <button
                type="button"
                class="passage-review st-{passage.review_state}"
                title="Changer l’état de revue du passage"
                onclick={() => void textAudio.cyclePassageReview(passage)}
              >
                {PASSAGE_REVIEW_LABELS[passage.review_state]}{passage.review_state === 'reviewed' ? ' ✓' : ''}
              </button>
              {#if passageDiagnostics(passage).length > 0}
                <span class="passage-diag" title="Points à contrôler">{passageDiagnostics(passage).length}</span>
              {/if}
            </div>
            <input
              class="text-input passage-text"
              value={passage.text}
              onfocus={() => textAudio.selectPassage(passage.passage_id)}
              onchange={(event) => void textAudio.updatePassageText(passage, event.currentTarget.value)}
            />
          </div>
        {/each}
        {#if passages.length === 0}
          <div class="muted script-empty">
            Aucun passage : écris le script ou active la synchro pour projeter les clips texte.
          </div>
        {/if}
      </div>

      {#if selected}
        <div class="passage-actions" role="toolbar" aria-label="Actions sur le passage sélectionné">
          <button
            type="button"
            class="btn xs"
            title="Scinder le passage au curseur (S)"
            disabled={!(studio.playheadUs > selected.start_us && studio.playheadUs < selected.end_us)}
            onclick={() => void textAudio.splitSelectedPassage()}
          >
            Scinder
          </button>
          <button
            type="button"
            class="btn xs"
            title="Placer le curseur au début du passage"
            onclick={() => textAudio.seek(selected.start_us)}
          >
            Début
          </button>
          <button
            type="button"
            class="btn xs"
            title="Illustrer ce passage dans la vue Visuels"
            onclick={() => illustrate(selected)}
          >
            Visuels
          </button>
          <button
            type="button"
            class="btn xs"
            title="Caler un son sur ce passage dans la vue Audio"
            onclick={() => anchorSound(selected)}
          >
            Audio
          </button>
          <button
            type="button"
            class="btn xs"
            title="Envoyer ce passage au Chat Copilote (coupe ou consigne de mise en scène sans modifier la narration)"
            onclick={() => sendPassageToChat(selected)}
          >
            ✦ Chat
          </button>
          <button
            type="button"
            class="btn xs danger"
            title="Supprimer ce passage (Suppr)"
            onclick={() => void textAudio.deleteSelectedPassage()}
          >
            Supprimer
          </button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .script-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    min-height: 0;
  }
  .script-content-fade {
    display: flex;
    flex-direction: column;
    gap: 8px;
    animation: script-fade-in 120ms ease-out;
  }
  @keyframes script-fade-in {
    from { opacity: 0; }
    to { opacity: 1; }
  }
  @media (prefers-reduced-motion: reduce) {
    .script-content-fade { animation: none; }
  }
  .script-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px;
  }
  .script-header-right {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .script-count {
    font-size: 11.5px;
    font-weight: 700;
  }
  .script-sync {
    font-size: 10.5px;
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .script-sync.active {
    color: var(--accent);
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
  }
  .script-editor {
    width: 100%;
    resize: vertical;
    font-size: 12.5px;
    line-height: 1.55;
    min-height: 120px;
  }
  .live-phrase-banner {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 5px 8px;
    border-radius: 7px;
    border: 1px solid var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--text-primary);
    font-size: 11px;
    text-align: left;
    cursor: pointer;
  }
  .live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }
  .live-phrase-text {
    min-width: 0;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .script-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .script-hint {
    font-size: 11px;
  }
  .script-section {
    border-top: 1px solid var(--separator);
    padding-top: 8px;
  }
  .script-section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    font-size: 11.5px;
  }
  .script-collapse {
    align-self: flex-start;
    background: none;
    border: none;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    padding: 0;
  }
  .script-shortcuts {
    margin: 0;
    padding-left: 16px;
    font-size: 11px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .script-passages {
    display: flex;
    flex-direction: column;
    gap: 5px;
    max-height: 40vh;
    overflow: auto;
  }
  .passage-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px 8px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .passage-card.selected {
    border-color: var(--accent);
  }
  .passage-card.live {
    background: var(--warning-soft);
    border-color: color-mix(in srgb, var(--warning) 55%, transparent);
  }
  .passage-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .passage-time {
    background: none;
    border: none;
    color: var(--text-secondary);
    font-size: 10.5px;
    cursor: pointer;
    padding: 0;
  }
  .passage-review {
    margin-left: auto;
    font-size: 10px;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .passage-review.st-reviewed {
    color: var(--success);
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
  }
  .passage-review.st-needs_review {
    color: var(--warning);
    border-color: var(--warning);
  }
  .passage-review.st-in_progress {
    color: var(--accent);
    border-color: var(--accent);
  }
  .passage-diag {
    font-size: 10px;
    font-weight: 700;
    color: var(--warning);
  }
  .script-save-pill {
    font-size: 10px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-surface);
    color: var(--text-muted);
    border: 1px solid var(--border-subtle);
  }
  .script-save-pill.pending {
    color: var(--warning);
    border-color: var(--warning);
    background: var(--warning-soft);
  }
  .passage-text {
    width: 100%;
    font-size: 12px;
  }
  .script-empty {
    font-size: 11.5px;
    padding: 10px 6px;
  }
  .passage-actions {
    position: sticky;
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    border-top: 1px solid var(--separator);
    background: var(--bg-panel);
    padding: 8px 0 2px;
    z-index: 2;
  }
  .passage-actions .btn {
    white-space: nowrap;
  }
  .script-skeleton {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ts-skel-bar {
    height: 14px;
    width: 60%;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    animation: ts-skel-pulse 1.2s ease-in-out infinite alternate;
  }
  .ts-skel-bar.short {
    width: 38%;
  }
  .ts-skel-editor {
    height: 130px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    animation: ts-skel-pulse 1.2s ease-in-out infinite alternate;
  }
  .ts-skel-card {
    height: 44px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    animation: ts-skel-pulse 1.2s ease-in-out infinite alternate;
  }
  @keyframes ts-skel-pulse {
    from { opacity: 0.45; }
    to { opacity: 0.9; }
  }
</style>
