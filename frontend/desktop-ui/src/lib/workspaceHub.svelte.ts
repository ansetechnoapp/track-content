import { bridge } from './ipc';
import type {
  ChannelDna,
  ChannelNicheBinding,
  ChannelNicheLinkRecord,
  ChannelParentBinding,
  NicheLinkRole,
  WorkspaceAccountSummary,
  WorkspaceBootstrapSummary,
  WorkspaceChannelSummary,
  WorkspaceCollaborationPreferences,
  WorkspacePlatform,
} from './types';

export type WorkspaceTab = 'account' | 'niches' | 'channels' | 'projects';
export type WorkspaceProjectRole = 'production' | 'benchmark';

export interface WorkspaceProjectBinding {
  channelId: string;
  accountId: string;
  role: WorkspaceProjectRole;
}

export interface AccountRequest {
  handle?: string;
  displayName?: string;
  email?: string;
  avatarColor?: string;
  pin?: string | null;
  currentPin?: string;
  collabPreferences?: WorkspaceCollaborationPreferences;
}

export interface ChannelRequest {
  accountId?: string;
  name?: string;
  slug?: string;
  nicheTopic?: string;
  language?: string;
  targetFormat?: '16:9' | '9:16';
  description?: string;
  accentColor?: string;
  dna?: Partial<ChannelDna>;
  archived?: boolean;
  platform?: WorkspacePlatform;
  /** Champ absent : lien conservé. `null` : lien retiré. */
  cefSessionId?: string | null;
  externalChannelId?: string | null;
  externalHandle?: string | null;
}

export interface BrowserSessionOption {
  id: string;
  name: string;
}

class WorkspaceHubStore {
  activeAccount = $state<WorkspaceAccountSummary | null>(null);
  activeChannel = $state<WorkspaceChannelSummary | null>(null);
  accounts = $state<WorkspaceAccountSummary[]>([]);
  channels = $state<WorkspaceChannelSummary[]>([]);
  projectChannelMap = $state<Record<string, WorkspaceProjectBinding>>({});
  channelNicheLinks = $state<ChannelNicheLinkRecord[]>([]);
  locked = $state(false);
  accountCount = $state(0);
  channelCount = $state(0);
  projectCount = $state(0);
  loading = $state(false);
  error = $state('');
  modalOpen = $state(false);
  modalTab = $state<WorkspaceTab>('account');
  filterSidebarByChannel = $state(true);
  browserSessions = $state<BrowserSessionOption[]>([]);

  hydrateFromBootstrap(summary: WorkspaceBootstrapSummary): void {
    this.activeAccount = summary.activeAccount;
    this.activeChannel = summary.activeChannel;
    this.accounts = summary.accounts;
    this.channels = summary.channels;
    this.projectChannelMap = summary.projectChannelMap;
    this.channelNicheLinks = summary.channelNicheLinks ?? [];
    this.locked = summary.locked;
    this.accountCount = summary.accountCount;
    this.channelCount = summary.channelCount;
    this.projectCount = summary.projectCount;
  }

  async refresh(): Promise<void> {
    const summary = await bridge.call<WorkspaceBootstrapSummary>('workspace.status');
    this.hydrateFromBootstrap(summary);
  }

  applyPush(payload: unknown): void {
    if (!payload || typeof payload !== 'object') return;
    this.hydrateFromBootstrap(payload as WorkspaceBootstrapSummary);
  }

  openModal(tab: WorkspaceTab = 'account'): void {
    this.modalTab = tab;
    this.modalOpen = true;
    this.error = '';
  }

  closeModal(): void {
    if (!this.locked) this.modalOpen = false;
  }

  async loginAccount(accountId: string, pin?: string): Promise<void> {
    await this.mutate('workspace.account.login', { accountId, pin });
    this.modalOpen = false;
  }

  async createAccount(payload: AccountRequest, activate = false): Promise<void> {
    await this.mutate('workspace.account.create', { request: payload, activate });
  }

  async updateAccount(accountId: string, payload: AccountRequest): Promise<void> {
    await this.mutate('workspace.account.update', { accountId, request: payload });
  }

  async lockAccount(): Promise<void> {
    await this.mutate('workspace.account.lock', {});
  }

  async unlockAccount(pin: string): Promise<void> {
    await this.mutate('workspace.account.unlock', { pin });
    this.modalOpen = false;
  }

  async createChannel(payload: ChannelRequest, activate = false): Promise<void> {
    await this.mutate('workspace.channel.create', { request: payload, activate });
  }

  async activateChannel(channelId: string): Promise<void> {
    await this.mutate('workspace.channel.activate', { channelId });
  }

  /** Lit la liste des sessions sans démarrer Chromium. */
  async loadBrowserSessions(): Promise<void> {
    const { sessions } = await bridge.call<{ sessions: BrowserSessionOption[] }>(
      'workspace.browser_sessions',
    );
    this.browserSessions = sessions;
  }

  async updateChannel(channelId: string, payload: ChannelRequest): Promise<void> {
    await this.mutate('workspace.channel.update', { channelId, request: payload });
  }

  async assignProject(
    projectId: string,
    channelId: string,
    role: WorkspaceProjectRole = 'production',
  ): Promise<void> {
    await this.mutate('workspace.channel.assign_project', { projectId, channelId, role });
  }

  async linkNiche(
    channelId: string,
    nicheId: string,
    options: {
      role?: NicheLinkRole;
      sharePct?: number;
      isPrimary?: boolean;
      notes?: string;
    } = {},
  ): Promise<void> {
    await this.mutate('workspace.channel.link_niche', {
      channelId,
      nicheId,
      ...options,
    });
  }

  async unlinkNiche(channelId: string, nicheId: string): Promise<void> {
    await this.mutate('workspace.channel.unlink_niche', { channelId, nicheId });
  }

  async setChannelNiches(
    channelId: string,
    niches: Array<{
      nicheId: string;
      role?: NicheLinkRole;
      sharePct?: number;
      isPrimary?: boolean;
      notes?: string;
    }>,
  ): Promise<void> {
    await this.mutate('workspace.channel.set_niches', {
      channelId,
      request: { niches },
    });
  }

  primaryParentFor(
    channel: WorkspaceChannelSummary | null = this.activeChannel,
  ): ChannelParentBinding | null {
    const parents = channel?.parentChannels ?? [];
    if (parents.length === 0) return null;
    return parents.find((parent) => parent.isPrimary) ?? parents[0] ?? null;
  }

  siblingNichesForActive(): {
    parentChannel: WorkspaceChannelSummary | null;
    niches: ChannelNicheBinding[];
  } {
    const active = this.activeChannel;
    if (!active) return { parentChannel: null, niches: [] };
    if ((active.linkedNiches?.length ?? 0) > 0) {
      return { parentChannel: active, niches: active.linkedNiches ?? [] };
    }
    const parentRef = this.primaryParentFor(active);
    if (!parentRef) return { parentChannel: null, niches: [] };
    const parent =
      this.channels.find((channel) => channel.channelId === parentRef.channelId) ?? null;
    return { parentChannel: parent, niches: parent?.linkedNiches ?? [] };
  }

  projectBelongsToActiveChannel(projectId: string): boolean {
    const binding = this.projectChannelMap[projectId];
    if (binding) return binding.channelId === this.activeChannel?.channelId;
    return this.activeChannel?.isDefault ?? false;
  }

  channelForProject(projectId: string): WorkspaceChannelSummary | null {
    const binding = this.projectChannelMap[projectId];
    if (!binding) return null;
    return this.channels.find((channel) => channel.channelId === binding.channelId) ?? null;
  }

  /**
   * La session du navigateur suit la chaîne choisie par l’utilisateur, seulement si
   * Chromium est déjà prêt et libre : un changement de chaîne ne le démarre jamais.
   */
  private async followBrowserSession(): Promise<void> {
    const sessionId = this.activeChannel?.cefSessionId;
    if (!sessionId) return;
    const { browser } = await import('./browser.svelte');
    const snapshot = browser.snapshot;
    if (!snapshot?.flow.nativeNavigationReady || snapshot.tabsLocked) return;
    if (!snapshot.principalView && snapshot.activeSessionId === sessionId) return;
    if (snapshot.sessions.some((session) => session.id === sessionId)) {
      browser.selectSession('session', sessionId);
    }
  }

  private async mutate(method: string, params: Record<string, unknown>): Promise<void> {
    const previousChannelId = this.activeChannel?.channelId;
    this.loading = true;
    this.error = '';
    try {
      await bridge.call(method, params);
      await this.refresh();
      if (this.activeChannel?.channelId !== previousChannelId) void this.followBrowserSession();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.loading = false;
    }
  }
}

export const workspaceHub = new WorkspaceHubStore();
