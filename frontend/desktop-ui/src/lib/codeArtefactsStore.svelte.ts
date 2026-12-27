import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import {
  ARTIFACT_ROLES, type ArtifactCategory, type ArtifactCreativeRole, type ArtifactKindFilter,
  type ArtifactSortOrder, type ArtifactStorageZone, type ProjectCodeArtifactsSnapshot,
  type ScannedProjectArtifact, type TimelineArtifactUsage,
} from './codeArtefactsTypes';

const PREFS = 'tc_ui_v2_code_artefacts_prefs';
const CACHE_FRESH_MS = 30_000;
const EMPTY_PREFS = { showTimeline: false, sort: 'size_desc' as ArtifactSortOrder };
function readPrefs() {
  try { return { ...EMPTY_PREFS, ...(JSON.parse(localStorage.getItem(PREFS) ?? '{}') as Partial<typeof EMPTY_PREFS>) }; }
  catch { return EMPTY_PREFS; }
}

function zoneOf(a: ScannedProjectArtifact): ArtifactStorageZone {
  const p = a.relative_project_path.toLowerCase();
  if (a.purgeable) return 'temporary_purgeable';
  if (p.startsWith('production/') || p.includes('/04_rendus') || /(?:\/rendus|\/exports|\/renders)(?:\/|$)/.test(p)) return 'production_and_renders';
  if (p.startsWith('work/') || p.startsWith('.cache/motion/')) return 'work_and_cache';
  if (p.includes('/02_generations/') || p.endsWith('/02_generations')) return 'media_generations';
  return 'media_sources';
}
function kindOf(a: ScannedProjectArtifact): Exclude<ArtifactKindFilter, 'all'> {
  if (a.is_directory) return 'directories';
  if (a.is_code) return 'code';
  if (['mp3','wav','ogg','flac','m4a','aac','opus'].includes(a.extension.toLowerCase())) return 'audio';
  if (['mp4','mov','mkv','webm','avi','png','jpg','jpeg','webp','gif','bmp'].includes(a.extension.toLowerCase())) return 'visuals';
  return 'other';
}
const protectedArtifact = (a: ScannedProjectArtifact) => !a.purgeable;
const roleLabel = (role: ArtifactCreativeRole) => ARTIFACT_ROLES.find((r) => r.id === role)?.label ?? role;
export const formatArtifactBytes = (bytes: number) => {
  if (bytes < 1024) return `${bytes} o`;
  const units = ['Kio','Mio','Gio','Tio']; let n = bytes / 1024; let i = 0;
  while (n >= 1024 && i < units.length - 1) { n /= 1024; i += 1; }
  return `${n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })} ${units[i]}`;
};

export class CodeArtefactsStore {
  snapshot = $state<ProjectCodeArtifactsSnapshot | null>(null);
  isScanning = $state(false);
  classifying = $state(false);
  purging = $state(false);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);
  category = $state<ArtifactCategory>('all');
  onlyUnusedOnTimeline = $state(false);
  zoneFilter = $state<ArtifactStorageZone | null>(null);
  kindFilter = $state<ArtifactKindFilter>('all');
  roleFilter = $state<ArtifactCreativeRole | 'all'>('all');
  hideProtected = $state(false);
  sortOrder = $state<ArtifactSortOrder>(readPrefs().sort);
  searchQuery = $state('');
  showTimeline = $state(readPrefs().showTimeline);
  selectedArtifactId = $state<string | null>(null);
  previewContents = $state<string | null>(null);
  previewTooLarge = $state(false);
  previewLoading = $state(false);
  pendingDeletePaths = $state<string[]>([]);
  private timer: number | null = null;
  private prefetchTimer: number | null = null;
  private scanBusy = false;
  private inFlightScan: { projectId: string; promise: Promise<void> } | null = null;
  private loadedProjectId = '';
  private cacheByProject = new Map<string, { snapshot: ProjectCodeArtifactsSnapshot; scannedAt: number; compositionRevision: number }>();
  private eventSubscribed = false;

  private initRealtimeSync(): void {
    if (this.eventSubscribed) return;
    this.eventSubscribed = true;
    bridge.onEvent((event, payload) => {
      if (event !== 'studio.composition.updated') return;
      const msg = (payload && typeof payload === 'object' ? payload : {}) as { projectId?: string };
      if (msg.projectId) {
        this.cacheByProject.delete(msg.projectId);
      } else {
        this.cacheByProject.clear();
      }
      if (
        (!msg.projectId || msg.projectId === app.activeProject.projectId) &&
        app.isStudio &&
        app.studioView === 'code_artefacts' &&
        !this.purging &&
        !this.classifying &&
        !studio.timelineDragActive
      ) {
        void this.scan(false);
      }
    });
  }

  get projectId() { return app.activeProject.projectId.trim(); }
  get selectedArtifact() { return this.snapshot?.artifacts.find((a) => a.id === this.selectedArtifactId) ?? null; }
  get totalBytes() { return this.snapshot?.metrics.total_project_bytes ?? 0; }
  get filteredArtifacts() {
    const rows = [...(this.snapshot?.artifacts ?? [])];
    const query = this.searchQuery.trim().toLocaleLowerCase('fr');
    const filtered = rows.filter((a) => {
      const status = a.status.status;
      if (this.hideProtected && protectedArtifact(a)) return false;
      if (this.zoneFilter && zoneOf(a) !== this.zoneFilter) return false;
      if (this.kindFilter !== 'all' && kindOf(a) !== this.kindFilter) return false;
      if (this.roleFilter !== 'all' && a.creative_role !== this.roleFilter) return false;
      if (this.onlyUnusedOnTimeline && a.timeline_usages.length) return false;
      if (this.category === 'code' && !(a.is_code || a.timeline_usages.length)) return false;
      if (this.category === 'active_timeline' && !a.timeline_usages.length) return false;
      if (this.category === 'unused' && a.timeline_usages.length) return false;
      if (this.category === 'build_code' && !a.is_code) return false;
      if (this.category === 'purgeable_temp' && !a.purgeable) return false;
      if (this.category === 'orphans' && status !== 'orphan_unreferenced') return false;
      if (query && ![a.file_name, a.relative_project_path, zoneOf(a), roleLabel(a.creative_role)].some((v) => v.toLocaleLowerCase('fr').includes(query))) return false;
      return true;
    });
    filtered.sort((a,b) => this.sortOrder === 'path_asc' ? a.relative_project_path.localeCompare(b.relative_project_path, 'fr')
      : this.sortOrder === 'actionable_first' ? Number(b.purgeable)-Number(a.purgeable) || b.size_bytes-a.size_bytes : b.size_bytes-a.size_bytes);
    return filtered;
  }
  get purgeableArtifacts() { return (this.snapshot?.artifacts ?? []).filter((a) => a.purgeable); }
  get orphanArtifacts() { return (this.snapshot?.artifacts ?? []).filter((a) => a.purgeable && a.status.status === 'orphan_unreferenced'); }
  get hiddenProtectedArtifacts() { return this.hideProtected ? (this.snapshot?.artifacts ?? []).filter(protectedArtifact) : []; }
  get heavyUnusedArtifacts() { return (this.snapshot?.artifacts ?? []).filter((a) => !a.is_code && !a.purgeable && !a.timeline_usages.length && a.size_bytes >= 1024*1024); }
  get canExecutePurge() {
    return !!this.snapshot?.timeline_verified && !!this.snapshot.render_state_verified && this.snapshot.render_lock_files.length === 0
      && !studio.dirty && !studio.saving && !studio.importingMedia && !app.renderStatus.running
      && !this.isScanning && !this.classifying && !this.purging;
  }
  get zoneTotals() {
    return (['temporary_purgeable','production_and_renders','work_and_cache','media_generations','media_sources'] as ArtifactStorageZone[]).map((zone) => {
      const artifacts = (this.snapshot?.artifacts ?? []).filter((a) => zoneOf(a) === zone);
      return { zone, count: artifacts.length, bytes: artifacts.reduce((sum,a) => sum+a.size_bytes,0) };
    });
  }
  get topFive() { return [...(this.snapshot?.artifacts ?? [])].sort((a,b) => b.size_bytes-a.size_bytes).slice(0,5); }
  get countsByCategory() {
    const rows = this.snapshot?.artifacts ?? [];
    return { all: rows.length, code: rows.filter((a) => a.is_code || a.timeline_usages.length).length,
      active_timeline: rows.filter((a) => a.timeline_usages.length).length, unused: rows.filter((a) => !a.timeline_usages.length).length,
      build_code: rows.filter((a) => a.is_code).length, purgeable_temp: rows.filter((a) => a.purgeable).length,
      orphans: rows.filter((a) => a.status.status === 'orphan_unreferenced').length };
  }

  /**
   * Silent background warm-up scheduled shortly after a project becomes active
   * so even the very first visit to Code & Artefacts opens instantaneously.
   */
  prefetchProject(projectId: string, delayMs = 3_000): void {
    this.initRealtimeSync();
    this.cancelPrefetch();
    const pid = projectId.trim();
    if (!pid) return;
    const cached = this.cacheByProject.get(pid);
    const currentRev = studio.activeComp?.revision ?? -1;
    if (cached && cached.compositionRevision === currentRev && Date.now() - cached.scannedAt < CACHE_FRESH_MS) return;
    if (this.inFlightScan?.projectId === pid) return;
    this.prefetchTimer = window.setTimeout(() => {
      this.prefetchTimer = null;
      if (document.visibilityState !== 'visible') return;
      if (this.projectId !== pid) return;
      if (this.scanBusy || this.purging || this.classifying || app.renderStatus.running) return;
      const latest = this.cacheByProject.get(pid);
      if (latest && latest.compositionRevision === (studio.activeComp?.revision ?? -1) && Date.now() - latest.scannedAt < CACHE_FRESH_MS) return;
      void this.runScan(pid, false, true);
    }, delayMs);
  }

  cancelPrefetch(): void {
    if (this.prefetchTimer !== null) {
      window.clearTimeout(this.prefetchTimer);
      this.prefetchTimer = null;
    }
  }

  /**
   * Stale-While-Revalidate activation per project:
   * - Returning to an already scanned project renders instantaneously from memory (0 ms).
   * - Revalidates silently in background only when cache is older than CACHE_FRESH_MS.
   */
  activateProject(projectId: string): void {
    this.initRealtimeSync();
    const pid = projectId.trim();
    if (!pid) {
      this.cancelPrefetch();
      this.loadedProjectId = '';
      this.snapshot = null;
      this.selectedArtifactId = null;
      this.previewContents = null;
      this.previewTooLarge = false;
      this.error = null;
      this.notice = null;
      return;
    }
    this.cancelPrefetch();
    const cached = this.cacheByProject.get(pid);
    const currentRev = studio.activeComp?.revision ?? -1;
    const sameProject = pid === this.loadedProjectId;
    if (sameProject && this.snapshot) {
      if (!cached || cached.compositionRevision !== currentRev || Date.now() - cached.scannedAt >= CACHE_FRESH_MS) {
        void this.scan(false);
      }
      return;
    }
    this.loadedProjectId = pid;
    this.selectedArtifactId = null;
    this.previewContents = null;
    this.previewTooLarge = false;
    this.error = null;
    this.notice = null;
    if (cached) {
      this.snapshot = cached.snapshot;
      if (cached.compositionRevision !== currentRev || Date.now() - cached.scannedAt >= CACHE_FRESH_MS) {
        void this.scan(false);
      }
      return;
    }
    this.snapshot = null;
    void this.scan(false);
  }

  start(): void {
    this.stop();
    this.timer = window.setInterval(() => {
      if (document.visibilityState === 'visible' && !this.purging && !this.classifying) {
        void this.scan(false);
      }
    }, CACHE_FRESH_MS);
  }
  stop(): void { if (this.timer !== null) window.clearInterval(this.timer); this.timer = null; }
  setShowTimeline(value: boolean) { this.showTimeline = value; this.persistPrefs(); }
  setSort(value: ArtifactSortOrder) { this.sortOrder = value; this.persistPrefs(); }
  private persistPrefs() { localStorage.setItem(PREFS, JSON.stringify({ showTimeline: this.showTimeline, sort: this.sortOrder })); }
  async scan(force = false): Promise<void> {
    const targetProjectId = this.projectId;
    if (!targetProjectId || this.purging || this.classifying) return;
    if (this.inFlightScan?.projectId === targetProjectId && !force) {
      this.isScanning = true;
      await this.inFlightScan.promise;
      return;
    }
    await this.runScan(targetProjectId, force, false);
  }
  private async runScan(targetProjectId: string, force: boolean, silent: boolean): Promise<void> {
    if (!targetProjectId || this.scanBusy || this.purging || this.classifying) return;
    this.scanBusy = true;
    if (!silent) {
      this.isScanning = true;
      this.error = null;
    }
    const task = (async () => {
      try {
        const snapshot = await bridge.call<ProjectCodeArtifactsSnapshot>('studio.code_artefacts.scan', { projectId: targetProjectId, force });
        this.cacheByProject.set(targetProjectId, { snapshot, scannedAt: Date.now(), compositionRevision: studio.activeComp?.revision ?? -1 });
        if (this.projectId !== targetProjectId) return;
        this.loadedProjectId = targetProjectId;
        this.snapshot = snapshot;
        if (this.selectedArtifactId && !snapshot.artifacts.some((a) => a.id === this.selectedArtifactId)) this.select(null);
      } catch (error) {
        const viewActive = app.isStudio && app.studioView === 'code_artefacts';
        if ((!silent || viewActive) && this.projectId === targetProjectId) {
          this.error = error instanceof Error ? error.message : 'Scan des artefacts impossible.';
        }
      } finally {
        this.isScanning = false;
        this.scanBusy = false;
        if (this.inFlightScan?.projectId === targetProjectId) {
          this.inFlightScan = null;
        }
      }
    })();
    this.inFlightScan = { projectId: targetProjectId, promise: task };
    await task;
  }
  select(id: string | null) { this.selectedArtifactId = id; this.previewContents = null; this.previewTooLarge = false; if (id) { const a=this.selectedArtifact; if(a?.is_code) void this.loadPreview(a.relative_project_path); } }
  async loadPreview(relativePath: string) {
    this.previewLoading = true;
    try { const r = await bridge.call<{ contents: string | null; tooLarge: boolean }>('studio.code_artefacts.preview', { projectId: this.projectId, relativePath }); this.previewContents=r.contents; this.previewTooLarge=r.tooLarge; }
    catch (error) { this.previewContents = error instanceof Error ? error.message : 'Aperçu indisponible.'; }
    finally { this.previewLoading=false; }
  }
  async classifyRole(relativePath: string, role: ArtifactCreativeRole) {
    const targetProjectId = this.projectId;
    this.classifying=true; this.error=null;
    try {
      const r=await bridge.call<{ snapshot: ProjectCodeArtifactsSnapshot }>('studio.code_artefacts.classify', { projectId: targetProjectId, relativePath, creativeRole:role });
      this.cacheByProject.set(targetProjectId, { snapshot: r.snapshot, scannedAt: Date.now(), compositionRevision: studio.activeComp?.revision ?? -1 });
      if (this.projectId === targetProjectId) {
        this.snapshot=r.snapshot;
        this.notice='Rôle créatif enregistré dans le journal du projet.';
      }
    }
    catch(error) { this.error=error instanceof Error?error.message:'Classification impossible.'; }
    finally { this.classifying=false; }
  }
  requestPurge(paths: string[]) { if (this.canExecutePurge) this.pendingDeletePaths=[...new Set(paths)]; }
  removePendingPath(path: string) { this.pendingDeletePaths=this.pendingDeletePaths.filter((p)=>p!==path); }
  cancelPurge() { this.pendingDeletePaths=[]; }
  async confirmPurge() {
    if (!this.canExecutePurge || !this.pendingDeletePaths.length) return;
    this.purging=true; this.error=null;
    const paths=[...this.pendingDeletePaths]; this.pendingDeletePaths=[];
    const state={dirty:studio.dirty,saving:studio.saving,mediaImportPending:studio.importingMedia,renderRunning:app.renderStatus.running};
    let deleted=0, freed=0; const failures:string[]=[];
    try {
      for (const relativePath of paths) {
        const a=this.snapshot?.artifacts.find((item)=>item.relative_project_path===relativePath);
        try { const r=await bridge.call<{ outcome:{bytes_freed:number} }>('studio.code_artefacts.purge',{ projectId:this.projectId, relativePath, confirm:true, creativeRole:a?.creative_role, expectedSha256:a?.sha256, expectedSizeBytes:a?.size_bytes, workspaceState:state }); deleted++; freed+=r.outcome.bytes_freed; }
        catch(error) { failures.push(`${relativePath}: ${error instanceof Error?error.message:'échec'}`); break; }
      }
      this.notice=deleted?`${deleted} artefact(s) supprimé(s) · ${formatArtifactBytes(freed)} libérés.`:null;
      if(failures.length) {
        const remaining = Math.max(0, paths.length - deleted - 1);
        const suffix = remaining > 0 ? ` (${remaining} élément(s) restant(s) non traité(s))` : '';
        this.error=`Purge partielle : ${failures.join(' · ')}${suffix}`;
      }
      this.purging=false;
      await this.scan(true);
    } finally { this.purging=false; }
  }
  async revealInExplorer(relativePath:string) { try { await bridge.call('studio.code_artefacts.reveal',{projectId:this.projectId,relativePath}); this.notice=`Ouvert dans l’Explorateur : ${relativePath}`; } catch(error) { this.error=error instanceof Error?error.message:'Explorateur indisponible.'; } }
  async focusTimelineUsage(usage:TimelineArtifactUsage) {
    this.setShowTimeline(true);
    if (!studio.data) await studio.bootstrap(this.projectId);
    if (studio.activeCompId!==usage.composition_id) studio.selectComposition(usage.composition_id);
    studio.selectClip(usage.clip_id); studio.seek(usage.time_us);
  }
}
export const codeArtefacts = new CodeArtefactsStore();
export { zoneOf as artifactZoneOf, kindOf as artifactKindOf, roleLabel as artifactRoleLabel };
