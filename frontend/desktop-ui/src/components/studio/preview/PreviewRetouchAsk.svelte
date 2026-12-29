<script lang="ts">
  import { targetedEdits, type TargetedEditTarget } from '../../../lib/studio/targetedEdits.svelte';
  import { createDragEntity, sendEntityToChat } from '../../../lib/dragEntity';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';

  let { target, onClose }: { target: () => TargetedEditTarget | null; onClose: () => void } = $props();

  let instruction = $state('');
  const canSend = $derived(!targetedEdits.submitting && instruction.trim().length > 0);

  async function submitToQueue(): Promise<void> {
    const t = target();
    if (t && canSend && (await targetedEdits.submit(t, instruction))) onClose();
  }

  function submitToIntegratedChat(): void {
    const t = target();
    if (!t || !instruction.trim()) return;
    const subId = typeof t.subElementId === 'string' && t.subElementId.trim() ? t.subElementId.trim() : null;
    const timeHint =
      typeof t.localTimeSec === 'number' && Number.isFinite(t.localTimeSec)
        ? ` @ ${t.localTimeSec.toFixed(2)}s`
        : '';
    const entity = createDragEntity({
      kind: 'clip',
      id: t.clipId,
      label: subId ? `${t.clipId} · #${subId}` : t.clipId,
      detail: subId
        ? `Retouche aperçu (${t.clipKind} · #${subId}${timeHint})`
        : `Retouche aperçu (${t.clipKind}${timeHint})`,
      startUs: studio.playheadUs,
      projectId: app.activeProject.projectId,
      compositionId: studio.activeCompId,
      ...(subId || t.component || t.localTimeSec !== undefined
        ? {
            meta: {
              ...(subId ? { subElementId: subId } : {}),
              ...(t.component ? { component: t.component } : {}),
              ...(t.localTimeSec !== undefined ? { localTimeSec: t.localTimeSec } : {}),
              ...(t.subElementRect ? { subElementRect: t.subElementRect } : {}),
            },
          }
        : {}),
    });
    const promptPrefix = subId ? `[Élément #${subId}${timeHint}] ` : '';
    sendEntityToChat(entity, {
      openPanel: true,
      mode: 'studio',
      promptText: `${promptPrefix}${instruction.trim()}`,
    });
    instruction = '';
    onClose();
  }

  function focusOnMount(node: HTMLInputElement): void {
    node.focus();
  }
</script>

<input
  class="retouch-ask"
  type="text"
  maxlength="280"
  placeholder="Que doit changer l’agent ici ?"
  aria-label="Instruction de retouche"
  disabled={targetedEdits.submitting}
  use:focusOnMount
  bind:value={instruction}
  onkeydown={(e) => {
    e.stopPropagation();
    if (e.key === 'Enter') submitToIntegratedChat();
    else if (e.key === 'Escape') onClose();
  }}
/>
<button
  type="button"
  class="retouch-send"
  title="Envoyer directement dans le Chat intégré (mode Studio)"
  disabled={!canSend}
  onclick={submitToIntegratedChat}
>Chat</button>
<button
  type="button"
  class="retouch-queue"
  title="Déposer en file pour un agent CLI externe"
  disabled={!canSend}
  onclick={() => void submitToQueue()}
>File</button>

<style>
  .retouch-ask {
    flex: 1 1 auto;
    width: 260px;
    min-width: 120px;
    height: 22px;
    padding: 0 6px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
  }
  .retouch-send,
  .retouch-queue {
    flex: 0 0 auto;
    height: 24px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .retouch-send {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-stroke);
  }
  .retouch-queue {
    background: var(--bg-surface);
    color: var(--text-secondary);
    border-color: var(--border-subtle);
  }
  .retouch-send:disabled,
  .retouch-queue:disabled { opacity: 0.45; cursor: not-allowed; }
</style>
