import { bridge } from './ipc';
import type { StageWorldPresetInfo } from './types';

export interface MotionUiPayload {
  mode: 'sequences' | 'templates' | 'worlds';
  worldCatalog?: StageWorldPresetInfo[];
  quality?: 'preview' | 'final';
  project: {
    projectId: string;
    title: string;
    revision: number;
    draftId: string | null;
    capcutTitle: string | null;
  } | null;
  sequenceCatalog: {
    sequences: Array<{ key: string; title: string; family: string; duration: number; description: string }>;
    palettes: Array<{ name: string; background: string; colors: string[] }>;
    fonts: string[];
    formats: string[];
    background_modes: string[];
    animation_modes: string[];
  };
  templateCatalog: { templates?: Array<Record<string, unknown>>; categories?: Array<Record<string, unknown>> };
  snapshot: Record<string, unknown> | null;
  templateDraft: Record<string, unknown> | null;
  sequencePreflight: Record<string, unknown> | null;
  templatePreflight: Record<string, unknown> | null;
  artifacts: Array<Record<string, unknown>>;
  readOnly: boolean;
  error: string | null;
}

export class MotionStore {
  data = $state<MotionUiPayload | null>(null);
  busy = $state(false);
  error = $state<string | null>(null);
  quality = $state<'preview' | 'final'>('preview');
  private loadedProjectId = '';
  private reloadSerial = 0;

  async load(projectId: string, force = false): Promise<void> {
    const serial = ++this.reloadSerial;
    this.busy = true;
    this.error = null;
    if (!projectId || projectId === 'desktop-global') {
      this.loadedProjectId = '';
      try {
        this.data = await bridge.call<MotionUiPayload>('motion.state', { projectId: '' });
      } catch (error) {
        this.error = error instanceof Error ? error.message : String(error);
      } finally {
        if (serial === this.reloadSerial) this.busy = false;
      }
      return;
    }
    if (!force && this.loadedProjectId === projectId && this.data?.project?.projectId === projectId) {
      this.busy = false;
      return;
    }
    this.loadedProjectId = projectId;
    try {
      const data = await bridge.call<MotionUiPayload>('motion.state', { projectId });
      if (serial === this.reloadSerial) {
        this.data = data;
        this.quality = data.quality ?? 'preview';
      }
    } catch (error) {
      if (serial === this.reloadSerial) this.error = error instanceof Error ? error.message : String(error);
    } finally {
      if (serial === this.reloadSerial) this.busy = false;
    }
  }

  async setMode(mode: 'sequences' | 'templates' | 'worlds'): Promise<void> {
    await bridge.call('motion.set_mode', { mode });
    if (this.data) this.data.mode = mode;
  }

  async saveSequence(snapshot: unknown): Promise<void> {
    const projectId = this.data?.project?.projectId;
    if (!projectId) return;
    this.busy = true;
    this.error = null;
    try {
      const result = await bridge.call<{ snapshot: Record<string, unknown> }>('motion.sequence.save', {
        projectId,
        expectedRevision: this.data?.project?.revision,
        snapshot,
      });
      if (this.data) this.data.snapshot = result.snapshot;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async saveTemplate(draft: unknown, quality = this.quality): Promise<void> {
    const projectId = this.data?.project?.projectId;
    if (!projectId) return;
    this.busy = true;
    this.error = null;
    try {
      const result = await bridge.call<{ draft: Record<string, unknown>; preflight: Record<string, unknown> }>(
        'motion.template.save',
        { projectId, expectedRevision: this.data?.project?.revision, draft, quality },
      );
      if (this.data) {
        this.data.templateDraft = result.draft;
        this.data.templatePreflight = result.preflight;
      }
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async action(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
    const projectId = this.data?.project?.projectId;
    this.busy = true;
    this.error = null;
    try {
      const result = await bridge.call(method, { projectId, expectedRevision: this.data?.project?.revision, ...params });
      if (method === 'motion.template.set_quality' && (params.quality === 'preview' || params.quality === 'final')) {
        this.quality = params.quality;
      }
      await this.load(projectId ?? '', true);
      return result;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.busy = false;
    }
  }
}
