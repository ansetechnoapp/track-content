import {
  RETENTION_RIBBON_HEIGHT_PX,
  type RetentionOverlayData,
} from '../../components/studio/timeline/timelineRetentionOverlay';
import { bridge } from '../ipc';
import { app } from '../state.svelte';

/** Courbe de la vidéo publiée, affichée au-dessus des pistes du montage qui l’a produite. */
class RetentionRibbonStore {
  curve = $state<RetentionOverlayData | null>(null);
  loading = $state(false);

  private target: { projectId: string; compositionId: string } | null = null;
  private sequence = 0;

  /** Décalage des pistes tant que la courbe est affichée. */
  get insetPx(): number {
    return this.curve ? RETENTION_RIBBON_HEIGHT_PX : 0;
  }

  async toggle(projectId: string, compositionId: string): Promise<void> {
    if (this.curve) {
      this.hide();
      return;
    }
    this.target = { projectId, compositionId };
    await this.reload((message) => app.notify('info', message));
  }

  /** Suit le montage ouvert ; sans courbe pour lui, la bande se referme. */
  follow(projectId: string, compositionId: string): void {
    if (!this.target) return;
    if (this.target.projectId === projectId && this.target.compositionId === compositionId) return;
    this.target = { projectId, compositionId };
    void this.reload();
  }

  async reload(onMissing?: (message: string) => void): Promise<void> {
    if (!this.target) return;
    const sequence = ++this.sequence;
    this.loading = true;
    try {
      const curve = await bridge.call<RetentionOverlayData>('analytics.video_for_project', { ...this.target });
      if (sequence === this.sequence) this.curve = curve;
    } catch (error) {
      if (sequence !== this.sequence) return;
      this.hide();
      onMissing?.(error instanceof Error ? error.message : String(error));
    } finally {
      if (sequence === this.sequence) this.loading = false;
    }
  }

  private hide(): void {
    this.sequence += 1;
    this.curve = null;
    this.loading = false;
    this.target = null;
  }
}

export const retentionRibbon = new RetentionRibbonStore();
