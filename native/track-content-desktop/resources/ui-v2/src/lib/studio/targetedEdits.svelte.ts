/** Pont « ✦ Retoucher » : un ticket ciblé rejoint la file de corrections déjà lue par les agents. */

import { bridge } from '../ipc';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';

export interface TargetedEditTarget {
  clipId: string;
  clipKind: string;
  component?: string;
  subElementId?: string;
  subElementRect?: { x: number; y: number; w: number; h: number };
  localTimeSec?: number;
  activeHumanOverrides?: Record<string, unknown>;
}

interface TargetedEditReceipt {
  batchId: string;
  ticketPath: string;
  clipboardText: string;
  pendingCount: number;
}

class TargetedEditsStore {
  pendingCount = $state(0);
  submitting = $state(false);
  private projectId = '';

  constructor() {
    bridge.onEvent((event, payload) => {
      if (event !== 'studio.corrections.updated' || !payload || typeof payload !== 'object') return;
      const msg = payload as { projectId?: string; pendingCount?: number };
      if (msg.projectId !== app.activeProject.projectId) return;
      this.projectId = msg.projectId;
      this.pendingCount = Math.max(0, Number(msg.pendingCount) || 0);
    });
  }

  /** Tickets en attente du projet affiché ; ceux d'un autre projet ne comptent pas. */
  get badgeCount(): number {
    return this.projectId === app.activeProject.projectId ? this.pendingCount : 0;
  }

  async submit(target: TargetedEditTarget, instruction: string): Promise<boolean> {
    const comp = studio.activeComp;
    const projectId = app.activeProject.projectId;
    const text = instruction.trim();
    if (!comp || !projectId || !text || this.submitting) return false;
    this.submitting = true;
    try {
      const shot = await bridge
        .call<{ path?: string; zoneFallback?: boolean }>('desktop.screenshot', { zone: 'preview' })
        .catch(() => null);
      const receipt = await bridge.call<TargetedEditReceipt>('studio.corrections.submit_targeted', {
        projectId,
        compositionId: comp.composition_id,
        expectedRevision: studio.activeComp?.revision ?? comp.revision,
        ...target,
        playheadUs: Math.round(studio.playheadUs),
        ...(shot?.path && !shot.zoneFallback ? { snapshotSourcePath: shot.path } : {}),
        userInstruction: text,
      });
      this.projectId = projectId;
      this.pendingCount = receipt.pendingCount;
      const copied = await navigator.clipboard.writeText(receipt.clipboardText).then(
        () => true,
        () => false,
      );
      app.notify(
        'success',
        copied ? 'Ticket enregistré et copié pour l’agent.' : `Ticket enregistré : ${receipt.ticketPath}`,
      );
      return true;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Ticket de retouche impossible.');
      return false;
    } finally {
      this.submitting = false;
    }
  }
}

export const targetedEdits = new TargetedEditsStore();
