<script lang="ts">
  import { onDestroy } from 'svelte';
  import { audioEngine } from '../../lib/audioEngine';
  import { bridge } from '../../lib/ipc';
  import { studio } from '../../lib/studio.svelte';
  import { formatTimestamp, videoReview } from '../../lib/videoReviewStore.svelte';
  import { buildAudioPlaybackSpecs } from './preview/previewHelpers';

  let comp = $derived(studio.activeComp);
  let durationUs = $derived(Math.max(1_000_000, studio.durationUs || 1_000_000));
  let vuLevel = $state(0);
  let vuRaf: number | null = null;
  let draggingRange = $state(false);
  let dragStartUs = $state(0);

  let audioTracks = $derived.by(() => {
    if (!comp) return [];
    const byTrack = new Map<string, typeof comp.audio_clips>();
    for (const c of comp.audio_clips) {
      const list = byTrack.get(c.track_id) ?? [];
      list.push(c);
      byTrack.set(c.track_id, list);
    }
    return Array.from(byTrack.entries()).map(([trackId, clips]) => ({
      trackId,
      name: comp.tracks.find((t) => t.track_id === trackId)?.name ?? trackId,
      clips,
    }));
  });

  $effect(() => {
    if (!comp || videoReview.sourceMode !== 'live') return;
    const specs = buildAudioPlaybackSpecs(comp, (path: string) => bridge.mediaUrl(path));
    audioEngine.setMasterVolume(videoReview.muted ? 0 : videoReview.volume);
    void audioEngine.sync(studio.playheadUs, studio.playing, specs, videoReview.playbackRate);

    if (studio.playing && videoReview.loopMode === 'comment' && videoReview.activeLoopWindow) {
      const win = videoReview.activeLoopWindow;
      if (studio.playheadUs / 1_000_000 >= win.endSec) {
        studio.seek(Math.round(win.startSec * 1_000_000));
      }
    }
  });

  $effect(() => {
    const tick = () => {
      vuLevel = studio.playing ? audioEngine.getMasterLevel() : 0;
      vuRaf = requestAnimationFrame(tick);
    };
    vuRaf = requestAnimationFrame(tick);
    return () => {
      if (vuRaf !== null) cancelAnimationFrame(vuRaf);
    };
  });

  onDestroy(() => {
    if (vuRaf !== null) cancelAnimationFrame(vuRaf);
    audioEngine.stopAll();
  });

  function usFromPointer(e: PointerEvent): number {
    const el = e.currentTarget as HTMLElement;
    const rect = el.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    return Math.round(ratio * durationUs);
  }

  function handleWaveDown(e: PointerEvent): void {
    const us = usFromPointer(e);
    if (e.shiftKey) {
      draggingRange = true;
      dragStartUs = us;
      studio.seek(us);
      videoReview.draftEndTimestampUs = null;
    } else {
      studio.seek(us);
    }
  }

  function handleWaveMove(e: PointerEvent): void {
    if (!draggingRange) return;
    const us = usFromPointer(e);
    if (us > dragStartUs) {
      videoReview.draftEndTimestampUs = us;
    }
  }

  function handleWaveUp(): void {
    draggingRange = false;
  }

  function commentPassage(startUs: number, endUs: number, text: string): void {
    studio.seek(startUs);
    videoReview.draftEndTimestampUs = endUs;
    videoReview.draftTranscriptExcerpt = text;
    videoReview.draftCategoryTag = 'audio';
    videoReview.beginComment();
  }

  let playheadPct = $derived(Math.min(100, Math.max(0, (studio.playheadUs / durationUs) * 100)));
</script>

<div class="vr-audio-stage">
  {#if comp}
    <div class="vr-audio-head">
      <div class="vr-audio-title">
        <span class="vr-audio-badge">Audio seul</span>
        <strong>{comp.name}</strong>
        <span class="vr-audio-meta">{audioTracks.length} piste(s) · {formatTimestamp(durationUs / 1_000_000)}</span>
      </div>
      <div class="vr-vu-wrap" title="Niveau master">
        <span class="vr-vu-label">VU</span>
        <div class="vr-vu-track">
          <div class="vr-vu-fill" style="width: {Math.min(100, Math.round(vuLevel * 100))}%"></div>
        </div>
      </div>
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="vr-wave-area"
      onpointerdown={handleWaveDown}
      onpointermove={handleWaveMove}
      onpointerup={handleWaveUp}
    >
      <div class="vr-audio-tracks">
        {#each audioTracks as track (track.trackId)}
          <div class="vr-audio-track-row">
            <span class="vr-audio-track-name">{track.name}</span>
            <div class="vr-audio-track-lane">
              {#each track.clips as clip (clip.clip_id)}
                {@const leftPct = (clip.start_us / durationUs) * 100}
                {@const widthPct = Math.max(0.5, (clip.duration_us / durationUs) * 100)}
                <div
                  class="vr-audio-clip-block"
                  style="left: {leftPct}%; width: {widthPct}%;"
                  title={`${clip.kind} · ${formatTimestamp(clip.start_us / 1_000_000)}`}
                ></div>
              {/each}
            </div>
          </div>
        {/each}
      </div>

      {#if videoReview.draftEndTimestampUs && videoReview.draftEndTimestampUs > studio.playheadUs}
        {@const startPct = playheadPct}
        {@const endPct = Math.min(100, (videoReview.draftEndTimestampUs / durationUs) * 100)}
        <div
          class="vr-wave-range"
          style="left: {startPct}%; width: {Math.max(1, endPct - startPct)}%;"
        ></div>
      {/if}

      {#each videoReview.comments as c (c.comment_id)}
        {@const cPct = Math.min(100, Math.max(0, (c.timestamp_us / durationUs) * 100))}
        <button
          type="button"
          class="vr-wave-marker"
          style="left: {cPct}%;"
          title={c.body}
          onclick={(e) => {
            e.stopPropagation();
            studio.seek(c.timestamp_us);
            videoReview.selectedCommentId = c.comment_id;
          }}
        ></button>
      {/each}

      <div class="vr-wave-playhead" style="left: {playheadPct}%;"></div>
    </div>

    <div class="vr-audio-hint">
      Cliquer pour déplacer la tête de lecture · <strong>Shift + glisser</strong> pour définir une plage [A → B]
    </div>

    {#if comp.text_clips.length > 0}
      <div class="vr-transcript-ribbon">
        <div class="vr-transcript-title">Script / Transcription synchronisée</div>
        <div class="vr-transcript-list">
          {#each comp.text_clips as tc (tc.clip_id)}
            {@const active = studio.playheadUs >= tc.start_us && studio.playheadUs <= tc.start_us + tc.duration_us}
            <div class="vr-transcript-row" class:active>
              <button
                type="button"
                class="vr-transcript-tc"
                onclick={() => studio.seek(tc.start_us)}
              >
                {formatTimestamp(tc.start_us / 1_000_000)}
              </button>
              <span class="vr-transcript-text">{tc.text}</span>
              <button
                type="button"
                class="vr-transcript-btn"
                onclick={() => commentPassage(tc.start_us, tc.start_us + tc.duration_us, tc.text)}
              >
                Commenter ce passage
              </button>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  .vr-audio-stage {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 22px;
    background: var(--bg-canvas);
    color: var(--text-primary);
    overflow-y: auto;
  }
  .vr-audio-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .vr-audio-title {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .vr-audio-badge {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 0.75rem;
    font-weight: 600;
  }
  .vr-audio-meta {
    color: var(--text-muted);
    font-size: 0.82rem;
  }
  .vr-vu-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .vr-vu-label {
    font-size: 0.72rem;
    color: var(--text-muted);
    font-weight: 600;
  }
  .vr-vu-track {
    width: 110px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    overflow: hidden;
  }
  .vr-vu-fill {
    height: 100%;
    background: var(--accent);
    transition: width 60ms linear;
  }
  .vr-wave-area {
    position: relative;
    min-height: 140px;
    padding: 10px 0;
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    cursor: crosshair;
    overflow: hidden;
    flex-shrink: 0;
  }
  .vr-audio-tracks {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 8px;
  }
  .vr-audio-track-row {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
  }
  .vr-audio-track-name {
    width: 90px;
    font-size: 0.72rem;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .vr-audio-track-lane {
    position: relative;
    flex: 1;
    height: 100%;
    background: var(--bg-canvas);
    border-radius: var(--radius-sm);
  }
  .vr-audio-clip-block {
    position: absolute;
    top: 3px;
    bottom: 3px;
    border-radius: var(--radius-sm);
    background: var(--accent);
    opacity: 0.65;
  }
  .vr-wave-range {
    position: absolute;
    top: 0;
    bottom: 0;
    background: var(--accent-soft);
    border-left: 2px solid var(--accent);
    border-right: 2px solid var(--accent);
    pointer-events: none;
  }
  .vr-wave-marker {
    position: absolute;
    top: 6px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--warning);
    border: 1px solid var(--bg-canvas);
    transform: translateX(-50%);
    cursor: pointer;
    padding: 0;
  }
  .vr-wave-playhead {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--text-primary);
    pointer-events: none;
  }
  .vr-audio-hint {
    font-size: 0.78rem;
    color: var(--text-muted);
  }
  .vr-transcript-ribbon {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .vr-transcript-title {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--text-secondary);
  }
  .vr-transcript-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 220px;
    overflow-y: auto;
  }
  .vr-transcript-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-canvas);
    border: 1px solid transparent;
  }
  .vr-transcript-row.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .vr-transcript-tc {
    font-family: var(--font-mono);
    font-size: 0.75rem;
    color: var(--accent);
    background: none;
    border: none;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
  }
  .vr-transcript-text {
    flex: 1;
    font-size: 0.82rem;
    color: var(--text-primary);
  }
  .vr-transcript-btn {
    font-size: 0.74rem;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
    flex-shrink: 0;
  }
  .vr-transcript-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
