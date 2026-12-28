<script lang="ts">
  import { onMount, tick } from 'svelte';
  import '../../styles/local-chat.css';
  import { localChat, formatTimecodeShort } from '../../lib/localChat.svelte';
  import {
    entityKindShortLabel,
    hasDragEntityPayload,
    readDragEntity,
  } from '../../lib/dragEntity';
  import { studio } from '../../lib/studio.svelte';
  import ChatModelPicker from './ChatModelPicker.svelte';

  let historyOpen = $state(false);
  let dropActive = $state(false);
  let textareaEl = $state<HTMLTextAreaElement | null>(null);
  let messagesEl = $state<HTMLElement | null>(null);

  const STARTERS = [
    'Analyse le rythme du Hook 0–30 s et indique les plans trop statiques.',
    'Vérifie la cohérence entre le script, le storyboard et les visuels posés.',
    'Propose des améliorations concrètes autour du timecode courant.',
  ];

  onMount(() => {
    localChat.init();
  });

  $effect(() => {
    const seq = localChat.focusComposerSeq;
    if (seq > 0) {
      void tick().then(() => textareaEl?.focus());
    }
  });

  $effect(() => {
    void localChat.messages.length;
    const lastLen = localChat.messages[localChat.messages.length - 1]?.content.length ?? 0;
    void lastLen;
    if (messagesEl) {
      messagesEl.scrollTop = messagesEl.scrollHeight;
    }
  });

  type TextPart =
    | { kind: 'text'; value: string }
    | { kind: 'timecode'; label: string; sec: number };

  function parseClickableParts(text: string): TextPart[] {
    const re = /\b(\d{1,2}):([0-5]\d)(?:\.(\d{1,2}))?\b/g;
    const out: TextPart[] = [];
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

  function handleDragOver(e: DragEvent): void {
    if (!hasDragEntityPayload(e.dataTransfer)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    dropActive = true;
  }

  function handleDrop(e: DragEvent): void {
    dropActive = false;
    const entity = readDragEntity(e.dataTransfer);
    if (!entity) return;
    e.preventDefault();
    e.stopPropagation();
    const cursorPos = textareaEl?.selectionStart ?? localChat.draftText.length;
    localChat.attachEntity(entity, cursorPos);
    void tick().then(() => textareaEl?.focus());
  }

  function handleKeydown(e: KeyboardEvent): void {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      void localChat.sendCurrentDraft();
    }
  }
</script>

<div class="lc-root">
  <div class="lc-topbar">
    <select
      class="lc-thread-select"
      aria-label="Conversation active"
      value={localChat.activeThreadId ?? ''}
      onchange={(e) => {
        const id = e.currentTarget.value;
        if (id) void localChat.selectThread(id);
      }}
    >
      {#if localChat.threads.length === 0}
        <option value="">Nouvelle discussion</option>
      {:else}
        {#each localChat.threads as t (t.threadId)}
          <option value={t.threadId}>{t.title} ({t.messageCount})</option>
        {/each}
      {/if}
    </select>
    <button
      type="button"
      class="btn xs"
      title="Nouvelle discussion"
      onclick={() => void localChat.createNewThread()}
    >+ Nouveau</button>
    <button
      type="button"
      class="btn xs"
      class:primary={historyOpen}
      title="Afficher / masquer l'historique du projet"
      onclick={() => (historyOpen = !historyOpen)}
    >Fils ({localChat.threads.length})</button>
  </div>

  {#if historyOpen}
    <div class="lc-history-drawer">
      {#if localChat.threads.length === 0}
        <div class="empty-box" style="padding:8px;">Aucune conversation enregistrée sur ce projet.</div>
      {:else}
        {#each localChat.threads as t (t.threadId)}
          <div class="lc-history-row" class:active={localChat.activeThreadId === t.threadId}>
            <button
              type="button"
              class="lc-history-title"
              style="border:none;background:transparent;color:inherit;text-align:left;cursor:pointer;padding:0;"
              onclick={() => {
                void localChat.selectThread(t.threadId);
                historyOpen = false;
              }}
            >
              {t.title}
            </button>
            <button
              type="button"
              class="lc-chip-x"
              title="Supprimer ce fil"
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

  <div class="lc-messages" bind:this={messagesEl}>
    {#if localChat.messages.length === 0}
      <div class="lc-empty">
        <div class="lc-empty-title">Copilote multi-abonnements prêt</div>
        <p class="lc-empty-sub">
          {localChat.readyProvidersCount}/3 abonnement(s) CLI détecté(s) (Claude Code, Codex, Antigravity · 0 € API).
          Glisse un clip, un média, un passage ou une capture directement dans la zone ci-dessous.
        </p>
        <div class="lc-starters">
          {#each STARTERS as starter (starter)}
            <button
              type="button"
              class="lc-starter-btn"
              onclick={() => {
                localChat.setDraftText(starter);
                textareaEl?.focus();
              }}
            >
              {starter}
            </button>
          {/each}
        </div>
      </div>
    {:else}
      {#each localChat.messages as msg (msg.messageId)}
        <article
          class="lc-msg"
          class:is-user={msg.role === 'user'}
          class:is-error={msg.status === 'error'}
        >
          <div class="lc-msg-head">
            <span class="lc-msg-author">
              {msg.role === 'user' ? 'Vous' : `${msg.modelId} · ${msg.mode === 'studio' ? 'Studio' : 'Conseil'}`}
            </span>
            <span class="mono">
              {#if msg.status === 'streaming'}
                En cours…
              {:else if msg.status === 'cancelled'}
                Interrompu
              {:else if msg.status === 'error'}
                Erreur
              {/if}
            </span>
          </div>

          {#if msg.entities && msg.entities.length > 0}
            <div class="lc-anchor-row">
              {#each msg.entities as ent (`${ent.kind}:${ent.id}`)}
                <button
                  type="button"
                  class="lc-entity-chip"
                  title={ent.detail ?? ent.label}
                  onclick={() => {
                    if (ent.kind === 'clip') localChat.revealClipById(ent.id);
                    else if (typeof ent.startUs === 'number') localChat.jumpToTimecodeSec(ent.startUs / 1_000_000);
                  }}
                >
                  <span>{entityKindShortLabel(ent.kind)}</span>
                  <span class="lc-chip-label">{ent.label}</span>
                </button>
              {/each}
            </div>
          {/if}

          <div class="lc-msg-body">
            {#if msg.role === 'assistant'}
              {#each parseClickableParts(msg.content || (msg.status === 'streaming' ? 'Réflexion…' : '')) as part, idx (idx)}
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
              {msg.content}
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
            <div style="color:var(--error);font-size:11px;">{msg.errorText}</div>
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
    ondragover={handleDragOver}
    ondragleave={() => (dropActive = false)}
    ondrop={handleDrop}
  >
    <div class="lc-anchor-row">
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
          <span>◎ {localChat.liveStudioAnchor.label}</span>
          <span>{localChat.anchorEnabled ? '×' : '+'}</span>
        </button>
      {/if}

      {#each localChat.draftEntities as ent (`draft:${ent.kind}:${ent.id}`)}
        <span class="lc-entity-chip" title={ent.detail ?? ent.path ?? ent.label}>
          <span>{entityKindShortLabel(ent.kind)}</span>
          <span class="lc-chip-label">{ent.label}</span>
          <button
            type="button"
            class="lc-chip-x"
            aria-label="Retirer {ent.label}"
            onclick={() => localChat.removeEntity(ent.kind, ent.id)}
          >×</button>
        </span>
      {/each}

      <button
        type="button"
        class="btn xs"
        style="margin-left:auto;"
        title="Joindre la sélection active (clip, plage ou instant courant · Ctrl+Maj+J)"
        onclick={() => localChat.sendActiveStudioSelectionToChat()}
      >
        + Sélection ({formatTimecodeShort(studio.playheadUs)})
      </button>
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

    <textarea
      bind:this={textareaEl}
      class="lc-textarea"
      rows="2"
      placeholder={dropActive
        ? 'Dépose cet élément ici pour l’insérer dans ta consigne…'
        : 'Pose une question ou glisse un clip / média ici… (Entrée pour envoyer)'}
      value={localChat.draftText}
      oninput={(e) => localChat.setDraftText(e.currentTarget.value)}
      onkeydown={handleKeydown}
    ></textarea>

    <div class="lc-footer">
      <ChatModelPicker />

      <div class="lc-mode-switch" role="group" aria-label="Mode du Chat">
        <button
          type="button"
          class="lc-mode-btn"
          class:active={localChat.selectedMode === 'conseil'}
          title="Lecture seule stricte : analyse et conseille sans rien modifier"
          onclick={() => (localChat.selectedMode = 'conseil')}
        >Conseil</button>
        <button
          type="button"
          class="lc-mode-btn is-studio"
          class:active={localChat.selectedMode === 'studio'}
          title="Agit directement sur le projet dans le respect des garde-fous"
          onclick={() => (localChat.selectedMode = 'studio')}
        >Studio</button>
      </div>

      {#if localChat.streaming}
        <button
          type="button"
          class="btn xs danger"
          onclick={() => void localChat.cancelActiveTurn()}
        >Stop</button>
      {:else}
        <button
          type="button"
          class="btn xs primary"
          disabled={localChat.sending || !localChat.draftText.trim()}
          onclick={() => void localChat.sendCurrentDraft()}
        >
          {localChat.sending ? '…' : 'Envoyer'}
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
    + Déposer « {localChat.pointerGhost.entity.label} » dans le Chat
  </div>
{/if}
