import { useLayoutEffect, useRef } from "react";
import { AbsoluteFill, Audio, Loop, OffthreadVideo, useCurrentFrame, useVideoConfig } from "remotion";
import { drawExportFrame, type MotionCanvasPalette, type MotionCanvasSequence } from "../app/lib/motion-export-canvas";

export type MotionSequenceRenderEntry = {
  sequence: MotionCanvasSequence;
  values: Record<string, string>;
  durationSeconds: number;
};

export type MotionSequenceCompositionProps = {
  format: "16:9" | "1:1" | "9:16";
  entries: MotionSequenceRenderEntry[];
  palette: MotionCanvasPalette;
  accent: string;
  secondary: string;
  font: string;
  backgroundMode: "gradient" | "solid" | "transparent";
  backgroundColor: string;
  animationMode: "smooth" | "spring" | "snappy" | "glitch" | "reveal";
  intensity: number;
  transparent: boolean;
  audioUrl?: string;
  houseVideoUrl?: string;
};

const FPS = 30;

function entryFrames(entry: MotionSequenceRenderEntry) {
  return Math.max(1, Math.round(Math.max(1.5, Math.min(8, entry.durationSeconds)) * FPS));
}

export function MotionSequenceComposition(props: MotionSequenceCompositionProps) {
  const frame = useCurrentFrame();
  const { width, height } = useVideoConfig();
  const canvas = useRef<HTMLCanvasElement>(null);
  const entries = props.entries.length ? props.entries : [{ sequence: { key: "intro", title: "Intro titre", family: "Intros", description: "Faire apparaître un titre fort." }, values: {}, durationSeconds: 3 }];
  let cursor = 0;
  let active = entries[entries.length - 1];
  let sceneStartFrame = 0;
  for (const entry of entries) {
    const duration = entryFrames(entry);
    if (frame < cursor + duration) {
      active = entry;
      sceneStartFrame = cursor;
      break;
    }
    cursor += duration;
    sceneStartFrame = cursor;
  }
  const sceneDuration = entryFrames(active);
  const progress = Math.min(1, Math.max(0, (frame - sceneStartFrame) / sceneDuration));
  const hasHouseVideo = active.sequence.key === "house-5s-pro" && !!props.houseVideoUrl;

  useLayoutEffect(() => {
    if (hasHouseVideo) return;
    const target = canvas.current;
    const context = target?.getContext("2d", { alpha: true });
    if (!context) return;
    drawExportFrame(
      context,
      width,
      height,
      progress,
      active.sequence,
      active.values,
      props.palette,
      props.accent,
      props.secondary,
      props.font,
      props.backgroundMode,
      props.backgroundColor,
      props.animationMode,
      props.intensity,
      props.transparent,
    );
  }, [active, frame, hasHouseVideo, height, progress, props, width]);

  return (
    <AbsoluteFill style={{ backgroundColor: props.transparent ? "transparent" : props.backgroundColor }}>
      {hasHouseVideo ? <HouseVideoScene {...props} src={props.houseVideoUrl!} progress={progress} durationInFrames={sceneDuration} /> : (
        <canvas ref={canvas} width={width} height={height} style={{ display: "block", width: "100%", height: "100%" }} />
      )}
      {props.audioUrl ? <Audio src={props.audioUrl} volume={1} /> : null}
    </AbsoluteFill>
  );
}

function HouseVideoScene(props: MotionSequenceCompositionProps & { src: string; progress: number; durationInFrames: number }) {
  const topIn = easeOut((props.progress - .04) / .16);
  const topOut = 1 - easeOut((props.progress - .48) / .1);
  const topAlpha = Math.min(topIn, topOut);
  const bottomAlpha = easeOut((props.progress - .52) / .16);
  const font = `${props.font}, Arial, sans-serif`;
  return (
    <AbsoluteFill style={{ overflow: "hidden", backgroundColor: "#0b1727", containerType: "size" }}>
      <Loop durationInFrames={props.durationInFrames}>
        <OffthreadVideo src={props.src} muted style={{ width: "100%", height: "100%", objectFit: "cover" }} />
      </Loop>
      <AbsoluteFill style={{ background: "linear-gradient(180deg, rgba(5,16,32,1) 0%, rgba(5,16,32,.98) 17%, rgba(5,16,32,.86) 24%, transparent 32%)" }} />
      <AbsoluteFill style={{ background: "linear-gradient(0deg, rgba(5,16,32,1) 0%, rgba(5,16,32,.98) 7%, rgba(5,16,32,.86) 25%, transparent 38%)" }} />
      <div style={{ position: "absolute", top: "7.5%", left: "8%", right: "8%", opacity: topAlpha, transform: `translateY(${(1 - topIn) * -2.5}%)`, textAlign: "center", color: "white", fontFamily: font, fontSize: "4.4cqw", fontWeight: 850, lineHeight: 1.08, textShadow: "0 3px 12px rgba(0,0,0,.3)" }}>
        Laquelle choisiriez-vous<br />pour vivre ?
      </div>
      <div style={{ position: "absolute", top: "20.5%", left: "8%", width: `${18 * topAlpha}%`, height: "0.6cqw", opacity: .82, background: props.accent }} />
      <div style={{ position: "absolute", bottom: "12.1%", left: "8%", right: "8%", opacity: bottomAlpha, transform: `translateY(${(1 - bottomAlpha) * 3}%)`, textAlign: "center", color: "white", fontFamily: font, fontSize: "3.7cqw", fontWeight: 850, lineHeight: 1.08, textShadow: "0 3px 12px rgba(0,0,0,.3)" }}>
        Combien pensez-vous que<br />ces constructions valent ?
      </div>
      <div style={{ position: "absolute", top: "79%", left: "8%", width: `${18 * bottomAlpha}%`, height: "0.6cqw", opacity: .82, background: props.secondary }} />
    </AbsoluteFill>
  );
}

function easeOut(value: number) {
  return 1 - Math.pow(1 - Math.min(1, Math.max(0, value)), 3);
}
