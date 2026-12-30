import { bridge } from './ipc';

export type MemoryCollection =
  | 'media_assets'
  | 'editorial_episodes'
  | 'lessons_golden'
  | 'reference_patterns'
  | 'verified_facts';

export interface CollectionCount {
  collection: MemoryCollection;
  labelFr: string;
  activeDocs: number;
  supersededDocs: number;
  pinnedDocs: number;
  vectorsCount: number;
}

export interface MemoryStatusReport {
  dbPath: string;
  dbSizeBytes: number;
  totalDocs: number;
  totalVectors: number;
  embeddingModelId: string;
  embeddingNeuronsUsedToday: number;
  embeddingNeuronsDailyCap: number;
  collections: CollectionCount[];
}

export interface MemoryDocRecord {
  docId: string;
  collection: MemoryCollection;
  accountId: string;
  channelId: string;
  projectId: string;
  entityId: string;
  title: string;
  body: string;
  tags: string;
  status: string;
  pinned: boolean;
  commercialSafe: boolean;
  mediaSha256: string | null;
  contentSha256: string;
  expiresAtMs: number | null;
  metadataJson: Record<string, unknown>;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface MemorySearchHit {
  docId: string;
  collection: MemoryCollection;
  channelId: string;
  projectId: string;
  entityId: string;
  title: string;
  snippet: string;
  score: number;
  ftsRank: number | null;
  vectorRank: number | null;
  pinned: boolean;
  status: string;
  commercialSafe: boolean;
  mediaSha256: string | null;
  usedRecentlyOnChannel: boolean;
  metadataJson: Record<string, unknown>;
  updatedAtMs: number;
}

export interface MemorySearchResponse {
  query: string;
  mode: string;
  totalHits: number;
  hits: MemorySearchHit[];
}

class MemoryIndexStore {
  status = $state<MemoryStatusReport | null>(null);
  docs = $state<MemoryDocRecord[]>([]);
  searchHits = $state<MemorySearchHit[]>([]);
  searchMode = $state<string>('fts5_bm25');
  mediaHits = $state<MemorySearchHit[]>([]);
  busy = $state(false);
  mediaSearching = $state(false);
  lastNotice = $state<string | null>(null);
  lastError = $state<string | null>(null);

  private initialized = false;

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    bridge.onEvent((event, payload) => {
      if (event === 'memory.index.updated') {
        const nextStatus = (payload as { status?: MemoryStatusReport } | null)?.status;
        if (nextStatus) {
          this.status = nextStatus;
        } else {
          void this.refreshStatus();
        }
      }
    });
    void this.refreshStatus();
  }

  async refreshStatus(): Promise<void> {
    try {
      const res = await bridge.call<{ status?: MemoryStatusReport }>('memory.status', {});
      if (res?.status) this.status = res.status;
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async listDocs(opts: {
    channelId?: string;
    collection?: MemoryCollection | '';
    includeSuperseded?: boolean;
    limit?: number;
  } = {}): Promise<void> {
    this.busy = true;
    try {
      const res = await bridge.call<{ docs?: MemoryDocRecord[] }>('memory.list', {
        channelId: opts.channelId || '',
        collection: opts.collection || undefined,
        includeSuperseded: Boolean(opts.includeSuperseded),
        limit: opts.limit ?? 60,
      });
      this.docs = res?.docs ?? [];
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async search(opts: {
    query: string;
    collections?: MemoryCollection[];
    channelId?: string;
    activeProjectId?: string;
    commercialSafeOnly?: boolean;
    includeSuperseded?: boolean;
    excludeRecentMediaOnChannel?: boolean;
    useVectors?: boolean;
    limit?: number;
  }): Promise<MemorySearchHit[]> {
    this.busy = true;
    try {
      const res = await bridge.call<MemorySearchResponse>('memory.search', {
        request: {
          query: opts.query,
          collections: opts.collections ?? [],
          channelId: opts.channelId || undefined,
          activeProjectId: opts.activeProjectId || undefined,
          commercialSafeOnly: Boolean(opts.commercialSafeOnly),
          includeSuperseded: Boolean(opts.includeSuperseded),
          excludeRecentMediaOnChannel: Boolean(opts.excludeRecentMediaOnChannel),
          limit: opts.limit ?? 20,
        },
        useVectors: Boolean(opts.useVectors),
      });
      this.searchHits = res?.hits ?? [];
      this.searchMode = res?.mode ?? 'fts5_bm25';
      this.lastError = null;
      return this.searchHits;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
      return [];
    } finally {
      this.busy = false;
    }
  }

  async searchMedia(query: string, channelId?: string, activeProjectId?: string): Promise<void> {
    const trimmed = query.trim();
    if (!trimmed) {
      this.mediaHits = [];
      return;
    }
    this.mediaSearching = true;
    try {
      const res = await bridge.call<MemorySearchResponse>('memory.search', {
        request: {
          query: trimmed,
          collections: ['media_assets'],
          channelId: channelId || undefined,
          activeProjectId: activeProjectId || undefined,
          commercialSafeOnly: true,
          includeSuperseded: false,
          excludeRecentMediaOnChannel: false,
          limit: 24,
        },
        useVectors: false,
      });
      this.mediaHits = res?.hits ?? [];
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.mediaSearching = false;
    }
  }

  async rebuild(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.lastNotice = null;
    try {
      const res = await bridge.call<{
        report?: { indexed: number; unchanged: number; durationMs: number };
        status?: MemoryStatusReport;
      }>('memory.rebuild', {});
      if (res?.status) this.status = res.status;
      if (res?.report) {
        this.lastNotice = `Index reconstruit en ${res.report.durationMs} ms (${res.report.indexed} mis à jour, ${res.report.unchanged} inchangés).`;
      }
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async syncEmbeddings(limit = 24): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.lastNotice = null;
    try {
      const res = await bridge.call<{ embedded?: number; status?: MemoryStatusReport }>(
        'memory.embeddings.sync',
        { limit },
      );
      if (res?.status) this.status = res.status;
      this.lastNotice = `${res?.embedded ?? 0} document(s) vectorisé(s) (@cf/baai/bge-m3).`;
      this.lastError = null;
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async setPinned(docId: string, pinned: boolean): Promise<void> {
    try {
      await bridge.call('memory.doc.set_pinned', { docId, pinned });
      this.docs = this.docs.map((d) => (d.docId === docId ? { ...d, pinned } : d));
      this.searchHits = this.searchHits.map((h) => (h.docId === docId ? { ...h, pinned } : h));
      await this.refreshStatus();
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }

  async setStatus(docId: string, status: 'active' | 'superseded'): Promise<void> {
    try {
      await bridge.call('memory.doc.set_status', { docId, status });
      this.docs = this.docs.map((d) => (d.docId === docId ? { ...d, status } : d));
      this.searchHits = this.searchHits.map((h) => (h.docId === docId ? { ...h, status } : h));
      await this.refreshStatus();
    } catch (error) {
      this.lastError = error instanceof Error ? error.message : String(error);
    }
  }
}

export const memoryIndex = new MemoryIndexStore();
