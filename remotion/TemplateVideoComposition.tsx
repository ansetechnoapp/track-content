import React from "react";
import { AbsoluteFill, Audio, Img, Loop, OffthreadVideo, interpolate, useCurrentFrame, useVideoConfig } from "remotion";
import type {
  MotionTemplateDefinition,
  MotionTemplateAutomationMode,
  MotionTemplateEffect,
  MotionTemplateMotion,
  MotionTemplateMotionProfile,
  MotionTemplateTransition,
  TemplateMediaSlot,
  TemplateVideoDraft,
} from "../app/domain/motion-template-catalog";

export type TemplateVideoCompositionProps = {
  draft: TemplateVideoDraft;
  template: MotionTemplateDefinition;
  mediaBaseUrl?: string;
};

type RenderSlot = TemplateMediaSlot & { mediaUrl?: string };
type TransitionLayer = "current" | "previous";

const FALLBACK_COLORS = ["#16212b", "#29233d", "#1d342f", "#3a2528", "#202a43"];
const DEFAULT_MOTION_PROFILE: MotionTemplateMotionProfile = { id: "fallback", label: "axe neutre", x: 0, y: 0, intensity: 1, tempo: 1, phase: 0 };
const MotionProfileContext = React.createContext<MotionTemplateMotionProfile>(DEFAULT_MOTION_PROFILE);

function mediaUrl(slot: RenderSlot, mediaBaseUrl?: string): string {
  if (slot.mediaUrl) return slot.mediaUrl;
  if (slot.mediaId && mediaBaseUrl) {
    const url = new URL(mediaBaseUrl);
    url.pathname = `${url.pathname.replace(/\/$/, "")}/${encodeURIComponent(slot.mediaId)}`;
    return url.toString();
  }
  return "";
}

function Placeholder({ slot, index, motionStyle }: { slot: RenderSlot; index: number; motionStyle: Pick<React.CSSProperties, "transform" | "transformOrigin"> }) {
  return <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "center", alignItems: "center", overflow: "hidden", background: `linear-gradient(145deg, ${FALLBACK_COLORS[index % FALLBACK_COLORS.length]}, #080a12)`, ...motionStyle }}>
    <div style={{ width: "52%", height: "30%", minHeight: 34, borderRadius: 30, border: "2px solid rgba(255,255,255,.2)", background: "linear-gradient(135deg, rgba(239,71,111,.45), rgba(17,138,178,.2))", transform: `rotate(${(index % 3) - 1}deg)` }} />
    <span style={{ marginTop: 18, color: "rgba(255,255,255,.78)", fontFamily: "Arial, sans-serif", fontSize: 24, fontWeight: 700, letterSpacing: 2 }}>IMAGE {String(slot.index).padStart(2, "0")}</span>
    <span style={{ marginTop: 7, color: "rgba(255,255,255,.56)", fontFamily: "Arial, sans-serif", fontSize: 17, letterSpacing: 1.4, textTransform: "uppercase" }}>Aperçu de structure</span>
  </div>;
}

function imageMotion(motion: MotionTemplateMotion, profile: MotionTemplateMotionProfile, index: number, progress: number): Pick<React.CSSProperties, "transform" | "transformOrigin"> {
  const direction = (index % 2 === 0 ? 1 : -1) * .48 + profile.x * .52;
  const alternate = ((index % 3) - 1) * .42 + profile.y * .58;
  const p = Math.min(1, progress * profile.tempo);
  const energy = profile.intensity;
  const sway = Math.sin((progress + profile.phase) * Math.PI) * energy;
  const originX = direction > .18 ? "left" : direction < -.18 ? "right" : "center";
  const originY = alternate > .18 ? "top" : alternate < -.18 ? "bottom" : "center";
  switch (motion) {
    case "detail-drift": return { transform: `scale(${1.09 + p * (.027 + energy * .018)}) translate3d(${direction * p * 3.4 * energy}%, ${alternate * p * 2.6 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "mosaic-assemble": return { transform: `scale(${.95 + p * (.075 + energy * .035)}) translate3d(${direction * (1 - p) * 4.8 * energy}%, ${alternate * (1 - p) * 3.3 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "split-swipe": return { transform: `scale(${1.04 + p * (.012 + energy * .012)}) translate3d(${direction * (1 - p) * 5.3 * energy}%, ${alternate * sway * .55}%, 0)`, transformOrigin: `${originX} center` };
    case "film-roll": return { transform: `scale(${1.068 + p * (.014 + energy * .012)}) translate3d(${direction * p * 1.5 * energy}%, ${alternate * (-7 + p * 15) * energy}%, 0) rotate(${direction * (.38 + energy * .26)}deg)`, transformOrigin: "center" };
    case "focus-orbit": return { transform: `scale(${1.125 - p * (.022 + energy * .016)}) translate3d(${Math.cos((p + profile.phase) * Math.PI) * direction * 2.8 * energy}%, ${Math.sin((p + profile.phase) * Math.PI) * alternate * 2 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "timeline-sweep": return { transform: `scale(${1.045 + p * (.016 + energy * .013)}) translate3d(${(-1 + p * 2) * direction * 2.4 * energy}%, ${alternate * (.5 + sway * .3)}%, 0)`, transformOrigin: `${originX} center` };
    case "stat-punch": return { transform: `scale(${1.02 + Math.sin((p + profile.phase) * Math.PI) * (.035 + energy * .026)}) translate3d(${direction * sway * .36}%, ${alternate * p * 1.05 * energy}%, 0)`, transformOrigin: "center" };
    case "curtain-reveal": return { transform: `scale(${1.15 - p * (.038 + energy * .024)}) translate3d(${direction * (1 - p) * 2.7 * energy}%, ${alternate * sway * .45}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "chapter-cascade": return { transform: `scale(${1.015 + p * (.032 + energy * .018)}) translate3d(${direction * p * 1.05 * energy}%, ${alternate * (-3.5 + p * 7) * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "occlusion-track": return { transform: `scale(${1.04 + p * .04}) translate3d(${direction * p * 4.2 * energy}%, ${alternate * p * 1.8 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "material-flow": return { transform: `scale(${1.02 + Math.sin(p * Math.PI) * .07}) translate3d(${direction * p * 2.8 * energy}%, ${alternate * p * 2.4 * energy}%, 0) rotate(${Math.sin((p + profile.phase) * Math.PI) * 1.1}deg)`, transformOrigin: `${originX} ${originY}` };
    case "echo-trail": return { transform: `scale(${1.035 + p * .025}) translate3d(${direction * p * 3.8 * energy}%, ${alternate * p * 3.2 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "autopsy-peel": return { transform: `scale(${1.08 - p * .035}) translate3d(${direction * (1 - p) * 2.2 * energy}%, ${alternate * (1 - p) * 2.2 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "trajectory-draw": return { transform: `scale(${1.03 + p * .02}) translate3d(${direction * p * 3.4 * energy}%, ${alternate * p * 1.2 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "mirror-drift": return { transform: `scale(${1.045 + p * .02}) translate3d(${direction * p * 2.3 * energy}%, ${alternate * Math.sin(p * Math.PI) * 3 * energy}%, 0) scaleX(${1 + Math.sin((p + profile.phase) * Math.PI) * .018})`, transformOrigin: `${originX} ${originY}` };
    case "causal-rewind": return { transform: `scale(${1.04 + p * .04}) translate3d(${direction * (p < .5 ? p : 1 - p) * 3.2 * energy}%, ${alternate * p * 1.3 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "surface-scan": return { transform: `scale(${1.035 + p * .03}) translate3d(${direction * p * 1.7 * energy}%, ${alternate * p * 2.8 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "radial-orbit": return { transform: `scale(${.99 + p * .07}) translate3d(${Math.cos((p + profile.phase) * Math.PI * 2) * direction * 2.2 * energy}%, ${Math.sin((p + profile.phase) * Math.PI * 2) * alternate * 2.2 * energy}%, 0) rotate(${Math.sin((p + profile.phase) * Math.PI * 2) * 1.4}deg)`, transformOrigin: "center" };
    case "gravity-pivot": return { transform: `scale(${1.03 + p * .025}) translate3d(${direction * p * 1.4 * energy}%, ${alternate * p * 1.4 * energy}%, 0) rotate(${(p - .5) * 3.5 * energy}deg)`, transformOrigin: "center" };
    case "witness-lock": return { transform: `scale(${1.025 + p * .02}) translate3d(${direction * p * .8 * energy}%, ${alternate * p * .8 * energy}%, 0)`, transformOrigin: "center" };
    case "seam-stitch": return { transform: `scale(${1.04 + p * .035}) translate3d(${direction * p * 2.5 * energy}%, ${alternate * p * 2 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
    case "cinematic-push":
    default: return { transform: `scale(${1.03 + p * (.043 + energy * .022)}) translate3d(${direction * p * 1.95 * energy}%, ${alternate * p * 1.3 * energy}%, 0)`, transformOrigin: `${originX} ${originY}` };
  }
}

function ImageLayer({ slot, index, mediaBaseUrl, motion, motionProgress = 0, style }: { slot: RenderSlot; index: number; mediaBaseUrl?: string; motion: MotionTemplateMotion; motionProgress?: number; style?: React.CSSProperties }) {
  const src = mediaUrl(slot, mediaBaseUrl);
  const profile = React.useContext(MotionProfileContext);
  const imageStyle = imageMotion(motion, profile, index, motionProgress);
  return <div style={{ position: "relative", width: "100%", height: "100%", minWidth: 0, minHeight: 0, overflow: "hidden" }}>
    {src
      ? <Img src={src} style={{ width: "100%", height: "100%", objectFit: slot.cropMode, ...imageStyle, ...style }} />
      : <Placeholder slot={slot} index={index} motionStyle={{ ...imageStyle, ...style }} />}
  </div>;
}

function assetUrl(assetId: string, mediaBaseUrl?: string): string {
  if (!assetId || !mediaBaseUrl) return "";
  const url = new URL(mediaBaseUrl);
  url.pathname = url.pathname.replace(/\/$/, "") + "/" + encodeURIComponent(assetId);
  return url.toString();
}

function CenteredCardBackground({ draft, slot, index, mediaBaseUrl, motion, motionProgress }: { draft: TemplateVideoDraft; slot: RenderSlot; index: number; mediaBaseUrl?: string; motion: MotionTemplateMotion; motionProgress: number }) {
  const videoSrc = draft.backgroundMode === "video" ? assetUrl(draft.backgroundVideoAssetId, mediaBaseUrl) : "";
  const { fps } = useVideoConfig();
  if (videoSrc) {
    const video = <OffthreadVideo src={videoSrc} muted style={{ width: "100%", height: "100%", objectFit: "cover", filter: "brightness(.58) saturate(.9)" }} />;
    const loopDuration = draft.backgroundVideoDurationSeconds > 0 ? Math.max(1, Math.round(draft.backgroundVideoDurationSeconds * fps)) : 0;
    return <AbsoluteFill style={{ background: draft.background }}>{loopDuration ? <Loop durationInFrames={loopDuration}>{video}</Loop> : video}<AbsoluteFill style={{ background: "linear-gradient(180deg, rgba(6,9,18,.36), rgba(6,9,18,.7))" }} /></AbsoluteFill>;
  }
  return <AbsoluteFill><ImageLayer slot={slot} index={index} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} style={{ filter: "brightness(.58) saturate(.9)" }} /><AbsoluteFill style={{ background: "linear-gradient(180deg, rgba(6,9,18,.32), rgba(6,9,18,.72))" }} /></AbsoluteFill>;
}

function renderCenteredAudioCard(draft: TemplateVideoDraft, slots: RenderSlot[], activeIndex: number, mediaBaseUrl: string | undefined, accent: string, motion: MotionTemplateMotion, motionProgress: number) {
  const active = slots[activeIndex] || slots[0];
  if (!active) return null;
  const cardIndex = activeIndex % 5;
  const entry = Math.min(1, Math.max(0, motionProgress * 1.7));
  const directions = ["translate3d(0, 34px, 0)", "scale(.82)", "translate3d(-72px, 0, 0)", "translate3d(72px, 0, 0) rotate(-3deg)", "translate3d(0, -26px, 0) scale(.94)"];
  const transform = directions[cardIndex];
  const easing = cardIndex === 1 ? "scale(" + (.82 + entry * .18) + ")" : "translate3d(0, 0, 0) " + (entry < 1 ? transform : "");
  const cardCaption = active.caption || active.role;
  return <AbsoluteFill>
    <CenteredCardBackground draft={draft} slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} />
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", padding: "7% 7%", pointerEvents: "none" }}>
      <div style={{ width: "78%", minHeight: "31%", padding: "5% 6%", borderRadius: 30, border: "1px solid " + accent + "aa", background: "rgba(8,12,24,.84)", boxShadow: "0 24px 90px rgba(0,0,0,.44), 0 0 0 10px " + accent + "16", opacity: entry, transform: easing, transformOrigin: "center", color: "#f8fafc", fontFamily: "Arial, sans-serif", display: "flex", flexDirection: "column", justifyContent: "center" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", color: accent, fontSize: 18, fontWeight: 900, letterSpacing: 3, textTransform: "uppercase" }}><span>{String(active.role).slice(0, 24)}</span><span>{String(activeIndex + 1).padStart(2, "0")}</span></div>
        <div style={{ marginTop: 22, fontSize: 60, lineHeight: 1.04, fontWeight: 850, letterSpacing: -.8 }}>{cardCaption}</div>
        <div style={{ display: "flex", alignItems: "end", gap: 6, height: 46, marginTop: 30, opacity: .84 }}>{Array.from({ length: 28 }, (_, index) => <i key={index} style={{ display: "block", width: 5, height: (14 + ((index * 13 + activeIndex * 9) % 27) * (.75 + motionProgress * .25)) + "px", borderRadius: 4, background: index % 4 === 0 ? "#fff" : accent }} />)}</div>
        <div style={{ marginTop: 22, color: "rgba(255,255,255,.62)", fontSize: 18, letterSpacing: 1.8 }}>AUDIO · TEXTE · IMAGE / VIDÉO</div>
      </div>
    </AbsoluteFill>
  </AbsoluteFill>;
}

function modularExplainerPhase(activeIndex: number, total: number): string {
  const position = activeIndex / Math.max(1, total - 1);
  if (position < .18) return "QUESTION";
  if (position < .48) return "MÉCANISME";
  if (position < .78) return "EXEMPLE";
  return "CONCLUSION";
}

function renderModularExplainer(slots: RenderSlot[], activeIndex: number, mediaBaseUrl: string | undefined, accent: string, motion: MotionTemplateMotion, motionProgress: number) {
  const active = slots[activeIndex] || slots[0];
  const previous = slots[Math.max(0, activeIndex - 1)] || active;
  const next = slots[Math.min(slots.length - 1, activeIndex + 1)] || active;
  if (!active) return null;
  const phase = modularExplainerPhase(activeIndex, slots.length);
  return <AbsoluteFill style={{ padding: 28, background: "#081a2b" }}>
    <div style={{ position: "absolute", inset: 18, border: `1px solid ${accent}55`, borderRadius: 28, pointerEvents: "none" }} />
    <div style={{ position: "relative", height: "67%", overflow: "hidden", border: `2px solid ${accent}aa`, borderRadius: 26, background: "#0b1018", boxShadow: `0 0 0 8px ${accent}12, 0 24px 70px rgba(0,0,0,.35)` }}>
      <ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} />
      <div style={{ position: "absolute", inset: 0, background: "linear-gradient(180deg, rgba(5,12,22,.06) 40%, rgba(5,12,22,.86) 100%)", pointerEvents: "none" }} />
      <div style={{ position: "absolute", top: 24, left: 24, padding: "8px 12px", borderRadius: 99, background: `${accent}e8`, color: "#06111e", fontFamily: "Arial, sans-serif", fontSize: 18, fontWeight: 900, letterSpacing: 2 }}>{phase}</div>
      <div style={{ position: "absolute", right: 24, top: 24, padding: "8px 12px", border: `1px solid ${accent}bb`, borderRadius: 99, background: "rgba(3,10,19,.72)", color: "#e9f8ff", fontFamily: "Arial, sans-serif", fontSize: 17, fontWeight: 800 }}>{String(activeIndex + 1).padStart(2, "0")} / {slots.length}</div>
      <div style={{ position: "absolute", left: 28, right: 28, bottom: 24, color: "#f8fafc", fontFamily: "Arial, sans-serif" }}>
        <div style={{ color: accent, fontSize: 17, fontWeight: 850, letterSpacing: 2, textTransform: "uppercase" }}>{active.role}</div>
        {active.caption ? <div style={{ marginTop: 7, fontSize: 31, fontWeight: 800, lineHeight: 1.08 }}>{active.caption}</div> : null}
      </div>
    </div>
    <div style={{ position: "absolute", left: "11%", right: "11%", top: "69.5%", height: 6, borderRadius: 9, background: "rgba(255,255,255,.18)" }}><div style={{ width: `${((activeIndex + 1) / slots.length) * 100}%`, height: "100%", borderRadius: 9, background: accent, boxShadow: `0 0 18px ${accent}88` }} /></div>
    <div style={{ position: "absolute", left: 28, right: 28, bottom: 34, height: "22%", display: "grid", gridTemplateColumns: "1fr 1.35fr 1fr", gap: 10 }}>
      {[previous, active, next].map((slot, index) => <div key={`${slot.id}-${index}`} style={{ position: "relative", overflow: "hidden", border: `${index === 1 ? 3 : 1}px solid ${index === 1 ? accent : "rgba(255,255,255,.22)"}`, borderRadius: 14, background: "#0b1018" }}><ImageLayer slot={slot} index={slot.index - 1} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ position: "absolute", left: 8, bottom: 7, padding: "4px 6px", borderRadius: 5, background: "rgba(3,10,19,.76)", color: index === 1 ? accent : "#dbeafe", fontFamily: "Arial, sans-serif", fontSize: 13, fontWeight: 800 }}>{index === 0 ? "AVANT" : index === 1 ? "ACTUEL" : "APRÈS"}</div></div>)}
    </div>
  </AbsoluteFill>;
}

function renderLayout(layout: MotionTemplateDefinition["layout"], slots: RenderSlot[], activeIndex: number, mediaBaseUrl: string | undefined, accent: string, motion: MotionTemplateMotion, motionProgress: number, templateId = "", draft?: TemplateVideoDraft) {
  const active = slots[activeIndex] || slots[0];
  const next = slots[(activeIndex + 1) % Math.max(1, slots.length)] || active;
  const previous = slots[Math.max(0, activeIndex - 1)] || active;
  if (!active) return null;
  if (templateId === "audio-centered-cards" && draft) return renderCenteredAudioCard(draft, slots, activeIndex, mediaBaseUrl, accent, motion, motionProgress);
  if (templateId === "explainer-vertical-modular") return renderModularExplainer(slots, activeIndex, mediaBaseUrl, accent, motion, motionProgress);
  if (layout === "detail-pair") return <AbsoluteFill style={{ display: "grid", gridTemplateRows: "68% 32%", gap: 5, background: "#0b1018" }}><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 5 }}><ImageLayer slot={previous} index={Math.max(0, activeIndex - 1)} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><ImageLayer slot={next} index={(activeIndex + 1) % slots.length} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></div></AbsoluteFill>;
  if (layout === "collage-three") return <AbsoluteFill style={{ display: "grid", gridTemplateColumns: "1.35fr 1fr", gridTemplateRows: "1fr 1fr", gap: 8, padding: 26, background: "#0b1018" }}><div style={{ gridRow: "1 / -1", borderRadius: 20, overflow: "hidden" }}><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></div><div style={{ borderRadius: 20, overflow: "hidden" }}><ImageLayer slot={next} index={(activeIndex + 1) % slots.length} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></div><div style={{ borderRadius: 20, overflow: "hidden" }}><ImageLayer slot={previous} index={Math.max(0, activeIndex - 1)} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></div></AbsoluteFill>;
  if (layout === "split-compare") return <AbsoluteFill style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 5, background: "#0b1018" }}><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><ImageLayer slot={next} index={(activeIndex + 1) % slots.length} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></AbsoluteFill>;
  if (layout === "filmstrip") return <AbsoluteFill style={{ padding: "5% 0", display: "grid", gridTemplateRows: "1fr 23%", gap: 16, background: "#0b1018" }}><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ display: "flex", gap: 8, padding: "0 26px", overflow: "hidden" }}>{[previous, active, next].map((slot, index) => <div key={`${slot.id}-${index}`} style={{ flex: 1, borderRadius: 14, overflow: "hidden", border: index === 1 ? `4px solid ${accent}` : "2px solid rgba(255,255,255,.18)" }}><ImageLayer slot={slot} index={slot.index - 1} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></div>)}</div></AbsoluteFill>;
  if (layout === "annotated-card") return <AbsoluteFill style={{ padding: 30, background: "#0b1018" }}><div style={{ position: "relative", height: "100%", overflow: "hidden", borderRadius: 24 }}><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ position: "absolute", top: "25%", right: "10%", width: 180, height: 180, border: `5px solid ${accent}`, borderRadius: "50%", boxShadow: `0 0 0 12px ${accent}33` }} /></div></AbsoluteFill>;
  if (layout === "timeline") return <AbsoluteFill><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ position: "absolute", left: 70, right: 70, bottom: 112, height: 8, borderRadius: 8, background: "rgba(255,255,255,.25)" }}><div style={{ height: "100%", width: `${((activeIndex + 1) / slots.length) * 100}%`, borderRadius: 8, background: accent }} /></div></AbsoluteFill>;
  if (layout === "proof-stats") return <AbsoluteFill><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ position: "absolute", top: 120, left: 72, padding: "18px 22px", borderRadius: 16, background: "rgba(8,10,18,.74)", borderLeft: `6px solid ${accent}`, color: "white", fontFamily: "Arial, sans-serif", fontSize: 42, fontWeight: 800 }}>{String(Math.round(((activeIndex + 1) / slots.length) * 100)).padStart(2, "0")} %</div></AbsoluteFill>;
  if (layout === "reveal-cta") return <AbsoluteFill><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /><div style={{ position: "absolute", inset: 0, background: `linear-gradient(180deg, transparent 35%, ${accent}55 100%)` }} /></AbsoluteFill>;
  return <AbsoluteFill><ImageLayer slot={active} index={activeIndex} mediaBaseUrl={mediaBaseUrl} motion={motion} motionProgress={motionProgress} /></AbsoluteFill>;
}

function sceneFilter(effect: MotionTemplateEffect): string {
  switch (effect) {
    case "product-clean": return "saturate(1.04) contrast(1.04) brightness(1.05)";
    case "local-warm": return "saturate(1.16) sepia(.08) contrast(1.05)";
    case "tutorial-blueprint": return "saturate(.88) contrast(1.12)";
    case "transformation-flash": return "saturate(1.26) contrast(1.18)";
    case "data-grid": return "saturate(.8) contrast(1.17)";
    case "testimonial-glow": return "saturate(1.08) brightness(1.06)";
    case "travel-film": return "saturate(.94) contrast(1.14) sepia(.08)";
    case "estate-editorial": return "saturate(.88) brightness(1.13) contrast(1.02)";
    case "recipe-macro": return "saturate(1.24) contrast(1.08) brightness(1.04)";
    case "fitness-pulse": return "saturate(1.2) contrast(1.2)";
    case "launch-neon": return "saturate(1.35) contrast(1.22)";
    case "story-contrast":
    default: return "contrast(1.13) saturate(1.06)";
  }
}

function transitionStyle(transition: MotionTemplateTransition, profile: MotionTemplateMotionProfile, progress: number, layer: TransitionLayer): React.CSSProperties {
  const current = layer === "current";
  const entering = current ? progress : 1 - progress;
  const horizontal = profile.x || (profile.id.length % 2 ? 1 : -1);
  const vertical = profile.y || (profile.id.length % 2 ? 1 : -1);
  const energy = profile.intensity;
  switch (transition) {
    case "vertical-wipe": return current ? { transform: `translateY(${vertical * (1 - progress) * 100}%)` } : { transform: `translateY(${vertical * -progress * (11 + energy * 4)}%)`, opacity: entering };
    case "grid-pop": return current ? { opacity: progress, transform: `scale(${.79 + progress * (.13 + energy * .08)})` } : { opacity: entering, transform: `scale(${1 + progress * (.045 + energy * .04)})` };
    case "side-swipe": return current ? { transform: `translateX(${horizontal * (1 - progress) * 100}%)` } : { transform: `translateX(${horizontal * -progress * (20 + energy * 8)}%)`, opacity: entering };
    // The flash itself is rendered as a separate overlay. Keeping filters out of
    // this transition preserves the template's own visual treatment underneath.
    case "frame-flash": return { opacity: current ? progress : entering };
    case "focus-iris": return current ? { clipPath: `circle(${15 + progress * 125}% at ${50 + horizontal * 16}% ${48 + vertical * 14}%)` } : { opacity: entering };
    case "progress-wipe": return current ? { clipPath: `inset(0 ${horizontal > 0 ? Math.max(0, (1 - progress) * 100) : 0}% 0 ${horizontal < 0 ? Math.max(0, (1 - progress) * 100) : 0}%)` } : { opacity: entering };
    case "number-punch": return current ? { opacity: progress, transform: `scale(${1.15 + energy * .05 - progress * (.14 + energy * .04)})` } : { opacity: entering, transform: `scale(${1 - progress * (.045 + energy * .04)})` };
    case "curtain-open": return current ? { clipPath: `polygon(${50 - progress * 50}% 0, ${50 + progress * 50}% 0, ${50 + progress * 50}% 100%, ${50 - progress * 50}% 100%)` } : { opacity: entering };
    case "chapter-fade": return current ? { opacity: progress, transform: `translateY(${vertical * (1 - progress) * (5 + energy * 3)}%)` } : { opacity: entering, transform: `translateY(${vertical * -progress * (2 + energy * 2)}%)` };
    case "occlusion-cover": return current ? { clipPath: `inset(${vertical > 0 ? 0 : (1 - progress) * 100}% ${horizontal < 0 ? 0 : (1 - progress) * 100}% ${vertical < 0 ? 0 : (1 - progress) * 100}% ${horizontal > 0 ? 0 : (1 - progress) * 100}%)` } : { opacity: entering, transform: `scale(${1 + progress * .035})` };
    case "material-bloom": return current ? { opacity: progress, transform: `scale(${.72 + progress * .28}) rotate(${(1 - progress) * horizontal * 2.5}deg)` } : { opacity: entering, transform: `scale(${1 + progress * .06})` };
    case "echo-offset": return current ? { opacity: progress, transform: `translate3d(${horizontal * (1 - progress) * 8}%, ${vertical * (1 - progress) * 5}%, 0)` } : { opacity: entering, transform: `translate3d(${horizontal * progress * -3}%, ${vertical * progress * -2}%, 0)` };
    case "layer-peel": return current ? { clipPath: `inset(${(1 - progress) * 100}% 0 0 0)`, transform: `translateY(${vertical * (1 - progress) * 3}%)` } : { opacity: entering };
    case "path-draw": return current ? { opacity: progress, clipPath: `inset(0 ${horizontal > 0 ? (1 - progress) * 100 : 0}% 0 ${horizontal < 0 ? (1 - progress) * 100 : 0}%)` } : { opacity: entering };
    case "mirror-snap": return current ? { opacity: progress, transform: `scaleX(${horizontal > 0 ? progress : 1})` } : { opacity: entering, transform: `scaleX(${horizontal > 0 ? 1 : progress})` };
    case "causal-rewind": return current ? { opacity: progress, transform: `scale(${1.08 - progress * .08}) rotate(${(1 - progress) * horizontal * 1.8}deg)` } : { opacity: entering, transform: `scale(${1 - progress * .04})` };
    case "surface-wipe": return current ? { clipPath: `inset(${vertical > 0 ? 0 : (1 - progress) * 100}% 0 ${vertical < 0 ? 0 : (1 - progress) * 100}% 0)` } : { opacity: entering };
    case "radial-collapse": return current ? { opacity: progress, clipPath: `circle(${progress * 75 + 10}% at 50% 50%)`, transform: `rotate(${(1 - progress) * horizontal * 4}deg)` } : { opacity: entering };
    case "gravity-turn": return current ? { opacity: progress, transform: `rotate(${(1 - progress) * horizontal * 8}deg) translateY(${vertical * (1 - progress) * 4}%)` } : { opacity: entering };
    case "witness-swap": return current ? { opacity: progress, transform: `translateX(${horizontal * (1 - progress) * 9}%)` } : { opacity: entering, transform: `translateX(${horizontal * progress * -4}%)` };
    case "seam-join": return current ? { opacity: progress, clipPath: `inset(0 ${horizontal > 0 ? (1 - progress) * 100 : 0}% 0 ${horizontal < 0 ? (1 - progress) * 100 : 0}%)` } : { opacity: entering };
    case "soft-dissolve":
    default: return { opacity: current ? progress : entering };
  }
}

function EffectOverlay({ effect, accent, frame, profile }: { effect: MotionTemplateEffect; accent: string; frame: number; profile: MotionTemplateMotionProfile }) {
  const pulse = .3 + Math.sin(frame / (8 / profile.tempo) + profile.phase * Math.PI) * (.055 + profile.intensity * .025);
  const x = 50 + profile.x * 29;
  const y = 50 + profile.y * 25;
  const shared: React.CSSProperties = { pointerEvents: "none" };
  if (effect === "product-clean") return <AbsoluteFill style={{ ...shared, background: `linear-gradient(${116 + profile.x * 14}deg, rgba(255,255,255,.13), transparent ${28 + profile.intensity * 4}%, transparent 72%, rgba(255,255,255,.08))` }} />;
  if (effect === "local-warm") return <AbsoluteFill style={{ ...shared, background: `radial-gradient(circle at ${x}% ${y}%, rgba(255,184,91,.27), transparent ${34 + profile.intensity * 4}%), linear-gradient(180deg, rgba(127,52,18,.08), rgba(83,29,8,.18))`, mixBlendMode: "screen" }} />;
  if (effect === "tutorial-blueprint") return <AbsoluteFill style={{ ...shared, opacity: .36, backgroundImage: "linear-gradient(rgba(127,205,255,.24) 1px, transparent 1px), linear-gradient(90deg, rgba(127,205,255,.24) 1px, transparent 1px)", backgroundSize: `${64 + Math.round(profile.intensity * 12)}px ${64 + Math.round(profile.intensity * 12)}px`, border: "2px solid rgba(127,205,255,.34)" }} />;
  if (effect === "transformation-flash") return <AbsoluteFill style={{ ...shared, opacity: pulse, background: `linear-gradient(90deg, ${accent}66, transparent 40%, rgba(126,225,255,.35))`, mixBlendMode: "screen" }} />;
  if (effect === "data-grid") return <AbsoluteFill style={{ ...shared, opacity: .38, backgroundImage: "linear-gradient(90deg, rgba(198,238,255,.22) 1px, transparent 1px), linear-gradient(rgba(198,238,255,.18) 1px, transparent 1px)", backgroundSize: "90px 90px", boxShadow: "inset 0 0 120px rgba(2,13,34,.66)" }} />;
  if (effect === "testimonial-glow") return <AbsoluteFill style={{ ...shared, background: `radial-gradient(circle at ${x}% ${y}%, ${accent}42, transparent 23%), radial-gradient(circle at ${100 - x}% ${100 - y}%, rgba(255,218,147,.28), transparent 26%)`, mixBlendMode: "screen" }} />;
  if (effect === "travel-film") return <AbsoluteFill style={{ ...shared, opacity: .42, backgroundImage: "repeating-radial-gradient(circle at 17% 21%, rgba(255,255,255,.19) 0 1px, transparent 1px 4px)", backgroundSize: "7px 7px", boxShadow: "inset 0 0 150px rgba(54,24,9,.5)" }} />;
  if (effect === "estate-editorial") return <AbsoluteFill style={{ ...shared, background: "linear-gradient(115deg, rgba(255,255,255,.24), transparent 29%), radial-gradient(circle at 50% 35%, transparent 38%, rgba(17,29,43,.35) 100%)" }} />;
  if (effect === "recipe-macro") return <AbsoluteFill style={{ ...shared, background: "radial-gradient(circle at 64% 42%, rgba(255,198,84,.24), transparent 34%), linear-gradient(0deg, rgba(116,31,7,.2), transparent 45%)", mixBlendMode: "screen" }} />;
  if (effect === "fitness-pulse") return <AbsoluteFill style={{ ...shared, display: "flex", alignItems: "center", justifyContent: "center" }}><div style={{ width: 600, height: 600, border: `6px solid ${accent}`, borderRadius: "50%", opacity: pulse, transform: `scale(${.7 + (Math.sin(frame / 8) + 1) * .12})` }} /></AbsoluteFill>;
  if (effect === "launch-neon") return <AbsoluteFill style={{ ...shared, opacity: .48, backgroundImage: `linear-gradient(${accent}55 1px, transparent 1px), linear-gradient(90deg, rgba(70,233,255,.34) 1px, transparent 1px)`, backgroundSize: "78px 78px", boxShadow: `inset 0 0 130px ${accent}70` }} />;
  return <AbsoluteFill style={{ ...shared, background: "linear-gradient(180deg, rgba(7,10,21,.32), transparent 42%, rgba(7,10,21,.5))" }} />;
}

function AutomationOverlay({ mode, accent, frame, durationInFrames, profile, text, anchor, variant }: { mode: MotionTemplateAutomationMode; accent: string; frame: number; durationInFrames: number; profile: MotionTemplateMotionProfile; text: string; anchor: string; variant: number }) {
  if (mode === "standard-story") return null;
  const progress = interpolate(frame, [0, Math.max(1, durationInFrames - 1)], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const pulse = .78 + Math.sin((frame / 10) + profile.phase * Math.PI) * .18;
  const label = text || anchor || "EFFET AUTOMATISÉ";
  const badge = <div style={{ position: "absolute", left: 70, top: 150, maxWidth: 700, padding: "8px 12px", border: `1px solid ${accent}aa`, borderRadius: 999, background: "rgba(5,10,18,.68)", color: accent, fontSize: 18, fontWeight: 800, letterSpacing: 2, textTransform: "uppercase" }}>{label}</div>;
  const shared: React.CSSProperties = { pointerEvents: "none", overflow: "hidden" };
  switch (mode) {
    case "occlusion-portal": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", top: 0, bottom: 0, left: `${progress * 100 - 42}%`, width: "42%", background: `linear-gradient(90deg, transparent, ${accent}33 18%, rgba(3,8,15,.94) 52%, ${accent}55)`, borderLeft: `4px solid ${accent}`, borderRight: `2px solid ${accent}99`, boxShadow: `0 0 45px ${accent}66` }} /><div style={{ position: "absolute", top: "31%", left: `${progress * 100 - 6}%`, width: 90, height: 90, border: `4px solid ${accent}`, borderRadius: "50%", opacity: pulse }} /></AbsoluteFill>;
    case "material-reveal": return <AbsoluteFill style={shared}>{badge}{[0, 1, 2].map((index) => <div key={index} style={{ position: "absolute", left: `${32 + index * 16 + Math.sin(frame / 15 + index) * 3}%`, top: `${47 + Math.cos(frame / 19 + index) * 10}%`, width: 180 + index * 54, height: 180 + index * 34, borderRadius: "50% 42% 58% 47%", background: `${accent}${index === 0 ? "77" : index === 1 ? "44" : "26"}`, filter: "blur(2px)", transform: `translate(-50%, -50%) rotate(${frame * (index + 1) * .35}deg) scale(${.7 + progress * .4})` }} />)}</AbsoluteFill>;
    case "temporal-echo": return <AbsoluteFill style={shared}>{badge}{[0, 1, 2].slice(0, 1 + variant).map((index) => <div key={index} style={{ position: "absolute", inset: `${22 + index * 5}% ${18 + index * 4}% ${24 + index * 3}% ${20 + index * 3}%`, border: `${index === 0 ? 5 : 3}px solid ${accent}${index === 0 ? "aa" : "55"}`, opacity: (1 - index * .22) * pulse, transform: `translate3d(${(index + 1) * profile.x * 3}%, ${(index + 1) * profile.y * 2}%, 0) rotate(${(index - 1) * 1.2}deg)` }} />)}</AbsoluteFill>;
    case "visual-autopsy": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", inset: "25% 14% 22%", border: `3px solid ${accent}bb`, opacity: pulse }} />{[0, 1, 2].map((index) => <div key={index} style={{ position: "absolute", left: `${22 + index * 20}%`, top: `${35 + (index % 2) * 18}%`, width: `${15 + index * 4}%`, height: `${10 + index * 3}%`, border: `2px dashed ${accent}99`, transform: `translate(${(1 - progress) * profile.x * (index + 1) * 6}%, ${(1 - progress) * profile.y * (index + 1) * 5}%)` }} />)}</AbsoluteFill>;
    case "trajectory-map": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "15%", top: "70%", width: "70%", height: 5, borderRadius: 5, background: accent, transformOrigin: "left center", transform: `rotate(${-30 + profile.x * 8}deg) scaleX(${.25 + progress * .85})`, boxShadow: `0 0 18px ${accent}` }} />{[0, 1, 2].map((index) => <div key={index} style={{ position: "absolute", left: `${20 + index * 25}%`, top: `${67 - index * 15}%`, width: 20 + index * 8, height: 20 + index * 8, borderRadius: "50%", background: accent, boxShadow: `0 0 0 8px ${accent}33`, opacity: progress >= index / 3 ? 1 : .25 }} />)}</AbsoluteFill>;
    case "mirror-future": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", inset: 0, background: `linear-gradient(135deg, transparent 49.7%, ${accent}cc 50%, transparent 50.3%)`, opacity: .75 }} /><div style={{ position: "absolute", right: "15%", top: "28%", width: "30%", height: "24%", border: `3px solid ${accent}`, opacity: pulse, transform: `scaleX(${1 + Math.sin(frame / 18) * .08}) skewX(${profile.x * 4}deg)` }} /><span style={{ position: "absolute", right: "15%", top: "54%", color: accent, fontSize: 18, fontWeight: 800, letterSpacing: 3 }}>REFLET +{Math.round(progress * 3)}s</span></AbsoluteFill>;
    case "causal-loop": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "25%", top: "34%", width: "50%", aspectRatio: "1", border: `5px solid ${accent}99`, borderRightColor: "transparent", borderRadius: "50%", transform: `rotate(${progress * 310}deg)`, boxShadow: `0 0 25px ${accent}44` }} /><div style={{ position: "absolute", left: "70%", top: "34%", width: 0, height: 0, borderTop: `16px solid transparent`, borderBottom: `16px solid transparent`, borderLeft: `28px solid ${accent}` }} /></AbsoluteFill>;
    case "surface-scan": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "8%", right: "8%", top: `${18 + progress * 64}%`, height: 5, background: accent, boxShadow: `0 0 24px ${accent}, 0 0 60px ${accent}88` }} /><div style={{ position: "absolute", inset: "18% 8% 18%", border: `1px solid ${accent}66`, backgroundImage: `linear-gradient(${accent}22 1px, transparent 1px), linear-gradient(90deg, ${accent}22 1px, transparent 1px)`, backgroundSize: "70px 70px", opacity: .6 }} /></AbsoluteFill>;
    case "radial-recompose": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "50%", top: "50%", width: 34, height: 34, borderRadius: "50%", background: accent, boxShadow: `0 0 0 14px ${accent}33, 0 0 40px ${accent}` }} />{Array.from({ length: 8 }, (_, index) => <div key={index} style={{ position: "absolute", left: "50%", top: "50%", width: `${18 + variant * 2}%`, height: 12, borderRadius: 12, background: `${accent}${index % 2 ? "88" : "55"}`, transformOrigin: "left center", transform: `rotate(${index * 45 + progress * 80}deg) translateX(${34 + Math.sin(progress * Math.PI) * 20}%)`, opacity: .85 }} />)}</AbsoluteFill>;
    case "gravity-shift": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "50%", top: "16%", width: 4, height: "68%", background: accent, transform: `rotate(${profile.x * 18 + progress * 90}deg)`, transformOrigin: "center" }} />{[0, 1, 2, 3].map((index) => <div key={index} style={{ position: "absolute", left: `${27 + index * 15}%`, top: `${24 + ((frame / 8 + index * 19) % 52)}%`, width: 16 + index * 5, height: 16 + index * 5, borderRadius: "50%", background: accent, opacity: .42 + index * .12 }} />)}</AbsoluteFill>;
    case "object-witness": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "38%", top: "36%", width: "24%", aspectRatio: "1", border: `6px solid ${accent}`, borderRadius: "50%", boxShadow: `0 0 0 16px ${accent}22, 0 0 35px ${accent}66`, transform: `scale(${.92 + Math.sin(frame / 12) * .06})` }} /><div style={{ position: "absolute", left: "18%", right: "18%", top: "68%", borderTop: `2px dashed ${accent}99` }} /><span style={{ position: "absolute", left: "18%", top: "70%", color: accent, fontSize: 18, fontWeight: 800, letterSpacing: 2 }}>OBJET TÉMOIN · VERROUILLÉ</span></AbsoluteFill>;
    case "seam-stitch": return <AbsoluteFill style={shared}>{badge}<div style={{ position: "absolute", left: "-8%", top: "52%", width: "116%", height: 6, background: `repeating-linear-gradient(90deg, ${accent} 0 22px, transparent 22px 36px)`, boxShadow: `0 0 22px ${accent}`, transform: `rotate(${-24 + profile.y * 10}deg) scaleX(${.25 + progress * .9})`, transformOrigin: "left center" }} /><div style={{ position: "absolute", left: `${progress * 100}%`, top: "52%", width: 22, height: 22, borderRadius: "50%", background: "#fff", boxShadow: `0 0 0 8px ${accent}66, 0 0 30px ${accent}` }} /></AbsoluteFill>;
    default: return null;
  }
}

export const TemplateVideoComposition: React.FC<TemplateVideoCompositionProps> = ({ draft, template, mediaBaseUrl }) => {
  const frame = useCurrentFrame();
  const { fps, durationInFrames, width, height } = useVideoConfig();
  const rawSlots = draft.slots as RenderSlot[];
  const isProvidedImageMode = draft.imageMode === "provided-images";
  const suppliedSlots = rawSlots.filter((slot) => Boolean(slot.mediaId));
  const slots = isProvidedImageMode ? (suppliedSlots.length ? suppliedSlots : rawSlots.slice(0, 1)) : rawSlots;
  const slotFrames = Math.max(1, Math.round(fps / 2));
  const sceneFrames = isProvidedImageMode ? durationInFrames / Math.max(1, slots.length) : slotFrames;
  const scenePosition = isProvidedImageMode ? (frame / Math.max(1, durationInFrames)) * slots.length : frame / slotFrames;
  const activeIndex = Math.min(Math.max(0, slots.length - 1), Math.floor(scenePosition));
  const motionProgress = isProvidedImageMode ? Math.min(1, Math.max(0, scenePosition - activeIndex)) : (frame % slotFrames) / slotFrames;
  const sceneFrame = isProvidedImageMode ? frame - activeIndex * sceneFrames : frame % slotFrames;
  const transitionFrames = Math.min(9, Math.max(1, Math.round(sceneFrames * .55)));
  const transitionProgress = activeIndex === 0 ? 1 : interpolate(sceneFrame, [0, transitionFrames], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const progress = interpolate(frame, [0, Math.max(1, durationInFrames - 1)], [0, 1]);
  const fade = interpolate(frame, [0, Math.min(12, durationInFrames / 3), Math.max(1, durationInFrames - 12), durationInFrames], [0, 1, 1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const accent = draft.accent || template.defaultAccent;
  const caption = slots[activeIndex]?.caption || draft.subtitle;
  const sceneBaseStyle: React.CSSProperties = { filter: sceneFilter(template.effect), overflow: "hidden" };
  const previousIndex = Math.max(0, activeIndex - 1);
  const isCenteredCardTemplate = template.id === "audio-centered-cards";
  const audioSrc = assetUrl(draft.voiceAssetId, mediaBaseUrl);
  return <MotionProfileContext.Provider value={template.motionProfile}>
    <AbsoluteFill style={{ background: draft.background || template.defaultBackground, color: "#f8fafc", fontFamily: "Arial, sans-serif", overflow: "hidden" }}>
      {audioSrc ? <Audio src={audioSrc} /> : null}
      {activeIndex > 0 && transitionProgress < 1 ? <AbsoluteFill style={{ ...sceneBaseStyle, ...transitionStyle(template.transition, template.motionProfile, transitionProgress, "previous") }}>{renderLayout(template.layout, slots, previousIndex, mediaBaseUrl, accent, template.motion, motionProgress, template.id, draft)}</AbsoluteFill> : null}
      <AbsoluteFill style={{ ...sceneBaseStyle, ...transitionStyle(template.transition, template.motionProfile, transitionProgress, "current") }}>{renderLayout(template.layout, slots, activeIndex, mediaBaseUrl, accent, template.motion, motionProgress, template.id, draft)}</AbsoluteFill>
      {template.transition === "frame-flash" && transitionProgress < 1 ? <AbsoluteFill style={{ background: "#fff", opacity: (1 - transitionProgress) * .58, pointerEvents: "none" }} /> : null}
      <EffectOverlay effect={template.effect} accent={accent} frame={frame} profile={template.motionProfile} />
      <AutomationOverlay mode={template.automation.mode} accent={accent} frame={frame} durationInFrames={durationInFrames} profile={template.motionProfile} text={draft.automationText} anchor={draft.automationAnchor} variant={draft.automationVariant} />
      <AbsoluteFill style={{ background: "linear-gradient(180deg, rgba(8,10,18,.22), transparent 48%, rgba(8,10,18,.78))", opacity: fade }} />
      <AbsoluteFill style={{ justifyContent: "space-between", padding: isCenteredCardTemplate ? "5% 6%" : "82px 72px 88px", pointerEvents: "none" }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: isCenteredCardTemplate ? 18 : 22, fontWeight: 800, letterSpacing: 3, textTransform: "uppercase" }}><span style={{ color: accent }}>{isCenteredCardTemplate ? "AUDIO / CARDS" : "TRACK / TEMPLATE"}</span><span style={{ opacity: .76 }}>{String(activeIndex + 1).padStart(3, "0")} / {slots.length}</span></div>
        <div>{!isCenteredCardTemplate && draft.showSubtitles && caption ? <div style={{ maxWidth: Math.min(900, width * .78), padding: "20px 24px", borderRadius: 18, background: "rgba(8,10,18,.72)", borderLeft: `6px solid ${accent}`, fontSize: height > width ? 38 : 32, lineHeight: 1.15, fontWeight: 700 }}>{caption}</div> : null}<div style={{ display: "flex", gap: 7, marginTop: isCenteredCardTemplate ? 0 : 26 }}>{Array.from({ length: Math.min(18, slots.length) }, (_, index) => <span key={index} style={{ flex: 1, height: 6, borderRadius: 6, background: index <= activeIndex % 18 ? accent : "rgba(255,255,255,.3)" }} />)}</div></div>
      </AbsoluteFill>
      <div style={{ position: "absolute", right: 28, bottom: 22, color: "rgba(255,255,255,.56)", fontSize: 16 }}>{Math.round(progress * 100)}%</div>
    </AbsoluteFill>
  </MotionProfileContext.Provider>;
};
