import { rpc } from './ipc';
import type { HomeSitesState } from './types';

export interface ArtifactPreviewState {
  kind: 'text' | 'image' | 'video' | 'audio';
  text?: string;
  truncated?: boolean;
  mediaUrl?: string;
  label?: string;
}

class HomeDashboardStore {
  sitesState = $state<HomeSitesState | null>(null);
  sitesBusy = $state(false);
  sitesError = $state('');
  sitesNotice = $state('');

  selectedProvider = $state('pexels');
  apiKeyInput = $state('');
  searchMediaType = $state<'video' | 'image'>('video');
  searchQuery = $state('');

  addFavoriteOpen = $state(false);
  addFavoriteTitle = $state('');
  addFavoriteUrl = $state('');

  operationsSearch = $state('');
  operationsSource = $state<'all' | 'plan' | 'script' | 'operation' | 'artifact'>('all');
  operationsStatus = $state('all');
  operationsSelection = $state<string | null>(null);

  previewState = $state<ArtifactPreviewState | null>(null);
  previewError = $state('');
  previewBusy = $state(false);

  focusZone = $state<'sites' | 'operations' | null>(null);

  async refreshSites(projectId: string): Promise<void> {
    try {
      this.sitesState = await rpc<HomeSitesState>('home.sites.state', { projectId });
      this.sitesError = '';
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    }
  }

  async saveApiKey(projectId: string): Promise<void> {
    if (!this.apiKeyInput.trim()) return;
    this.sitesBusy = true;
    this.sitesError = '';
    try {
      await rpc('home.sites.save_api_key', {
        providerId: this.selectedProvider,
        apiKey: this.apiKeyInput.trim(),
      });
      this.apiKeyInput = '';
      this.sitesNotice = 'Clé API enregistrée dans Windows Credential Manager.';
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    } finally {
      this.sitesBusy = false;
    }
  }

  async deleteApiKey(projectId: string): Promise<void> {
    this.sitesBusy = true;
    this.sitesError = '';
    try {
      await rpc('home.sites.delete_api_key', {
        providerId: this.selectedProvider,
      });
      this.sitesNotice = 'Clé API supprimée.';
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    } finally {
      this.sitesBusy = false;
    }
  }

  async searchMedia(projectId: string): Promise<void> {
    if (!this.searchQuery.trim()) return;
    this.sitesBusy = true;
    this.sitesError = '';
    this.sitesNotice = '';
    try {
      await rpc('home.sites.search', {
        projectId,
        providerId: this.selectedProvider,
        mediaType: this.searchMediaType,
        query: this.searchQuery.trim(),
      });
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    } finally {
      this.sitesBusy = false;
    }
  }

  async downloadMedia(
    projectId: string,
    providerId: string,
    url: string,
    mediaType: string,
    title: string,
  ): Promise<void> {
    this.sitesBusy = true;
    this.sitesError = '';
    try {
      await rpc('home.sites.download', {
        projectId,
        providerId,
        url,
        mediaType,
        title,
      });
      this.sitesNotice = 'Téléchargement lancé.';
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    } finally {
      this.sitesBusy = false;
    }
  }

  async transitionJob(projectId: string, jobId: string, action: 'pause' | 'resume' | 'cancel'): Promise<void> {
    this.sitesError = '';
    try {
      await rpc('home.sites.transition_job', { jobId, action });
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    }
  }

  async openBookmark(url: string): Promise<void> {
    try {
      await rpc('home.sites.bookmarks_open', { url });
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    }
  }

  async addBookmark(projectId: string): Promise<void> {
    if (!this.addFavoriteUrl.trim()) return;
    this.sitesBusy = true;
    this.sitesError = '';
    try {
      await rpc('home.sites.bookmarks_add', {
        title: this.addFavoriteTitle.trim(),
        url: this.addFavoriteUrl.trim(),
      });
      this.addFavoriteTitle = '';
      this.addFavoriteUrl = '';
      this.addFavoriteOpen = false;
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    } finally {
      this.sitesBusy = false;
    }
  }

  async retryBookmarks(projectId: string): Promise<void> {
    try {
      await rpc('home.sites.bookmarks_retry', {});
      await this.refreshSites(projectId);
    } catch (error) {
      this.sitesError = error instanceof Error ? error.message : String(error);
    }
  }

  async exportArtifact(storageRef: string, fileName?: string): Promise<void> {
    try {
      await rpc('home.artifact_export', { storageRef, fileName });
    } catch (error) {
      this.previewError = error instanceof Error ? error.message : String(error);
    }
  }

  async openArtifact(storageRef: string, reveal = false): Promise<void> {
    try {
      await rpc('home.artifact_open', { storageRef, reveal });
    } catch (error) {
      this.previewError = error instanceof Error ? error.message : String(error);
    }
  }

  async loadArtifactPreview(storageRef: string, mimeType?: string | null, label?: string): Promise<void> {
    this.previewBusy = true;
    this.previewError = '';
    try {
      const res = await rpc<ArtifactPreviewState>('home.artifact_preview', {
        storageRef,
        mimeType,
      });
      this.previewState = { ...res, label };
    } catch (error) {
      this.previewError = error instanceof Error ? error.message : String(error);
      this.previewState = null;
    } finally {
      this.previewBusy = false;
    }
  }

  clearPreview(): void {
    this.previewState = null;
    this.previewError = '';
  }

  async copyText(text: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // ignore clipboard errors in restricted webviews
    }
  }
}

export const homeStore = new HomeDashboardStore();
