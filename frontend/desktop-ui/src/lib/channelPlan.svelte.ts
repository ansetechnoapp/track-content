import { bridge } from './ipc';
import { app } from './state.svelte';
import { workspaceHub } from './workspaceHub.svelte';
import type { AutoCheckSpec, ProjectSkillRecord } from './activePlanner.svelte';

export type ChannelPlanItemStatus =
  | 'idea'
  | 'proposed'
  | 'approved'
  | 'scheduled'
  | 'in_production'
  | 'ready_to_publish'
  | 'published'
  | 'dropped';

export type ChannelPlanBucket = 'all' | 'review' | 'ready' | 'active' | 'publish' | 'published';

export interface TopicSkillSeed {
  title: string;
  objective: string;
  rulesAdd: string[];
  parametersOverride: Record<string, unknown>;
  allowedCommandsAdd: string[];
  autoChecksOverride: AutoCheckSpec[];
}

export interface ChannelPillarRecord {
  pillarId: string;
  accountId: string;
  channelId: string;
  slug: string;
  title: string;
  description: string;
  targetSharePct: number;
  defaultFormat: string;
  defaultStyleVariationId?: string;
  priority: number;
  archived: boolean;
  itemCount: number;
  createdAtMs: number;
  updatedAtMs: number;
}

export type MonetizationMode = 'adsense_only' | 'adsense_plus_affiliate' | 'adsense_plus_sponsor';

export interface MonetizationPlan {
  mode: MonetizationMode;
  offerName: string;
  affiliateUrlOrNote: string;
  targetSlotSec: number | null;
  disclosureText: string;
}

export interface SponsorHintSummaryItem {
  sponsor: string;
  mentionCount: number;
  creatorCount: number;
  sampleVideoIds: string[];
}

export interface NicheSponsorsSummary {
  channelId: string;
  totalVideosWithSponsors: number;
  sponsors: SponsorHintSummaryItem[];
}

export interface ChannelPlanItemRecord {
  itemId: string;
  pillarId: string | null;
  title: string;
  angle: string;
  hookSeed: string;
  targetAudiencePromise: string;
  thumbnailConcept: string;
  targetDurationSec: number;
  sourceVideoIds: string[];
  sourceGapIds: string[];
  monetizationPlan?: MonetizationPlan;
  styleVariationId?: string;
  projectSkillSeed: TopicSkillSeed;
  priority: number;
  status: ChannelPlanItemStatus;
  plannedPublishDate: string | null;
  linkedProjectId: string | null;
  linkedDecisionId: string | null;
  publishedExternalId?: string | null;
  publishedUrl?: string | null;
  publishedAtMs?: number | null;
  createdBy: string;
  notes: string;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface ChannelPlanStatusCounts {
  idea: number;
  proposed: number;
  approved: number;
  scheduled: number;
  inProduction: number;
  readyToPublish: number;
  published: number;
  dropped: number;
}

export interface ChannelPlanSummary {
  accountId: string;
  channelId: string;
  channelName: string;
  pillarCount: number;
  totalItems: number;
  openGapsCount: number;
  statusCounts: ChannelPlanStatusCounts;
  nextReadyItem: ChannelPlanItemRecord | null;
}

export interface ChannelPlanGapBrief {
  gapId: string;
  title: string;
  severity: string;
  layer: string;
  status: string;
}

export interface PillarDriftReport {
  pillarId: string;
  platform: 'youtube' | 'tiktok';
  eligibleVideos: number;
  avgSubsPer1k: number | null;
  avgHookHoldPct: number | null;
  avgCtrPct: number | null;
  status: 'insufficient_data' | 'healthy' | 'warning' | 'split_recommended';
  reason: string;
}

export interface ChannelPlanBoard {
  summary: ChannelPlanSummary;
  pillars: ChannelPillarRecord[];
  items: ChannelPlanItemRecord[];
  openGaps: ChannelPlanGapBrief[];
  pillarDrifts?: PillarDriftReport[];
}

export interface LaunchItemReport {
  item: ChannelPlanItemRecord;
  projectId: string;
  folderId: string | null;
  createdNewProject: boolean;
  stepCount: number;
  contextualizedSteps: string[];
  topicSeedSkill: ProjectSkillRecord | null;
}

function matchesBucket(status: ChannelPlanItemStatus, bucket: ChannelPlanBucket): boolean {
  if (bucket === 'review') return status === 'idea' || status === 'proposed';
  if (bucket === 'ready') return status === 'approved' || status === 'scheduled';
  if (bucket === 'active') return status === 'in_production';
  if (bucket === 'publish') return status === 'ready_to_publish';
  if (bucket === 'published') return status === 'published';
  return status !== 'dropped';
}

class ChannelPlanStore {
  board = $state<ChannelPlanBoard | null>(null);
  filterPillarId = $state<string>('all');
  filterBucket = $state<ChannelPlanBucket>('all');
  loading = $state(false);
  busyItemId = $state<string | null>(null);
  error = $state('');

  private loadSequence = 0;
  private activeChannelId = '';
  private pushTimer: ReturnType<typeof setTimeout> | null = null;

  get summary(): ChannelPlanSummary | null {
    return this.board?.summary ?? null;
  }

  get pillars(): ChannelPillarRecord[] {
    return this.board?.pillars ?? [];
  }

  get items(): ChannelPlanItemRecord[] {
    return this.board?.items ?? [];
  }

  get openGaps(): ChannelPlanGapBrief[] {
    return this.board?.openGaps ?? [];
  }

  get filteredItems(): ChannelPlanItemRecord[] {
    return this.items.filter((item) => {
      if (this.filterPillarId !== 'all' && item.pillarId !== this.filterPillarId) return false;
      return matchesBucket(item.status, this.filterBucket);
    });
  }

  get reviewCount(): number {
    const counts = this.summary?.statusCounts;
    return counts ? counts.idea + counts.proposed : 0;
  }

  get readyCount(): number {
    const counts = this.summary?.statusCounts;
    return counts ? counts.approved + counts.scheduled : 0;
  }

  get inProductionCount(): number {
    return this.summary?.statusCounts.inProduction ?? 0;
  }

  get publishCount(): number {
    return this.summary?.statusCounts.readyToPublish ?? 0;
  }

  get publishedCount(): number {
    return this.summary?.statusCounts.published ?? 0;
  }

  async loadBoard(options?: { quiet?: boolean; channelId?: string }): Promise<void> {
    const channelId = options?.channelId ?? workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) {
      this.activeChannelId = '';
      this.board = null;
      this.error = '';
      return;
    }
    if (channelId !== this.activeChannelId) {
      this.activeChannelId = channelId;
      this.board = null;
      this.filterPillarId = 'all';
    }
    const sequence = ++this.loadSequence;
    if (!options?.quiet) {
      this.loading = true;
    }
    this.error = '';
    try {
      const board = await bridge.call<ChannelPlanBoard>('channel_plan.board', { channelId });
      if (sequence !== this.loadSequence || channelId !== workspaceHub.activeChannel?.channelId) {
        return;
      }
      this.board = board;
    } catch (error) {
      if (sequence !== this.loadSequence) return;
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      if (sequence === this.loadSequence) {
        this.loading = false;
      }
    }
  }

  async setItemStatus(itemId: string, status: ChannelPlanItemStatus, note?: string): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) return;
    this.busyItemId = itemId;
    try {
      await bridge.call('channel_plan.items.set_status', {
        channelId,
        itemId,
        status,
        ...(note ? { note } : {}),
      });
      await this.loadBoard({ quiet: true, channelId });
      app.notify('success', 'Statut du sujet mis à jour.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      this.busyItemId = null;
    }
  }

  async moveItemPriority(itemId: string, direction: 'up' | 'down'): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) return;
    const list = this.filteredItems;
    const index = list.findIndex((item) => item.itemId === itemId);
    const targetIndex = direction === 'up' ? index - 1 : index + 1;
    if (index < 0 || targetIndex < 0 || targetIndex >= list.length) return;
    const reordered = list.map((item) => item.itemId);
    [reordered[index], reordered[targetIndex]] = [reordered[targetIndex], reordered[index]];
    this.busyItemId = itemId;
    try {
      await bridge.call('channel_plan.items.reorder', { channelId, itemIds: reordered });
      await this.loadBoard({ quiet: true, channelId });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      this.busyItemId = null;
    }
  }

  async deleteItem(itemId: string): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) return;
    this.busyItemId = itemId;
    try {
      await bridge.call('channel_plan.items.delete', { channelId, itemId });
      await this.loadBoard({ quiet: true, channelId });
      app.notify('info', 'Sujet supprimé du plan chaîne.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      this.busyItemId = null;
    }
  }

  async launchItem(
    itemId: string,
    options?: { force?: boolean; projectId?: string },
  ): Promise<LaunchItemReport | null> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) return null;
    this.busyItemId = itemId;
    try {
      const report = await bridge.call<LaunchItemReport>('channel_plan.launch', {
        channelId,
        itemId,
        ...(options?.force ? { force: true } : {}),
        ...(options?.projectId ? { projectId: options.projectId } : {}),
      });
      await this.loadBoard({ quiet: true, channelId });
      app.notify('success', `Sujet lancé dans le projet ${report.projectId}.`);
      return report;
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
      return null;
    } finally {
      this.busyItemId = null;
    }
  }

  async createItemFromVideo(
    videoId: string,
    pillarId?: string,
  ): Promise<ChannelPlanItemRecord | null> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId || !videoId.trim()) return null;
    this.busyItemId = videoId;
    try {
      const item = await bridge.call<ChannelPlanItemRecord>('channel_plan.items.from_video', {
        channelId,
        videoId: videoId.trim(),
        ...(pillarId?.trim() ? { pillarId: pillarId.trim() } : {}),
      });
      await this.loadBoard({ quiet: true, channelId });
      app.notify('success', 'Sujet ajouté au Plan Chaîne depuis cette référence.');
      return item;
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
      return null;
    } finally {
      this.busyItemId = null;
    }
  }

  async createRemakeBrief(options: {
    videoIds?: string[];
    creatorId?: string;
    maxVideos?: number;
    pillarId?: string;
    customTopic?: string;
  }): Promise<ChannelPlanItemRecord | null> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) return null;
    const busyKey = options.videoIds?.[0] ?? options.creatorId ?? 'remake';
    this.busyItemId = busyKey;
    try {
      const item = await bridge.call<ChannelPlanItemRecord>('channel_plan.items.remake_brief', {
        channelId,
        ...(options.videoIds?.length ? { videoIds: options.videoIds } : {}),
        ...(options.creatorId?.trim() ? { creatorId: options.creatorId.trim() } : {}),
        ...(options.maxVideos ? { maxVideos: options.maxVideos } : {}),
        ...(options.pillarId?.trim() ? { pillarId: options.pillarId.trim() } : {}),
        ...(options.customTopic?.trim() ? { customTopic: options.customTopic.trim() } : {}),
      });
      await this.loadBoard({ quiet: true, channelId });
      app.notify('success', `Brief Remake créé : ${item.title}`);
      return item;
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
      return null;
    } finally {
      this.busyItemId = null;
    }
  }

  /** Un lien vide retire la vidéo publiée du sujet. */
  async savePublishedUrl(item: ChannelPlanItemRecord, publishedUrl: string): Promise<boolean> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!channelId) return false;
    this.busyItemId = item.itemId;
    try {
      await bridge.call('channel_plan.items.upsert', {
        channelId,
        itemId: item.itemId,
        title: item.title,
        publishedUrl,
      });
      await this.loadBoard({ quiet: true, channelId });
      app.notify('success', publishedUrl ? 'Vidéo publiée reliée à ce sujet.' : 'Lien de la vidéo publiée retiré.');
      return true;
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
      return false;
    } finally {
      this.busyItemId = null;
    }
  }

  applyPush(payload: unknown): void {
    const channelId =
      payload && typeof payload === 'object' && 'channelId' in payload
        ? String((payload as { channelId?: unknown }).channelId ?? '')
        : '';
    const activeId = workspaceHub.activeChannel?.channelId ?? '';
    if (!activeId || (channelId && channelId !== activeId)) return;
    if (this.pushTimer) clearTimeout(this.pushTimer);
    this.pushTimer = setTimeout(() => {
      this.pushTimer = null;
      if (!this.loading && !this.busyItemId) {
        void this.loadBoard({ quiet: true, channelId: activeId });
      }
    }, 80);
  }
}

export const channelPlan = new ChannelPlanStore();
