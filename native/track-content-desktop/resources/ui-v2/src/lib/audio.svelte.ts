/**
 * Store Svelte 5 de la Vue 5 — Atelier « Audio » (`audio_workshop`).
 *
 * Porte l'état UI local de `EditingStudioUiState` (onglet gauche, largeurs,
 * filtres, brouillons vocaux, monitoring) et délègue toutes les mutations au
 * pont RPC `studio.audio.*` (`src/ui_bridge/studio_audio.rs`). Le cœur métier
 * (bus, traitements, ducking, silences) n'est jamais recalculé ici.
 */

import { PreviewAudioMeter } from './audioMeter';
import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import type {
  AudacityPlanResponse,
  AudacityRunEvent,
  AudacityRunStarted,
  AudacityRunSummary,
  AudacityStatus,
  AudacityValidation,
  AudioAnchor,
  AudioBusGains,
  AudioBusId,
  AudioClipFull,
  AudioCompactPanel,
  AudioLeftTab,
  AudioMeterSnapshot,
  AudioSortOption,
  AudioSourceFilter,
  AudioRowKind,
  AudioStatePayload,
  AudioStateResponse,
  AudioTrackKind,
  AudioTreatment,
  GainPoint,
  ProjectAudioResult,
  SilenceJobSnapshot,
  VoiceGeneratorProvider,
} from './audioTypes';
import type { Composition } from './types';
import type { TextAudioResponse } from './textAudioTypes';

const LEFT_WIDTH_KEY = 'tc_ui_v2_audio_left_width';
const INSPECTOR_WIDTH_KEY = 'tc_ui_v2_audio_inspector_width';
const TIMELINE_HEIGHT_KEY = 'tc_ui_v2_audio_timeline_height';
const LEFT_TAB_KEY = 'tc_ui_v2_audio_left_tab';

/** Contrats de la Vue 5 (`editing_studio_audio_ui` / `panel_resize.rs`). */
export const AUDIO_LAYOUT = {
  leftMin: 240,
  leftMax: 720,
  inspectorMin: 260,
  inspectorMax: 720,
  previewMin: 220,
  splitter: 8,
  leftRatio: 0.34,
  inspectorRatio: 0.31,
  compactBelow: 1000,
  timelineDefault: 274,
  timelineMin: 188,
  timelineMax: 520,
  timelineRatio: 0.34,
  snappingPx: 6,
  zoomMin: 0.25,
  zoomMax: 8,
} as const;

/** `ROW_HEIGHT_STEPS` — densité de la timeline Audio. */
export const AUDIO_ROW_HEIGHT_STEPS = [32, 42, 56] as const;

/** Paliers de ducking de la console : `Discret`, `Standard`, `Fort`. */
export const DUCK_PRESETS = [
  { id: 'discrete', label: 'Discret −6 dB', gain: 0.5 },
  { id: 'standard', label: 'Standard −11 dB', gain: 0.28 },
  { id: 'strong', label: 'Fort −16 dB', gain: 0.158 },
] as const;

export const LOUDNESS_TARGET_PRESETS = [
  { id: 'youtube', label: 'YouTube', targetLufs: -14, maxTruePeak: -1 },
  { id: 'podcast', label: 'Podcast', targetLufs: -16, maxTruePeak: -1 },
  { id: 'ebu_r128', label: 'EBU R128', targetLufs: -23, maxTruePeak: -1 },
] as const;

export const PEAK_HOLD_SECONDS = 1.5;

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function readStoredNumber(key: string): number | null {
  if (typeof window === 'undefined') return null;
  const raw = window.localStorage.getItem(key);
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

function readStoredTab(): AudioLeftTab {
  if (typeof window === 'undefined') return 'sources';
  const raw = window.localStorage.getItem(LEFT_TAB_KEY);
  return raw === 'audacity' ||
    raw === 'cues' ||
    raw === 'skills' ||
    raw === 'library' ||
    raw === 'voice'
    ? raw
    : 'sources';
}

// ── Conversions canoniques de la console (échelle fader −60 dB..+6 dB) ───────

export function gainToDb(gain: number): number {
  if (!Number.isFinite(gain) || gain <= 0) return -60;
  return clamp(20 * Math.log10(gain), -60, 6);
}

export function dbToGain(db: number): number {
  return clamp(10 ** (db / 20), 0.001, 2);
}

/** Position `0..1` du fader pour un gain linéaire. */
export function gainToFader(gain: number): number {
  return clamp((gainToDb(gain) + 60) / 66, 0, 1);
}

/** Gain linéaire pour une position de fader `0..1` (`[0, 2.0]`). */
export function faderToGain(position: number): number {
  return dbToGain(clamp(position, 0, 1) * 66 - 60);
}

export function formatGainDb(gain: number): string {
  const db = gainToDb(gain);
  if (gain <= 0.001) return '−∞ dB';
  return `${db >= 0 ? '+' : ''}${db.toFixed(1)} dB`;
}

export function formatGainShort(gain: number): string {
  if (gain <= 0.001) return '−∞';
  return `${gainToDb(gain) >= 0 ? '+' : ''}${gainToDb(gain).toFixed(1)}`;
}

export function formatSeconds(us: number, digits = 2): string {
  return (Math.max(0, us) / 1_000_000).toFixed(digits);
}

export function formatClock(us: number): string {
  const total = Math.max(0, us) / 1_000_000;
  const minutes = Math.floor(total / 60);
  const seconds = total - minutes * 60;
  return `${String(minutes).padStart(2, '0')}:${seconds.toFixed(2).padStart(5, '0')}`;
}

export function audioKindKey(kind: string): AudioRowKind {
  return kind === 'music' ? 'music' : kind === 'effect' ? 'effects' : 'voice';
}

export function kindLabel(kind: AudioRowKind): string {
  return kind === 'voice' ? 'Voix' : kind === 'music' ? 'Musique' : 'Effets';
}

// ── Géométrie ───────────────────────────────────────────────────────────────

export interface AudioWidths {
  left: number;
  inspector: number;
  compact: boolean;
  columnsFit: boolean;
}

export function resolveAudioWidths(
  availableWidth: number,
  leftOverride: number | null,
  inspectorOverride: number | null,
): AudioWidths {
  const layout = AUDIO_LAYOUT;
  const width = Math.max(0, availableWidth);
  const minNeeded = layout.leftMin + layout.inspectorMin + layout.previewMin + layout.splitter * 2;
  if (width < minNeeded) {
    return {
      left: Math.min(width * layout.leftRatio, layout.leftMax),
      inspector: Math.min(width * layout.inspectorRatio, layout.inspectorMax),
      compact: width < layout.compactBelow,
      columnsFit: false,
    };
  }
  const maximumLeft = clamp(
    width - layout.inspectorMin - layout.splitter * 2 - layout.previewMin,
    layout.leftMin,
    layout.leftMax,
  );
  const automaticLeft = Math.min(
    clamp(width * layout.leftRatio, layout.leftMin, layout.leftMax),
    maximumLeft,
  );
  const left = clamp(leftOverride ?? automaticLeft, layout.leftMin, maximumLeft);
  const maximumInspector = clamp(
    width - left - layout.splitter * 2 - layout.previewMin,
    layout.inspectorMin,
    layout.inspectorMax,
  );
  const automaticInspector = Math.min(
    clamp(width * layout.inspectorRatio, layout.inspectorMin, layout.inspectorMax),
    maximumInspector,
  );
  const inspector = clamp(
    inspectorOverride ?? automaticInspector,
    layout.inspectorMin,
    maximumInspector,
  );
  return { left, inspector, compact: width < layout.compactBelow, columnsFit: true };
}

export function resolveAudioTimelineHeight(
  availableHeight: number,
  override: number | null,
): number {
  const layout = AUDIO_LAYOUT;
  if (override !== null) return clamp(override, layout.timelineMin, layout.timelineMax);
  return clamp(
    availableHeight * layout.timelineRatio,
    layout.timelineMin,
    layout.timelineMax,
  );
}

export class AudioStore {
  state = $state<AudioStatePayload | null>(null);
  loading = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);

  leftTab = $state<AudioLeftTab>(readStoredTab());
  compactPanel = $state<AudioCompactPanel>('preview');

  leftWidthOverride = $state<number | null>(readStoredNumber(LEFT_WIDTH_KEY));
  inspectorWidthOverride = $state<number | null>(readStoredNumber(INSPECTOR_WIDTH_KEY));
  timelineHeightOverride = $state<number | null>(readStoredNumber(TIMELINE_HEIGHT_KEY));

  searchQuery = $state('');
  sourceFilter = $state<AudioSourceFilter>('all');
  sortBy = $state<AudioSortOption>('name');
  productionResultsOpen = $state(true);

  timelineZoom = $state(1);
  rowHeightIndex = $state(0);
  snapEnabled = $state(true);

  meter = $state<AudioMeterSnapshot | null>(null);
  meterPeaks = $state<Record<string, number>>({});
  /** `true` quand les valeurs affichées viennent d'une mesure réelle. */
  meterLive = $state(false);
  private peakTimers: Record<string, number> = {};
  private previewMeter = new PreviewAudioMeter();
  private meterTimer: number | null = null;

  silenceJob = $state<SilenceJobSnapshot | null>(null);
  silenceThresholdDb = $state(-36);
  silenceMinimumSeconds = $state(0.6);
  silenceEdgePaddingSeconds = $state(0.12);
  silenceIncluded = $state<number[]>([]);
  silenceBusy = $state(false);

  voiceProvider = $state<VoiceGeneratorProvider>('edge_tts');
  voiceMode = $state<'solo' | 'duo'>('solo');
  voiceStep = $state(1);
  voiceText = $state('');
  voiceRate = $state(0);
  voiceProfile = $state('standard');
  voiceLanguage = $state('fr');

  audacityPath = $state('');
  audacityVersion = $state<'3.7.x' | '4.x'>('4.x');
  audacityTrackId = $state('');
  audacityTrackName = $state('');
  audacityRunId = $state('');
  audacityReplaceExisting = $state(false);
  audacitySaveConfirmed = $state(false);
  audacity = $state<AudacityStatus | null>(null);
  audacityValidation = $state<AudacityValidation | null>(null);
  audacityPreview = $state<unknown>(null);
  audacityLastRun = $state<AudacityRunSummary | null>(null);
  audacityBusy = $state(false);
  audacityError = $state<string | null>(null);

  private initialized = false;
  private lastLoadedCompId = '';
  private lastLoadedRev = -1;
  private syncRefreshTimer: number | null = null;

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    app.onProjectChanged(() => {
      this.state = null;
      this.silenceJob = null;
      this.silenceIncluded = [];
      this.lastLoadedCompId = '';
      this.lastLoadedRev = -1;
      void this.refresh();
    });
    bridge.onEvent((event, payload) => {
      if (event === 'studio.composition.updated' && payload && typeof payload === 'object') {
        const msg = payload as { projectId?: string; composition?: Composition };
        const matchesProject = !msg.projectId || msg.projectId === app.activeProject.projectId;
        if (!matchesProject || this.busy || studio.timelineDragActive) return;
        const rev = msg.composition?.revision ?? -1;
        const cid = msg.composition?.composition_id ?? '';
        if (cid === this.lastLoadedCompId && rev === this.lastLoadedRev && rev >= 0) return;
        if (app.isStudio && app.studioView === 'audio_workshop') {
          if (this.syncRefreshTimer !== null) window.clearTimeout(this.syncRefreshTimer);
          this.syncRefreshTimer = window.setTimeout(() => {
            this.syncRefreshTimer = null;
            if (!this.busy && !studio.timelineDragActive) void this.refresh();
          }, 120);
        } else {
          this.lastLoadedCompId = '';
          this.lastLoadedRev = -1;
        }
      } else if (event === 'studio.audio.audacity.changed' && payload && typeof payload === 'object') {
        const change = payload as AudacityRunEvent;
        if (change.run) this.audacityLastRun = change.run;
        if (change.terminal) {
          this.audacityBusy = false;
          void this.audacityRefresh();
        }
      } else if (event === 'studio.audio.audacity.error' && payload && typeof payload === 'object') {
        const failure = payload as AudacityRunEvent;
        this.audacityBusy = false;
        this.audacityError = failure.error ?? 'Run Audacity interrompu.';
      } else if (event === 'studio.audio.meter' && payload && typeof payload === 'object') {
        this.acceptMeter(payload as AudioMeterSnapshot);
      } else if (event === 'studio.silence.changed' && payload && typeof payload === 'object') {
        this.acceptSilence(payload as SilenceJobSnapshot);
      }
    });
    if (studio.activeCompId) void this.refresh();
  }

  get composition(): Composition | null {
    return studio.activeComp;
  }

  get clips(): AudioClipFull[] {
    return (this.composition?.audio_clips ?? []) as AudioClipFull[];
  }

  get assets() {
    return this.composition?.assets ?? [];
  }

  get buses(): AudioBusGains {
    return this.state?.buses ?? { voice: 1, music: 1, effects: 1, master: 1 };
  }

  get monitor() {
    return (
      this.state?.monitor ?? {
        mono: false,
        dim: false,
        listenLevel: 1,
        listenMuted: false,
        meterAvailable: false,
      }
    );
  }

  get ducking() {
    return (
      this.state?.ducking ?? {
        targetGain: 0.28,
        attackUs: 120_000,
        releaseUs: 350_000,
        music: false,
        effects: false,
        voiceClipCount: 0,
      }
    );
  }

  get rowFlags() {
    return this.state?.rowFlags ?? null;
  }

  get projectResults(): ProjectAudioResult[] {
    return this.state?.projectResults ?? [];
  }

  get passages() {
    return this.state?.passages ?? [];
  }

  get selectedClip(): AudioClipFull | null {
    const id = studio.selectedClipId;
    if (!id) return null;
    return this.clips.find((clip) => clip.clip_id === id) ?? null;
  }

  get selectedTreatment(): AudioTreatment | null {
    const clip = this.selectedClip;
    if (!clip) return null;
    return this.treatmentFor(clip.clip_id);
  }

  treatmentFor(clipId: string): AudioTreatment {
    return (
      this.state?.treatments.find((treatment) => treatment.clip_id === clipId) ?? {
        clip_id: clipId,
        envelope: [],
        anchor: null,
        ducking: null,
        muted: false,
        solo: false,
        locked: false,
      }
    );
  }

  clipById(clipId: string): AudioClipFull | null {
    return this.clips.find((clip) => clip.clip_id === clipId) ?? null;
  }

  clipsOf(kind: AudioRowKind): AudioClipFull[] {
    return this.clips.filter((clip) => audioKindKey(clip.kind) === kind);
  }

  get voiceClips(): AudioClipFull[] {
    return this.clipsOf('voice');
  }

  get musicClips(): AudioClipFull[] {
    return this.clipsOf('music');
  }

  get effectClips(): AudioClipFull[] {
    return this.clipsOf('effects');
  }

  get candidateClips(): AudioClipFull[] {
    return this.clips.filter(
      (clip) => clip.voiceover_generation?.status === 'candidate',
    );
  }

  get durationUs(): number {
    const composition = this.composition;
    const clipEnd = this.clips.reduce(
      (max, clip) => Math.max(max, clip.start_us + clip.duration_us),
      0,
    );
    const compositionEnd = composition
      ? Math.max(
          ...composition.video_clips.map((clip) => clip.start_us + clip.duration_us),
          ...composition.image_clips.map((clip) => clip.start_us + clip.duration_us),
          ...composition.text_clips.map((clip) => clip.start_us + clip.duration_us),
          clipEnd,
        )
      : clipEnd;
    return Math.max(1_000_000, compositionEnd);
  }

  get zoomPxPerSecond(): number {
    return 40 * this.timelineZoom;
  }

  setLeftTab(tab: AudioLeftTab): void {
    this.leftTab = tab;
    if (typeof window !== 'undefined') window.localStorage.setItem(LEFT_TAB_KEY, tab);
  }

  setColumnWidths(left: number | null, inspector: number | null): void {
    this.leftWidthOverride = left;
    this.inspectorWidthOverride = inspector;
    if (typeof window === 'undefined') return;
    if (left === null) window.localStorage.removeItem(LEFT_WIDTH_KEY);
    else window.localStorage.setItem(LEFT_WIDTH_KEY, String(Math.round(left)));
    if (inspector === null) window.localStorage.removeItem(INSPECTOR_WIDTH_KEY);
    else window.localStorage.setItem(INSPECTOR_WIDTH_KEY, String(Math.round(inspector)));
  }

  setTimelineHeight(height: number | null): void {
    this.timelineHeightOverride = height;
    if (typeof window === 'undefined') return;
    if (height === null) window.localStorage.removeItem(TIMELINE_HEIGHT_KEY);
    else window.localStorage.setItem(TIMELINE_HEIGHT_KEY, String(Math.round(height)));
  }

  setZoom(zoom: number): void {
    this.timelineZoom = clamp(zoom, AUDIO_LAYOUT.zoomMin, AUDIO_LAYOUT.zoomMax);
  }

  cycleRowHeight(): void {
    this.rowHeightIndex = (this.rowHeightIndex + 1) % AUDIO_ROW_HEIGHT_STEPS.length;
  }

  get rowHeight(): number {
    return AUDIO_ROW_HEIGHT_STEPS[this.rowHeightIndex];
  }

  selectClip(clipId: string | null): void {
    if (clipId) studio.selectClip(clipId);
  }

  seek(us: number): void {
    studio.seek(Math.max(0, Math.round(us)));
  }

  // ── Liaison Audacity (registre de scripts agents, sans egui) ──────────────

  /** Entrées déclarées par le script, hors `projectId`/`projectTitle` injectés
   *  par le pont depuis le registre Desktop. */
  private audacityInputs(scriptId: string): Record<string, string> {
    const inputs: Record<string, string> = {};
    if (scriptId === 'audacity.projects' || scriptId === 'audacity.link-status') return inputs;
    if (scriptId === 'audacity.run-files') {
      inputs.runId = this.audacityRunId.trim();
      return inputs;
    }
    inputs.projectPath = this.audacityPath.trim();
    inputs.appVersion = this.audacityVersion;
    if (scriptId === 'audacity.link-save') {
      inputs.trackId = this.audacityTrackId.trim();
      inputs.trackName = this.audacityTrackName.trim();
      inputs.replaceExisting = this.audacityReplaceExisting ? 'true' : 'false';
      const fingerprint = this.audacity?.linkedFingerprint;
      if (fingerprint) inputs.expectedCurrentFingerprint = fingerprint;
    }
    return inputs;
  }

  async audacityRefresh(): Promise<void> {
    this.audacityBusy = true;
    this.audacityError = null;
    try {
      const res = await bridge.call<AudacityStatus>('studio.audio.audacity.status', {
        projectId: app.activeProject.projectId,
      });
      this.audacity = res;
      if (res.linkedPath && !this.audacityPath) this.audacityPath = res.linkedPath;
    } catch (err) {
      this.audacityError =
        err instanceof Error ? err.message : 'Liaison Audacity indisponible.';
    } finally {
      this.audacityBusy = false;
    }
  }

  async audacityValidate(): Promise<void> {
    const projectPath = this.audacityPath.trim();
    if (!projectPath) {
      this.audacityError = 'Choisis un fichier .aup3.';
      return;
    }
    this.audacityBusy = true;
    this.audacityError = null;
    try {
      const res = await bridge.call<AudacityValidation>('studio.audio.audacity.validate', {
        projectId: app.activeProject.projectId,
        projectPath,
      });
      this.audacityValidation = res;
      if (!res.valid && res.error) this.audacityError = res.error;
    } catch (err) {
      this.audacityValidation = null;
      this.audacityError = err instanceof Error ? err.message : 'Fichier refusé.';
    } finally {
      this.audacityBusy = false;
    }
  }

  async audacityPlan(scriptId: string): Promise<void> {
    this.audacityBusy = true;
    this.audacityError = null;
    this.audacityPreview = null;
    try {
      const res = await bridge.call<AudacityPlanResponse>('studio.audio.audacity.plan', {
        projectId: app.activeProject.projectId,
        scriptId,
        projectPath: this.audacityPath.trim() || undefined,
        inputs: this.audacityInputs(scriptId),
      });
      this.audacityPreview = res.plan;
    } catch (err) {
      this.audacityError = err instanceof Error ? err.message : 'Précontrôle refusé.';
    } finally {
      this.audacityBusy = false;
    }
  }

  async audacityRun(scriptId: string, confirm = false): Promise<void> {
    this.audacityBusy = true;
    this.audacityError = null;
    try {
      const res = await bridge.call<AudacityRunStarted>('studio.audio.audacity.run', {
        projectId: app.activeProject.projectId,
        scriptId,
        projectPath: this.audacityPath.trim() || undefined,
        inputs: this.audacityInputs(scriptId),
        confirm,
      });
      this.audacityLastRun = res.run;
      if (scriptId === 'audacity.link-status' || scriptId === 'audacity.project-info') {
        await this.audacityRefresh();
      }
    } catch (err) {
      this.audacityBusy = false;
      this.audacityError = err instanceof Error ? err.message : 'Action Audacity refusée.';
    }
  }

  acceptMeter(snapshot: AudioMeterSnapshot): void {
    this.meter = snapshot;
    if (!snapshot.available) return;
    const next: Record<string, number> = { ...this.meterPeaks };
    const buses: Array<[string, number]> = [
      ['voice', Math.max(snapshot.voice?.peakLeft ?? 0, snapshot.voice?.peakRight ?? 0)],
      ['music', Math.max(snapshot.music?.peakLeft ?? 0, snapshot.music?.peakRight ?? 0)],
      ['effects', Math.max(snapshot.effects?.peakLeft ?? 0, snapshot.effects?.peakRight ?? 0)],
      ['master', Math.max(snapshot.master?.peakLeft ?? 0, snapshot.master?.peakRight ?? 0)],
    ];
    for (const [bus, peak] of buses) {
      if (peak >= (next[bus] ?? 0)) {
        next[bus] = peak;
        if (this.peakTimers[bus]) window.clearTimeout(this.peakTimers[bus]);
        this.peakTimers[bus] = window.setTimeout(() => {
          this.meterPeaks = { ...this.meterPeaks, [bus]: 0 };
        }, PEAK_HOLD_SECONDS * 1000);
      }
    }
    this.meterPeaks = next;
  }

  /**
   * Mesure le mix réellement entendu dans l'aperçu (Web Audio).
   *
   * `studio.audio.meter` reste indisponible dans le processus UI v2 (pas de
   * moteur natif) : cette source est donc la seule mesure réelle disponible,
   * et elle ne produit rien hors lecture.
   */
  startPreviewMeter(root?: ParentNode): void {
    if (typeof window === 'undefined') return;
    const scope = root ?? document.querySelector('.stage-viewport') ?? document;
    const attached = this.previewMeter.attach(scope);
    if (attached === 0) return;
    if (this.meterTimer !== null) window.clearInterval(this.meterTimer);
    this.meterTimer = window.setInterval(() => this.publishPreviewMeter(), 50);
  }

  stopPreviewMeter(): void {
    if (this.meterTimer !== null && typeof window !== 'undefined') {
      window.clearInterval(this.meterTimer);
    }
    this.meterTimer = null;
    this.previewMeter.detach();
    this.meterLive = false;
    this.meter = {
      available: false,
      momentaryLufs: null,
      shortTermLufs: null,
      integratedLufs: null,
      loudnessRangeLu: null,
      truePeakDbtp: null,
      phaseCorrelation: null,
      master: undefined,
    };
  }

  private publishPreviewMeter(): void {
    const reading = this.previewMeter.reading();
    if (!reading) return;
    this.meterLive = true;
    // Les bus Voix / Musique / Effets ne sont pas séparables dans le média
    // d'aperçu : ils restent non mesurés (« — ») plutôt que simulés.
    this.acceptMeter({
      available: true,
      momentaryLufs: reading.momentaryLufs,
      shortTermLufs: reading.shortTermLufs,
      integratedLufs: reading.integratedLufs,
      loudnessRangeLu: null,
      truePeakDbtp: null,
      phaseCorrelation: reading.phaseCorrelation,
      master: {
        peakLeft: reading.peakLeft,
        peakRight: reading.peakRight,
        rms: reading.rms,
      },
    });
  }

  async refresh(): Promise<void> {
    const compositionId = studio.activeCompId;
    if (!compositionId) {
      this.state = null;
      return;
    }
    this.loading = true;
    this.error = null;
    try {
      const res = await bridge.call<AudioStateResponse>('studio.audio.state', {
        projectId: app.activeProject.projectId,
        compositionId,
      });
      if (res.composition) {
        this.lastLoadedCompId = res.composition.composition_id;
        this.lastLoadedRev = res.composition.revision;
        studio.replaceComposition(res.composition);
      }
      if (res.audioState) this.state = res.audioState;
    } catch (err) {
      this.error =
        err instanceof Error ? err.message : 'Chargement de l’atelier Audio impossible.';
    } finally {
      this.loading = false;
    }
  }

  private async mutate<T extends { composition?: Composition; audioState?: AudioStatePayload }>(
    method: string,
    params: Record<string, unknown>,
    label?: string,
  ): Promise<T | null> {
    const composition = this.composition;
    if (!composition) {
      app.notify('error', 'Ouvre un montage pour modifier l’audio.');
      return null;
    }
    this.busy = true;
    this.error = null;
    studio.pushUndo();
    try {
      const res = await bridge.call<T>(method, {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        ...params,
      });
      if (res.composition) {
        this.lastLoadedCompId = res.composition.composition_id;
        this.lastLoadedRev = res.composition.revision;
        studio.replaceComposition(res.composition);
      }
      if (res.audioState) this.state = res.audioState;
      if (label) app.notify('success', label);
      return res;
    } catch (err) {
      studio.dropUndo();
      const message = err instanceof Error ? err.message : 'Modification audio refusée.';
      this.error = message;
      app.notify('error', message);
      return null;
    } finally {
      this.busy = false;
    }
  }

  async setBusGain(bus: AudioBusId, gain: number): Promise<void> {
    const composition = this.composition;
    if (!composition) return;
    this.busy = true;
    studio.pushUndo();
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.apply', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        operations: [{ action: 'set_audio_bus_gain', bus, gain }],
      });
      if (res.composition) studio.replaceComposition(res.composition);
      await this.refresh();
    } catch (err) {
      studio.dropUndo();
      app.notify('error', err instanceof Error ? err.message : 'Gain du bus refusé.');
    } finally {
      this.busy = false;
    }
  }

  async setMonitor(patch: Partial<{ mono: boolean; dim: boolean; listenLevel: number; listenMuted: boolean }>): Promise<void> {
    try {
      const monitor = await bridge.call<AudioStatePayload['monitor']>('studio.audio.monitor', {
        projectId: app.activeProject.projectId,
        ...patch,
      });
      if (this.state) this.state = { ...this.state, monitor };
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Monitoring indisponible.');
    }
  }

  async duckTrack(kind: 'music' | 'effects', enabled: boolean, targetGain?: number): Promise<void> {
    await this.mutate(
      'studio.audio.duck_track',
      { kind, enabled, targetGain },
      enabled ? 'Ducking activé.' : 'Ducking coupé.',
    );
  }

  async setTrackFlags(
    kind: AudioRowKind,
    flags: { muted?: boolean; solo?: boolean; locked?: boolean },
  ): Promise<void> {
    await this.mutate('studio.audio.track_flags', { kind, ...flags });
  }

  async updateClip(
    clipId: string,
    patch: Partial<{
      gain: number;
      fadeInUs: number;
      fadeOutUs: number;
      startUs: number;
      sourceInUs: number;
      durationUs: number;
      kind: AudioTrackKind | AudioRowKind;
      envelope: GainPoint[];
      addEnvelopeAtUs: number;
      anchor: AudioAnchor | null;
    }>,
  ): Promise<boolean> {
    const res = await this.mutate('studio.audio.clip_update', { clipId, ...patch });
    return res !== null;
  }

  async candidateAction(
    clipId: string,
    action: 'validate' | 'reject' | 'solo_toggle',
  ): Promise<void> {
    const label =
      action === 'validate'
        ? 'Prise validée.'
        : action === 'reject'
          ? 'Prise rejetée.'
          : 'Solo Voix basculé.';
    const res = await this.mutate('studio.audio.candidate_action', { clipId, action }, label);
    if (res && action === 'reject') studio.selectClip(null);
  }

  async refreshProjectResults(): Promise<void> {
    try {
      const res = await bridge.call<{ projectResults: ProjectAudioResult[] }>(
        'studio.audio.project_results_refresh',
        { projectId: app.activeProject.projectId },
      );
      if (this.state) this.state = { ...this.state, projectResults: res.projectResults };
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Rendus audio indisponibles.');
    }
  }

  async reviewProjectResult(
    result: ProjectAudioResult,
    decision: 'pending' | 'approved' | 'rejected',
  ): Promise<void> {
    const composition = this.composition;
    if (!composition) return;
    try {
      const res = await bridge.call<{ projectResults: ProjectAudioResult[] }>(
        'studio.audio.project_result_review',
        {
          projectId: app.activeProject.projectId,
          compositionId: composition.composition_id,
          requestId: result.requestId,
          decision,
        },
      );
      if (this.state) this.state = { ...this.state, projectResults: res.projectResults };
      app.notify('success', 'Décision de revue enregistrée.');
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Décision refusée.');
    }
  }

  // ── Pauses, silences & rythme vocal (`studio.silence.*`) ───────────────────

  acceptSilence(snapshot: SilenceJobSnapshot): void {
    if (this.silenceJob && snapshot.jobId !== this.silenceJob.jobId) return;
    this.silenceJob = snapshot;
    if (snapshot.status === 'ready') {
      this.silenceIncluded = snapshot.ranges.map((_, index) => index);
    }
  }

  async analyzeSilence(clipId: string): Promise<void> {
    const composition = this.composition;
    if (!composition) return;
    this.silenceBusy = true;
    try {
      const snapshot = await bridge.call<SilenceJobSnapshot>('studio.silence.analyze', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        clipId,
        thresholdDb: this.silenceThresholdDb,
        minimumSilenceSeconds: this.silenceMinimumSeconds,
        edgePaddingSeconds: this.silenceEdgePaddingSeconds,
      });
      this.silenceJob = snapshot;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Analyse des silences impossible.');
    } finally {
      this.silenceBusy = false;
    }
  }

  async updateSilenceSelection(included: number[]): Promise<void> {
    if (!this.silenceJob) return;
    this.silenceIncluded = included;
    try {
      const snapshot = await bridge.call<SilenceJobSnapshot>('studio.silence.status', {
        projectId: app.activeProject.projectId,
        jobId: this.silenceJob.jobId,
        includedIndices: included,
      });
      this.silenceJob = snapshot;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Sélection impossible.');
    }
  }

  async cancelSilence(): Promise<void> {
    if (!this.silenceJob) return;
    try {
      const snapshot = await bridge.call<SilenceJobSnapshot>('studio.silence.cancel', {
        projectId: app.activeProject.projectId,
        jobId: this.silenceJob.jobId,
      });
      this.silenceJob = snapshot;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Annulation impossible.');
    }
  }

  async applySilence(confirmFullClip: boolean): Promise<void> {
    if (!this.silenceJob) return;
    this.silenceBusy = true;
    try {
      await bridge.call<SilenceJobSnapshot>('studio.silence.apply', {
        projectId: app.activeProject.projectId,
        jobId: this.silenceJob.jobId,
        includedIndices: this.silenceIncluded,
        confirmFullClip,
      });
      app.notify('success', 'Coupes de silence appliquées.');
      this.silenceJob = null;
      await this.refresh();
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Application refusée.');
    } finally {
      this.silenceBusy = false;
    }
  }

  // ── Filtrage de la liste des sources ──────────────────────────────────────

  get visibleClips(): AudioClipFull[] {
    const query = this.searchQuery.trim().toLowerCase();
    let list = this.clips;
    if (this.sourceFilter === 'voice') list = list.filter((c) => audioKindKey(c.kind) === 'voice');
    else if (this.sourceFilter === 'music')
      list = list.filter((c) => audioKindKey(c.kind) === 'music');
    else if (this.sourceFilter === 'effects')
      list = list.filter((c) => audioKindKey(c.kind) === 'effects');
    if (query) {
      list = list.filter((clip) => {
        const asset = this.assets.find((item) => item.asset_id === clip.asset_id);
        return (asset?.name ?? clip.clip_id).toLowerCase().includes(query);
      });
    }
    const sorted = [...list];
    sorted.sort((a, b) => {
      if (this.sortBy === 'duration') return b.duration_us - a.duration_us;
      if (this.sortBy === 'type')
        return audioKindKey(a.kind).localeCompare(audioKindKey(b.kind));
      const nameA = this.assets.find((item) => item.asset_id === a.asset_id)?.name ?? a.clip_id;
      const nameB = this.assets.find((item) => item.asset_id === b.asset_id)?.name ?? b.clip_id;
      return nameA.localeCompare(nameB);
    });
    return sorted;
  }

  get sourceCounts(): Record<AudioSourceFilter, number> {
    return {
      all: this.clips.length,
      voice: this.voiceClips.length,
      music: this.musicClips.length,
      effects: this.effectClips.length,
    };
  }

  waveformUrl(clip: AudioClipFull): string {
    const asset = this.assets.find((item) => item.asset_id === clip.asset_id);
    return asset?.waveform_path ? bridge.mediaUrl(asset.waveform_path) : '';
  }

  mediaUrlForResult(result: ProjectAudioResult): string {
    return result.localPath ? bridge.mediaUrl(result.localPath) : '';
  }
}

export const audio = new AudioStore();
