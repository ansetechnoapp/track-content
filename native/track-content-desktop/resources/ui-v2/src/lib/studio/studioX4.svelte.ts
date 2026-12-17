import { bridge } from '../ipc';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';

export interface WhisperRuntimeProbe {
  ready: boolean;
  binaryPath?: string | null;
  modelPath?: string | null;
  vadModelPath?: string | null;
  missing: string[];
}

export interface TranscriptSegmentView {
  clipId: string;
  trackId: string;
  startUs: number;
  endUs: number;
  durationUs: number;
  text: string;
  isFiller: boolean;
  matchedFillers: string[];
}

export interface CopyrightFinding {
  code: string;
  severity: string;
  startUs: number;
  clipId?: string | null;
  message: string;
}

export interface CopyrightAuditReport {
  monetizationScore: number;
  verdict: string;
  blockerCount: number;
  warningCount: number;
  syntheticDisclosureRecommended: boolean;
  findings: CopyrightFinding[];
}

export type CaptionStyle = 'doc_clean' | 'kinetic_yellow' | 'pill_accent' | 'minimal_bottom';

class StudioX4Store {
  whisperProbe = $state<WhisperRuntimeProbe | null>(null);
  captionGenerating = $state(false);
  captionStyle = $state<CaptionStyle>('doc_clean');
  captionLanguage = $state<'fr' | 'en' | 'auto'>('fr');
  transcriptSegments = $state<TranscriptSegmentView[]>([]);
  copyrightReport = $state<CopyrightAuditReport | null>(null);
  copyrightLoading = $state(false);
  previewingSlug = $state<string | null>(null);
  error = $state<string | null>(null);

  private previewAudio: HTMLAudioElement | null = null;

  async previewSfx(slug: string): Promise<void> {
    this.previewingSlug = slug;
    this.error = null;
    try {
      const pid = app.activeProject?.projectId || '';
      const res = await bridge.call<{ path?: string }>('studio.sfx.preview', {
        projectId: pid,
        slug,
      });
      if (res.path) {
        if (this.previewAudio) {
          this.previewAudio.pause();
        }
        this.previewAudio = new Audio(bridge.mediaUrl(res.path));
        void this.previewAudio.play().catch(() => undefined);
      }
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.previewingSlug = null;
    }
  }

  async probeWhisper(): Promise<void> {
    try {
      this.whisperProbe = await bridge.call<WhisperRuntimeProbe>('studio.captions.probe', {});
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async generateCaptions(): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.captionGenerating = true;
    this.error = null;
    try {
      await bridge.call('studio.captions.generate', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        language: this.captionLanguage,
        style: this.captionStyle,
        clipId: studio.selectedClipId ?? undefined,
      });
      await this.refreshTranscript();
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.captionGenerating = false;
    }
  }

  async applyCaptionStyleBatch(style: CaptionStyle): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.captionStyle = style;
    this.error = null;
    try {
      await bridge.call('studio.captions.style_batch', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        style,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async refreshTranscript(): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    try {
      const res = await bridge.call<{ segments?: TranscriptSegmentView[] }>(
        'studio.transcript.list',
        { projectId: pid, compositionId: studio.activeComp?.composition_id },
      );
      this.transcriptSegments = res.segments ?? [];
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async updateTranscriptText(clipId: string, text: string): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.error = null;
    try {
      await bridge.call('studio.transcript.update', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        clipId,
        text,
      });
      await this.refreshTranscript();
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async deleteTranscriptRipple(clipId: string, ripple = true): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.error = null;
    try {
      await bridge.call('studio.transcript.delete_ripple', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        clipId,
        ripple,
      });
      await this.refreshTranscript();
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async runCopyrightAudit(): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.copyrightLoading = true;
    this.error = null;
    try {
      this.copyrightReport = await bridge.call<CopyrightAuditReport>('studio.copyright.audit', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.copyrightLoading = false;
    }
  }
}

export const studioX4 = new StudioX4Store();
