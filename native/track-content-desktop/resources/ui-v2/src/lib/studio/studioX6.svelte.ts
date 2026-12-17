import { rpc } from '../ipc';
import { studio } from '../studio.svelte';

export interface SubjectMaskProbe {
  ready: boolean;
  activeBackend: string;
  missing: string[];
}

export interface SubjectMaskExtractResult {
  ok: boolean;
  cacheHit: boolean;
  backend: string;
  confidence: number;
  maskPath: string;
  cutoutPath: string;
  subjectCenterX: number;
  subjectCenterY: number;
}

class StudioX6Store {
  busy = $state(false);
  lastError = $state<string | null>(null);
  lastNotice = $state<string | null>(null);
  probe = $state<SubjectMaskProbe | null>(null);
  lastCutout = $state<SubjectMaskExtractResult | null>(null);

  async probeSubjectMask(): Promise<SubjectMaskProbe | null> {
    try {
      const res = (await rpc('studio.subject_mask.probe', {})) as SubjectMaskProbe;
      this.probe = res;
      return res;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return null;
    }
  }

  async extractSubjectMask(
    sourcePath: string,
    timeUs = 0
  ): Promise<SubjectMaskExtractResult | null> {
    this.busy = true;
    this.lastError = null;
    try {
      const res = (await rpc('studio.subject_mask.extract', {
        sourcePath,
        timeUs,
      })) as SubjectMaskExtractResult;
      this.lastCutout = res;
      return res;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return null;
    } finally {
      this.busy = false;
    }
  }

  async applySubjectFx(kind: string, clipId?: string): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    this.lastNotice = null;
    try {
      const selectedId = clipId ?? studio.selectedClipId ?? undefined;
      const isTextClip =
        kind === 'behind_people' &&
        Boolean(selectedId && studio.activeComp?.text_clips?.some((t) => t.clip_id === selectedId));
      await studio.mutate('studio.subject_fx.apply', {
        kind,
        clipId: isTextClip ? undefined : selectedId,
        textClipId: isTextClip ? selectedId : undefined,
      });
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }

  async runAutoReframe(createCopy = true): Promise<boolean> {
    this.busy = true;
    this.lastError = null;
    this.lastNotice = null;
    try {
      await studio.mutate('studio.auto_reframe.run', { createCopy });
      if (createCopy) {
        this.lastNotice = 'Chronologie Shorts 9:16 créée';
      }
      return true;
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = false;
    }
  }
}

export const studioX6 = new StudioX6Store();
