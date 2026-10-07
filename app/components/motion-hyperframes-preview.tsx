"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { buildMotionHyperFramesComponent } from "../domain/motion-hyperframes/component";
import { motionHyperFramesDurationFor } from "../domain/motion-hyperframes/timing";
import type { MotionTemplateDefinition, TemplateVideoDraft } from "../domain/motion-template-catalog";

type Props = {
  draft: TemplateVideoDraft;
  template: MotionTemplateDefinition;
  mediaBaseUrl: string;
  width: number;
  height: number;
};

const PREVIEW_CLIP_VISIBILITY = `<script>(() => {
  function syncPreview(seconds, playing) {
    document.querySelectorAll(".motion-scene").forEach((scene) => {
      const start = Number(scene.dataset.start) || 0;
      const end = start + (Number(scene.dataset.duration) || 0);
      scene.style.visibility = seconds >= start && seconds < end ? "visible" : "hidden";
    });
    document.querySelectorAll("video[data-start], audio[data-start]").forEach((media) => {
      const start = Number(media.dataset.start) || 0;
      const end = start + (Number(media.dataset.duration) || 0);
      const active = seconds >= start && seconds < end;
      if (media instanceof HTMLVideoElement) media.style.visibility = active ? "visible" : "hidden";
      if (!active) {
        if (!media.paused) media.pause();
        return;
      }
      const sourceTime = (Number(media.dataset.mediaStart) || 0) + seconds - start;
      if (Number.isFinite(sourceTime) && Math.abs(media.currentTime - sourceTime) > .12) {
        try { media.currentTime = Math.max(0, sourceTime); } catch {}
      }
      if (playing && media.paused) void media.play().catch(() => undefined);
      else if (!playing && !media.paused) media.pause();
    });
  }
  window.addEventListener("message", (event) => {
    if (event.source !== window.parent || event.data?.type !== "motion-hyperframes-seek") return;
    syncPreview(Math.max(0, Number(event.data.seconds) || 0), event.data.playing === true);
  });
  syncPreview(0, false);
})();</script>`;

export default function MotionHyperFramesPreview({ draft, template, mediaBaseUrl, width, height }: Props) {
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const secondsRef = useRef(0);
  const [playing, setPlaying] = useState(true);
  const [seconds, setSeconds] = useState(0);
  const [frameSize, setFrameSize] = useState({ width: 0, height: 0 });
  const duration = motionHyperFramesDurationFor(draft.durationSeconds, 30);
  const html = useMemo(() => buildMotionHyperFramesComponent({
    draft,
    template,
    mediaBaseUrl,
    width,
    height,
    fps: 30,
    stylesheetHref: "/demos/motion-hyperframes/tailwind.css",
    gsapHref: "/demos/motion-hyperframes/gsap.min.js",
  }), [draft, height, mediaBaseUrl, template, width]);
  const previewHtml = useMemo(() => html.replace("</body>", `${PREVIEW_CLIP_VISIBILITY}</body>`), [html]);

  useEffect(() => {
    secondsRef.current = 0;
    setSeconds(0);
  }, [html]);

  // L'iframe garde le cadre canonique (1080 × 1920 ou 1920 × 1080) et est réduite par
  // transform: l'aperçu reste donc la même mise en page que le MP4, pas une version
  // recomposée dans un plus petit cadre.
  useEffect(() => {
    const node = frameRef.current;
    if (!node) return;
    const measure = () => setFrameSize({ width: node.clientWidth, height: node.clientHeight });
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, []);
  const scale = frameSize.width > 0 ? Math.min(1, frameSize.width / width, frameSize.height / height) : 0;

  useEffect(() => {
    if (!playing) return;
    let previous = 0;
    let lastDisplayUpdate = 0;
    let frameId = 0;
    const step = (now: number) => {
      if (previous) {
        const elapsed = Math.min(0.08, (now - previous) / 1000);
        const next = (secondsRef.current + elapsed) % duration;
        secondsRef.current = next;
        iframeRef.current?.contentWindow?.postMessage({ type: "motion-hyperframes-seek", seconds: next, playing: true }, "*");
        if (now - lastDisplayUpdate >= 100) {
          lastDisplayUpdate = now;
          setSeconds(next);
        }
      }
      previous = now;
      frameId = window.requestAnimationFrame(step);
    };
    frameId = window.requestAnimationFrame(step);
    return () => window.cancelAnimationFrame(frameId);
  }, [duration, playing]);

  useEffect(() => {
    if (!playing) iframeRef.current?.contentWindow?.postMessage({ type: "motion-hyperframes-seek", seconds, playing: false }, "*");
  }, [playing, previewHtml, seconds]);

  return <div className="motion-hyperframes-player" style={{ aspectRatio: `${width} / ${height}` }}>
    <div ref={frameRef} className="motion-hyperframes-frame">
      <div className="motion-hyperframes-stage" style={{ width, height, transform: scale ? `scale(${scale})` : undefined }}>
        <iframe ref={iframeRef} srcDoc={previewHtml} title={`Aperçu HyperFrames · ${template.name}`} onLoad={() => iframeRef.current?.contentWindow?.postMessage({ type: "motion-hyperframes-seek", seconds: secondsRef.current, playing }, "*")} />
      </div>
    </div>
    <div className="motion-hyperframes-transport">
      <button type="button" onClick={() => setPlaying((current) => !current)} aria-pressed={playing}>{playing ? "Pause" : "Lire"}</button>
      <input aria-label="Position de l’aperçu HyperFrames" type="range" min="0" max={duration} step="0.01" value={Math.min(seconds, duration)} onChange={(event) => { const next = Number(event.target.value); secondsRef.current = next; setPlaying(false); setSeconds(next); }} />
      <small>{seconds.toFixed(1)} s / {duration} s</small>
    </div>
  </div>;
}

