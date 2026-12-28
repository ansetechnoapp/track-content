<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../Icon.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { autopilot } from '../../lib/autopilot.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';
  import { targetedEdits } from '../../lib/studio/targetedEdits.svelte';
  import {
    hasDragEntityPayload,
    readDragEntity,
    sendEntityToChat,
    subscribeCanvasPointerDrag,
  } from '../../lib/dragEntity';
  import { tooltip } from '../../lib/tooltip';

  const visible = $derived(!app.workPanelVisible && !studio.expandedPreviewOpen);
  const projectId = $derived(app.activeProject.projectId);
  const pendingDecisions = $derived(autopilot.pendingCount);
  const activeAgentCount = $derived(
    workspaceLeases.leases.filter(
      (l) => l.projectId === projectId && l.ownerKind !== 'human_ui',
    ).length,
  );
  let dragOver = $state(false);
  let canvasPointerOver = $state(false);

  onMount(() => {
    return subscribeCanvasPointerDrag((snap) => {
      canvasPointerOver = Boolean(snap?.overChatDropzone);
    });
  });

  $effect(() => {
    const pid = projectId;
    if (!pid) return;
    if (autopilot.summary === null && !autopilot.loading) {
      void autopilot.loadForProject(pid, { quiet: true }).catch(() => undefined);
    }
  });

  function handleClick(): void {
    app.openWorkPanelTab(pendingDecisions > 0 ? 'governance' : 'home');
  }

  function handleDragOver(e: DragEvent): void {
    if (!hasDragEntityPayload(e.dataTransfer)) return;
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    dragOver = true;
  }

  function handleDrop(e: DragEvent): void {
    dragOver = false;
    const entity = readDragEntity(e.dataTransfer);
    if (!entity) return;
    e.preventDefault();
    e.stopPropagation();
    sendEntityToChat(entity, { openPanel: true });
  }
</script>

{#if visible}
  <button
    type="button"
    class="copilot-floating-pill"
    class:has-decisions={pendingDecisions > 0}
    class:has-agent={pendingDecisions === 0 && activeAgentCount > 0}
    class:is-drop-over={dragOver || canvasPointerOver}
    data-tc-dropzone="copilot-pill"
    use:tooltip={{ label: 'Ouvrir le Copilote & Chat (ou déposer un élément)', shortcut: 'Ctrl+J' }}
    onclick={handleClick}
    ondragover={handleDragOver}
    ondragleave={() => (dragOver = false)}
    ondrop={handleDrop}
  >
    {#if dragOver || canvasPointerOver}
      <Icon name="sparkles" size={13} />
      <span>Déposer dans le Chat</span>
    {:else if pendingDecisions > 0}
      <Icon name="bell" size={13} />
      <span>Décisions ({pendingDecisions})</span>
    {:else if activeAgentCount > 0}
      <Icon name="sparkles" size={13} />
      <span>Agent actif ({activeAgentCount})</span>
    {:else}
      <Icon name="sparkles" size={13} />
      <span>Copilote</span>
    {/if}
    {#if targetedEdits.badgeCount > 0}
      <span class="pill-retouch" title="Retouches en attente d’un agent">✦ {targetedEdits.badgeCount}</span>
    {/if}
  </button>
{/if}

<style>
  .copilot-floating-pill {
    position: absolute;
    right: 14px;
    bottom: 14px;
    z-index: 24;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    box-shadow: var(--shadow-popup);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    transition: background-color 120ms ease, border-color 120ms ease, color 120ms ease;
  }

  .pill-retouch {
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 10.5px;
  }

  .copilot-floating-pill:hover,
  .copilot-floating-pill.is-drop-over {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent);
  }

  .copilot-floating-pill.has-decisions {
    background: var(--warning-soft);
    color: var(--warning);
    border-color: var(--warning);
  }

  .copilot-floating-pill.has-decisions:hover {
    background: color-mix(in srgb, var(--warning-soft) 80%, var(--bg-surface-hover));
  }

  .copilot-floating-pill.has-agent {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-stroke);
  }
</style>
