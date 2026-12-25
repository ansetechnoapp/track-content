import type { ExtendedComposition, UnifiedClipRef } from '../../../lib/studio.svelte';
import { fetchNativeAudioPeaks } from '../audio/audioWaveformFast';

const DEFAULT_WAVEFORM_HEIGHT = 28;
const waveformCache = new Map<string, number[]>();
const waveformInflight = new Set<string>();
const videoThumbCache = new Map<string, string>();
const videoThumbInflight = new Set<string>();

export function getCachedWaveform(localPath: string | null): number[] | null {
  if (!localPath) return null;
  return waveformCache.get(localPath) ?? null;
}

export function getCachedVideoThumb(localPath: string | null): string | null {
  if (!localPath) return null;
  return videoThumbCache.get(localPath) ?? null;
}

/**
 * Décode de façon asynchrone les pics audio d'un fichier média pour le rendu
 * de la forme d'onde directement dans les clips audio de la timeline principale.
 */
export function requestAudioWaveform(
  localPath: string,
  mediaUrl: string,
  onReady: (path: string, peaks: number[]) => void,
  durationUs = 0,
): void {
  if (!localPath || !mediaUrl || waveformCache.has(localPath) || waveformInflight.has(localPath)) {
    return;
  }
  waveformInflight.add(localPath);
  void (async () => {
    try {
      const targetBuckets =
        durationUs > 0
          ? Math.max(360, Math.min(8192, Math.ceil((durationUs / 1_000_000) * 20)))
          : 1024;
      const nativePeaks = await fetchNativeAudioPeaks(localPath, targetBuckets, durationUs);
      if (nativePeaks && nativePeaks.length > 0) {
        waveformCache.set(localPath, nativePeaks);
        onReady(localPath, nativePeaks);
        return;
      }
      const response = await fetch(mediaUrl);
      if (!response.ok) return;
      const arrayBuf = await response.arrayBuffer();
      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return;
      const ctx = new AudioCtx();
      try {
        const decoded = await ctx.decodeAudioData(arrayBuf.slice(0));
        const channel = decoded.getChannelData(0);
        const targetBins = Math.max(120, Math.min(2048, Math.round(decoded.duration * 6)));
        const blockSize = Math.max(1, Math.floor(channel.length / targetBins));
        const bins: number[] = [];
        let maxPeak = 0.001;
        for (let i = 0; i < targetBins; i += 1) {
          const start = i * blockSize;
          const end = Math.min(channel.length, start + blockSize);
          let peak = 0;
          const step = Math.max(1, Math.floor((end - start) / 256));
          for (let j = start; j < end; j += step) {
            const abs = Math.abs(channel[j]);
            if (abs > peak) peak = abs;
          }
          bins.push(peak);
          if (peak > maxPeak) maxPeak = peak;
        }
        const normalized = bins.map((v) => Math.max(0.08, Math.min(1, v / maxPeak)));
        waveformCache.set(localPath, normalized);
        onReady(localPath, normalized);
      } finally {
        void ctx.close().catch(() => undefined);
      }
    } catch {
      // ignore unsupported codecs
    } finally {
      waveformInflight.delete(localPath);
    }
  })();
}

export function buildWaveformPath(peaks: number[], height = DEFAULT_WAVEFORM_HEIGHT): string {
  if (peaks.length === 0) return '';
  const mid = height / 2;
  const halfMax = height * 0.44;
  let top = `M 0 ${mid.toFixed(2)}`;
  let bottom = '';
  for (let i = 0; i < peaks.length; i += 1) {
    const amp = Math.max(0.06, Math.min(1, peaks[i])) * halfMax;
    const x = i + 0.5;
    top += ` L ${x} ${(mid - amp).toFixed(2)}`;
    bottom = ` L ${x} ${(mid + amp).toFixed(2)}` + bottom;
  }
  return `${top} L ${peaks.length} ${mid.toFixed(2)}${bottom} Z`;
}

/**
 * Capture une vignette réelle (JPEG dataURL) depuis un fichier vidéo via un
 * <video> hors écran afin d'alimenter le filmstrip répété sur la timeline.
 */
export function requestVideoThumb(
  localPath: string,
  mediaUrl: string,
  onReady: (path: string, dataUrl: string) => void,
): void {
  if (!localPath || !mediaUrl || videoThumbCache.has(localPath) || videoThumbInflight.has(localPath)) {
    return;
  }
  if (typeof document === 'undefined') return;
  videoThumbInflight.add(localPath);

  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.preload = 'metadata';
  video.crossOrigin = 'anonymous';

  let settled = false;
  const finish = () => {
    if (settled) return;
    settled = true;
    videoThumbInflight.delete(localPath);
    video.removeAttribute('src');
    video.load();
  };

  const timer = window.setTimeout(finish, 8000);

  const captureFrame = () => {
    try {
      const vw = video.videoWidth || 160;
      const vh = video.videoHeight || 90;
      const targetH = 36;
      const targetW = Math.max(24, Math.min(96, Math.round((vw / Math.max(1, vh)) * targetH)));
      const canvas = document.createElement('canvas');
      canvas.width = targetW;
      canvas.height = targetH;
      const ctx = canvas.getContext('2d');
      if (ctx) {
        ctx.drawImage(video, 0, 0, targetW, targetH);
        const dataUrl = canvas.toDataURL('image/jpeg', 0.7);
        if (dataUrl && dataUrl.startsWith('data:image/')) {
          videoThumbCache.set(localPath, dataUrl);
          onReady(localPath, dataUrl);
        }
      }
    } catch {
      // ignore tainted canvas or decode errors
    } finally {
      window.clearTimeout(timer);
      finish();
    }
  };

  video.onloadedmetadata = () => {
    const targetSec = Number.isFinite(video.duration) && video.duration > 0.25 ? Math.min(0.25, video.duration * 0.1) : 0;
    if (targetSec > 0) {
      video.onseeked = captureFrame;
      try {
        video.currentTime = targetSec;
      } catch {
        captureFrame();
      }
    } else {
      captureFrame();
    }
  };
  video.onerror = () => {
    window.clearTimeout(timer);
    finish();
  };
  video.src = mediaUrl;
}

export interface ClipKeyframeDot {
  frame: number;
  offsetUs: number;
  absUs: number;
  properties: string[];
}

export function clipKeyframeDots(
  comp: ExtendedComposition | null,
  clip: UnifiedClipRef,
  fps: number,
): ClipKeyframeDot[] {
  if (!comp?.keyframes || comp.keyframes.length === 0) return [];
  const byFrame = new Map<number, string[]>();
  for (const kf of comp.keyframes) {
    if (kf.clip_id !== clip.clipId) continue;
    const list = byFrame.get(kf.frame) ?? [];
    if (!list.includes(kf.property)) list.push(kf.property);
    byFrame.set(kf.frame, list);
  }
  if (byFrame.size === 0) return [];
  const safeFps = fps > 0 ? fps : 30;
  const out: ClipKeyframeDot[] = [];
  for (const [frame, properties] of byFrame.entries()) {
    const offsetUs = Math.round((frame / safeFps) * 1_000_000);
    if (offsetUs < 0 || offsetUs > clip.durationUs) continue;
    out.push({
      frame,
      offsetUs,
      absUs: clip.startUs + offsetUs,
      properties,
    });
  }
  out.sort((a, b) => a.frame - b.frame);
  return out;
}

export interface ClipVisualBadges {
  fxCount: number;
  varCount: number;
  playbackRate: number | null;
  isCandidate: boolean;
}

export function clipVisualBadges(
  comp: ExtendedComposition | null,
  clip: UnifiedClipRef,
): ClipVisualBadges {
  const fxCount = (comp?.clip_effects?.[clip.clipId] ?? []).filter((e) => e.enabled).length;
  const v = comp?.clip_visual_variations?.[clip.clipId];
  let varCount = 0;
  if (v) {
    if (v.flip_horizontal) varCount += 1;
    if (v.reframe_crop) varCount += 1;
    if (v.slow_zoom) varCount += 1;
    if (v.subtle_look) varCount += 1;
  }
  const rate = comp?.video_playback_rates?.[clip.clipId];
  const playbackRate = typeof rate === 'number' && Math.abs(rate - 1) > 0.01 ? rate : null;
  const isCandidate =
    clip.kind === 'audio' &&
    Boolean(
      comp?.audio_clips.find(
        (a) =>
          a.clip_id === clip.clipId &&
          (a as { voiceover_generation?: { status?: string } }).voiceover_generation?.status === 'candidate',
      ),
    );
  return { fxCount, varCount, playbackRate, isCandidate };
}
