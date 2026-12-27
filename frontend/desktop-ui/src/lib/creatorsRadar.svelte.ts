import { bridge } from './ipc';
import type {
  CreatorUpdatePatch,
  FreshnessStatus,
  RadarHealthReport,
  ReferenceTier,
} from './referenceTiers';
import type { ChannelDna, WorkspacePlatform } from './types';
import { workspaceHub } from './workspaceHub.svelte';

export type CreatorsRadarTab = 'followed' | 'outliers' | 'discovery' | 'to_study';

export interface CreatorsRadarSummary {
  accountId: string;
  channelId: string;
  channelName: string;
  nicheTopic: string;
  creatorCount: number;
  followedVideoCount: number;
  outlierVideoCount: number;
  discoveryVideoCount: number;
  toStudyCount: number;
  benchmarkedCount: number;
  apiKeyConfigured: boolean;
  lastSyncedAtMs: number | null;
  localLeadersCount?: number;
  usVanguardCount?: number;
  risingChallengersCount?: number;
  freshCreatorCount?: number;
  slowCreatorCount?: number;
  staleCreatorCount?: number;
}

export interface RadarCreator {
  creatorId: string;
  channelId: string;
  youtubeChannelId: string;
  handle: string;
  title: string;
  avatarUrl: string;
  subscriberCount: number | null;
  baselineViews: number;
  notes: string;
  lastSyncedAtMs: number | null;
  referenceTier: ReferenceTier;
  marketLang: string;
  cadenceTargetDays: number | null;
  lastUploadAtMs: number | null;
  medianUploadIntervalDays: number | null;
  uploadsLast30d: number;
  uploadsLast90d: number;
  freshnessStatus: FreshnessStatus;
  growthVelocityScore: number;
  platform: WorkspacePlatform;
}

/** Une vidéo TikTok épinglée n’a ni vues, ni durée, ni ratio : TikTok ne les donne pas ici. */
export interface RadarVideo {
  videoId: string;
  creatorId: string | null;
  youtubeVideoId: string;
  platform: WorkspacePlatform;
  /** Identifiant de la vidéo sur sa plateforme. */
  externalVideoId: string;
  creatorTitle: string;
  title: string;
  description: string;
  thumbnailUrl: string;
  videoUrl: string;
  publishedAtMs: number;
  durationSec: number;
  isShort: boolean;
  viewCount: number;
  likeCount: number;
  commentCount: number;
  outlierRatio: number;
  discoveryRatio: number;
  sourceKind: string;
  status: string;
  watched: boolean;
  userNotes: string;
  sponsors: string[];
}

export interface RadarPattern {
  patternId: string;
  videoId: string;
  startSec: number;
  endSec: number;
  category: string;
  title: string;
  techniqueNotes: string;
  targetCapability: string;
}

export interface PatternPayload {
  startSec: number;
  endSec: number;
  category: string;
  title: string;
  techniqueNotes: string;
  targetCapability: string;
}

type VideoPatch = { status?: string; watched?: boolean; notes?: string };

class CreatorsRadarStore {
  summary = $state<CreatorsRadarSummary | null>(null);
  creators = $state<RadarCreator[]>([]);
  videos = $state<RadarVideo[]>([]);
  activeTab = $state<CreatorsRadarTab>('followed');
  selectedCreatorFilterId = $state('');
  includeShorts = $state(false);
  apiKeyConfigured = $state(false);
  syncing = $state(false);
  discovering = $state(false);
  loading = $state(false);
  initialized = $state(false);
  error = $state('');
  notice = $state('');
  activePlayerVideo = $state<RadarVideo | null>(null);
  activePatterns = $state<RadarPattern[]>([]);
  discoveryQuery = $state('');
  health = $state<RadarHealthReport | null>(null);
  selectedTierFilter = $state<ReferenceTier | ''>('');
  recentOnly90d = $state(false);
  updatingCreatorId = $state('');

  private loadSequence = 0;
  private videoLoadSequence = 0;
  private patternLoadSequence = 0;
  private activeChannelId = '';
  private initializedChannelId = '';

  private switchChannel(channelId: string): void {
    if (!channelId || channelId === this.activeChannelId) return;
    this.activeChannelId = channelId;
    this.videoLoadSequence += 1;
    this.summary = null;
    this.creators = [];
    this.videos = [];
    this.apiKeyConfigured = false;
    this.closePlayer();
    this.error = '';
    this.notice = '';
    this.health = null;
    this.selectedTierFilter = '';
    this.recentOnly90d = false;
  }

  private get channelParams(): Record<string, unknown> {
    const channelId = workspaceHub.activeChannel?.channelId ?? this.summary?.channelId;
    return channelId ? { channelId } : {};
  }

  async loadAll(options?: { quiet?: boolean }): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? this.summary?.channelId;
    const params = channelId ? { channelId } : {};
    this.switchChannel(channelId ?? '');
    if (channelId && channelId !== this.initializedChannelId) {
      this.initialized = false;
    }
    const sequence = ++this.loadSequence;
    const quiet = options?.quiet === true;
    if (!quiet) {
      this.loading = true;
      this.error = '';
    }
    try {
      const [summary, creators, keyStatus, health] = await Promise.all([
        bridge.call<CreatorsRadarSummary>('creators.summary', params),
        bridge.call<{ creators: RadarCreator[] }>('creators.list', params),
        bridge.call<{ apiKeyConfigured: boolean }>('creators.api_key.status'),
        bridge.call<RadarHealthReport>('creators.health', params).catch(() => null),
      ]);
      if (
        sequence !== this.loadSequence ||
        (channelId && channelId !== (workspaceHub.activeChannel?.channelId ?? this.summary?.channelId))
      ) return;
      this.summary = summary;
      this.creators = creators.creators ?? [];
      this.apiKeyConfigured = Boolean(keyStatus.apiKeyConfigured || summary.apiKeyConfigured);
      this.health = health;
      if (!this.discoveryQuery.trim()) this.discoveryQuery = summary.nicheTopic;
      await this.loadVideos();
    } catch (error) {
      if (sequence === this.loadSequence) {
        this.error = error instanceof Error ? error.message : String(error);
      }
    } finally {
      if (sequence === this.loadSequence) {
        this.initialized = true;
        if (channelId) this.initializedChannelId = channelId;
        if (!quiet) this.loading = false;
      }
    }
  }

  async loadVideos(): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? this.summary?.channelId ?? '';
    const channelParams = channelId ? { channelId } : {};
    const sequence = ++this.videoLoadSequence;
    const result = await bridge.call<{ videos: RadarVideo[] }>('creators.videos.list', {
      ...channelParams,
      tab: this.activeTab,
      creatorId: this.selectedCreatorFilterId || undefined,
      referenceTier: this.selectedTierFilter || undefined,
      publishedWithinDays: this.recentOnly90d ? 90 : undefined,
      includeShorts: this.includeShorts,
      limit: 100,
    });
    if (
      sequence !== this.videoLoadSequence ||
      (channelId && channelId !== (workspaceHub.activeChannel?.channelId ?? this.summary?.channelId))
    ) return;
    this.videos = result.videos ?? [];
  }

  async addCreator(
    channelInput: string,
    options?: {
      notes?: string;
      referenceTier?: ReferenceTier;
      marketLang?: string;
      cadenceTargetDays?: number;
    },
  ): Promise<void> {
    this.error = '';
    const input = channelInput.trim();
    if (!input) return;
    const request: Record<string, unknown> = {
      channel_input: input,
      notes: options?.notes ?? '',
    };
    if (options?.referenceTier) request.reference_tier = options.referenceTier;
    if (options?.marketLang) request.market_lang = options.marketLang;
    if (options?.cadenceTargetDays != null) {
      request.cadence_target_days = options.cadenceTargetDays;
    }
    await bridge.call('creators.add', {
      ...this.channelParams,
      request,
    });
    this.notice = 'Chaîne ajoutée aux créateurs suivis.';
    await this.loadAll();
  }

  async updateCreator(creatorId: string, patch: CreatorUpdatePatch): Promise<RadarCreator | null> {
    this.updatingCreatorId = creatorId;
    this.error = '';
    try {
      const request: Record<string, unknown> = {};
      if (patch.referenceTier !== undefined) request.referenceTier = patch.referenceTier;
      if (patch.marketLang !== undefined) request.marketLang = patch.marketLang;
      if (patch.cadenceTargetDays !== undefined) request.cadenceTargetDays = patch.cadenceTargetDays;
      if (patch.clearCadenceTarget !== undefined) request.clearCadenceTarget = patch.clearCadenceTarget;
      if (patch.subscriberCount !== undefined) request.subscriberCount = patch.subscriberCount;
      if (patch.title !== undefined) request.title = patch.title;
      if (patch.notes !== undefined) request.notes = patch.notes;
      const updated = await bridge.call<RadarCreator>('creators.update', {
        ...this.channelParams,
        creatorId,
        request,
      });
      this.notice = 'Référence mise à jour.';
      await this.loadAll({ quiet: true });
      return updated;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return null;
    } finally {
      this.updatingCreatorId = '';
    }
  }

  async removeCreator(creatorId: string): Promise<void> {
    await bridge.call('creators.remove', { ...this.channelParams, creatorId });
    if (this.selectedCreatorFilterId === creatorId) this.selectedCreatorFilterId = '';
    this.notice = 'Créateur retiré du suivi.';
    await this.loadAll();
  }

  async sync(creatorId?: string): Promise<void> {
    this.syncing = true;
    this.error = '';
    try {
      await bridge.call('creators.sync', {
        ...this.channelParams,
        creatorId,
        includeShorts: this.includeShorts,
      });
      this.notice = 'Synchronisation terminée.';
      await this.loadAll();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.syncing = false;
    }
  }

  async addVideoUrl(url: string): Promise<void> {
    await bridge.call('creators.videos.add_url', {
      ...this.channelParams,
      url: url.trim(),
      status: 'to_study',
    });
    this.notice = 'Vidéo ajoutée à « À creuser ».';
    await this.loadAll();
  }

  async pinTikTokUrl(url: string, title: string): Promise<void> {
    await bridge.call('creators.pin_tiktok_url', {
      ...this.channelParams,
      url,
      ...(title ? { title } : {}),
    });
    this.notice = 'Vidéo TikTok épinglée dans « À creuser ».';
    await this.loadAll();
  }

  async updateVideo(videoId: string, patch: VideoPatch): Promise<void> {
    const updated = await bridge.call<RadarVideo>('creators.videos.update', {
      ...this.channelParams,
      videoId,
      ...patch,
    });
    this.videos = $state.snapshot(this.videos).map((video) =>
      video.videoId === videoId ? updated : video,
    );
    if (this.activePlayerVideo?.videoId === videoId) this.activePlayerVideo = updated;
  }

  async discover(
    query: string,
    options?: {
      tier?: ReferenceTier | '';
      lang?: string;
      maxSubs?: number;
      publishedWithinDays?: number;
    },
  ): Promise<void> {
    this.discovering = true;
    this.error = '';
    this.activeTab = 'discovery';
    this.discoveryQuery = query;
    try {
      await bridge.call('creators.discover', {
        ...this.channelParams,
        query: query.trim(),
        maxResults: 20,
        tier: options?.tier || undefined,
        lang: options?.lang || undefined,
        maxSubs: options?.maxSubs,
        publishedWithinDays: options?.publishedWithinDays,
      });
      await this.loadVideos();
      this.notice = `${this.videos.length} résultat(s) de découverte.`;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.discovering = false;
    }
  }

  async openPlayer(video: RadarVideo): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? this.summary?.channelId ?? '';
    const sequence = ++this.patternLoadSequence;
    this.error = '';
    this.activePlayerVideo = video;
    this.activePatterns = [];
    try {
      const result = await bridge.call<{ patterns: RadarPattern[] }>('creators.patterns.list', {
        ...this.channelParams,
        videoId: video.videoId,
      });
      if (
        sequence === this.patternLoadSequence &&
        this.activePlayerVideo?.videoId === video.videoId &&
        (!channelId || channelId === (workspaceHub.activeChannel?.channelId ?? this.summary?.channelId))
      ) {
        this.activePatterns = result.patterns ?? [];
      }
    } catch (error) {
      if (sequence === this.patternLoadSequence) {
        this.error = error instanceof Error ? error.message : String(error);
      }
    }
  }

  closePlayer(): void {
    this.patternLoadSequence += 1;
    this.activePlayerVideo = null;
    this.activePatterns = [];
  }

  async addPattern(videoId: string, payload: PatternPayload): Promise<void> {
    const result = await bridge.call<RadarPattern>('creators.patterns.add', {
      ...this.channelParams,
      videoId,
      request: {
        start_sec: payload.startSec,
        end_sec: payload.endSec,
        category: payload.category,
        title: payload.title,
        technique_notes: payload.techniqueNotes,
        target_capability: payload.targetCapability,
      },
    });
    this.activePatterns = [...$state.snapshot(this.activePatterns), result].sort(
      (a, b) => a.startSec - b.startSec,
    );
  }

  async deletePattern(patternId: string): Promise<void> {
    await bridge.call('creators.patterns.delete', { ...this.channelParams, patternId });
    this.activePatterns = $state
      .snapshot(this.activePatterns)
      .filter((pattern) => pattern.patternId !== patternId);
  }

  async saveApiKey(key: string): Promise<void> {
    const result = await bridge.call<{ apiKeyConfigured: boolean }>('creators.api_key.save', {
      apiKey: key.trim(),
    });
    this.apiKeyConfigured = result.apiKeyConfigured;
    this.notice = 'Clé YouTube Data API v3 enregistrée dans le Keyring du compte.';
    await this.loadAll();
  }

  async deleteApiKey(): Promise<void> {
    const result = await bridge.call<{ apiKeyConfigured: boolean }>('creators.api_key.delete');
    this.apiKeyConfigured = result.apiKeyConfigured;
    this.notice = 'Clé YouTube Data API v3 retirée du Keyring.';
    await this.loadAll();
  }

  applyPush(payload: unknown): void {
    if (!payload || typeof payload !== 'object') return;
    const summary = payload as CreatorsRadarSummary;
    if (summary.channelId) {
      const activeId = workspaceHub.activeChannel?.channelId;
      if (activeId && summary.channelId !== activeId) return;
      this.summary = summary;
      this.apiKeyConfigured = Boolean(summary.apiKeyConfigured);
      if (!this.loading && !this.syncing && !this.discovering) {
        void this.loadAll({ quiet: true }).catch((error: unknown) => {
          this.error = error instanceof Error ? error.message : String(error);
        });
      }
    }
  }

  buildProductionBrief(
    video: RadarVideo,
    patterns: RadarPattern[],
    channelDna: ChannelDna,
  ): string {
    const channel = this.summary;
    const ratio = video.sourceKind === 'discovery_api' ? video.discoveryRatio : video.outlierRatio;
    const measures =
      video.platform === 'tiktok'
        ? ['Chiffres : non fournis par TikTok']
        : [
            `Ratio hors-norme / découverte : ${ratio.toFixed(2)}×`,
            `Sponsors détectés : ${video.sponsors.length ? video.sponsors.join(', ') : 'Aucun'}`,
          ];
    const lines = [
      `Niche : ${channel?.channelName || channel?.nicheTopic || 'Non renseignée'}`,
      `Sujet : ${channel?.nicheTopic || 'Non renseigné'}`,
      `Référence : ${video.title}`,
      `Créateur : ${video.creatorTitle || 'Non renseigné'}`,
      `URL : ${video.videoUrl}`,
      ...measures,
      '',
      'Patterns techniques horodatés :',
      ...(patterns.length
        ? patterns.map((pattern) =>
            `- ${pattern.startSec}s–${pattern.endSec}s · ${pattern.category} · ${pattern.title}: ${pattern.techniqueNotes || 'Pas de note'}${pattern.targetCapability ? ` (capacité : ${pattern.targetCapability})` : ''}`,
          )
        : ['- Aucun pattern enregistré.']),
      '',
      'ADN de chaîne :',
      `- Promesse éditoriale : ${channelDna.editorialPromise || 'Non renseignée'}`,
      `- Audience cible : ${channelDna.targetAudience || 'Non renseignée'}`,
      `- Durée cible : ${channelDna.targetDurationSec}s`,
      `- Intervalle de coupe cible : ${channelDna.targetCutIntervalSec}s`,
      `- Niveau sonore cible : ${channelDna.targetLufs} LUFS`,
      `- Ton : ${channelDna.toneKeywords.join(', ') || 'Non renseigné'}`,
      `- À éviter : ${channelDna.avoidRules.join(', ') || 'Non renseigné'}`,
      `- Compétences préférées : ${channelDna.preferredSkills.join(', ') || 'Non renseignées'}`,
      `- Monde par défaut : ${channelDna.defaultWorldId || 'Non défini'}`,
      `- Recette par défaut : ${channelDna.defaultRecipeId || 'Non définie'}`,
      `- Notes de référence : ${channelDna.referenceNotes || 'Aucune'}`,
    ];
    return lines.join('\n');
  }
}

export const creatorsRadar = new CreatorsRadarStore();
