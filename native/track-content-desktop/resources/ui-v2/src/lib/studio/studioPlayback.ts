import { audioEngine } from '../audioEngine';
import { timelineViewport } from './timelineViewport.svelte';

export const PREVIEW_VOLUME_STORAGE_KEY = 'tc_ui_v2_preview_volume';

export type LoopMode = 'off' | 'all' | 'work_area';
export type TimecodeDisplayMode = 'timecode' | 'frames';
export type PreviewQuality = 'full' | 'half' | 'quarter';

export interface StudioPlaybackHost {
  playheadUs: number;
  playing: boolean;
  montageSoloMuted: boolean;
  playbackRate: number;
  playbackSeekNonce: number;
  loopMode: LoopMode;
  masterVolume: number;
  monitorMono: boolean;
  monitorDim: boolean;
  timecodeDisplayMode: TimecodeDisplayMode;
  readonly timelineDragActive?: boolean;
  readonly durationUs: number;
  readonly workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null };
  readonly activeComp: { fps_num: number; fps_den: number } | null;
}

export function readStoredPreviewVolume(): number {
  if (typeof window === 'undefined') return 1;
  try {
    const raw = window.localStorage.getItem(PREVIEW_VOLUME_STORAGE_KEY);
    if (raw === null) return 1;
    const parsed = Number(raw);
    return Number.isFinite(parsed) ? Math.max(0, Math.min(1, parsed)) : 1;
  } catch {
    return 1;
  }
}

export function writeStoredPreviewVolume(volume: number): void {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(PREVIEW_VOLUME_STORAGE_KEY, String(volume));
  } catch {
    // ignore storage errors
  }
}

export function hasActiveWorkArea(workArea: { inUs: number | null; outUs: number | null }): boolean {
  return workArea.inUs !== null && workArea.outUs !== null && workArea.outUs > workArea.inUs;
}

export class StudioPlaybackController {
  private playbackRaf: number | null = null;
  private playbackLastTs: number | null = null;
  private reverseRaf: number | null = null;
  private reverseRate = 1;

  stopReverse(): void {
    if (this.reverseRaf !== null) {
      window.cancelAnimationFrame(this.reverseRaf);
      this.reverseRaf = null;
    }
    this.reverseRate = 1;
  }

  setPlaybackRate(host: StudioPlaybackHost, rate: number): void {
    host.playbackRate = Math.max(0.25, Math.min(4, Number.isFinite(rate) ? rate : 1));
    host.playbackSeekNonce += 1;
  }

  cycleLoopMode(host: StudioPlaybackHost): void {
    if (host.loopMode === 'off') {
      host.loopMode = 'all';
    } else if (host.loopMode === 'all') {
      host.loopMode = hasActiveWorkArea(host.workArea) ? 'work_area' : 'off';
    } else {
      host.loopMode = 'off';
    }
  }

  setMasterVolume(host: StudioPlaybackHost, vol: number): void {
    const clamped = Math.max(0, Math.min(1, Number.isFinite(vol) ? vol : 1));
    host.masterVolume = clamped;
    writeStoredPreviewVolume(clamped);
    if (clamped > 0 && host.montageSoloMuted) {
      host.montageSoloMuted = false;
      audioEngine.setMasterMuted(false);
    }
    audioEngine.setMasterVolume(clamped);
  }

  toggleMasterMuted(host: StudioPlaybackHost): void {
    host.montageSoloMuted = !host.montageSoloMuted;
    audioEngine.setMasterMuted(host.montageSoloMuted);
  }

  toggleMonitorMono(host: StudioPlaybackHost): void {
    host.monitorMono = !host.monitorMono;
    audioEngine.setMonitorMono(host.monitorMono);
  }

  toggleMonitorDim(host: StudioPlaybackHost): void {
    host.monitorDim = !host.monitorDim;
    audioEngine.setMonitorDim(host.monitorDim);
  }

  toggleTimecodeDisplayMode(host: StudioPlaybackHost): void {
    host.timecodeDisplayMode = host.timecodeDisplayMode === 'timecode' ? 'frames' : 'timecode';
  }

  shuttleForward(host: StudioPlaybackHost): void {
    this.stopReverse();
    if (!host.playing) {
      host.playbackRate = 1;
      this.play(host);
      return;
    }
    if (host.playbackRate < 1.5) host.playbackRate = 1.5;
    else if (host.playbackRate < 2) host.playbackRate = 2;
    host.playbackSeekNonce += 1;
  }

  shuttleStop(host: StudioPlaybackHost): void {
    this.pause(host);
    host.playbackRate = 1;
    this.stopReverse();
  }

  shuttleReverse(host: StudioPlaybackHost): void {
    if (host.playing) this.pause(host);
    if (this.reverseRaf !== null) {
      this.reverseRate = 2;
      return;
    }
    this.reverseRate = 1;
    let lastTs = performance.now();
    const tickRev = (now: number) => {
      const dtMs = Math.min(100, Math.max(0, now - lastTs));
      lastTs = now;
      const next = Math.max(0, host.playheadUs - dtMs * 1000 * this.reverseRate);
      host.playheadUs = next;
      if (next <= 0) {
        this.stopReverse();
        return;
      }
      this.reverseRaf = window.requestAnimationFrame(tickRev);
    };
    this.reverseRaf = window.requestAnimationFrame(tickRev);
  }

  togglePlay(host: StudioPlaybackHost): void {
    if (host.playing) this.pause(host);
    else this.play(host);
  }

  play(host: StudioPlaybackHost): void {
    this.stopReverse();
    if (this.playbackRaf !== null) {
      window.cancelAnimationFrame(this.playbackRaf);
      this.playbackRaf = null;
    }
    const workLoop = host.loopMode === 'work_area' && hasActiveWorkArea(host.workArea);
    const limit = host.durationUs > 0 ? host.durationUs : 10_000_000;
    if (workLoop) {
      const inUs = host.workArea.inUs!;
      const outUs = host.workArea.outUs!;
      if (host.playheadUs < inUs || host.playheadUs >= outUs) {
        host.playheadUs = inUs;
        host.playbackSeekNonce += 1;
      }
    } else if (host.playheadUs >= limit) {
      host.playheadUs = 0;
      host.playbackSeekNonce += 1;
    }
    host.playing = true;
    this.playbackLastTs = null;
    const tick = (now: number) => {
      if (!host.playing) return;
      const rate = Number.isFinite(host.playbackRate) && host.playbackRate > 0 ? host.playbackRate : 1;
      const dtMs =
        this.playbackLastTs === null
          ? 16.67
          : Math.min(100, Math.max(0, now - this.playbackLastTs));
      this.playbackLastTs = now;
      const baseUs = Number.isFinite(host.playheadUs) ? host.playheadUs : 0;
      const next = baseUs + dtMs * 1000 * rate;
      const curLimit = host.durationUs > 0 ? host.durationUs : 10_000_000;
      const liveWorkLoop = host.loopMode === 'work_area' && hasActiveWorkArea(host.workArea);
      if (liveWorkLoop && next >= host.workArea.outUs!) {
        host.playheadUs = host.workArea.inUs!;
        host.playbackSeekNonce += 1;
      } else if (next >= curLimit) {
        if (host.loopMode === 'all') {
          host.playheadUs = 0;
          host.playbackSeekNonce += 1;
        } else {
          host.playheadUs = curLimit;
          this.pause(host);
          return;
        }
      } else {
        host.playheadUs = next;
      }
      timelineViewport.ensurePlayheadVisibleOnPlayback(
        host.playheadUs,
        Boolean(host.timelineDragActive),
      );
      this.playbackRaf = window.requestAnimationFrame(tick);
    };
    this.playbackRaf = window.requestAnimationFrame(tick);
  }

  pause(host: StudioPlaybackHost): void {
    host.playing = false;
    this.playbackLastTs = null;
    if (this.playbackRaf !== null) {
      window.cancelAnimationFrame(this.playbackRaf);
      this.playbackRaf = null;
    }
    this.stopReverse();
    audioEngine.stopAll();
  }

  stop(host: StudioPlaybackHost): void {
    this.pause(host);
    host.playheadUs = 0;
    host.playbackSeekNonce += 1;
  }

  stepFrame(host: StudioPlaybackHost, delta: number): void {
    this.pause(host);
    const c = host.activeComp;
    const fps = c && c.fps_den > 0 ? c.fps_num / c.fps_den : 30;
    const frameUs = Math.round(1_000_000 / Math.max(1, fps));
    host.playheadUs = Math.max(0, host.playheadUs + delta * frameUs);
    host.playbackSeekNonce += 1;
  }

  seek(host: StudioPlaybackHost, us: number): void {
    this.stopReverse();
    host.playheadUs = Math.max(0, Math.round(us));
    host.playbackSeekNonce += 1;
  }
}
