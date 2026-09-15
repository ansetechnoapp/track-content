import React from "react";
import { AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";
import type { DynamicTextCue, DynamicTextDraft, DynamicTextTemplate } from "../app/domain/dynamic-text";

export type DynamicTextCompositionProps = {
  draft: DynamicTextDraft;
  template: DynamicTextTemplate;
};

function currentCueIndex(cues: DynamicTextCue[], elapsedUs: number): number {
  const index = cues.findIndex((cue) => elapsedUs >= cue.startUs && elapsedUs < cue.startUs + cue.durationUs);
  return index >= 0 ? index : Math.max(0, cues.length - 1);
}

function safeTextColor(template: DynamicTextTemplate): string {
  return template.id === "advice-card" ? template.primaryColor : "#f8fafc";
}

function zoneStyle(zone: DynamicTextTemplate["safeZone"]): React.CSSProperties {
  if (zone === "upper") return { top: 260, bottom: "auto" };
  if (zone === "center") return { top: "50%", bottom: "auto", transform: "translateY(-50%)" };
  return { top: "auto", bottom: 250 };
}

function wordLine(cues: DynamicTextCue[], activeIndex: number, template: DynamicTextTemplate, draft: DynamicTextDraft) {
  const start = Math.max(0, activeIndex - (template.maxLines === 1 ? 2 : 3));
  const end = Math.min(cues.length, activeIndex + (template.maxLines === 1 ? 3 : 4));
  return cues.slice(start, end).map((cue, index) => {
    const absoluteIndex = start + index;
    const active = absoluteIndex === activeIndex;
    const important = cue.emphasis || active;
    return <span key={cue.id} style={{
      display: "inline-block",
      marginRight: 16,
      color: important ? draft.accentColor : safeTextColor(template),
      opacity: active ? 1 : .72,
      transform: active && template.activeEffect === "keyword-punch" ? "scale(1.08)" : "scale(1)",
      textShadow: active ? "0 0 24px " + draft.accentColor + "99" : "0 3px 12px rgba(0,0,0,.45)",
    }}>{template.id === "hook-impact" ? cue.text.toUpperCase() : cue.text}</span>;
  });
}

export const DynamicTextComposition: React.FC<DynamicTextCompositionProps> = ({ draft, template }) => {
  const frame = useCurrentFrame();
  const { fps, durationInFrames } = useVideoConfig();
  const cues = draft.cues.length ? draft.cues : [{ id: "empty", text: "Votre texte", startUs: 0, durationUs: 1, role: "normal" as const, emphasis: false }];
  const elapsedUs = Math.round((frame / fps) * 1_000_000);
  const activeIndex = Math.min(cues.length - 1, currentCueIndex(cues, elapsedUs));
  const activeCue = cues[activeIndex];
  const entry = spring({ frame: Math.max(0, frame - activeIndex * .5), fps, config: { damping: 18, stiffness: 150, mass: .7 } });
  const progress = interpolate(frame, [0, Math.max(1, durationInFrames - 1)], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const pulse = 1 + Math.sin(frame / 8) * .025;
  const textColor = safeTextColor(template);
  const textTransform = template.enterEffect === "slide-left"
    ? "translateX(" + ((1 - entry) * 100) + "px)"
    : template.enterEffect === "fade-up" || template.enterEffect === "card"
      ? "translateY(" + ((1 - entry) * 48) + "px)"
      : "scale(" + (.86 + entry * .14) + ")";
  const card = template.id === "advice-card";
  const badge = template.id === "cta-final";
  const baseTextStyle: React.CSSProperties = {
    maxWidth: 900,
    color: textColor,
    fontFamily: "Arial, sans-serif",
    fontSize: template.fontSize,
    fontWeight: template.fontWeight,
    lineHeight: 1.08,
    letterSpacing: template.letterSpacing,
    textAlign: "center",
    wordBreak: "break-word",
    transform: template.activeEffect === "cta-pulse" ? textTransform + " scale(" + pulse + ")" : textTransform,
  };
  return <AbsoluteFill style={{
    overflow: "hidden",
    background: "radial-gradient(circle at 50% 32%, " + draft.accentColor + "42, transparent 38%), linear-gradient(145deg, " + draft.backgroundColor + " 0%, #090b12 100%)",
    color: textColor,
    fontFamily: "Arial, sans-serif",
  }}>
    <AbsoluteFill style={{ opacity: .5, background: "linear-gradient(120deg, transparent 25%, " + draft.accentColor + "22 50%, transparent 75%)", transform: "translateX(" + ((progress * 160) - 80) + "px)" }} />
    <div style={{ position: "absolute", left: 70, right: 70, top: 78, display: "flex", justifyContent: "space-between", alignItems: "center", color: textColor, opacity: .68, fontSize: 20, fontWeight: 800, letterSpacing: 3, textTransform: "uppercase" }}>
      <span>TRACK / TEXTE DYNAMIQUE</span>
      <span>{String(activeIndex + 1).padStart(3, "0")} / {String(cues.length).padStart(3, "0")}</span>
    </div>
    <div style={{ position: "absolute", left: 55, right: 55, ...zoneStyle(template.safeZone), display: "flex", justifyContent: "center", padding: "0 15px" }}>
      <div style={{
        position: "relative",
        width: "100%",
        display: "grid",
        justifyItems: "center",
        gap: 18,
        padding: card ? "46px 48px" : "28px 34px",
        borderRadius: card ? 32 : badge ? 24 : 18,
        background: card ? "#f4f8e9" : badge ? draft.accentColor + "24" : "rgba(7, 10, 18, .64)",
        border: badge ? "2px solid " + draft.accentColor + "aa" : "1px solid rgba(255,255,255,.14)",
        boxShadow: card ? "0 24px 80px rgba(0,0,0,.22)" : "0 18px 60px rgba(0,0,0,.28)",
      }}>
        {template.id === "advice-card" ? <div style={{ alignSelf: "start", color: draft.accentColor, fontSize: 18, fontWeight: 900, letterSpacing: 3, textTransform: "uppercase" }}>Conseil {String(activeIndex + 1).padStart(2, "0")}</div> : null}
        <div style={{ ...baseTextStyle, color: card ? template.primaryColor : textColor }}>{wordLine(cues, activeIndex, template, draft)}</div>
        {template.id === "keyword-punch" && activeCue.emphasis ? <div style={{ color: draft.accentColor, fontSize: 20, fontWeight: 850, letterSpacing: 4, textTransform: "uppercase" }}>mot important</div> : null}
        {template.id === "cta-final" ? <div style={{ color: draft.accentColor, fontSize: 18, fontWeight: 900, letterSpacing: 3, textTransform: "uppercase" }}>À toi de jouer</div> : null}
      </div>
    </div>
    {draft.showProgress ? <div style={{ position: "absolute", left: 70, right: 70, bottom: 96, height: 8, overflow: "hidden", borderRadius: 8, background: "rgba(255,255,255,.18)" }}><div style={{ width: (progress * 100) + "%", height: "100%", borderRadius: 8, background: draft.accentColor }} /></div> : null}
    <div style={{ position: "absolute", left: 70, right: 70, bottom: 46, display: "flex", justifyContent: "space-between", color: textColor, opacity: .5, fontSize: 16 }}><span>{template.name}</span><span>{draft.durationSeconds}s</span></div>
  </AbsoluteFill>;
};
