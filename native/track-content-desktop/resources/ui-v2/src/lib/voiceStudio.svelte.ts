/**
 * Store Svelte 5 du Voice Studio 0 € (Gemini 3.8 Free Tier + Edge TTS local).
 * Suivi multi-tâches non bloquant : le chutier, l'écoute et la navigation ne sont
 * jamais bloqués par une génération en cours.
 */
import { bridge } from './ipc';
import {
  ACTIVE_SESSION_STATUSES,
  type ChannelVoicePreset,
  type ChannelVoiceRoster,
  type EdgeVoiceItem,
  type GeminiStudioVoice,
  type StylePreset,
  type VoiceBatchAccepted,
  type VoiceBatchGenerationParams,
  type VoiceBatchSummary,
  type VoiceCleanupReport,
  type VoiceGenerationPlan,
  type VoiceProfile,
  type VoiceRetentionPolicy,
  type VoiceReviewFilter,
  type VoiceReviewStatus,
  type VoiceSamplePreview,
  type VoiceSessionSummary,
  type VoiceStorageStats,
  type VoiceStudioStatus,
} from './voiceStudioTypes';

export type * from './voiceStudioTypes';

const POLL_INTERVAL_MS = 1_200;

const REVIEW_RANK: Record<VoiceReviewStatus, number> = {
  approved: 0,
  shortlist: 1,
  inbox: 2,
  rejected: 3,
};

export function reviewOf(session: VoiceSessionSummary): VoiceReviewStatus {
  return session.reviewStatus ?? 'inbox';
}

function isActive(session: VoiceSessionSummary): boolean {
  return ACTIVE_SESSION_STATUSES.includes(session.status);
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

  /* --- Top Voix de la niche active --------------------------------------- */
  channelVoiceChannelId = $state('');
  channelVoicePrimary = $state<ChannelVoicePreset[]>([]);
  channelVoiceFallback = $state<ChannelVoicePreset | null>(null);
  channelVoiceMaxPrimary = $state(5);

  /* --- Chutier multi-sélection ------------------------------------------- */
  sessions = $state<VoiceSessionSummary[]>([]);
  batches = $state<VoiceBatchSummary[]>([]);
  selectedSessionIds = $state<string[]>([]);
  lastSelectedSessionId = $state<string | null>(null);
  playingSessionId = $state<string | null>(null);
  previewCachePaths = $state<Record<string, string>>({});
  previewLoadingKey = $state<string | null>(null);

  /* --- Préférences d'interface (survivent au démontage de l'onglet) ------- */
  activeSubTab = $state<'generate' | 'takes'>('generate');
  userPickedSubTab = $state(false);
  preferredProvider = $state<'edge_tts' | 'gemini' | null>(null);

  resolveDefaultProvider(): 'edge_tts' | 'gemini' {
    if (this.preferredProvider) return this.preferredProvider;
    return this.status.geminiKeyConfigured ? 'gemini' : 'edge_tts';
  }

  /* --- Rétention ---------------------------------------------------------- */
  retentionPolicy = $state<VoiceRetentionPolicy | null>(null);
  storageStats = $state<VoiceStorageStats | null>(null);
  lastCleanupReport = $state<VoiceCleanupReport | null>(null);

  /* --- Filtres du chutier ------------------------------------------------ */
  activeProjectId = $state('');
  filterProjectScope = $state<'active' | 'all'>('active');
  filterProvider = $state<'all' | 'gemini' | 'edge_tts'>('all');
  filterReview = $state<VoiceReviewFilter>('active');
  filterUninserted = $state(false);

  lastError = $state<string | null>(null);
  labOpen = $state(false);
  loadingCatalog = $state(false);
  loadingSessions = $state(false);

  activeSessionIds = $derived.by(() =>
    this.sessions.filter(isActive).map((session) => session.sessionId),
  );
  hasActiveJobs = $derived.by(() => this.activeSessionIds.length > 0);
  visibleSessions = $derived.by(() => {
    const scope = this.filterProjectScope;
    const project = this.activeProjectId;
    const provider = this.filterProvider;
    return this.sessions.filter((session) => {
      if (scope === 'active' && project && session.projectId !== project) return false;
      if (provider !== 'all' && session.provider !== provider) return false;
      if (this.filterUninserted && (session.insertedCount ?? 0) > 0) return false;
      return true;
    });
  });
  /** Prises terminées dans la portée courante, avant le filtre de curation. */
  scopedTakes = $derived.by(() =>
    this.visibleSessions.filter((s) => s.status === 'completed' && Boolean(s.outputWavPath)),
  );
  /** Ordre d'affichage (validées, top, à trier) : la sélection par plage le suit. */
  selectableTakes = $derived.by(() => {
    const filter = this.filterReview;
    return this.scopedTakes
      .filter((s) => (filter === 'active' ? reviewOf(s) !== 'rejected' : reviewOf(s) === filter))
      .sort((a, b) => REVIEW_RANK[reviewOf(a)] - REVIEW_RANK[reviewOf(b)]);
  });
  selectedCount = $derived.by(() => this.selectedSessionIds.length);

  private unsubEvents: (() => void) | null = null;
  private pollTimer: ReturnType<typeof setInterval> | null = null;
  private pollInFlight = false;

  initListeners() {
    if (this.unsubEvents) return;
    this.unsubEvents = bridge.onEvent((event: string, payload: unknown) => {
      if (event === 'studio.audio.voice.progress') {
        const p = payload as { sessionId?: string; stage?: string };
        if (p.sessionId && p.sessionId !== '') {
          void this.loadSessions();
        }
      } else if (event === 'studio.audio.voice.batch.progress') {
        void this.loadSessions();
        this.ensurePolling();
      } else if (
        event === 'studio.audio.voice.completed' ||
        event === 'studio.audio.voice.batch.completed' ||
        event === 'studio.audio.voice.sessions.changed'
      ) {
        void this.loadSessions();
        void this.refreshStatus();
      } else if (event === 'studio.audio.voice.roster.changed') {
        void this.loadChannelVoiceRoster();
      }
    });
  }

  private ensurePolling() {
    if (this.pollTimer !== null) return;
    this.pollTimer = setInterval(() => {
      if (!this.hasActiveJobs) {
        this.stopPolling();
        return;
      }
      if (this.pollInFlight) return;
      this.pollInFlight = true;
      void this.loadSessions().finally(() => {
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

  async refreshStatus() {
    const res = await bridge.call<VoiceStudioStatus>('studio.audio.voice.status', {});
    this.status = res;
    if (res.activeChannelId) {
      this.applyRoster({
        channelId: res.activeChannelId,
        channelVoicePrimary: res.channelVoicePrimary ?? [],
        channelVoiceFallback: res.channelVoiceFallback,
        channelVoiceMaxPrimary: res.channelVoiceMaxPrimary ?? 5,
      });
    }
    this.batches = res.recentBatches ?? this.batches;
    this.storageStats = res.storageStats ?? this.storageStats;
    this.retentionPolicy = res.retentionPolicy ?? this.retentionPolicy;
    if (this.sessions.length === 0 && res.recentSessions) {
      this.sessions = res.recentSessions;
    }
    if (this.hasActiveJobs) this.ensurePolling();
    else this.stopPolling();
  }

  async loadSessions() {
    this.loadingSessions = true;
    try {
      const res = await bridge.call<{ sessions?: VoiceSessionSummary[] }>(
        'studio.audio.voice.sessions.list',
        { limit: 300 },
      );
      this.sessions = res.sessions ?? [];
      const selectableIds = new Set(
        this.sessions
          .filter((session) => session.status === 'completed' && Boolean(session.outputWavPath))
          .map((session) => session.sessionId),
      );
      this.selectedSessionIds = this.selectedSessionIds.filter((id) => selectableIds.has(id));
      if (this.hasActiveJobs) this.ensurePolling();
      else this.stopPolling();
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.loadingSessions = false;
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
      }>('studio.audio.voice.catalog', { provider: 'all', refresh });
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

  /* --- Top Voix par niche ------------------------------------------------ */

  private applyRoster(roster: ChannelVoiceRoster) {
    this.channelVoiceChannelId = roster.channelId;
    this.channelVoicePrimary = roster.channelVoicePrimary;
    this.channelVoiceFallback = roster.channelVoiceFallback ?? null;
    this.channelVoiceMaxPrimary = roster.channelVoiceMaxPrimary;
  }

  /** Appelle une route `niche_voices.*` et affiche le casting renvoyé. */
  private async rosterCall(action: string, params: Record<string, unknown>): Promise<boolean> {
    this.lastError = null;
    try {
      this.applyRoster(
        await bridge.call<ChannelVoiceRoster>(`studio.audio.voice.niche_voices.${action}`, params),
      );
      return true;
    } catch (error: unknown) {
      this.lastError = error instanceof Error ? error.message : String(error);
      return false;
    }
  }

  loadChannelVoiceRoster(channelId?: string) {
    return this.rosterCall('list', channelId ? { channelId } : {});
  }

  saveChannelVoicePreset(preset: Record<string, unknown>) {
    return this.rosterCall('save', {
      channelId: this.channelVoiceChannelId || undefined,
      ...preset,
    });
  }

  promoteSessionToNicheTop(
    sessionId: string,
    options: { makeDefault?: boolean; replacePresetId?: string } = {},
  ) {
    return this.saveChannelVoicePreset({ fromSessionId: sessionId, ...options });
  }

  setChannelVoiceRank(presetId: string, rank: number) {
    return this.rosterCall('set_rank', { presetId, rank });
  }

  deleteChannelVoicePreset(presetId: string) {
    return this.rosterCall('delete', { presetId });
  }

  /** Entrée du casting qui porte la même recette que cette prise. */
  nichePresetFor(take: VoiceSessionSummary): ChannelVoicePreset | undefined {
    const all = this.channelVoiceFallback
      ? [...this.channelVoicePrimary, this.channelVoiceFallback]
      : this.channelVoicePrimary;
    const mode = take.mode === 'duo' ? 'duo' : 'solo';
    return all.find(
      (preset) =>
        preset.provider === take.provider &&
        preset.mode === mode &&
        preset.voiceId === take.voiceId &&
        (mode === 'solo' || preset.secondaryVoiceId === take.secondaryVoiceId) &&
        preset.defaultStyle === (take.style?.trim() ?? ''),
    );
  }

  /* --- Planification & génération ---------------------------------------- */

  async planGeneration(params: Record<string, unknown>): Promise<VoiceGenerationPlan> {
    const res = await bridge.call<{ plan: VoiceGenerationPlan }>(
      'studio.audio.voice.plan',
      params,
    );
    return res.plan;
  }

  async generateBatch(params: VoiceBatchGenerationParams): Promise<VoiceBatchAccepted> {
    this.initListeners();
    this.lastError = null;
    try {
      const res = await bridge.call<VoiceBatchAccepted>(
        'studio.audio.voice.generate_batch',
        params,
      );
      await this.loadSessions();
      this.ensurePolling();
      return res;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
      throw error;
    }
  }

  async resumeBatch(batchId: string) {
    await bridge.call('studio.audio.voice.batch.resume', { batchId });
    await this.loadSessions();
    this.ensurePolling();
  }

  async resumeSession(sessionId: string) {
    const session = this.sessions.find((item) => item.sessionId === sessionId);
    if (session?.batchId) {
      await this.resumeBatch(session.batchId);
      return;
    }
    await bridge.call('studio.audio.voice.session.resume', { sessionId });
    await this.loadSessions();
    this.ensurePolling();
  }

  async cancelTarget(targetId: string) {
    await bridge.call('studio.audio.voice.cancel', { targetId });
    await this.loadSessions();
  }

  /* --- Chutier ------------------------------------------------------------ */

  async togglePin(sessionId: string, pinned?: boolean, refresh = true): Promise<void> {
    const current = this.sessions.find((session) => session.sessionId === sessionId);
    const next = pinned ?? !(current?.pinned ?? false);
    try {
      await bridge.call('studio.audio.voice.sessions.pin', { sessionId, pinned: next });
      if (refresh) {
        await this.loadSessions();
      }
    } catch (error: unknown) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async setReviewStatus(sessionId: string, status: VoiceReviewStatus, note?: string): Promise<void> {
    try {
      await bridge.call('studio.audio.voice.sessions.review', {
        sessionId,
        reviewStatus: status,
        reviewNote: note,
      });
      if (status === 'rejected') {
        this.selectedSessionIds = this.selectedSessionIds.filter((id) => id !== sessionId);
      }
      await this.loadSessions();
    } catch (error: unknown) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async deleteSessions(sessionIds: string[]) {
    if (sessionIds.length === 0) return;
    await bridge.call('studio.audio.voice.sessions.delete', { sessionIds });
    this.selectedSessionIds = this.selectedSessionIds.filter(
      (id) => !sessionIds.includes(id),
    );
    await this.loadSessions();
  }

  async insertCandidatesBatch(params: {
    projectId: string;
    compositionId?: string;
    sessionIds: string[];
    layout?: 'sequential' | 'stacked_tracks';
    startUs?: number;
    gapUs?: number;
  }) {
    const res = await bridge.call<{ insertedCount?: number }>(
      'studio.audio.voice.insert_candidates_batch',
      params,
    );
    await this.loadSessions();
    return res;
  }

  async insertCandidate(
    projectId: string,
    compositionId: string | undefined,
    sessionId: string,
    startUs = 0,
  ) {
    const res = await bridge.call('studio.audio.voice.insert_candidate', {
      projectId,
      compositionId,
      sessionId,
      startUs,
    });
    await this.loadSessions();
    return res;
  }

  async previewVoiceSample(provider: string, voiceId: string, model?: string) {
    const key = `${provider}:${voiceId}`;
    if (this.previewCachePaths[key]) return this.previewCachePaths[key];
    this.previewLoadingKey = key;
    try {
      const res = await bridge.call<{ preview: VoiceSamplePreview }>(
        'studio.audio.voice.preview_sample',
        { provider, voiceId, model },
      );
      this.previewCachePaths = { ...this.previewCachePaths, [key]: res.preview.wavPath };
      return res.preview.wavPath;
    } finally {
      this.previewLoadingKey = null;
    }
  }

  /* --- Sélection multiple ------------------------------------------------- */

  toggleSelection(sessionId: string) {
    this.selectedSessionIds = this.selectedSessionIds.includes(sessionId)
      ? this.selectedSessionIds.filter((id) => id !== sessionId)
      : [...this.selectedSessionIds, sessionId];
    this.lastSelectedSessionId = sessionId;
  }

  selectRange(sessionId: string) {
    const ids = this.selectableTakes.map((session) => session.sessionId);
    const anchor = this.lastSelectedSessionId ?? sessionId;
    const from = ids.indexOf(anchor);
    const to = ids.indexOf(sessionId);
    if (from < 0 || to < 0) {
      this.toggleSelection(sessionId);
      return;
    }
    const [start, end] = from <= to ? [from, to] : [to, from];
    const range = ids.slice(start, end + 1);
    this.selectedSessionIds = Array.from(new Set([...this.selectedSessionIds, ...range]));
    this.lastSelectedSessionId = sessionId;
  }

  selectAllVisible() {
    this.selectedSessionIds = this.selectableTakes.map((session) => session.sessionId);
  }

  clearSelection() {
    this.selectedSessionIds = [];
    this.lastSelectedSessionId = null;
  }

  togglePlayback(sessionId: string) {
    this.playingSessionId = this.playingSessionId === sessionId ? null : sessionId;
  }

  /* --- Rétention ---------------------------------------------------------- */

  async loadRetention() {
    const res = await bridge.call<{
      policy: VoiceRetentionPolicy;
      stats: VoiceStorageStats;
    }>('studio.audio.voice.retention.get', {});
    this.retentionPolicy = res.policy;
    this.storageStats = res.stats;
  }

  async saveRetentionPolicy(patch: {
    mode: 'manual' | 'auto';
    retentionDays?: number;
    maxTakesPerProject?: number;
    protectPinned?: boolean;
    protectInserted?: boolean;
  }) {
    const res = await bridge.call<{ policy: VoiceRetentionPolicy }>(
      'studio.audio.voice.retention.set',
      patch,
    );
    this.retentionPolicy = res.policy;
    await this.loadRetention();
  }

  async runRetentionCleanup(apply: boolean) {
    const res = await bridge.call<{ report: VoiceCleanupReport }>(
      'studio.audio.voice.retention.cleanup',
      { apply },
    );
    this.lastCleanupReport = res.report;
    this.storageStats = res.report.statsBefore;
    if (apply) {
      await this.loadSessions();
      await this.loadRetention();
    }
    return res.report;
  }
}

export const voiceStudio = new VoiceStudioStore();
