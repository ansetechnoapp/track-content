import { rpc } from '../ipc';
import { studio } from '../studio.svelte';
import type { ColorGradeSpec } from './visualFxWebgl2';

export interface AdjustmentLayerItem {
  layer_id: string;
  name: string;
  start_us: number;
  duration_us: number;
  enabled: boolean;
  grade: ColorGradeSpec;
}

class StudioX5Store {
  busy = $state(false);
  lastError = $state<string | null>(null);
  adjustmentLayers = $state<AdjustmentLayerItem[]>([]);

  async setTransition(
    kind: string,
    durationMs?: number,
    fromClipId?: string,
    toClipId?: string
  ): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    try {
      const payload: Record<string, unknown> = {
        kind,
        playheadUs: studio.playheadUs,
      };
      if (durationMs !== undefined) payload.durationMs = durationMs;
      if (fromClipId) payload.fromClipId = fromClipId;
      if (toClipId) payload.toClipId = toClipId;
      await studio.mutate('studio.transitions.set', payload);
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async removeTransition(transitionId: string): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    try {
      await studio.mutate('studio.transitions.remove', { transitionId });
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async applyGrade(grade: ColorGradeSpec, clipId?: string): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    try {
      await studio.mutate('studio.grade.apply', {
        clipId: clipId ?? studio.selectedClipId ?? undefined,
        lutPreset: grade.lut_preset ?? undefined,
        exposure: grade.exposure,
        contrast: grade.contrast,
        saturation: grade.saturation,
        temperature: grade.temperature,
        highlights: grade.highlights,
        shadows: grade.shadows,
        vignette: grade.vignette,
        fade: grade.fade,
        intensity: grade.intensity,
      });
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async clearGrade(clipId: string): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    try {
      await studio.mutate('studio.grade.clear', { clipId });
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async listTransitions(): Promise<unknown> {
    return rpc('studio.transitions.list', {});
  }

  async listAdjustmentLayers(): Promise<AdjustmentLayerItem[]> {
    const res = (await rpc('studio.adjustment_layer.list', {})) as {
      adjustmentLayers?: AdjustmentLayerItem[];
    };
    this.adjustmentLayers = res?.adjustmentLayers ?? [];
    return this.adjustmentLayers;
  }

  async createAdjustmentLayer(name: string, grade: ColorGradeSpec): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    try {
      await studio.mutate('studio.adjustment_layer.create', {
        name,
        startUs: studio.playheadUs,
        durationUs: 5_000_000,
        lutPreset: grade.lut_preset ?? undefined,
        exposure: grade.exposure,
        contrast: grade.contrast,
        saturation: grade.saturation,
        temperature: grade.temperature,
        vignette: grade.vignette,
        intensity: grade.intensity,
      });
      await this.listAdjustmentLayers();
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async deleteAdjustmentLayer(layerId: string): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    try {
      await studio.mutate('studio.adjustment_layer.delete', { layerId });
      await this.listAdjustmentLayers();
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }
}

export const studioX5 = new StudioX5Store();
