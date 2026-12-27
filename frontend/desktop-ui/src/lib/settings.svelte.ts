import { bridge } from './ipc';
import { app } from './state.svelte';
import type {
  DriveConfig,
  DriveDetection,
  GeminiProposalItem,
  SettingsDashboardTab,
} from './types';

function defaultDriveConfig(): DriveConfig {
  return {
    backend: 'api_v3',
    fallback_to_desktop: true,
    auto_sync_enabled: true,
    auto_sync_interval_secs: 300,
    desktop_root_path: '',
    api_v3_client_id: '',
    api_v3_root_folder_id: '',
    api_v3_convert_google_docs: true,
    scope: {
      export_editing_context: true,
      export_contact_sheet: true,
      include_documents: true,
      generate_gemini_index: true,
    },
  };
}

function cloneDriveConfig(c: DriveConfig): DriveConfig {
  return {
    ...c,
    scope: { ...c.scope },
  };
}

function configsEqual(a: DriveConfig, b: DriveConfig): boolean {
  return (
    a.backend === b.backend &&
    a.fallback_to_desktop === b.fallback_to_desktop &&
    a.auto_sync_enabled === b.auto_sync_enabled &&
    a.auto_sync_interval_secs === b.auto_sync_interval_secs &&
    a.desktop_root_path === b.desktop_root_path &&
    a.api_v3_client_id === b.api_v3_client_id &&
    a.api_v3_root_folder_id === b.api_v3_root_folder_id &&
    a.api_v3_convert_google_docs === b.api_v3_convert_google_docs &&
    a.scope.export_editing_context === b.scope.export_editing_context &&
    a.scope.export_contact_sheet === b.scope.export_contact_sheet &&
    a.scope.include_documents === b.scope.include_documents &&
    a.scope.generate_gemini_index === b.scope.generate_gemini_index
  );
}

export class SettingsStore {
  activeTab = $state<SettingsDashboardTab>('overview');
  settingsFeedback = $state<string | null>(null);
  layoutFeedback = $state<string | null>(null);

  savedDriveConfig = $state<DriveConfig>(defaultDriveConfig());
  driveDraft = $state<DriveConfig>(defaultDriveConfig());
  clientSecretDraft = $state('');
  detection = $state<DriveDetection>({
    drive_desktop_installed: false,
    configured_root_accessible: false,
    api_v3_token_present: false,
    summary: 'Non vérifié',
  });

  driveBusy = $state(false);
  driveJobLabel = $state<string | null>(null);
  driveFeedback = $state<{ ok: boolean; text: string } | null>(null);
  driveAccountEmail = $state<string | null>(null);
  driveProposals = $state<GeminiProposalItem[]>([]);
  lastAutoSyncSummary = $state<string | null>(null);
  lastConflictCount = $state(0);
  lastUsedFallback = $state(false);
  systemDarkDetected = $state(false);

  constructor() {
    this.detectSystemTheme();
  }

  get hasUnsavedDriveChanges(): boolean {
    return (
      !configsEqual(this.driveDraft, this.savedDriveConfig) ||
      this.clientSecretDraft.trim().length > 0
    );
  }

  get driveReady(): boolean {
    if (this.savedDriveConfig.backend === 'desktop_folder') {
      return this.detection.configured_root_accessible;
    }
    return (
      this.detection.api_v3_token_present ||
      (this.savedDriveConfig.fallback_to_desktop &&
        this.detection.configured_root_accessible)
    );
  }

  get activeScopeCount(): number {
    const s = this.driveDraft.scope;
    return [
      s.export_editing_context,
      s.export_contact_sheet,
      s.include_documents,
      s.generate_gemini_index,
    ].filter(Boolean).length;
  }

  setTab(tab: SettingsDashboardTab) {
    this.activeTab = tab;
  }

  setSettingsFeedback(text: string) {
    this.settingsFeedback = text;
  }

  setLayoutFeedback(text: string) {
    this.layoutFeedback = text;
  }

  detectSystemTheme() {
    if (typeof window !== 'undefined' && window.matchMedia) {
      this.systemDarkDetected = window.matchMedia(
        '(prefers-color-scheme: dark)',
      ).matches;
    }
  }

  async loadDriveStatus() {
    try {
      const res = await bridge.call<{
        config: DriveConfig;
        detection: DriveDetection;
        proposals?: GeminiProposalItem[];
      }>('drive.get_status', {});
      const prevDirty = this.hasUnsavedDriveChanges;
      this.savedDriveConfig = cloneDriveConfig(res.config);
      if (!prevDirty) {
        this.driveDraft = cloneDriveConfig(res.config);
      }
      this.detection = res.detection;
      if (res.proposals) {
        this.driveProposals = res.proposals;
      }
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    }
  }

  private buildUpdatePayload(cfg: DriveConfig, secret?: string) {
    return {
      backend: cfg.backend,
      fallbackToDesktop: cfg.fallback_to_desktop,
      autoSyncEnabled: cfg.auto_sync_enabled,
      autoSyncIntervalSecs: cfg.auto_sync_interval_secs,
      desktopRootPath: cfg.desktop_root_path,
      apiV3ClientId: cfg.api_v3_client_id,
      apiV3RootFolderId: cfg.api_v3_root_folder_id,
      apiV3ConvertGoogleDocs: cfg.api_v3_convert_google_docs,
      scope: cfg.scope,
      ...(secret && secret.trim().length > 0
        ? { apiV3ClientSecret: secret.trim() }
        : {}),
    };
  }

  async saveDriveConfig() {
    this.driveBusy = true;
    this.driveJobLabel = 'Enregistrement des réglages Drive…';
    try {
      const res = await bridge.call<{
        config: DriveConfig;
        detection: DriveDetection;
      }>(
        'drive.update_config',
        this.buildUpdatePayload(this.driveDraft, this.clientSecretDraft),
      );
      this.savedDriveConfig = cloneDriveConfig(res.config);
      this.driveDraft = cloneDriveConfig(res.config);
      this.clientSecretDraft = '';
      this.detection = res.detection;
      this.driveFeedback = { ok: true, text: 'Réglages Google Drive enregistrés.' };
      this.settingsFeedback = 'Réglages Google Drive enregistrés.';
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  revertDriveDraft() {
    this.driveDraft = cloneDriveConfig(this.savedDriveConfig);
    this.clientSecretDraft = '';
    this.driveFeedback = { ok: true, text: 'Modifications annulées.' };
  }

  async toggleAutoSync(enabled: boolean) {
    this.driveDraft.auto_sync_enabled = enabled;
    await this.saveDriveConfig();
  }

  async syncNow() {
    this.driveBusy = true;
    this.driveJobLabel = 'Synchronisation Google Drive en cours…';
    try {
      const res = await bridge.call<{
        report?: string;
        usedFallback?: boolean;
        conflictCount?: number;
        proposals?: GeminiProposalItem[];
      }>('drive.sync_now', {});
      this.lastUsedFallback = Boolean(res.usedFallback);
      this.lastConflictCount = res.conflictCount ?? 0;
      if (res.proposals) {
        this.driveProposals = res.proposals;
      }
      const summary = res.report || 'Synchronisation terminée.';
      this.lastAutoSyncSummary = summary;
      this.driveFeedback = { ok: true, text: summary };
      this.settingsFeedback = 'Synchronisation Drive terminée.';
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  async probe() {
    this.driveBusy = true;
    this.driveJobLabel = 'Test de la connexion Google Drive…';
    try {
      const res = await bridge.call<{
        message: string;
        accountEmail?: string | null;
      }>('drive.probe', {});
      if (res.accountEmail) {
        this.driveAccountEmail = res.accountEmail;
      }
      this.driveFeedback = { ok: true, text: res.message };
      this.settingsFeedback = 'Test Google Drive réussi.';
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  async importOAuthJson() {
    this.driveBusy = true;
    this.driveJobLabel = 'Import du fichier OAuth Google…';
    try {
      const res = await bridge.call<{
        cancelled?: boolean;
        config?: DriveConfig;
        detection?: DriveDetection;
        message?: string;
      }>('drive.import_oauth_json', {});
      if (res.cancelled) return;
      if (res.config) {
        this.savedDriveConfig = cloneDriveConfig(res.config);
        this.driveDraft = cloneDriveConfig(res.config);
      }
      if (res.detection) {
        this.detection = res.detection;
      }
      this.clientSecretDraft = '';
      if (res.message) {
        this.driveFeedback = { ok: true, text: res.message };
        this.settingsFeedback = res.message;
      }
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  async connectOAuth() {
    this.driveBusy = true;
    this.driveJobLabel = 'Connexion OAuth Google dans le navigateur…';
    try {
      const res = await bridge.call<{
        config?: DriveConfig;
        detection?: DriveDetection;
        message: string;
        accountEmail?: string | null;
      }>(
        'drive.oauth_connect',
        this.buildUpdatePayload(this.driveDraft, this.clientSecretDraft),
      );
      if (res.config) {
        this.savedDriveConfig = cloneDriveConfig(res.config);
        this.driveDraft = cloneDriveConfig(res.config);
      }
      if (res.detection) {
        this.detection = res.detection;
      }
      this.clientSecretDraft = '';
      if (res.accountEmail) {
        this.driveAccountEmail = res.accountEmail;
      }
      this.driveFeedback = { ok: true, text: res.message };
      this.settingsFeedback = 'Compte Google Drive connecté.';
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  async disconnectOAuth() {
    this.driveBusy = true;
    this.driveJobLabel = 'Déconnexion du compte Google…';
    try {
      const res = await bridge.call<{
        config: DriveConfig;
        detection: DriveDetection;
      }>('drive.disconnect', {});
      this.savedDriveConfig = cloneDriveConfig(res.config);
      this.driveDraft = cloneDriveConfig(res.config);
      this.detection = res.detection;
      this.driveAccountEmail = null;
      this.driveFeedback = { ok: true, text: 'Compte Google déconnecté.' };
      this.settingsFeedback = 'Compte Google déconnecté.';
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  async pickRootFolder() {
    try {
      const res = await bridge.call<{ cancelled?: boolean; path?: string }>(
        'drive.pick_root_folder',
        {},
      );
      if (!res.cancelled && res.path) {
        this.driveDraft.desktop_root_path = res.path;
      }
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    }
  }

  async openOnDrive() {
    try {
      const res = await bridge.call<{ message: string }>('drive.open_target', {});
      this.driveFeedback = { ok: true, text: res.message };
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    }
  }

  async importProposal(fileName: string) {
    this.driveBusy = true;
    this.driveJobLabel = `Import de ${fileName} en chronologie…`;
    try {
      const res = await bridge.call<{
        proposals?: GeminiProposalItem[];
      }>('drive.proposals.import', { fileName });
      if (res.proposals) {
        this.driveProposals = res.proposals;
      }
      this.driveFeedback = {
        ok: true,
        text: `Proposition « ${fileName} » importée en chronologie.`,
      };
      this.settingsFeedback = `Proposition « ${fileName} » importée.`;
    } catch (error) {
      this.driveFeedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.driveBusy = false;
      this.driveJobLabel = null;
    }
  }

  async copyText(label: string, value: string) {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      this.settingsFeedback = `${label} copié dans le presse-papiers.`;
    } catch {
      this.settingsFeedback = `Impossible de copier ${label}.`;
    }
  }
}

export const settingsStore = new SettingsStore();
