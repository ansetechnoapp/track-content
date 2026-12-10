export interface AudioClipPlaybackSpec {
  id: string;
  assetId: string;
  url: string;
  startUs: number;
  endUs: number;
  sourceStartUs?: number;
  gainDb?: number;
  fadeInUs?: number;
  fadeOutUs?: number;
  muted?: boolean;
  bus?: 'voice' | 'music' | 'effects';
}

class AudioEngine {
  private ctx: AudioContext | null = null;
  private busAnalysers: Record<'voice' | 'music' | 'effects', AnalyserNode | null> = {
    voice: null,
    music: null,
    effects: null,
  };
  private masterMonoNode: GainNode | null = null;
  private masterGainNode: GainNode | null = null;
  private masterAnalyser: AnalyserNode | null = null;

  private masterVolume = 1;
  private masterMuted = false;
  private monitorDim = false;
  private monitorMono = false;

  private buffers = new Map<string, AudioBuffer>();
  private inFlightPreloads = new Map<string, Promise<AudioBuffer | null>>();
  private streamingUrls = new Set<string>();
  private activeSources = new Map<string, { source: AudioBufferSourceNode; gain: GainNode }>();
  private activeElements = new Map<string, { el: HTMLAudioElement; baseGain: number }>();
  private streamTimers = new Set<number>();
  private isPlaying = false;
  private lastPlayheadUs = 0;
  private syncGeneration = 0;
  private lastFingerprint = '';
  private lastSeekNonce = -1;

  private applyMasterGain(): void {
    const effectiveGain = this.masterMuted ? 0 : this.masterVolume * (this.monitorDim ? 0.2512 : 1.0);
    if (this.masterGainNode && this.ctx) {
      this.masterGainNode.gain.setValueAtTime(effectiveGain, this.ctx.currentTime);
    }
    for (const [, entry] of this.activeElements) {
      entry.el.muted = this.masterMuted;
      entry.el.volume = Math.max(0, Math.min(1, entry.baseGain * effectiveGain));
    }
  }

  private applyMasterMono(): void {
    if (!this.masterMonoNode) return;
    if (this.monitorMono) {
      this.masterMonoNode.channelCount = 1;
      this.masterMonoNode.channelCountMode = 'explicit';
      this.masterMonoNode.channelInterpretation = 'speakers';
    } else {
      this.masterMonoNode.channelCount = 2;
      this.masterMonoNode.channelCountMode = 'max';
      this.masterMonoNode.channelInterpretation = 'speakers';
    }
  }

  private ensureContext(): AudioContext {
    if (!this.ctx) {
      this.ctx = new AudioContext();
      this.masterMonoNode = this.ctx.createGain();
      this.applyMasterMono();

      this.masterGainNode = this.ctx.createGain();
      this.applyMasterGain();

      this.masterAnalyser = this.ctx.createAnalyser();
      this.masterAnalyser.fftSize = 256;

      this.masterMonoNode.connect(this.masterGainNode);
      this.masterGainNode.connect(this.masterAnalyser);
      this.masterAnalyser.connect(this.ctx.destination);

      (['voice', 'music', 'effects'] as const).forEach((bus) => {
        if (!this.ctx || !this.masterMonoNode) return;
        const analyser = this.ctx.createAnalyser();
        analyser.fftSize = 256;
        analyser.connect(this.masterMonoNode);
        this.busAnalysers[bus] = analyser;
      });
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume();
    }
    return this.ctx;
  }

  setMasterVolume(volume: number): void {
    this.masterVolume = Math.max(0, Math.min(1, Number.isFinite(volume) ? volume : 1));
    this.applyMasterGain();
  }

  setMasterMuted(muted: boolean): void {
    this.masterMuted = Boolean(muted);
    this.applyMasterGain();
  }

  setMonitorDim(dim: boolean): void {
    this.monitorDim = Boolean(dim);
    this.applyMasterGain();
  }

  setMonitorMono(mono: boolean): void {
    this.monitorMono = Boolean(mono);
    this.applyMasterMono();
  }

  getMasterLevel(): number {
    if (!this.masterAnalyser || !this.isPlaying) return 0;
    const data = new Uint8Array(this.masterAnalyser.frequencyBinCount);
    this.masterAnalyser.getByteTimeDomainData(data);
    let peak = 0;
    for (let i = 0; i < data.length; i++) {
      const v = Math.abs((data[i] - 128) / 128);
      if (v > peak) peak = v;
    }
    return Math.min(1, peak);
  }

  async preload(url: string): Promise<AudioBuffer | null> {
    if (this.buffers.has(url)) return this.buffers.get(url) ?? null;
    if (this.streamingUrls.has(url)) return null;
    const inflight = this.inFlightPreloads.get(url);
    if (inflight) return inflight;

    const task = (async () => {
      try {
        const ctx = this.ensureContext();
        const res = await fetch(url);
        if (res.status === 206) {
          this.streamingUrls.add(url);
          return null;
        }
        if (!res.ok) return null;
        const arr = await res.arrayBuffer();
        try {
          const decoded = await ctx.decodeAudioData(arr);
          this.buffers.set(url, decoded);
          return decoded;
        } catch {
          this.streamingUrls.add(url);
          return null;
        }
      } catch {
        return null;
      } finally {
        this.inFlightPreloads.delete(url);
      }
    })();

    this.inFlightPreloads.set(url, task);
    return task;
  }

  stopAll(): void {
    this.syncGeneration += 1;
    for (const timerId of this.streamTimers) {
      window.clearTimeout(timerId);
    }
    this.streamTimers.clear();
    for (const [, entry] of this.activeElements) {
      try {
        entry.el.pause();
        entry.el.removeAttribute('src');
        entry.el.load();
      } catch {
        // ignore
      }
    }
    this.activeElements.clear();
    for (const [, entry] of this.activeSources) {
      try {
        entry.source.stop();
        entry.source.disconnect();
        entry.gain.disconnect();
      } catch {
        // ignore already stopped
      }
    }
    this.activeSources.clear();
    this.isPlaying = false;
    this.lastFingerprint = '';
  }

  async sync(
    playheadUs: number,
    playing: boolean,
    clips: AudioClipPlaybackSpec[],
    playbackRate = 1.0,
    seekNonce = 0,
  ): Promise<void> {
    if (!playing) {
      if (this.isPlaying) this.stopAll();
      this.lastPlayheadUs = playheadUs;
      this.lastSeekNonce = seekNonce;
      return;
    }

    const safeRate = Math.max(0.25, Math.min(4.0, playbackRate || 1.0));
    const fingerprint = `${safeRate.toFixed(2)}|` + clips
      .filter((c) => !c.muted)
      .map((c) => `${c.id}:${c.url}:${c.startUs}:${c.endUs}:${c.sourceStartUs ?? 0}:${c.gainDb ?? 0}:${c.fadeInUs ?? 0}:${c.fadeOutUs ?? 0}:${c.bus ?? 'music'}`)
      .join(';');

    const seekChanged = seekNonce !== this.lastSeekNonce;
    const jumped = seekChanged || Math.abs(playheadUs - this.lastPlayheadUs) > 400_000 * Math.max(1, safeRate);
    const needsReschedule = !this.isPlaying || jumped || fingerprint !== this.lastFingerprint;

    this.lastPlayheadUs = playheadUs;
    this.lastSeekNonce = seekNonce;

    if (!needsReschedule) return;

    this.stopAll();
    const gen = ++this.syncGeneration;
    this.isPlaying = true;
    this.lastFingerprint = fingerprint;
    this.lastSeekNonce = seekNonce;

    const ctx = this.ensureContext();
    const activeClips = clips.filter((c) => !c.muted && c.endUs > playheadUs);
    const settled = await Promise.allSettled(activeClips.map((c) => this.preload(c.url)));

    if (gen !== this.syncGeneration || !this.isPlaying) return;

    for (let i = 0; i < activeClips.length; i++) {
      const clip = activeClips[i];
      const result = settled[i];
      const buffer = result.status === 'fulfilled' ? result.value : null;
      if (!buffer) {
        const startMediaUs = Math.max(playheadUs, clip.startUs);
        const offsetSec = Math.max(
          0,
          (startMediaUs - clip.startUs + (clip.sourceStartUs ?? 0)) / 1_000_000,
        );
        const delaySec = Math.max(0, (clip.startUs - playheadUs) / 1_000_000 / safeRate);
        const remainingTimelineSec = Math.max(0.01, (clip.endUs - startMediaUs) / 1_000_000);
        const realPlayDurationSec = remainingTimelineSec / safeRate;
        const baseGain = Math.max(0, Math.min(1, Math.pow(10, (clip.gainDb ?? 0) / 20)));
        const effectiveMaster = this.masterMuted
          ? 0
          : this.masterVolume * (this.monitorDim ? 0.2512 : 1.0);
        const el = new Audio();
        el.preload = 'auto';
        el.src = clip.url;
        el.playbackRate = safeRate;
        el.muted = this.masterMuted || Boolean(clip.muted);
        el.volume = Math.max(0, Math.min(1, baseGain * effectiveMaster));
        this.activeElements.set(clip.id, { el, baseGain });

        const scheduleStop = () => {
          const stopTimerId = window.setTimeout(() => {
            this.streamTimers.delete(stopTimerId);
            if (gen !== this.syncGeneration) return;
            try {
              el.pause();
            } catch {
              // ignore
            }
            const current = this.activeElements.get(clip.id);
            if (current?.el === el) {
              this.activeElements.delete(clip.id);
            }
          }, realPlayDurationSec * 1000);
          this.streamTimers.add(stopTimerId);
        };

        const startElement = () => {
          if (gen !== this.syncGeneration || !this.isPlaying) return;
          const seekAndPlay = () => {
            if (gen !== this.syncGeneration || !this.isPlaying) return;
            try {
              if (offsetSec > 0 && Number.isFinite(offsetSec)) {
                if (Number.isFinite(el.duration) && offsetSec >= el.duration) {
                  return;
                }
                el.currentTime = offsetSec;
              }
            } catch {
              // ignore seek error
            }
            void el.play().catch(() => undefined);
            scheduleStop();
          };
          if (offsetSec > 0 && el.readyState < 1) {
            el.addEventListener('loadedmetadata', seekAndPlay, { once: true });
          } else {
            seekAndPlay();
          }
        };

        if (delaySec === 0) {
          startElement();
        } else {
          const timerId = window.setTimeout(() => {
            this.streamTimers.delete(timerId);
            startElement();
          }, delaySec * 1000);
          this.streamTimers.add(timerId);
        }
        continue;
      }

      const startMediaUs = Math.max(playheadUs, clip.startUs);
      const offsetSec = Math.max(0, (startMediaUs - clip.startUs + (clip.sourceStartUs ?? 0)) / 1_000_000);
      if (offsetSec >= buffer.duration) continue;

      const delaySec = Math.max(0, (clip.startUs - playheadUs) / 1_000_000 / safeRate);
      const remainingTimelineSec = Math.max(0.01, (clip.endUs - startMediaUs) / 1_000_000);
      const sourceDurationSec = Math.min(remainingTimelineSec, Math.max(0.01, buffer.duration - offsetSec));
      const realPlayDurationSec = sourceDurationSec / safeRate;
      const startWhen = ctx.currentTime + delaySec;
      const endWhen = startWhen + realPlayDurationSec;

      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.playbackRate.setValueAtTime(safeRate, ctx.currentTime);

      const gainNode = ctx.createGain();
      const peakGain = Math.max(0, Math.pow(10, (clip.gainDb ?? 0) / 20));
      const clipDurUs = Math.max(1, clip.endUs - clip.startUs);
      const fadeInUs = Math.min(Math.max(0, clip.fadeInUs ?? 0), clipDurUs);
      const fadeOutUs = Math.min(Math.max(0, clip.fadeOutUs ?? 0), clipDurUs);
      const localStartUs = startMediaUs - clip.startUs;

      if (fadeInUs > 0 && localStartUs < fadeInUs) {
        const startRatio = localStartUs / fadeInUs;
        const remainingFadeInSec = (fadeInUs - localStartUs) / 1_000_000 / safeRate;
        gainNode.gain.setValueAtTime(peakGain * startRatio, startWhen);
        gainNode.gain.linearRampToValueAtTime(peakGain, Math.min(endWhen, startWhen + remainingFadeInSec));
      } else {
        gainNode.gain.setValueAtTime(peakGain, startWhen);
      }

      if (fadeOutUs > 0) {
        const fadeOutStartLocalUs = clipDurUs - fadeOutUs;
        if (localStartUs >= fadeOutStartLocalUs) {
          const ratio = Math.max(0, (clipDurUs - localStartUs) / fadeOutUs);
          gainNode.gain.setValueAtTime(peakGain * ratio, startWhen);
          gainNode.gain.linearRampToValueAtTime(0.0001, endWhen);
        } else {
          const fadeOutStartWhen = startWhen + (fadeOutStartLocalUs - localStartUs) / 1_000_000 / safeRate;
          if (fadeOutStartWhen < endWhen) {
            gainNode.gain.setValueAtTime(peakGain, fadeOutStartWhen);
            gainNode.gain.linearRampToValueAtTime(0.0001, endWhen);
          }
        }
      }

      const bus = clip.bus ?? 'music';
      const target = this.busAnalysers[bus] ?? this.masterMonoNode ?? ctx.destination;
      source.connect(gainNode);
      gainNode.connect(target);

      try {
        source.start(startWhen, offsetSec, sourceDurationSec);
        this.activeSources.set(clip.id, { source, gain: gainNode });
      } catch {
        // ignore out-of-range offset
      }
    }
  }

  getBusLevel(bus: 'voice' | 'music' | 'effects'): number {
    const analyser = this.busAnalysers[bus];
    if (!analyser || !this.isPlaying) return 0;
    const data = new Uint8Array(analyser.frequencyBinCount);
    analyser.getByteTimeDomainData(data);
    let peak = 0;
    for (let i = 0; i < data.length; i++) {
      const v = Math.abs((data[i] - 128) / 128);
      if (v > peak) peak = v;
    }
    return Math.min(1, peak);
  }
}

export const audioEngine = new AudioEngine();
