import { bridge } from '../../../lib/ipc';

const nativePeaksCache = new Map<string, number[]>();
const nativePeaksInflight = new Map<string, Promise<number[] | null>>();

/**
 * Interroge le calcul natif Rust (`studio.audio.peaks` / `peak_profile.rs`) en
 * priorité avec cache mémoire et déduplication `inFlight`.
 * `durationUs` (durée du clip) est transmise pour que le calcul fonctionne aussi
 * sur MP3/M4A non encore en cache ; sans durée, seuls les caches et WAV répondent.
 */
export function fetchNativeAudioPeaks(
  localPath: string,
  buckets = 512,
  durationUs = 0,
): Promise<number[] | null> {
  const pathKey = localPath.trim();
  if (!pathKey) return Promise.resolve(null);
  const clampedBuckets = Math.max(32, Math.min(8192, Math.round(buckets)));
  const cacheKey = `${pathKey}#${clampedBuckets}`;
  const cached = nativePeaksCache.get(cacheKey);
  if (cached) return Promise.resolve(cached);
  const pending = nativePeaksInflight.get(cacheKey);
  if (pending) return pending;

  const task = bridge
    .call<{ peaks?: number[] }>('studio.audio.peaks', {
      path: pathKey,
      buckets: clampedBuckets,
      ...(Number.isFinite(durationUs) && durationUs > 0 ? { durationUs: Math.round(durationUs) } : {}),
    })
    .then((res) => {
      if (Array.isArray(res?.peaks) && res.peaks.length > 0) {
        const normalized = res.peaks.map((v) =>
          Number.isFinite(v) ? Math.max(0.04, Math.min(1, Math.abs(v))) : 0.04,
        );
        nativePeaksCache.set(cacheKey, normalized);
        return normalized;
      }
      return null;
    })
    .catch(() => null)
    .finally(() => {
      nativePeaksInflight.delete(cacheKey);
    });

  nativePeaksInflight.set(cacheKey, task);
  return task;
}

function readTag(view: DataView, offset: number): string {
  return String.fromCharCode(
    view.getUint8(offset),
    view.getUint8(offset + 1),
    view.getUint8(offset + 2),
    view.getUint8(offset + 3),
  );
}

export function extractFastWaveformPeaks(
  buffer: ArrayBuffer,
  bins: number,
): number[] | null {
  if (bins < 1 || buffer.byteLength < 44) return null;
  const view = new DataView(buffer);
  if (readTag(view, 0) !== 'RIFF' || readTag(view, 8) !== 'WAVE') return null;

  let offset = 12;
  let format = 0;
  let channels = 0;
  let blockAlign = 0;
  let bitsPerSample = 0;
  let dataOffset = -1;
  let dataSize = 0;
  while (offset + 8 <= view.byteLength) {
    const tag = readTag(view, offset);
    const size = view.getUint32(offset + 4, true);
    const start = offset + 8;
    const end = start + size;
    if (end > view.byteLength) return null;
    if (tag === 'fmt ' && size >= 16) {
      format = view.getUint16(start, true);
      channels = view.getUint16(start + 2, true);
      blockAlign = view.getUint16(start + 12, true);
      bitsPerSample = view.getUint16(start + 14, true);
    } else if (tag === 'data') {
      dataOffset = start;
      dataSize = size;
    }
    offset = end + (size & 1);
  }

  const isPcm16 = format === 1 && bitsPerSample === 16;
  const isFloat32 = format === 3 && bitsPerSample === 32;
  if ((!isPcm16 && !isFloat32) || channels < 1 || dataOffset < 0) return null;
  const bytesPerSample = bitsPerSample / 8;
  if (blockAlign < channels * bytesPerSample) return null;

  const frames = Math.floor(dataSize / blockAlign);
  if (frames < 1) return null;
  const peaks: number[] = [];
  let maxPeak = 0;
  for (let bin = 0; bin < bins; bin += 1) {
    const first = Math.floor((bin * frames) / bins);
    const last = Math.max(first + 1, Math.floor(((bin + 1) * frames) / bins));
    const step = Math.max(1, Math.floor((last - first) / 256));
    let peak = 0;
    for (let frame = first; frame < last; frame += step) {
      const frameOffset = dataOffset + frame * blockAlign;
      for (let channel = 0; channel < channels; channel += 1) {
        const sampleOffset = frameOffset + channel * bytesPerSample;
        const sample = isPcm16
          ? view.getInt16(sampleOffset, true) / 32768
          : view.getFloat32(sampleOffset, true);
        if (Number.isFinite(sample)) peak = Math.max(peak, Math.abs(sample));
      }
    }
    peaks.push(peak);
    maxPeak = Math.max(maxPeak, peak);
  }

  return peaks.map((peak) => Math.max(0.06, Math.min(1, peak / Math.max(maxPeak, 0.001))));
}
