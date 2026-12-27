import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { browser } from './browser.svelte';
import type { BrowserPage, BrowserSession } from './types';

export const SESSION_COLORS = [
  'var(--accent)',
  'var(--success)',
  'var(--track-text)',
  'var(--warning)',
  'var(--track-template)',
  'var(--track-visual)',
  'var(--track-audio)',
  'var(--error)',
] as const;

export function sessionColor(session: BrowserSession): string {
  if (session.id === 'default') return 'var(--accent)';
  let hash = 0;
  for (let i = 0; i < session.id.length; i += 1) {
    hash = (hash * 31 + session.id.charCodeAt(i)) >>> 0;
  }
  return SESSION_COLORS[hash % SESSION_COLORS.length];
}

export function isAuthUrl(url: string | null | undefined): boolean {
  const lower = (url ?? '').toLowerCase();
  return (
    lower.includes('accounts.google.com') ||
    lower.includes('/signin') ||
    lower.includes('/login') ||
    lower.includes('/oauth')
  );
}

class NavigatorActionsState {
  get allPages(): BrowserPage[] {
    return browser.snapshot?.pages ?? [];
  }

  get principalViewActive(): boolean {
    return Boolean(browser.snapshot?.principalView);
  }

  get visiblePages(): BrowserPage[] {
    const pages = this.allPages;
    if (this.principalViewActive) return pages;
    const sid = browser.snapshot?.activeSessionId;
    if (!sid) return pages;
    return pages.filter((page) => page.sessionId === sid);
  }

  get activePage(): BrowserPage | null {
    const activeId = browser.snapshot?.activePageId;
    if (activeId == null) return null;
    return this.visiblePages.find((page) => page.id === activeId) ?? null;
  }

  get isAuthPage(): boolean {
    return isAuthUrl(this.activePage?.url);
  }

  get activeProjectId(): string {
    return browser.snapshot?.flow.targetProject?.projectId || app.activeProject.projectId || '';
  }

  get projectMediaCount(): number | null {
    const pid = this.activeProjectId;
    if (!pid || studio.data?.projectId !== pid) return null;
    return studio.data?.hubMedia?.length ?? null;
  }

  get controlled(): boolean {
    return Boolean(browser.snapshot?.flow.controlled);
  }

  get captureArming(): boolean {
    return Boolean(browser.snapshot?.flow.captureArming);
  }

  get tabsLocked(): boolean {
    return Boolean(browser.snapshot?.tabsLocked);
  }

  get picking(): boolean {
    return Boolean(browser.snapshot?.flow.picking);
  }

  get selectedCount(): number {
    return browser.snapshot?.flow.selectedCount ?? 0;
  }

  get pendingImport(): { projectId: string; operationId: string } | null {
    return browser.snapshot?.flow.pendingImport ?? null;
  }

  get captureModeActive(): boolean {
    return (
      this.captureArming || this.picking || this.selectedCount > 0 || this.pendingImport !== null
    );
  }

  private dismissedReport = $state('');

  private get importReportKey(): string {
    const report = browser.snapshot?.flow.importReport;
    return report ? `${report.operation_id}:${report.saved_count}:${report.failed_count}` : '';
  }

  get importReportVisible(): boolean {
    return this.importReportKey !== '' && this.importReportKey !== this.dismissedReport;
  }

  dismissImportReport(): void {
    this.dismissedReport = this.importReportKey;
  }

  get importReportFailedCount(): number {
    return browser.snapshot?.flow.importReport?.failed_count ?? 0;
  }

  get importReportSavedCount(): number {
    return browser.snapshot?.flow.importReport?.saved_count ?? 0;
  }

  get effectiveSessionKey(): string {
    if (browser.pendingSessionId) return browser.pendingSessionId;
    if (this.principalViewActive) return '__principal__';
    return browser.snapshot?.activeSessionId ?? '__loading__';
  }

  get activeSessionSummary(): {
    label: string;
    countLabel: string;
    color: string;
    isFiltered: boolean;
    pending: boolean;
  } {
    const total = this.allPages.length;
    const visible = this.visiblePages.length;
    const key = this.effectiveSessionKey;
    const pending = browser.pendingSessionId !== null;
    if (key === '__principal__') {
      return {
        label: 'Toutes les sessions',
        countLabel: `${total}`,
        color: 'var(--text-muted)',
        isFiltered: false,
        pending,
      };
    }
    if (key === '__loading__') {
      return {
        label: 'Ouverture…',
        countLabel: `${total}`,
        color: 'var(--text-muted)',
        isFiltered: false,
        pending: true,
      };
    }
    const session = (browser.snapshot?.sessions ?? []).find((s) => s.id === key) ?? null;
    const label = session?.name ?? 'Session';
    const isFiltered = visible !== total;
    return {
      label,
      countLabel: isFiltered ? `${visible} sur ${total}` : `${visible}`,
      color: session ? sessionColor(session) : 'var(--accent)',
      isFiltered,
      pending,
    };
  }

  countPagesForSession(sessionId: string): number {
    return this.allPages.filter((page) => page.sessionId === sessionId).length;
  }

  sessionTabBreakdown(sessionId: string): { total: number; live: number } {
    let total = 0;
    let live = 0;
    for (const page of this.allPages) {
      if (page.sessionId !== sessionId) continue;
      total += 1;
      if (!page.discarded) live += 1;
    }
    return { total, live };
  }

  openMediaOrProject(): void {
    if (this.activeProjectId) {
      app.openStudioView('script_visuals');
    } else {
      app.openProjectsSidebar();
    }
  }

  toggleCapturePicker(): void {
    browser.call('browser.media.toggle_picker');
  }

  importSelectedMedia(): void {
    browser.call(this.pendingImport ? 'browser.media.reverify' : 'browser.media.import');
  }

  detachOrReattachActivePage(): void {
    const page = this.activePage;
    if (!page) return;
    if (page.detached) {
      browser.reattachPage(page.id);
    } else {
      browser.detachPage(page.id);
    }
  }
}

export const navigatorActions = new NavigatorActionsState();
