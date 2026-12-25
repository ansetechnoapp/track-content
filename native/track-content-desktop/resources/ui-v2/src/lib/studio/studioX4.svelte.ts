import { bridge } from '../ipc';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';

export type CaptionEngine = 'auto' | 'gemini' | 'groq' | 'cloudflare' | 'local';
export type CaptionPrivacyMode = 'standard' | 'private_zdr';

export interface CloudProviderProbe {
  id: 'gemini' | 'groq' | 'cloudflare';
  label: string;
  configured: boolean;
  source: 'keyring' | 'env_process' | 'env_user' | 'none';
  maskedHint?: string | null;
  zdrCompatible: boolean;
  model: string;
  quotaRemainingHint: string;
  inCooldown: boolean;
}

export interface CloudSttConfigInput {
  provider: 'groq' | 'cloudflare';
  apiKey?: string;
  accountId?: string;
  delete?: boolean;
}

export interface WhisperRuntimeProbe {
  ready: boolean;
  binaryPath?: string | null;
  modelPath?: string | null;
  vadModelPath?: string | null;
  missing: string[];
  cloudReady: boolean;
  recommendedEngine: CaptionEngine | 'none';
  cloudProviders: CloudProviderProbe[];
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
  captionEngine = $state<CaptionEngine>('auto');
  captionPrivacyMode = $state<CaptionPrivacyMode>('standard');
  lastEngineUsed = $state<CaptionEngine | null>(null);
  cloudConfigSaving = $state(false);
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

  /** Enregistre ou supprime une clé dans Windows Keyring, puis relit l'état masqué. */
  async saveCloudSttConfig(input: CloudSttConfigInput): Promise<boolean> {
    this.cloudConfigSaving = true;
    this.error = null;
    try {
      await bridge.call('studio.captions.cloud_config', { ...input });
      await this.probeWhisper();
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.cloudConfigSaving = false;
    }
  }

  async generateCaptions(): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.captionGenerating = true;
    this.error = null;
    try {
      const res = await bridge.call<{ engineUsed?: CaptionEngine }>('studio.captions.generate', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        language: this.captionLanguage,
        style: this.captionStyle,
        clipId: studio.selectedClipId ?? undefined,
        engine: this.captionEngine,
        privacyMode: this.captionPrivacyMode,
      });
      this.lastEngineUsed = res.engineUsed ?? null;
      await Promise.all([this.refreshTranscript(), this.probeWhisper()]);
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
