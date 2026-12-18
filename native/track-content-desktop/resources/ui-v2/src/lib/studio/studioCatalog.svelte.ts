import { bridge } from '../ipc';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';

export interface StudioCatalogItem {
  id: string;
  domain: string;
  category: string;
  title: string;
  subtitle: string;
  tags: string[];
  aspectRatio?: string | null;
  slotCount?: number | null;
  durationSec?: number | null;
  license: string;
  favorite: boolean;
  nicheScore: number;
  nicheMatched: boolean;
  previewStyle?: {
    colorHex?: string;
    bgHex?: string;
    borderHex?: string;
    gradientHex?: string;
    pill?: string;
  };
}

export interface SubprojectSummary {
  subprojectId: string;
  projectId: string;
  channelId?: string | null;
  name: string;
  aspectRatio: string;
  durationUs: number;
  clipCount: number;
  createdAtMs: number;
}

interface CatalogSearchResponse {
  channelId?: string | null;
  channelName?: string | null;
  totalCount: number;
  nicheMatchCount: number;
  favoriteCount: number;
  categories: string[];
  items: StudioCatalogItem[];
}

export type CatalogFilterMode = 'all' | 'for_niche' | 'favorites' | 'category';

class StudioCatalogStore {
  items = $state<StudioCatalogItem[]>([]);
  categories = $state<string[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  domain = $state<string>('text_styles');
  query = $state<string>('');
  selectedFilter = $state<CatalogFilterMode>('all');
  selectedCategory = $state<string>('');
  aspectFilter = $state<string>('');
  nicheMatchCount = $state(0);
  favoriteCount = $state(0);
  channelName = $state<string | null>(null);
  subprojects = $state<SubprojectSummary[]>([]);
  subprojectsLoading = $state(false);
  private requestSeq = 0;
  private cache = new Map<string, CatalogSearchResponse>();

  async search(
    nextDomain?: string,
    overrides?: {
      query?: string;
      selectedFilter?: CatalogFilterMode;
      selectedCategory?: string;
      aspectFilter?: string;
    },
  ): Promise<void> {
    if (nextDomain !== undefined) this.domain = nextDomain;
    if (overrides?.query !== undefined) this.query = overrides.query;
    if (overrides?.selectedFilter !== undefined) this.selectedFilter = overrides.selectedFilter;
    if (overrides?.selectedCategory !== undefined) this.selectedCategory = overrides.selectedCategory;
    if (overrides?.aspectFilter !== undefined) this.aspectFilter = overrides.aspectFilter;

    const seq = ++this.requestSeq;
    const pid = app.activeProject?.projectId || undefined;
    const cacheKey = `${pid ?? ''}|${this.domain}|${this.query}|${this.selectedFilter}|${this.selectedCategory}|${this.aspectFilter}`;
    const cached = this.cache.get(cacheKey);
    if (cached) {
      this.items = cached.items ?? [];
      this.categories = cached.categories ?? [];
      this.nicheMatchCount = cached.nicheMatchCount ?? 0;
      this.favoriteCount = cached.favoriteCount ?? 0;
      this.channelName = cached.channelName ?? null;
      this.loading = false;
    } else {
      this.loading = true;
    }
    this.error = null;
    try {
      const res = await bridge.call<CatalogSearchResponse>('studio.catalog.search', {
        projectId: pid,
        domain: this.domain,
        query: this.query.trim() || undefined,
        category:
          this.selectedFilter === 'category' && this.selectedCategory
            ? this.selectedCategory
            : undefined,
        aspectRatio: this.aspectFilter || undefined,
        forNiche: this.selectedFilter === 'for_niche',
        favoritesOnly: this.selectedFilter === 'favorites',
      });
      if (seq !== this.requestSeq) return;
      this.cache.set(cacheKey, res);
      this.items = res.items ?? [];
      this.categories = res.categories ?? [];
      this.nicheMatchCount = res.nicheMatchCount ?? 0;
      this.favoriteCount = res.favoriteCount ?? 0;
      this.channelName = res.channelName ?? null;
    } catch (err) {
      if (seq !== this.requestSeq) return;
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      if (seq === this.requestSeq) {
        this.loading = false;
      }
    }
  }

  async toggleFavorite(item: StudioCatalogItem): Promise<void> {
    const nextFav = !item.favorite;
    item.favorite = nextFav;
    this.favoriteCount = Math.max(0, this.favoriteCount + (nextFav ? 1 : -1));
    try {
      await bridge.call('studio.catalog.favorite', {
        itemId: item.id,
        domain: item.domain,
        favorite: nextFav,
      });
      this.cache.clear();
    } catch (err) {
      item.favorite = !nextFav;
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async applyItem(
    item: StudioCatalogItem,
    opts?: { playheadUs?: number; clipId?: string },
  ): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    this.error = null;
    try {
      await bridge.call('studio.catalog.apply', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        itemId: item.id,
        playheadUs: opts?.playheadUs ?? studio.playheadUs ?? 0,
        clipId: opts?.clipId ?? studio.selectedClipId ?? undefined,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async refreshSubprojects(): Promise<void> {
    this.subprojectsLoading = true;
    try {
      const pid = app.activeProject?.projectId || undefined;
      const res = await bridge.call<{ subprojects?: SubprojectSummary[] }>(
        'studio.subprojects.list',
        { projectId: pid },
      );
      this.subprojects = res.subprojects ?? [];
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.subprojectsLoading = false;
    }
  }

  async createSubprojectFromSelection(name: string): Promise<boolean> {
    const pid = app.activeProject?.projectId;
    const clipIds = studio.selectedClipIds?.length
      ? studio.selectedClipIds
      : studio.selectedClipId
        ? [studio.selectedClipId]
        : [];
    if (!pid || clipIds.length === 0 || !name.trim()) return false;
    try {
      await bridge.call('studio.subprojects.create', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        name: name.trim(),
        clipIds,
      });
      await this.refreshSubprojects();
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    }
  }

  async insertSubproject(subprojectId: string): Promise<void> {
    const pid = app.activeProject?.projectId;
    if (!pid) return;
    try {
      await bridge.call('studio.subprojects.insert', {
        projectId: pid,
        compositionId: studio.activeComp?.composition_id,
        subprojectId,
        playheadUs: studio.playheadUs ?? 0,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async deleteSubproject(subprojectId: string): Promise<void> {
    try {
      await bridge.call('studio.subprojects.delete', { subprojectId });
      this.subprojects = this.subprojects.filter((s) => s.subprojectId !== subprojectId);
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }
}

export const studioCatalog = new StudioCatalogStore();
