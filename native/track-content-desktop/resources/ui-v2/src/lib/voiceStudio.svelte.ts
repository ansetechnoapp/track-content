/**
 * Store Svelte 5 dédié au Voice Studio 0 € (Google Gemini 3.8 Free Tier + Edge TTS local).
 * Déporté hors de `audio.svelte.ts` pour respecter le plafond strict < 45 Ko.
 *
 * Double suivi WebSocket + polling de secours (1,2 s) sur `studio.audio.voice.status`
 * afin que le bouton ne reste jamais bloqué si un événement WebSocket est manqué.
 */
import { bridge } from './ipc';

export interface VoiceStudioStatus {
  available: boolean;
  edgeAvailable: boolean;
  geminiKeyConfigured: boolean;
  geminiKeySource: 'keyring' | 'env_process' | 'env_user' | 'none';
  geminiKeyMaskedHint?: string | null;
  dailyGeminiRequests: number;
  activeChannelVoiceId?: string | null;
  notice: string;
}

export interface EdgeVoiceItem {
  id: string;
  label: string;
  language: string;
  gender: string;
}

export interface GeminiStudioVoice {
  id: string;
  name: string;
  gender: string;
  tone: string;
  recommendedFor: string;
  defaultTag: string;
}

export interface VoiceProfile {
  profileId: string;
  accountId: string;
  channelId: string;
  provider: string;
  voiceId: string;
  displayName: string;
  mode: string;
  baseVoice?: string | null;
  designPrompt?: string | null;
  defaultStyle?: string | null;
  samplePath?: string | null;
  isChannelDefault: boolean;
}

export interface StylePreset {
  label: string;
  prompt: string;
}

export interface VoiceSessionSummary {
  sessionId: string;
  projectId: string;
  compositionId: string;
  provider: string;
  model: string;
  voiceId: string;
  style?: string | null;
  status: string;
  totalChunks: number;
  completedChunks: number;
  outputWavPath?: string | null;
  durationSec?: number | null;
  measuredLufs?: number | null;
  truePeakDb?: number | null;
  lastError?: string | null;
  createdAtMs?: number;
  updatedAtMs?: number;
}

export interface VoiceGenerateResult {
  sessionId: string;
  status: string;
  provider: string;
  model: string;
  voiceId?: string;
  totalChunks: number;
  completedChunks: number;
  outputWavPath?: string | null;
  durationSec?: number | null;
  measuredLufs?: number | null;
  truePeakDb?: number | null;
  lastError?: string | null;
}

const POLL_INTERVAL_MS = 1_200;

function sessionToResult(session: VoiceSessionSummary): VoiceGenerateResult {
  return {
    sessionId: session.sessionId,
    status: session.status,
    provider: session.provider,
    model: session.model,
    voiceId: session.voiceId,
    totalChunks: session.totalChunks,
    completedChunks: session.completedChunks,
    outputWavPath: session.outputWavPath ?? null,
    durationSec: session.durationSec ?? null,
    measuredLufs: session.measuredLufs ?? null,
    truePeakDb: session.truePeakDb ?? null,
    lastError: session.lastError ?? null,
  };
}

class VoiceStudioStore {
  status = $state<VoiceStudioStatus>({
    available: false,
    edgeAvailable: false,
    geminiKeyConfigured: false,
    geminiKeySource: 'none',
    dailyGeminiRequests: 0,
    notice: 'Chargement du statut Voice Studio…',
  });
  edgeVoices = $state<EdgeVoiceItem[]>([]);
  geminiStudioVoices = $state<GeminiStudioVoice[]>([]);
  customProfiles = $state<VoiceProfile[]>([]);
  extendedLibrary = $state<Record<string, unknown> | null>(null);
  stylePresets = $state<StylePreset[]>([]);
  recentSessions = $state<VoiceSessionSummary[]>([]);

  generating = $state(false);
  activeSessionId = $state<string | null>(null);
  progressCurrent = $state(0);
  progressTotal = $state(0);
  progressStage = $state('');
  lastResult = $state<VoiceGenerateResult | null>(null);
  lastError = $state<string | null>(null);
  labOpen = $state(false);
  loadingCatalog = $state(false);

  private unsubEvents: (() => void) | null = null;
  private pollTimer: ReturnType<typeof setInterval> | null = null;
  private pollInFlight = false;

  initListeners() {
    if (this.unsubEvents) return;
    this.unsubEvents = bridge.onEvent((event: string, payload: unknown) => {
      if (event === 'studio.audio.voice.progress') {
        const p = payload as {
          sessionId?: string;
          current?: number;
          total?: number;
          stage?: string;
        };
        if (this.activeSessionId && p.sessionId && p.sessionId !== this.activeSessionId) {
          return;
        }
        if (p.sessionId) this.activeSessionId = p.sessionId;
        this.progressCurrent = p.current ?? this.progressCurrent;
        this.progressTotal = Math.max(1, p.total ?? this.progressTotal);
        this.progressStage = p.stage ?? '';
      } else if (event === 'studio.audio.voice.completed') {
        const p = payload as {
          ok?: boolean;
          sessionId?: string;
          result?: VoiceGenerateResult;
          error?: { code?: string; message?: string };
        };
        if (this.activeSessionId && p.sessionId && p.sessionId !== this.activeSessionId) {
          return;
        }
        this.stopPolling();
        this.generating = false;
        this.activeSessionId = null;
        this.progressStage = p.ok ? 'completed' : 'failed';
        if (p.ok && p.result) {
          this.lastResult = p.result;
          this.lastError = null;
        } else if (p.error) {
          this.lastError = p.error.message ?? 'Erreur de génération vocale.';
        }
        void this.refreshStatus();
      }
    });
  }

  private startPolling() {
    this.stopPolling();
    this.pollTimer = setInterval(() => {
      if (!this.generating) {
        this.stopPolling();
        return;
      }
      if (this.pollInFlight) return;
      this.pollInFlight = true;
      void this.refreshStatus().finally(() => {
        this.pollInFlight = false;
      });
    }, POLL_INTERVAL_MS);
  }

  private stopPolling() {
    if (this.pollTimer !== null) {
      clearInterval(this.pollTimer);
      this.pollTimer = null;
    }
  }

  private reconcileSessions(sessions: VoiceSessionSummary[]) {
    if (this.generating) {
      const tracked = this.activeSessionId
        ? sessions.find((s) => s.sessionId === this.activeSessionId)
        : sessions[0];
      if (!tracked) return;
      this.progressCurrent = tracked.completedChunks;
      this.progressTotal = Math.max(1, tracked.totalChunks);
      if (tracked.status === 'completed') {
        this.stopPolling();
        this.generating = false;
        this.activeSessionId = null;
        this.progressStage = 'completed';
        this.lastResult = sessionToResult(tracked);
        this.lastError = null;
      } else if (tracked.status === 'failed' || tracked.status === 'paused_quota') {
        this.stopPolling();
        this.generating = false;
        this.activeSessionId = null;
        this.progressStage = tracked.status;
        this.lastError =
          tracked.lastError ??
          (tracked.status === 'paused_quota'
            ? 'Quota Free Tier temporairement atteint : clique sur Reprendre.'
            : 'Erreur lors de la génération vocale.');
      }
      return;
    }

    if (!this.lastResult) {
      const latestCompleted = sessions.find(
        (s) => s.status === 'completed' && Boolean(s.outputWavPath),
      );
      if (latestCompleted) {
        this.lastResult = sessionToResult(latestCompleted);
      }
    }
  }

  async refreshStatus() {
    const res = await bridge.call<
      VoiceStudioStatus & { recentSessions?: VoiceSessionSummary[] }
    >('studio.audio.voice.status', {});
    this.status = res;
    if (res.recentSessions) {
      this.recentSessions = res.recentSessions;
      this.reconcileSessions(res.recentSessions);
    }
  }

  async loadCatalog(refresh = false) {
    this.loadingCatalog = true;
    try {
      const res = await bridge.call<{
        edgeVoices?: EdgeVoiceItem[];
        geminiStudioVoices?: GeminiStudioVoice[];
        customProfiles?: VoiceProfile[];
        extendedLibrary?: Record<string, unknown> | null;
        stylePresets?: StylePreset[];
      }>('studio.audio.voice.catalog', {
        provider: 'all',
        refresh,
      });
      this.edgeVoices = res.edgeVoices ?? [];
      this.geminiStudioVoices = res.geminiStudioVoices ?? [];
      this.customProfiles = res.customProfiles ?? [];
      this.extendedLibrary = res.extendedLibrary ?? null;
      this.stylePresets = res.stylePresets ?? [];
    } finally {
      this.loadingCatalog = false;
    }
  }

  async saveApiKey(apiKey: string) {
    await bridge.call('studio.audio.voice.api_key.save', { apiKey });
    await this.refreshStatus();
  }

  async deleteApiKey() {
    await bridge.call('studio.audio.voice.api_key.delete', {});
    await this.refreshStatus();
  }

  async designVoice(params: {
    mode: 'prompted' | 'remixed';
    prompt: string;
    baseVoice?: string;
    sampleText: string;
    displayName: string;
    defaultStyle?: string;
    setAsDefault?: boolean;
  }) {
    const res = await bridge.call<{
      ok: boolean;
      profile: VoiceProfile;
      samplePath?: string | null;
    }>('studio.audio.voice.design', params);
    await this.loadCatalog(false);
    await this.refreshStatus();
    return res;
  }

  async setDefaultProfile(profileId: string) {
    await bridge.call('studio.audio.voice.profile.set_default', { profileId });
    await this.loadCatalog(false);
    await this.refreshStatus();
  }

  async deleteProfile(profileId: string, deleteRemote = false) {
    await bridge.call('studio.audio.voice.profile.delete', { profileId, deleteRemote });
    await this.loadCatalog(false);
  }

  async generate(params: Record<string, unknown>) {
    this.initListeners();
    this.generating = true;
    this.lastError = null;
    this.progressCurrent = 0;
    this.progressTotal = 1;
    this.progressStage = 'started';
    try {
      const res = await bridge.call<{
        accepted?: boolean;
        sessionId?: string;
        totalChunks?: number;
      }>('studio.audio.voice.generate', params);
      if (res?.sessionId) this.activeSessionId = res.sessionId;
      if (res?.totalChunks) this.progressTotal = Math.max(1, res.totalChunks);
      this.startPolling();
    } catch (e) {
      this.stopPolling();
      this.generating = false;
      this.activeSessionId = null;
      this.lastError = e instanceof Error ? e.message : String(e);
      throw e;
    }
  }

  async resumeSession(sessionId: string) {
    this.initListeners();
    this.generating = true;
    this.activeSessionId = sessionId;
    this.lastError = null;
    this.progressStage = 'resuming';
    try {
      const res = await bridge.call<{
        accepted?: boolean;
        sessionId?: string;
        totalChunks?: number;
        completedChunks?: number;
      }>('studio.audio.voice.session.resume', { sessionId });
      if (res?.totalChunks) this.progressTotal = Math.max(1, res.totalChunks);
      if (typeof res?.completedChunks === 'number') {
        this.progressCurrent = res.completedChunks;
      }
      this.startPolling();
    } catch (e) {
      this.stopPolling();
      this.generating = false;
      this.activeSessionId = null;
      this.lastError = e instanceof Error ? e.message : String(e);
      throw e;
    }
  }

  async resetTrackingAndRefresh() {
    this.stopPolling();
    this.generating = false;
    this.activeSessionId = null;
    this.progressStage = '';
    await this.refreshStatus();
  }

  async insertCandidate(
    projectId: string,
    compositionId: string | undefined,
    sessionId: string,
    startUs = 0,
  ) {
    return bridge.call('studio.audio.voice.insert_candidate', {
      projectId,
      compositionId,
      sessionId,
      startUs,
    });
  }
}

export const voiceStudio = new VoiceStudioStore();
