<script lang="ts">
  import { targetedEdits, type TargetedEditTarget } from '../../../lib/studio/targetedEdits.svelte';

  let { target, onClose }: { target: () => TargetedEditTarget | null; onClose: () => void } = $props();

  let instruction = $state('');
  const canSend = $derived(!targetedEdits.submitting && instruction.trim().length > 0);

  async function submit(): Promise<void> {
    const t = target();
    if (t && canSend && (await targetedEdits.submit(t, instruction))) onClose();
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
    if (e.key === 'Enter') void submit();
    else if (e.key === 'Escape') onClose();
  }}
/>
<button type="button" class="retouch-send" disabled={!canSend} onclick={() => void submit()}>Envoyer</button>

<style>
  .retouch-ask {
    flex: 1 1 auto;
    width: 300px;
    min-width: 120px;
    height: 22px;
    padding: 0 6px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
  }
  .retouch-send {
    flex: 0 0 auto;
    height: 24px;
    padding: 0 8px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .retouch-send:disabled { opacity: 0.45; cursor: not-allowed; }
</style>
