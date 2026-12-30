<script lang="ts">
  import { onMount, tick } from 'svelte';
  import '../../styles/local-chat.css';
  import '../../styles/local-chat-quota.css';
  import Icon from '../Icon.svelte';
  import { localChat, formatTimecodeShort } from '../../lib/localChat.svelte';
  import {
    entityKindShortLabel,
    hasDragEntityPayload,
    readDragEntity,
    type TcDragEntity,
    type TcEntityKind,
  } from '../../lib/dragEntity';
  import ChatModelPicker from './ChatModelPicker.svelte';
  import ChatInlineComposer from './ChatInlineComposer.svelte';
  import ChatQuotaPopover from './ChatQuotaPopover.svelte';
  import ChatFallbackBanner from './ChatFallbackBanner.svelte';

  let historyOpen = $state(false);
  let modeMenuOpen = $state(false);
  let dropActive = $state(false);
  let messagesEl = $state<HTMLElement | null>(null);
  let modeWrapEl = $state<HTMLElement | null>(null);
  let composerRef = $state<{
    getCaretOffset: () => number;
    focusEnd: () => void;
    focusAt?: (offset: number) => void;
  } | null>(null);

  const STARTERS = [
    'Analyse le rythme du Hook 0–30 s et indique les plans trop statiques.',
    'Vérifie la cohérence entre le script, le storyboard et les visuels posés.',
    'Propose des améliorations concrètes autour du timecode courant.',
  ];

  const activeTitle = $derived(localChat.activeThread?.title || 'Nouvelle discussion');
  const recentThreads = $derived(
    localChat.threads
      .filter((t) => t.threadId !== localChat.activeThreadId || t.messageCount > 0)
      .slice(0, 3),
  );

  onMount(() => {
    localChat.init();
  });

  $effect(() => {
    void localChat.messages.length;
    const lastLen = localChat.messages[localChat.messages.length - 1]?.content.length ?? 0;
    void lastLen;
    if (messagesEl) {
      messagesEl.scrollTop = messagesEl.scrollHeight;
    }
  });

  type AssistantPart =
    | { kind: 'text'; value: string }
    | { kind: 'timecode'; label: string; sec: number };

  type UserPart =
    | { kind: 'text'; value: string }
    | { kind: 'entity'; entity: TcDragEntity };

  function parseClickableTimecodes(text: string): AssistantPart[] {
    const re = /\b(\d{1,2}):([0-5]\d)(?:\.(\d{1,2}))?\b/g;
    const out: AssistantPart[] = [];
    let last = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(text)) !== null) {
      if (m.index > last) {
        out.push({ kind: 'text', value: text.slice(last, m.index) });
      }
      const mins = Number(m[1]);
      const secs = Number(m[2]);
      const frac = m[3] ? Number(`0.${m[3]}`) : 0;
      out.push({ kind: 'timecode', label: m[0], sec: mins * 60 + secs + frac });
      last = m.index + m[0].length;
    }
    if (last < text.length) {
      out.push({ kind: 'text', value: text.slice(last) });
    }
    return out;
  }

  function parseUserInlineEntities(text: string, entities: TcDragEntity[]): UserPart[] {
    if (!entities || entities.length === 0) {
      return [{ kind: 'text', value: text }];
    }
    const byToken = new Map<string, TcDragEntity>();
    for (const ent of entities) {
      byToken.set(ent.token, ent);
    }
    const re = /\[@[a-z]+:[a-zA-Z0-9._:-]+\]/g;
    const out: UserPart[] = [];
    let last = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(text)) !== null) {
      const ent = byToken.get(m[0]);
      if (!ent) continue;
      if (m.index > last) {
        out.push({ kind: 'text', value: text.slice(last, m.index) });
      }
      out.push({ kind: 'entity', entity: ent });
      last = m.index + m[0].length;
    }
    if (last < text.length) {
      out.push({ kind: 'text', value: text.slice(last) });
    }
    return out;
  }

  function entityGlyph(kind: TcEntityKind): string {
    switch (kind) {
      case 'clip':
        return '▸';
      case 'time_range':
        return '◷';
      case 'script_passage':
        return '¶';
      case 'review_comment':
        return '✎';
      case 'media_asset':
        return '◫';
      case 'storyboard_plan':
        return '▦';
      case 'radar_video':
        return '◉';
      case 'frame_capture':
        return '▣';
      case 'plan_step':
        return '◈';
      case 'skill':
        return '✦';
      case 'project_file':
      default:
        return '▤';
    }
  }

  function formatRelativeAge(ms: number): string {
    const diffSec = Math.max(0, Math.floor((Date.now() - ms) / 1000));
    if (diffSec < 60) return 'à l’instant';
    const min = Math.floor(diffSec / 60);
    if (min < 60) return `${min} min`;
    const hours = Math.floor(min / 60);
    if (hours < 24) return `${hours} h`;
    const days = Math.floor(hours / 24);
    return `${days} j`;
  }

  function openEntityInStudio(ent: TcDragEntity): void {
    const rawClipId =
      typeof ent.meta?.clipId === 'string' && ent.meta.clipId.trim()
        ? ent.meta.clipId.trim()
        : typeof ent.meta?.targetClipId === 'string' && ent.meta.targetClipId.trim()
          ? ent.meta.targetClipId.trim()
          : null;
    if (
      ent.kind === 'clip' ||
      ((ent.kind === 'frame_capture' || ent.kind === 'review_comment') && rawClipId)
    ) {
      localChat.revealClipById(rawClipId ?? ent.id, ent.startUs);
    } else if (typeof ent.startUs === 'number') {
      localChat.jumpToTimecodeSec(ent.startUs / 1_000_000);
    }
  }

  function handleComposerDragOver(e: DragEvent): void {
    if (!hasDragEntityPayload(e.dataTransfer)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    dropActive = true;
  }

  function handleComposerDrop(e: DragEvent): void {
    dropActive = false;
    const entity = readDragEntity(e.dataTransfer);
    if (!entity) return;
    e.preventDefault();
    e.stopPropagation();
    const caret = composerRef?.getCaretOffset() ?? localChat.draftText.length;
    localChat.attachEntity(entity, caret);
    void tick().then(() => {
      const idx = localChat.draftText.indexOf(entity.token);
      if (idx >= 0 && composerRef?.focusAt) {
        composerRef.focusAt(idx + entity.token.length + 1);
      } else {
        composerRef?.focusEnd();
      }
    });
  }

  function handleAttachSelection(): void {
    const caret = composerRef?.getCaretOffset();
    localChat.sendActiveStudioSelectionToChat(caret);
  }

  function handleWindowPointerDown(event: PointerEvent): void {
    if (modeMenuOpen && modeWrapEl && !modeWrapEl.contains(event.target as Node)) {
      modeMenuOpen = false;
    }
  }
</script>

<svelte:window
  onpointerdown={handleWindowPointerDown}
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      modeMenuOpen = false;
      historyOpen = false;
    }
  }}
/>

<div class="lc-root">
  <header class="lc-header">
    <button
      type="button"
      class="lc-header-title"
      title={activeTitle}
      onclick={() => {
        if (localChat.threads.length > 0) historyOpen = !historyOpen;
      }}
    >
      <span class="lc-header-title-text">{activeTitle}</span>
    </button>
    <div class="lc-header-actions">
      <button
        type="button"
        class="lc-icon-btn"
        title="Nouvelle discussion"
        aria-label="Nouvelle discussion"
        onclick={() => {
          historyOpen = false;
          void localChat.createNewThread();
        }}
      >
        <Icon name="plus" size={13} />
      </button>
      <button
        type="button"
        class="lc-icon-btn"
        class:active={historyOpen}
        title="Historique des discussions ({localChat.threads.length})"
        aria-label="Historique des discussions"
        onclick={() => (historyOpen = !historyOpen)}
      >
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="12" cy="12" r="9" />
          <polyline points="12 7 12 12 15.5 14" />
        </svg>
      </button>
    </div>
  </header>

  {#if historyOpen}
    <div class="lc-history-drawer">
      <div class="lc-history-head">
        <span>Discussions du projet ({localChat.threads.length})</span>
        <button type="button" class="lc-inline-link" onclick={() => (historyOpen = false)}>Fermer</button>
      </div>
      {#if localChat.threads.length === 0}
        <div class="lc-picker-empty">Aucune discussion enregistrée sur ce projet.</div>
      {:else}
        {#each localChat.threads as t (t.threadId)}
          <div class="lc-history-row" class:active={localChat.activeThreadId === t.threadId}>
            <button
              type="button"
              class="lc-history-title"
              onclick={() => {
                void localChat.selectThread(t.threadId);
                historyOpen = false;
              }}
            >
              {t.title}
            </button>
            <span class="lc-history-age">{formatRelativeAge(t.updatedAtMs)}</span>
            <button
              type="button"
              class="lc-chip-x"
              title="Supprimer ce fil"
              aria-label="Supprimer {t.title}"
              onclick={() => void localChat.deleteThread(t.threadId)}
            >×</button>
          </div>
        {/each}
      {/if}
    </div>
  {/if}

  {#if localChat.error}
    <div class="lc-error-banner" role="alert">{localChat.error}</div>
  {/if}

  <ChatFallbackBanner />

  <div class="lc-messages" bind:this={messagesEl}>
    {#if localChat.messages.length === 0}
      <div class="lc-empty-stage">
        <div class="lc-hero">
          <span class="lc-hero-icon" aria-hidden="true">
            <Icon name="sparkles" size={20} />
          </span>
          <div class="lc-hero-title">Monter &amp; créer plus vite</div>
          <p class="lc-hero-sub">
            Glisse un clip, un média ou un passage directement dans ta phrase.
          </p>
          <div class="lc-starters">
            {#each STARTERS as starter (starter)}
              <button
                type="button"
                class="lc-starter-btn"
                onclick={() => {
                  localChat.setDraftText(starter);
                  void tick().then(() => composerRef?.focusEnd());
                }}
              >
                <span class="lc-starter-arrow" aria-hidden="true">↳</span>
                <span>{starter}</span>
              </button>
            {/each}
          </div>
        </div>

        {#if recentThreads.length > 0 && !historyOpen}
          <div class="lc-past-chats">
            <div class="lc-past-head">
              <span>Fils récents</span>
              <button
                type="button"
                class="lc-inline-link"
                onclick={() => (historyOpen = true)}
              >Tout voir</button>
            </div>
            {#each recentThreads as t (t.threadId)}
              <button
                type="button"
                class="lc-past-row"
                onclick={() => void localChat.selectThread(t.threadId)}
              >
                <span class="lc-past-title">{t.title}</span>
                <span class="lc-history-age">{formatRelativeAge(t.updatedAtMs)}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {:else}
      {#each localChat.messages as msg (msg.messageId)}
        <article
          class="lc-msg"
          class:is-user={msg.role === 'user'}
          class:is-assistant={msg.role === 'assistant'}
          class:is-error={msg.status === 'error'}
        >
          {#if msg.role === 'assistant'}
            <div class="lc-msg-head">
              <span class="lc-msg-author">
                {msg.modelId} · {msg.mode === 'studio' ? 'Studio' : 'Conseil'}
              </span>
              {#if msg.status !== 'complete'}
                <span class="lc-msg-status">
                  {#if msg.status === 'streaming'}
                    En cours…
                  {:else if msg.status === 'cancelled'}
                    Interrompu
                  {:else if msg.status === 'error'}
                    Erreur
                  {/if}
                </span>
              {/if}
            </div>
          {/if}

          <div class="lc-msg-body">
            {#if msg.role === 'assistant'}
              {#each parseClickableTimecodes(msg.content || (msg.status === 'streaming' ? 'Réflexion…' : '')) as part, idx (idx)}
                {#if part.kind === 'timecode'}
                  <button
                    type="button"
                    class="lc-tc-link"
                    title="Sauter à {part.label} dans le lecteur"
                    onclick={() => localChat.jumpToTimecodeSec(part.sec)}
                  >
                    {part.label}
                  </button>
                {:else}
                  {part.value}
                {/if}
              {/each}
            {:else}
              {#each parseUserInlineEntities(msg.content, msg.entities) as part, idx (idx)}
                {#if part.kind === 'entity'}
                  <button
                    type="button"
                    class="lc-inline-pill is-clickable"
                    title="{entityKindShortLabel(part.entity.kind)} · {part.entity.detail ?? part.entity.label}"
                    onclick={() => openEntityInStudio(part.entity)}
                  >
                    <span class="lc-inline-pill-glyph">{entityGlyph(part.entity.kind)}</span>
                    <span class="lc-inline-pill-text">{part.entity.label}</span>
                  </button>
                {:else}
                  {part.value}
                {/if}
              {/each}
            {/if}
          </div>

          {#if msg.tools && msg.tools.length > 0}
            <details class="lc-tools-fold">
              <summary>⚡ {msg.tools.length} action(s) outil</summary>
              {#each msg.tools as tool, tidx (tidx)}
                <div class="lc-tool-row">{tool.name} · {tool.summary}</div>
              {/each}
            </details>
          {/if}

          {#if msg.errorText}
            <div class="lc-msg-err-text">{msg.errorText}</div>
          {/if}
        </article>
      {/each}
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="lc-composer"
    class:is-drop-active={dropActive || Boolean(localChat.pointerGhost?.overChatDropzone)}
    data-tc-dropzone="chat"
    ondragover={handleComposerDragOver}
    ondragleave={(e) => {
      if (e.currentTarget === e.target) dropActive = false;
    }}
    ondrop={handleComposerDrop}
  >
    <div class="lc-context-strip">
      <button
        type="button"
        class="lc-context-add"
        title="Joindre la sélection active (clip, passage ou instant {formatTimecodeShort(localChat.liveStudioAnchor ? Number(localChat.liveStudioAnchor.payload.playheadSec ?? 0) * 1_000_000 : 0)} · Ctrl+Maj+J)"
        aria-label="Joindre la sélection Studio"
        onclick={handleAttachSelection}
      >
        <Icon name="plus" size={11} />
      </button>

      {#if localChat.liveStudioAnchor}
        <button
          type="button"
          class="lc-anchor-pill"
          class:is-off={!localChat.anchorEnabled}
          title={localChat.anchorEnabled
            ? 'Contexte Studio actif joint automatiquement — cliquer pour désactiver'
            : 'Contexte Studio désactivé — cliquer pour réactiver'}
          onclick={() => (localChat.anchorEnabled = !localChat.anchorEnabled)}
        >
          <span class="lc-anchor-dot" aria-hidden="true"></span>
          <span class="lc-anchor-text">{localChat.liveStudioAnchor.label}</span>
          <span class="lc-anchor-toggle">{localChat.anchorEnabled ? '×' : '+'}</span>
        </button>
      {/if}

      {#each localChat.draftEntities as ent (`ctx:${ent.kind}:${ent.id}`)}
        <span class="lc-mini-chip" title="{entityKindShortLabel(ent.kind)} · {ent.detail ?? ent.path ?? ent.label}">
          <button
            type="button"
            class="lc-mini-chip-main"
            onclick={() => openEntityInStudio(ent)}
          >
            <span class="lc-inline-pill-glyph">{entityGlyph(ent.kind)}</span>
            <span class="lc-chip-label">{ent.label}</span>
          </button>
          <button
            type="button"
            class="lc-chip-x"
            aria-label="Retirer {ent.label}"
            onclick={() => localChat.removeEntity(ent.kind, ent.id)}
          >×</button>
        </span>
      {/each}

      <ChatQuotaPopover />
    </div>

    {#if localChat.queuedTurn}
      <div class="lc-queue-bar">
        <span class="lc-chip-label">En file : {localChat.queuedTurn.prompt}</span>
        <button
          type="button"
          class="lc-chip-x"
          title="Annuler le message en file"
          onclick={() => (localChat.queuedTurn = null)}
        >×</button>
      </div>
    {/if}

    <ChatInlineComposer
      bind:this={composerRef}
      draftText={localChat.draftText}
      draftEntities={localChat.draftEntities}
      {dropActive}
      focusSeq={localChat.focusComposerSeq}
      onDraftChange={(next) => localChat.setDraftText(next)}
      onAttachEntity={(entity, insertAt) => localChat.attachEntity(entity, insertAt)}
      onRemoveEntity={(kind, id) => localChat.removeEntity(kind, id)}
      onSubmit={() => void localChat.sendCurrentDraft()}
      onDropStateChange={(active) => (dropActive = active)}
    />

    <div class="lc-footer">
      <div class="lc-footer-left">
        <div class="lc-mode-wrap" bind:this={modeWrapEl}>
          <button
            type="button"
            class="lc-ghost-trigger lc-mode-trigger"
            class:is-studio={localChat.selectedMode === 'studio'}
            class:is-open={modeMenuOpen}
            aria-haspopup="menu"
            aria-expanded={modeMenuOpen}
            title={localChat.selectedMode === 'studio'
              ? 'Mode Studio : peut modifier le montage dans le respect des garde-fous'
              : 'Mode Conseil : lecture seule stricte, ne modifie rien'}
            onclick={() => (modeMenuOpen = !modeMenuOpen)}
          >
            <span class="lc-mode-glyph" aria-hidden="true">{localChat.selectedMode === 'studio' ? '⚡' : '◎'}</span>
            <span>{localChat.selectedMode === 'studio' ? 'Studio' : 'Conseil'}</span>
            <span class="lc-caret" aria-hidden="true">▾</span>
          </button>

          {#if modeMenuOpen}
            <div class="lc-mode-popover" role="menu" aria-label="Mode d’accès du Copilote">
              <button
                type="button"
                role="menuitemradio"
                aria-checked={localChat.selectedMode === 'conseil'}
                class="lc-mode-option"
                class:active={localChat.selectedMode === 'conseil'}
                onclick={() => {
                  localChat.selectedMode = 'conseil';
                  modeMenuOpen = false;
                }}
              >
                <span class="lc-mode-opt-title">◎ Conseil</span>
                <span class="lc-mode-opt-desc">Lecture seule stricte · analyse et idées</span>
              </button>
              <button
                type="button"
                role="menuitemradio"
                aria-checked={localChat.selectedMode === 'studio'}
                class="lc-mode-option"
                class:active={localChat.selectedMode === 'studio'}
                onclick={() => {
                  localChat.selectedMode = 'studio';
                  modeMenuOpen = false;
                }}
              >
                <span class="lc-mode-opt-title">⚡ Studio</span>
                <span class="lc-mode-opt-desc">Action directe sur le projet avec garde-fous</span>
              </button>
            </div>
          {/if}
        </div>

        <ChatModelPicker />
      </div>

      {#if localChat.streaming}
        <button
          type="button"
          class="lc-send-circle is-stop"
          title="Interrompre la réponse"
          aria-label="Interrompre la réponse"
          onclick={() => void localChat.cancelActiveTurn()}
        >
          <span class="lc-stop-sq" aria-hidden="true"></span>
        </button>
      {:else}
        <button
          type="button"
          class="lc-send-circle"
          title="Envoyer (Entrée)"
          aria-label="Envoyer le message"
          disabled={localChat.sending || !localChat.draftText.trim()}
          onclick={() => void localChat.sendCurrentDraft()}
        >
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <line x1="12" y1="19" x2="12" y2="5" />
            <polyline points="6 11 12 5 18 11" />
          </svg>
        </button>
      {/if}
    </div>
  </div>
</div>

{#if localChat.pointerGhost?.overChatDropzone}
  <div
    class="lc-pointer-ghost"
    style="left:{localChat.pointerGhost.clientX}px; top:{localChat.pointerGhost.clientY}px;"
  >
    + Insérer « {localChat.pointerGhost.entity.label} » dans la phrase
  </div>
{/if}
