"use client";

import { useEffect, useRef, useState } from "react";

type Props = { html: string; compositionId: string; title: string; width: number; height: number; duration: number };

export default function HyperFramesInlinePreview({ html, compositionId, title, width, height, duration }: Props) {
  const frameRef = useRef<HTMLDivElement>(null);
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const timeRef = useRef(0);
  const [playing, setPlaying] = useState(true);
  const [time, setTime] = useState(0);
  const [size, setSize] = useState({ width: 0, height: 0 });

  useEffect(() => {
    const node = frameRef.current;
    if (!node) return;
    const observer = new ResizeObserver(() => setSize({ width: node.clientWidth, height: node.clientHeight }));
    observer.observe(node);
    setSize({ width: node.clientWidth, height: node.clientHeight });
    return () => observer.disconnect();
  }, []);
  const scale = size.width ? Math.min(1, size.width / width, size.height / height) : 0;

  useEffect(() => {
    if (!playing) return;
    let previous = 0;
    let lastDisplay = 0;
    let frameId = 0;
    const tick = (now: number) => {
      if (previous) {
        const next = (timeRef.current + Math.min(.08, (now - previous) / 1000)) % duration;
        timeRef.current = next;
        iframeRef.current?.contentWindow?.postMessage({ type: "track-hyperframes-seek", compositionId, seconds: next }, "*");
        if (now - lastDisplay >= 100) { lastDisplay = now; setTime(next); }
      }
      previous = now;
      frameId = window.requestAnimationFrame(tick);
    };
    frameId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frameId);
  }, [compositionId, duration, playing]);

  useEffect(() => {
    if (!playing) iframeRef.current?.contentWindow?.postMessage({ type: "track-hyperframes-seek", compositionId, seconds: time }, "*");
  }, [compositionId, playing, time]);
  useEffect(() => { timeRef.current = 0; setTime(0); }, [html]);

  return <div style={{ aspectRatio: width + " / " + height, width: "min(100%, 310px)", margin: "0 auto", background: "#0b1220", overflow: "hidden", position: "relative" }}>
    <div ref={frameRef} style={{ position: "absolute", inset: 0, overflow: "hidden" }}>
      <div style={{ width, height, transform: scale ? "scale(" + scale + ")" : undefined, transformOrigin: "top left" }}>
        <iframe ref={iframeRef} srcDoc={html} title={title} onLoad={() => iframeRef.current?.contentWindow?.postMessage({ type: "track-hyperframes-seek", compositionId, seconds: timeRef.current }, "*")} style={{ width, height, border: 0, display: "block" }} />
      </div>
    </div>
    <div style={{ position: "absolute", left: 0, right: 0, bottom: 0, padding: "10px 12px", display: "flex", gap: 8, alignItems: "center", background: "rgba(4,8,16,.84)", color: "white" }}>
      <button type="button" onClick={() => setPlaying((value) => !value)} aria-pressed={playing}>{playing ? "Pause" : "Lire"}</button>
      <input aria-label="Position de l’aperçu HyperFrames" type="range" min="0" max={duration} step="0.01" value={Math.min(time, duration)} onChange={(event) => { const next = Number(event.target.value); timeRef.current = next; setPlaying(false); setTime(next); }} style={{ flex: 1 }} />
      <small>{time.toFixed(1)} / {duration}s</small>
    </div>
  </div>;
}
